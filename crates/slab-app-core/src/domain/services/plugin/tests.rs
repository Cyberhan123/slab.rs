use reqwest::Url;
use serde_json::json;
use slab_utils::hash::sha256_hex_bytes as hash_bytes_hex;
use std::fs;
use std::path::PathBuf;

use super::package::{
    ensure_path_within, load_package_bytes, load_package_bytes_limited, locate_plugin_root,
};
use super::plugin_api_base_url_from_bind_address;
use super::scan::{scan_plugin_dir, scan_plugins};
use super::validation::normalize_relative_path;
use super::view::build_plugin_view;
use super::{
    PluginService, RUNTIME_STATUS_STOPPED, SOURCE_KIND_IMPORT_PACK, SOURCE_KIND_PACKAGE_URL,
};
use crate::domain::models::InstallPluginCommand;
use crate::error::AppCoreError;
use crate::infra::db::{PluginStateRecord, PluginStateStore};
use crate::test_support::{TestAppCore, build_pack_bytes};
use chrono::Utc;

fn temp_dir(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("slab-plugin-service-{name}-{}", uuid::Uuid::new_v4()))
}

fn write(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write file");
}

#[test]
fn normalize_relative_path_rejects_parent_segments() {
    assert!(normalize_relative_path("../plugin.json").is_err());
    assert_eq!(normalize_relative_path("ui/index.html").expect("normalize"), "ui/index.html");
}

#[test]
fn ensure_path_within_accepts_canonical_root_and_absolute_child() {
    let root = temp_dir("ensure-path-within");
    let child = root.join("plugin");
    fs::create_dir_all(&child).expect("create child");

    let canonical_root = root.canonicalize().expect("canonical root");

    ensure_path_within(&child, &canonical_root).expect("child should be within root");
    ensure_path_within(&child.join("missing").join("asset.txt"), &canonical_root)
        .expect("missing descendant should be within root");
    assert!(ensure_path_within(&root.with_file_name("outside-plugin"), &canonical_root).is_err());
}

#[test]
fn plugin_api_base_url_accepts_bare_bind_address() {
    assert_eq!(plugin_api_base_url_from_bind_address("127.0.0.1:51843"), "http://127.0.0.1:51843/");
}

#[test]
fn scan_plugin_dir_validates_integrity() {
    let root = temp_dir("scan");
    let plugin_root = root.join("example-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    let html_hash = hash_bytes_hex(b"<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "example-plugin",
            "name": "Example Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "integrity": { "filesSha256": { "ui/index.html": html_hash } },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");
    assert!(scanned.valid);
    assert_eq!(scanned.id, "example-plugin");
}

