use std::collections::HashSet;
use std::fs;
use std::net::IpAddr;

use tauri::http::{self, Method, StatusCode, header};
use tauri::{AppHandle, Manager, Runtime};

use super::registry::{
    LoadedPlugin, PluginRegistryState, is_path_within_root, normalize_relative_path,
};
use super::types::{PluginNetworkManifest, PluginNetworkMode};
use crate::setup::ApiEndpointConfig;

pub fn register_protocol<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.register_asynchronous_uri_scheme_protocol(
        "slab-plugin",
        |context, request, responder| {
            let app_handle = context.app_handle().clone();
            std::thread::spawn(move || {
                let response = handle_protocol_request(&app_handle, request);
                responder.respond(response);
            });
        },
    )
}

pub fn handle_protocol_request<R: Runtime>(
    app_handle: &AppHandle<R>,
    request: http::Request<Vec<u8>>,
) -> http::Response<Vec<u8>> {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return build_text_response(
            StatusCode::METHOD_NOT_ALLOWED,
            "method not allowed",
            Some("text/plain; charset=utf-8"),
            None,
        );
    }

    let registry = app_handle.state::<PluginRegistryState>();
    // The plugin is named by the host of the address, which is what keeps
    // every plugin page on an origin of its own.
    let (plugin_id, raw_asset_path) = match request.uri().host() {
        // The address every plugin page shared before; it names no plugin.
        Some("localhost") | None => {
            return build_text_response(
                StatusCode::BAD_REQUEST,
                "plugin asset request names no plugin",
                Some("text/plain; charset=utf-8"),
                None,
            );
        }
        Some(plugin_id) => (plugin_id, request.uri().path().trim_start_matches('/')),
    };
    if raw_asset_path.is_empty() {
        return build_text_response(
            StatusCode::BAD_REQUEST,
            "invalid plugin asset path",
            Some("text/plain; charset=utf-8"),
            None,
        );
    }

    let normalized_asset_path = match normalize_relative_path(raw_asset_path) {
        Ok(path) => path,
        Err(error) => {
            return build_text_response(
                StatusCode::BAD_REQUEST,
                &error,
                Some("text/plain; charset=utf-8"),
                None,
            );
        }
    };

    let plugin = match registry.get_plugin(plugin_id) {
        Ok(plugin) => plugin,
        Err(error) => {
            return build_text_response(
                StatusCode::NOT_FOUND,
                &error,
                Some("text/plain; charset=utf-8"),
                None,
            );
        }
    };

    if !plugin.files_sha256.contains_key(&normalized_asset_path) {
        return build_text_response(
            StatusCode::FORBIDDEN,
            "asset is not declared in integrity.filesSha256",
            Some("text/plain; charset=utf-8"),
            None,
        );
    }

    let asset_path = plugin.root_dir.join(&normalized_asset_path);
    if !is_path_within_root(&plugin.root_dir, &asset_path) {
        return build_text_response(
            StatusCode::FORBIDDEN,
            "path traversal detected",
            Some("text/plain; charset=utf-8"),
            None,
        );
    }

    let bytes = match fs::read(&asset_path) {
        Ok(bytes) => bytes,
        Err(e) => {
            return build_text_response(
                StatusCode::NOT_FOUND,
                &format!("failed to read asset: {e}"),
                Some("text/plain; charset=utf-8"),
                None,
            );
        }
    };

    let content_type = mime_guess::from_path(&asset_path).first_or_octet_stream().to_string();
    let csp = if content_type.starts_with("text/html") {
        let api_endpoint = app_handle.state::<ApiEndpointConfig>().inner().clone();
        Some(build_plugin_csp(&plugin.manifest.permissions.network, &api_endpoint))
    } else {
        None
    };

    build_bytes_response(StatusCode::OK, bytes, &content_type, csp.as_deref())
}

/// The address of a plugin's page. The plugin's id is the host, so that every
/// plugin page is on an origin of its own; Windows loads it from the address
/// wry rewrites it to, `http://slab-plugin.<id>/<entry>`.
pub fn plugin_ui_url(plugin: &LoadedPlugin) -> Result<String, String> {
    let host = plugin_page_host(&plugin.manifest.id)?;
    Ok(format!("slab-plugin://{host}/{}", plugin.ui_entry))
}

/// The plugin's id as the host of its page, when nothing about the id makes
/// that address ambiguous.
fn plugin_page_host(plugin_id: &str) -> Result<&str, String> {
    if plugin_id == "localhost" {
        return Err(
            "plugin id `localhost` cannot be the host of a plugin page: it is the address every plugin shared before"
                .to_owned(),
        );
    }
    // What app-core accepts of an installed plugin's id. Anything else, a dot
    // or an upper-case letter included, would not be told apart the same way
    // on every platform.
    let usable = plugin_id.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
    });
    if plugin_id.is_empty() || !usable {
        return Err(format!(
            "plugin id `{plugin_id}` cannot be the host of a plugin page: use lowercase letters, numbers, '-' or '_'"
        ));
    }
    Ok(plugin_id)
}

/// The hosts a plugin page may navigate to, as `is_allowed_navigation` looks
/// them up: an `allowHosts` entry that names a port as `host:port`, every other
/// one as its bare host.
pub fn collect_navigation_allow_hosts(network: &PluginNetworkManifest) -> HashSet<String> {
    if network.mode != PluginNetworkMode::Allowlist {
        return HashSet::new();
    }

    network.allow_hosts.iter().filter_map(|entry| allow_host_key(entry)).collect::<HashSet<_>>()
}

/// Whether the page of the plugin `plugin_id` may go to `url`: its own origin,
/// in the form the host wrote it and in the form Windows loads it as, or a host
/// the manifest allows, on the port its entry names when it names one.
pub fn is_allowed_navigation(
    url: &tauri::Url,
    plugin_id: &str,
    allow_hosts: &HashSet<String>,
) -> bool {
    if is_own_page(url, plugin_id) {
        return true;
    }

    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();

    // An entry that names no port covers every port.
    allow_hosts.contains(&host)
        || url
            .port_or_known_default()
            .is_some_and(|port| allow_hosts.contains(&format!("{host}:{port}")))
}

fn is_own_page(url: &tauri::Url, plugin_id: &str) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    match url.scheme() {
        "slab-plugin" => host == plugin_id,
        "http" | "https" => host == format!("slab-plugin.{plugin_id}"),
        _ => false,
    }
}

/// An `allowHosts` entry as `is_allowed_navigation` looks it up. Entries are
/// read the way the JS backend reads them for `fetch` (`host_matches` in
/// `bin/slab-js-runtime/src/infra/deno/mod.rs`); a page may go where the
/// plugin's backend may fetch, and no further.
fn allow_host_key(entry: &str) -> Option<String> {
    let entry = entry.trim();
    if entry.is_empty() {
        return None;
    }

    let with_scheme = entry.contains("://");
    // On its own, `host:port` is read as a scheme and a path.
    let parsed = if with_scheme {
        tauri::Url::parse(entry)
    } else {
        tauri::Url::parse(&format!("http://{entry}"))
    }
    .ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();

    // A port that is the scheme's own is dropped by the parser, so whether the
    // entry names one is read from the entry itself.
    if with_scheme || names_port(entry) {
        return match parsed.port_or_known_default() {
            Some(port) => Some(format!("{host}:{port}")),
            None => Some(host),
        };
    }

    Some(host)
}

/// Whether an entry ends its host name with `:<port>`.
fn names_port(entry: &str) -> bool {
    let authority = entry.split(['/', '?', '#']).next().unwrap_or_default();
    let after_last_colon = authority.rsplit(':').next().unwrap_or_default();
    !after_last_colon.is_empty() && after_last_colon.bytes().all(|byte| byte.is_ascii_digit())
}

fn build_bytes_response(
    status: StatusCode,
    body: Vec<u8>,
    content_type: &str,
    csp: Option<&str>,
) -> http::Response<Vec<u8>> {
    let mut response = http::Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header("X-Content-Type-Options", "nosniff");

    response = if cfg!(debug_assertions) {
        response.header(header::CACHE_CONTROL, "no-store")
    } else {
        response.header(header::CACHE_CONTROL, "public, max-age=3600")
    };

    if let Some(csp_value) = csp {
        response = response.header("Content-Security-Policy", csp_value);
    }

    response.body(body).unwrap_or_else(|_| http::Response::new(Vec::new()))
}

fn build_text_response(
    status: StatusCode,
    body: &str,
    content_type: Option<&str>,
    csp: Option<&str>,
) -> http::Response<Vec<u8>> {
    build_bytes_response(
        status,
        body.as_bytes().to_vec(),
        content_type.unwrap_or("text/plain; charset=utf-8"),
        csp,
    )
}

fn build_plugin_csp(network: &PluginNetworkManifest, api_endpoint: &ApiEndpointConfig) -> String {
    let mut connect_src = vec!["'self'".to_string()];

    if network.mode == PluginNetworkMode::Allowlist {
        for host in &network.allow_hosts {
            let trimmed = host.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed.contains("://") {
                push_plugin_connect_src(&mut connect_src, trimmed.to_string(), api_endpoint);
            } else {
                push_plugin_connect_src(
                    &mut connect_src,
                    format!("https://{trimmed}"),
                    api_endpoint,
                );
                push_plugin_connect_src(
                    &mut connect_src,
                    format!("http://{trimmed}"),
                    api_endpoint,
                );
            }
        }
    }

    connect_src.sort();
    connect_src.dedup();

    format!(
        "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src {}; base-uri 'none'; frame-ancestors 'none';",
        connect_src.join(" ")
    )
}