#[test]
fn package_url_plugins_expose_update_from_source() {
    let root = temp_dir("package-url-update-source");
    let plugin_root = root.join("example-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    let html_hash = hash_bytes_hex(b"<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "example-plugin",
            "name": "Example Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "integrity": { "filesSha256": { "ui/index.html": html_hash } },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, SOURCE_KIND_PACKAGE_URL).expect("scan plugin");
    let now = Utc::now();
    let state = PluginStateRecord {
        plugin_id: "example-plugin".to_owned(),
        source_kind: SOURCE_KIND_PACKAGE_URL.to_owned(),
        source_ref: Some("https://plugins.example.com/example.plugin.slab".to_owned()),
        install_root: Some(plugin_root.to_string_lossy().into_owned()),
        installed_version: Some("0.1.0".to_owned()),
        manifest_hash: scanned.manifest_hash.clone(),
        enabled: true,
        runtime_status: RUNTIME_STATUS_STOPPED.to_owned(),
        last_error: None,
        installed_at: now,
        updated_at: now,
        last_seen_at: Some(now),
        last_started_at: None,
        last_stopped_at: None,
    };

    let view = build_plugin_view(&scanned, Some(&state), "http://127.0.0.1:1420/");

    assert!(view.removable);
    assert!(view.update_available);
    assert_eq!(view.source_ref.as_deref(), Some("https://plugins.example.com/example.plugin.slab"));
}

#[test]
fn scan_plugin_dir_rejects_reserved_plugin_id_namespace() {
    let root = temp_dir("scan-reserved-id");
    let plugin_root = root.join("slab-core");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    let html_hash = hash_bytes_hex(b"<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "slab-core",
            "name": "Reserved Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "integrity": { "filesSha256": { "ui/index.html": html_hash } },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(!scanned.valid);
    assert!(scanned.error.as_deref().unwrap().contains("namespace is reserved"));
}

#[test]
fn scan_plugin_dir_accepts_dev_manifest_without_integrity() {
    let root = temp_dir("scan-dev-without-integrity");
    let plugin_root = root.join("example-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "example-plugin",
            "name": "Example Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(scanned.valid, "{:?}", scanned.error);
}

#[test]
fn scan_plugin_dir_rejects_pack_manifest_without_integrity() {
    let root = temp_dir("scan-pack-without-integrity");
    let plugin_root = root.join("example-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "example-plugin",
            "name": "Example Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, SOURCE_KIND_IMPORT_PACK).expect("scan plugin");

    assert!(!scanned.valid);
    assert!(scanned.error.as_deref().expect("validation error").contains("integrity.filesSha256"));
}

#[test]
fn scan_plugin_dir_accepts_python_backend_entry() {
    let root = temp_dir("scan-python");
    let plugin_root = root.join("python-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    write(&plugin_root.join("python/plugin.py"), "def run(params):\n    return params\n");
    let html_hash = hash_bytes_hex(b"<html></html>");
    let python_hash = hash_bytes_hex(b"def run(params):\n    return params\n");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "python-plugin",
            "name": "Python Plugin",
            "version": "0.1.0",
            "runtime": {
                "ui": { "entry": "ui/index.html" },
                "python": { "entry": "python/plugin.py" }
            },
            "integrity": {
                "filesSha256": {
                    "ui/index.html": html_hash,
                    "python/plugin.py": python_hash
                }
            },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(scanned.valid);
    assert!(scanned.manifest.unwrap().runtime.python.is_some());
}

#[test]
fn scan_plugin_dir_rejects_multiple_callable_runtimes() {
    let root = temp_dir("scan-multiple-callable-runtimes");
    let plugin_root = root.join("multi-runtime");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    write(&plugin_root.join("dist/plugin.js"), "export function run() {}\n");
    write(&plugin_root.join("python/plugin.py"), "def run(params):\n    return params\n");
    let html_hash = hash_bytes_hex(b"<html></html>");
    let js_hash = hash_bytes_hex(b"export function run() {}\n");
    let python_hash = hash_bytes_hex(b"def run(params):\n    return params\n");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "multi-runtime",
            "name": "Multi Runtime",
            "version": "0.1.0",
            "runtime": {
                "ui": { "entry": "ui/index.html" },
                "js": { "entry": "dist/plugin.js" },
                "python": { "entry": "python/plugin.py" }
            },
            "integrity": {
                "filesSha256": {
                    "ui/index.html": html_hash,
                    "dist/plugin.js": js_hash,
                    "python/plugin.py": python_hash
                }
            },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(!scanned.valid);
    assert!(scanned.error.as_deref().unwrap().contains("at most one callable runtime"));
}

#[test]
fn scan_plugin_dir_accepts_pack_python_bundle_without_source_entry() {
    let root = temp_dir("scan-python-bundle");
    let plugin_root = root.join("python-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    write(&plugin_root.join("python/backend.slabpy"), "{}");
    let html_hash = hash_bytes_hex(b"<html></html>");
    let bundle_hash = hash_bytes_hex(b"{}");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "python-plugin",
            "name": "Python Plugin",
            "version": "0.1.0",
            "runtime": {
                "ui": { "entry": "ui/index.html" },
                "python": {
                    "entry": "python/plugin.py",
                    "bundle": "python/backend.slabpy"
                }
            },
            "integrity": {
                "filesSha256": {
                    "ui/index.html": html_hash,
                    "python/backend.slabpy": bundle_hash
                }
            },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, SOURCE_KIND_IMPORT_PACK).expect("scan plugin");

    assert!(scanned.valid, "{:?}", scanned.error);
}

#[test]
fn scan_plugin_dir_accepts_language_server_contribution() {
    let root = temp_dir("scan-language-server");
    let plugin_root = root.join("lsp-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    let html_hash = hash_bytes_hex(b"<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "lsp-plugin",
            "name": "LSP Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "integrity": { "filesSha256": { "ui/index.html": html_hash } },
            "permissions": {
                "network": { "mode": "blocked", "allowHosts": [] },
                "lsp": ["languageServer:declare"]
            },
            "contributes": {
                "languageServers": [{
                    "id": "lsp-plugin.pyright",
                    "languages": ["python"],
                    "transport": { "type": "stdio", "command": "pyright-langserver", "args": ["--stdio"] }
                }]
            }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(scanned.valid);
    let manifest = scanned.manifest.expect("manifest");
    assert_eq!(manifest.contributes.language_servers[0].id, "lsp-plugin.pyright");
}

#[test]
fn scan_plugin_dir_rejects_language_server_without_lsp_permission() {
    let root = temp_dir("scan-language-server-permission");
    let plugin_root = root.join("lsp-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    let html_hash = hash_bytes_hex(b"<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "lsp-plugin",
            "name": "LSP Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "integrity": { "filesSha256": { "ui/index.html": html_hash } },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } },
            "contributes": {
                "languageServers": [{
                    "id": "lsp-plugin.pyright",
                    "languages": ["python"],
                    "transport": { "type": "stdio", "command": "pyright-langserver", "args": ["--stdio"] }
                }]
            }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(!scanned.valid);
    assert!(scanned.error.as_deref().unwrap().contains("permissions.lsp"));
}

#[test]
fn scan_plugin_dir_accepts_agent_hook_contribution() {
    let root = temp_dir("scan-agent-hook");
    let plugin_root = root.join("hook-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    write(&plugin_root.join("dist/plugin.js"), "export function onAgentHook() {}\n");
    let html_hash = hash_bytes_hex(b"<html></html>");
    let js_hash = hash_bytes_hex(b"export function onAgentHook() {}\n");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "hook-plugin",
            "name": "Hook Plugin",
            "version": "0.1.0",
            "runtime": {
                "ui": { "entry": "ui/index.html" },
                "js": { "entry": "dist/plugin.js" }
            },
            "integrity": {
                "filesSha256": {
                    "ui/index.html": html_hash,
                    "dist/plugin.js": js_hash
                }
            },
            "permissions": {
                "network": { "mode": "blocked", "allowHosts": [] },
                "agent": ["hook:declare"]
            },
            "contributes": {
                "agentHooks": [{
                    "id": "memory-context",
                    "events": ["on_agent_start", "on_llm_start"],
                    "transport": { "runtime": "javascript", "function": "onAgentHook" }
                }]
            }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(scanned.valid, "{:?}", scanned.error);
    let manifest = scanned.manifest.expect("manifest");
    assert_eq!(manifest.contributes.agent_hooks[0].id, "memory-context");
}

#[test]
fn scan_plugin_dir_rejects_agent_hook_without_agent_permission() {
    let root = temp_dir("scan-agent-hook-permission");
    let plugin_root = root.join("hook-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    write(&plugin_root.join("dist/plugin.js"), "export function onAgentHook() {}\n");
    let html_hash = hash_bytes_hex(b"<html></html>");
    let js_hash = hash_bytes_hex(b"export function onAgentHook() {}\n");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "hook-plugin",
            "name": "Hook Plugin",
            "version": "0.1.0",
            "runtime": {
                "ui": { "entry": "ui/index.html" },
                "js": { "entry": "dist/plugin.js" }
            },
            "integrity": {
                "filesSha256": {
                    "ui/index.html": html_hash,
                    "dist/plugin.js": js_hash
                }
            },
            "permissions": { "network": { "mode": "blocked", "allowHosts": [] } },
            "contributes": {
                "agentHooks": [{
                    "id": "memory-context",
                    "events": ["on_agent_start"],
                    "transport": { "runtime": "javascript", "function": "onAgentHook" }
                }]
            }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(!scanned.valid);
    assert!(scanned.error.as_deref().unwrap().contains("permissions.agent"));
}

#[test]
fn scan_plugin_dir_rejects_agent_hook_without_declared_runtime() {
    let root = temp_dir("scan-agent-hook-runtime");
    let plugin_root = root.join("hook-plugin");
    write(&plugin_root.join("ui/index.html"), "<html></html>");
    let html_hash = hash_bytes_hex(b"<html></html>");
    write(
        &plugin_root.join("plugin.json"),
        &serde_json::to_string_pretty(&json!({
            "manifestVersion": 1,
            "id": "hook-plugin",
            "name": "Hook Plugin",
            "version": "0.1.0",
            "runtime": { "ui": { "entry": "ui/index.html" } },
            "integrity": { "filesSha256": { "ui/index.html": html_hash } },
            "permissions": {
                "network": { "mode": "blocked", "allowHosts": [] },
                "agent": ["hook:declare"]
            },
            "contributes": {
                "agentHooks": [{
                    "id": "memory-context",
                    "events": ["on_agent_start"],
                    "transport": { "runtime": "javascript", "function": "onAgentHook" }
                }]
            }
        }))
        .expect("manifest json"),
    );

    let scanned = scan_plugin_dir(&plugin_root, "dev").expect("scan plugin");

    assert!(!scanned.valid);
    assert!(scanned.error.as_deref().unwrap().contains("runtime.js"));
}

#[test]
fn locate_plugin_root_accepts_nested_archive_layout() {
    let root = temp_dir("locate");
    let nested = root.join("archive-root").join("example-plugin");
    write(&nested.join("plugin.json"), "{}");
    let located = locate_plugin_root(&root).expect("locate plugin root");
    assert_eq!(located, nested);
}

#[test]
fn scan_plugins_ignores_dist_directory() {
    let root = temp_dir("scan-plugins");
    fs::create_dir_all(root.join("dist")).expect("create dist dir");
    fs::write(root.join("dist").join("example.plugin.slab"), b"pack").expect("write pack");

    let rows = scan_plugins(&root).expect("scan plugins");

    assert!(rows.is_empty());
}

#[test]
fn scan_plugins_ignores_non_plugin_directories() {
    let root = temp_dir("scan-non-plugin-directories");
    fs::create_dir_all(root.join("scripts")).expect("create scripts dir");
    fs::write(root.join("scripts").join("generate-plugin-packs.ts"), b"export {};")
        .expect("write helper");

    let rows = scan_plugins(&root).expect("scan plugins");

    assert!(rows.is_empty());
}

// ── Install sources and package scripts ──────────────────────────────────────

/// `postinstall` writes this file next to `package.json` if anything executes it.
const POSTINSTALL_MARKER: &str = "postinstall-ran.txt";
const POSTINSTALL_SCRIPT: &str =
    "bun -e \"require('fs').writeFileSync('postinstall-ran.txt', 'yes')\"";

/// A `.plugin.slab` whose `integrity.filesSha256` covers every file it ships.
/// The plugin sits in a folder named after it, the way the validator expects.
/// `manifest_extra` replaces top-level manifest keys of the same name.
fn install_pack(id: &str, manifest_extra: serde_json::Value, files: &[(&str, &str)]) -> Vec<u8> {
    let mut manifest = json!({
        "manifestVersion": 1,
        "id": id,
        "name": "Scripted Plugin",
        "version": "0.1.0",
        "runtime": { "ui": { "entry": "ui/index.html" } },
        "permissions": { "network": { "mode": "blocked", "allowHosts": [] } }
    });
    for (key, value) in manifest_extra.as_object().expect("manifest extra object") {
        manifest[key] = value.clone();
    }
    let mut integrity = serde_json::Map::new();
    let mut entries = vec![(format!("{id}/plugin.json"), manifest.to_string())];
    for (path, content) in files {
        integrity.insert((*path).to_owned(), json!(hash_bytes_hex(content.as_bytes())));
        entries.push((format!("{id}/{path}"), (*content).to_owned()));
    }
    manifest["integrity"] = json!({ "filesSha256": integrity });
    entries[0].1 = manifest.to_string();
    let entries = entries.iter().map(|(path, content)| (path.as_str(), content.clone())).collect();
    build_pack_bytes(entries)
}

fn scripted_package_json() -> String {
    json!({
        "name": "scripted-plugin",
        "version": "1.0.0",
        "private": true,
        "scripts": { "postinstall": POSTINSTALL_SCRIPT }
    })
    .to_string()
}

/// Installs a pack that ships a `package.json` with a `postinstall` script and
/// returns the app (which owns the install directory) and the install root.
async fn install_scripted_pack(language_server: bool) -> (TestAppCore, PathBuf) {
    let app = TestAppCore::new().await;
    let service = PluginService::new(app.model_state.clone());
    let manifest_extra = if language_server {
        json!({
            "permissions": {
                "network": { "mode": "blocked", "allowHosts": [] },
                "lsp": ["languageServer:declare"]
            },
            "contributes": {
                "languageServers": [{
                    "id": "scripted-plugin.typescript",
                    "languages": ["typescript"],
                    "transport": { "type": "nodePackage", "package": "typescript-language-server" }
                }]
            }
        })
    } else {
        json!({})
    };
    let package_json = scripted_package_json();
    let pack = install_pack(
        "scripted-plugin",
        manifest_extra,
        &[("ui/index.html", "<html></html>"), ("package.json", package_json.as_str())],
    );

    let view = service.import_plugin_pack_bytes(&pack, None).await.expect("install pack");

    (app, PathBuf::from(view.install_root.expect("install root")))
}

#[tokio::test]
async fn installing_a_pack_does_not_run_its_package_scripts() {
    let (_app, install_root) = install_scripted_pack(false).await;

    assert!(
        !install_root.join(POSTINSTALL_MARKER).exists(),
        "a package script ran while installing the plugin"
    );
    assert!(
        !install_root.join("node_modules").exists(),
        "no dependency install without a NodePackage language server"
    );
}

#[tokio::test]
async fn node_package_language_server_packs_install_dependencies_without_scripts() {
    let (_app, install_root) = install_scripted_pack(true).await;

    assert!(
        !install_root.join(POSTINSTALL_MARKER).exists(),
        "a package script ran while installing the plugin"
    );
}

#[tokio::test]
async fn package_sources_other_than_http_are_rejected() {
    let root = tempfile::tempdir().expect("temp dir");
    let path = root.path().join("example.plugin.slab");
    fs::write(&path, b"not a real pack").expect("write file");
    let sources = [
        path.to_string_lossy().into_owned(),
        Url::from_file_path(&path).expect("file URL").to_string(),
        r"\\server\share\example.plugin.slab".to_owned(),
        "ftp://example.com/example.plugin.slab".to_owned(),
    ];

    for source in sources {
        let error =
            load_package_bytes(&source).await.err().expect("only http(s) sources are accepted");
        assert!(matches!(error, AppCoreError::BadRequest(_)), "{source}: {error}");
    }
}

#[tokio::test]
async fn package_downloads_stop_at_the_size_limit() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    tokio::spawn(async move {
        // No declared length, and it streams until the client goes away: only
        // the byte limit can end the read.
        let (mut socket, _) = listener.accept().await.expect("accept");
        let mut request = [0u8; 1024];
        let _ = socket.read(&mut request).await;
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
            .await
            .expect("response head");
        let chunk = vec![b'x'; 16 * 1024];
        while socket.write_all(&chunk).await.is_ok() {}
    });

    let error =
        load_package_bytes_limited(&format!("http://{addr}/example.plugin.slab"), 64 * 1024)
            .await
            .err()
            .expect("an oversized package must be rejected");

    assert!(
        matches!(&error, AppCoreError::BadRequest(message) if message.contains("exceeds")),
        "{error}"
    );
}

#[tokio::test]
async fn a_declared_length_above_the_limit_is_rejected_before_reading() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.expect("accept");
        let mut request = [0u8; 1024];
        let _ = socket.read(&mut request).await;
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2147483648\r\n\r\n")
            .await
            .expect("response head");
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    });

    let started = std::time::Instant::now();
    let error = load_package_bytes(&format!("http://{addr}/example.plugin.slab"))
        .await
        .err()
        .expect("an oversized package must be rejected");

    assert!(
        matches!(&error, AppCoreError::BadRequest(message) if message.contains("exceeds")),
        "{error}"
    );
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "the declared length alone must be enough to reject the package"
    );
}

/// Answers every request with the same `body` and returns the base URL.
async fn serve_body(body: Vec<u8>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base_url = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move {
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let head = head.clone();
            let body = body.clone();
            tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};

                let mut request = [0u8; 4096];
                let _ = socket.read(&mut request).await;
                if socket.write_all(head.as_bytes()).await.is_ok() {
                    let _ = socket.write_all(&body).await;
                }
            });
        }
    });
    base_url
}

#[tokio::test]
async fn url_installs_require_a_hash_unless_they_reinstall_the_recorded_source() {
    let app = TestAppCore::new().await;
    let service = PluginService::new(app.model_state.clone());
    let pack = install_pack("recorded-plugin", json!({}), &[("ui/index.html", "<html></html>")]);
    let base_url = serve_body(pack).await;
    let recorded = format!("{base_url}/example.plugin.slab");
    let changed = format!("{base_url}/moved/example.plugin.slab");
    let now = Utc::now();
    app.store
        .upsert_plugin_state(PluginStateRecord {
            plugin_id: "recorded-plugin".to_owned(),
            source_kind: SOURCE_KIND_PACKAGE_URL.to_owned(),
            source_ref: Some(recorded.clone()),
            install_root: None,
            installed_version: None,
            manifest_hash: None,
            enabled: true,
            runtime_status: RUNTIME_STATUS_STOPPED.to_owned(),
            last_error: None,
            installed_at: now,
            updated_at: now,
            last_seen_at: None,
            last_started_at: None,
            last_stopped_at: None,
        })
        .await
        .expect("seed plugin state");
    let install = |plugin_id: &str, url: &str, sha256: Option<&str>| InstallPluginCommand {
        plugin_id: plugin_id.to_owned(),
        source_id: None,
        version: None,
        package_url: Some(url.to_owned()),
        package_sha256: sha256.map(str::to_owned),
    };

    // The update path: the very source the plugin was installed from.
    service
        .install_plugin(install("recorded-plugin", &recorded, None))
        .await
        .expect("reinstalling the recorded source needs no hash");

    let cases = [
        ("a new plugin", install("recorded-plugin-2", &recorded, None)),
        ("a changed source", install("recorded-plugin", &changed, None)),
        ("a wrong hash", install("recorded-plugin", &recorded, Some(&"0".repeat(64)))),
    ];
    for (label, command) in cases {
        let error = service.install_plugin(command).await.err().expect(label);
        assert!(matches!(error, AppCoreError::BadRequest(_)), "{label}: {error}");
    }
}