fn push_plugin_connect_src(
    connect_src: &mut Vec<String>,
    candidate: String,
    api_endpoint: &ApiEndpointConfig,
) {
    if !is_api_endpoint_origin(&candidate, api_endpoint) {
        connect_src.push(candidate);
    }
}

fn is_api_endpoint_origin(candidate: &str, api_endpoint: &ApiEndpointConfig) -> bool {
    let Ok(candidate_url) = tauri::Url::parse(candidate) else {
        return false;
    };
    let Ok(api_url) = tauri::Url::parse(&api_endpoint.api_origin) else {
        return false;
    };

    let Some(candidate_host) = candidate_url.host_str() else {
        return false;
    };
    let Some(api_host) = api_url.host_str() else {
        return false;
    };

    if candidate_url.port_or_known_default() != api_url.port_or_known_default() {
        return false;
    }
    // On the API's port any host name may stand for this machine — one that
    // resolves to 127.0.0.1, or the IPv4-mapped loopback address — so there the
    // host is not trusted and everything is refused. Ports 80 and 443 are the
    // web's own: refusing them would refuse most of the web, so on those the
    // host name is all that can be checked.
    !matches!(api_url.port_or_known_default(), Some(80 | 443))
        || hosts_match_local_api(candidate_host, api_host)
}

fn hosts_match_local_api(candidate_host: &str, api_host: &str) -> bool {
    candidate_host.eq_ignore_ascii_case(api_host)
        || (is_loopback_host(candidate_host) && is_loopback_host(api_host))
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip_address| ip_address.is_loopback())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    /// A plugin with the id `id`, whose page is `ui/index.html`.
    fn loaded_plugin(id: &str) -> LoadedPlugin {
        let manifest = serde_json::from_value(json!({
            "manifestVersion": 1,
            "id": id,
            "name": id,
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
        }))
        .expect("test manifest");
        LoadedPlugin {
            manifest,
            root_dir: PathBuf::new(),
            ui_entry: "ui/index.html".to_owned(),
            wasm_entry_path: None,
            js_entry_path: None,
            python_entry_path: None,
            files_sha256: HashMap::new(),
        }
    }

    #[test]
    fn a_plugins_page_is_on_a_host_of_its_own() {
        let page = plugin_ui_url(&loaded_plugin("probe-a")).expect("the page's address");
        let page = tauri::Url::parse(&page).expect("the page's address parses");

        assert_eq!(page.scheme(), "slab-plugin");
        assert_eq!(page.host_str(), Some("probe-a"));
        assert_eq!(page.path(), "/ui/index.html");
    }

    #[test]
    fn a_plugins_page_stays_on_its_own_origin_and_the_manifests_hosts() {
        let allowed = HashSet::from(["example.com".to_owned()]);
        let url = |text: &str| tauri::Url::parse(text).expect("a URL");

        // Its own page, as the host wrote it and as Windows loads it.
        for own in
            ["slab-plugin://probe-a/ui/index.html", "http://slab-plugin.probe-a/ui/index.html"]
        {
            assert!(is_allowed_navigation(&url(own), "probe-a", &allowed), "{own}");
        }
        for other in [
            "slab-plugin://probe_b/ui/index.html",
            "http://slab-plugin.probe_b/ui/index.html",
            "https://slab-plugin.probe_b/ui/index.html",
            // The address every plugin shared before.
            "slab-plugin://localhost/probe_b/ui/index.html",
            "http://slab-plugin.localhost/probe_b/ui/index.html",
            "https://example.com.evil.test/",
            "file:///C:/Windows/win.ini",
        ] {
            assert!(!is_allowed_navigation(&url(other), "probe-a", &allowed), "{other}");
        }
        assert!(is_allowed_navigation(&url("https://example.com/x"), "probe-a", &allowed));
    }

    #[test]
    fn navigation_allow_hosts_read_an_entrys_port_the_way_the_js_backend_does() {
        // The same entries as `allowlist_entries_name_a_host_and_its_port` in
        // `bin/slab-js-runtime/src/infra/deno/mod.rs`. A page may go where the
        // plugin's backend may fetch, and no further.
        let url = |text: &str| tauri::Url::parse(text).expect("a URL");
        let allowed = |entry: &str, target: &str| {
            let network = PluginNetworkManifest {
                mode: PluginNetworkMode::Allowlist,
                allow_hosts: vec![entry.to_owned()],
            };
            is_allowed_navigation(
                &url(target),
                "probe-a",
                &collect_navigation_allow_hosts(&network),
            )
        };

        // An entry that names a port covers that port only.
        assert!(allowed("example.com:8443", "https://example.com:8443/x"));
        assert!(allowed("localhost:3000", "http://localhost:3000/x"));
        assert!(allowed("127.0.0.1:3000", "http://127.0.0.1:3000/x"));
        assert!(!allowed("example.com:8443", "https://example.com/x"));
        assert!(!allowed("example.com:8443", "https://example.com:9443/x"));
        assert!(!allowed("example.com:8443", "https://other.com:8443/x"));
        // A port that is the scheme's own matches the address that leaves it out.
        assert!(allowed("example.com:443", "https://example.com/x"));

        // An entry without a port covers every port.
        assert!(allowed("example.com", "https://example.com:8443/x"));
        assert!(allowed("localhost", "http://localhost:3000/x"));

        // An entry with a scheme is compared by its port, the default included.
        assert!(allowed("https://example.com:8443", "https://example.com:8443/x"));
        assert!(!allowed("https://example.com:8443", "https://example.com:9443/x"));
        assert!(!allowed("https://example.com", "https://example.com:8443/x"));
        assert!(allowed("https://example.com", "https://example.com/x"));

        // An entry that names no host covers nothing.
        assert!(!allowed("", "https://example.com/x"));
        assert!(!allowed("example.com:not-a-port", "https://example.com/x"));
    }

    #[test]
    fn an_id_that_cannot_be_a_host_gets_no_page_address() {
        for id in ["probe_b", "x", "123", &"l".repeat(64)] {
            assert!(plugin_ui_url(&loaded_plugin(id)).is_ok(), "{id:?}");
        }
        for id in ["", "localhost", "probe.a", "Probe-A", "probe a", "probe/a"] {
            assert!(plugin_ui_url(&loaded_plugin(id)).is_err(), "{id:?}");
        }
    }

    #[test]
    fn csp_blocks_external_by_default() {
        let csp = build_plugin_csp(
            &PluginNetworkManifest { mode: PluginNetworkMode::Blocked, allow_hosts: Vec::new() },
            &ApiEndpointConfig::desktop(),
        );
        assert!(csp.contains("default-src 'none'"));
        assert!(!csp.contains("https://example.com"));
        assert!(!csp.contains("http://127.0.0.1:3000"));
    }

    #[test]
    fn csp_filters_direct_local_api_access_from_plugin_allowlist() {
        let csp = build_plugin_csp(
            &PluginNetworkManifest {
                mode: PluginNetworkMode::Allowlist,
                allow_hosts: vec![
                    "example.com".to_string(),
                    "127.0.0.1:3000".to_string(),
                    "localhost:3000".to_string(),
                    ApiEndpointConfig::desktop().api_origin,
                ],
            },
            &ApiEndpointConfig::desktop(),
        );

        assert!(csp.contains("https://example.com"));
        assert!(csp.contains("http://example.com"));
        assert!(!csp.contains("http://127.0.0.1:3000"));
        assert!(!csp.contains("https://127.0.0.1:3000"));
        assert!(!csp.contains("http://localhost:3000"));
        assert!(!csp.contains("https://localhost:3000"));
    }

    #[test]
    fn csp_drops_every_host_on_the_api_port_not_only_the_literal_loopback_ones() {
        // Names that resolve to this machine, and the IPv4-mapped loopback
        // address, reach the API as surely as `127.0.0.1` does.
        let csp = build_plugin_csp(
            &PluginNetworkManifest {
                mode: PluginNetworkMode::Allowlist,
                allow_hosts: vec![
                    "127.0.0.1.nip.io:3000".to_string(),
                    "[::ffff:127.0.0.1]:3000".to_string(),
                    "example.com:3000".to_string(),
                    "example.com".to_string(),
                ],
            },
            &ApiEndpointConfig::desktop(),
        );

        assert!(!csp.contains(":3000"), "{csp}");
        assert!(csp.contains("https://example.com"), "{csp}");
        assert!(csp.contains("http://example.com"), "{csp}");
    }

    #[test]
    fn csp_keeps_the_web_when_the_api_sits_on_a_default_port() {
        // Banning port 80 would ban most of the web; there the host name is all
        // that can be checked.
        let api_endpoint = ApiEndpointConfig {
            gateway_bind: String::new(),
            api_origin: "http://192.168.0.42:80".to_owned(),
            connect_src: Vec::new(),
        };
        let csp = build_plugin_csp(
            &PluginNetworkManifest {
                mode: PluginNetworkMode::Allowlist,
                allow_hosts: vec!["example.com".to_string(), "192.168.0.42".to_string()],
            },
            &api_endpoint,
        );

        assert!(csp.contains("http://example.com"), "{csp}");
        assert!(csp.contains("https://example.com"), "{csp}");
        assert!(!csp.contains("http://192.168.0.42"), "{csp}");
    }
}
