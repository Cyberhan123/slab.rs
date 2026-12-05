//! Who may talk to the gateway: the `Origin` and `Host` checks every request
//! passes before it reaches a route.
//!
//! CORS only decides whether a page may *read* an answer. It does not keep a
//! page from opening a WebSocket to `127.0.0.1`, or from sending it a "simple"
//! POST, and either is enough to drive the agent or to type into the workspace
//! terminal. So the gateway decides for itself:
//!
//! - A request that carries an `Origin` — any browser page — must name a
//!   Slab app origin. Non-browser clients (the desktop host, the Flutter app,
//!   `curl`, tests) send none and are not affected.
//! - The `Host` must be `localhost` or an IP address. A DNS name is what DNS
//!   rebinding needs to make a foreign page look same-origin with the gateway.

use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header::HOST;
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use slab_app_core::context::AppState;
use slab_types::{desktop_dev_allowed_origins, web_dev_allowed_origins};

/// Browser origins allowed to drive the gateway: both dev shells plus
/// `server.cors.allowed_origins`. Unlike the CORS layer, a configured list adds
/// to the built-in origins here: CORS only governs reading responses, while
/// this gate also carries the WebSockets the shells depend on, so replacing the
/// list would cut the desktop app off the moment a user configures CORS.
pub(crate) fn allowed_origins(configured: &[String]) -> Vec<String> {
    let mut origins: Vec<String> = desktop_dev_allowed_origins()
        .iter()
        .chain(web_dev_allowed_origins())
        .map(|origin| (*origin).to_owned())
        .collect();
    origins.extend(
        configured
            .iter()
            .map(|origin| origin.trim().to_owned())
            .filter(|origin| !origin.is_empty()),
    );
    origins
}

/// Why the gateway refused a request before it reached a route.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Rejection {
    Origin(String),
    Host(String),
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Origin(origin) => write!(f, "Origin `{origin}` is not a Slab app origin"),
            Self::Host(host) => write!(f, "Host `{host}` is neither localhost nor an IP address"),
        }
    }
}

pub(crate) fn check_request(
    headers: &HeaderMap,
    allowed_origins: &[String],
) -> Result<(), Rejection> {
    for value in headers.get_all(header::ORIGIN) {
        let is_app_origin = value.to_str().is_ok_and(|origin| {
            allowed_origins.iter().any(|allowed| allowed.eq_ignore_ascii_case(origin))
        });
        if !is_app_origin {
            return Err(Rejection::Origin(value.to_str().unwrap_or("<non-UTF-8>").to_owned()));
        }
    }

    // No `Host` at all is how HTTP/1.0 clients and in-process callers look;
    // a browser always names the host it dialed.
    if let Some(host) = headers.get(HOST) {
        let is_local = host.to_str().is_ok_and(host_is_local_address);
        if !is_local {
            return Err(Rejection::Host(host.to_str().unwrap_or("<non-UTF-8>").to_owned()));
        }
    }
    Ok(())
}

/// `localhost` or an IP address, with or without a port. DNS names are refused
/// even when they resolve here (`127.0.0.1.nip.io`): nothing in the name says
/// which machine it leads to.
fn host_is_local_address(host: &str) -> bool {
    let (hostname, _) = split_host_port(host.trim());
    hostname.eq_ignore_ascii_case("localhost") || hostname.parse::<IpAddr>().is_ok()
}

/// Split a `Host` value into its host and optional port, keeping IPv6 literals
/// in their brackets off the port split.
fn split_host_port(host: &str) -> (&str, Option<&str>) {
    if let Some(rest) = host.strip_prefix('[') {
        return match rest.split_once(']') {
            Some((address, tail)) => (address, tail.strip_prefix(':')),
            None => (host, None),
        };
    }
    match host.rsplit_once(':') {
        Some((hostname, port)) if !hostname.contains(':') => (hostname, Some(port)),
        _ => (host, None),
    }
}

pub async fn origin_middleware(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    let configured = state.context.pmid.config().server.cors.allowed_origins;
    let check = check_request(req.headers(), &allowed_origins(&configured));

    match check {
        Ok(()) => next.run(req).await,
        Err(rejection) => {
            tracing::warn!(
                path = %req.uri().path(),
                %rejection,
                "refused a request that did not come from a Slab app"
            );
            (StatusCode::FORBIDDEN, format!("{rejection}. Only the Slab apps may use this server."))
                .into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::header::{HOST, ORIGIN};
    use axum::http::{HeaderMap, HeaderName, HeaderValue};

    use super::{
        Rejection, allowed_origins, check_request, host_is_local_address, split_host_port,
    };

    fn check(headers: &[(HeaderName, &str)], allowed: &[&str]) -> Result<(), Rejection> {
        let mut map = HeaderMap::new();
        for (name, value) in headers {
            map.append(name, HeaderValue::from_str(value).expect("header value"));
        }
        let allowed: Vec<String> = allowed.iter().map(|origin| (*origin).to_owned()).collect();
        check_request(&map, &allowed)
    }

    #[test]
    fn configured_origins_are_added_to_both_dev_shells() {
        let allowed = allowed_origins(&[" https://partner.example ".to_owned(), " ".to_owned()]);

        for origin in ["http://localhost:1420", "http://127.0.0.1:1430", "https://partner.example"]
        {
            assert!(allowed.contains(&origin.to_owned()), "missing {origin}");
        }
        assert!(!allowed.iter().any(String::is_empty));
    }

    #[test]
    fn the_packaged_desktop_webview_origins_are_app_origins() {
        // Tauri 2 serves the packaged webview from `http://tauri.localhost` on Windows and
        // Android, from `tauri://localhost` on macOS and Linux, and from `https://tauri.localhost`
        // when `useHttpsScheme` is set; none of them depends on the app identifier. Observed on a
        // Windows build: every request of the packaged UI arrived with `http://tauri.localhost`.
        let owned = allowed_origins(&[]);
        let allowed: Vec<&str> = owned.iter().map(String::as_str).collect();
        for origin in ["http://tauri.localhost", "https://tauri.localhost", "tauri://localhost"] {
            assert_eq!(check(&[(ORIGIN, origin)], &allowed), Ok(()), "origin {origin}");
        }
    }

    #[test]
    fn an_origin_must_be_an_app_origin() {
        let allowed = ["https://partner.example", "http://localhost:1420"];
        for origin in ["http://localhost:1420", "HTTP://LOCALHOST:1420", "https://partner.example"]
        {
            assert_eq!(check(&[(ORIGIN, origin)], &allowed), Ok(()), "origin {origin}");
        }

        for origin in ["https://evil.example", "null", "", "http://localhost:3001"] {
            assert_eq!(
                check(&[(ORIGIN, origin)], &["https://partner.example"]),
                Err(Rejection::Origin(origin.to_owned()))
            );
        }
    }

    #[test]
    fn every_origin_header_line_is_checked() {
        let mut headers = HeaderMap::new();
        headers.append(ORIGIN, HeaderValue::from_static("http://localhost:1420"));
        headers.append(ORIGIN, HeaderValue::from_static("https://evil.example"));

        assert_eq!(
            check_request(&headers, &allowed_origins(&[])),
            Err(Rejection::Origin("https://evil.example".to_owned()))
        );
    }

    #[test]
    fn requests_without_an_origin_pass() {
        assert_eq!(check(&[], &[]), Ok(()));
        assert_eq!(check(&[(HOST, "127.0.0.1:3000")], &[]), Ok(()));
    }

    #[test]
    fn the_host_must_be_localhost_or_an_ip_address() {
        for host in [
            "localhost:3000",
            "LOCALHOST:3000",
            "127.0.0.1:3000",
            "[::1]:3000",
            "192.168.0.42:3000",
        ] {
            assert_eq!(check(&[(HOST, host)], &[]), Ok(()), "host {host}");
        }

        for host in [
            "evil.example:3000",
            "127.0.0.1.nip.io:3000",
            "slab.localhost:3000",
            "localhost.evil.example:3000",
            "localhost@evil.example",
        ] {
            assert_eq!(
                check(&[(HOST, host)], &[]),
                Err(Rejection::Host(host.to_owned())),
                "host {host}"
            );
        }
    }

    #[test]
    fn a_host_that_is_not_utf_8_is_refused() {
        let mut headers = HeaderMap::new();
        headers.append(HOST, HeaderValue::from_bytes(&[0xff]).expect("header value"));

        assert_eq!(check_request(&headers, &[]), Err(Rejection::Host("<non-UTF-8>".to_owned())));
    }

    #[test]
    fn host_and_port_split_keeps_ipv6_literals_whole() {
        assert_eq!(split_host_port("127.0.0.1:3000"), ("127.0.0.1", Some("3000")));
        assert_eq!(split_host_port("example.com"), ("example.com", None));
        assert_eq!(split_host_port("[::1]:3000"), ("::1", Some("3000")));
        assert_eq!(split_host_port("[::1]"), ("::1", None));
        assert_eq!(split_host_port("[::1"), ("[::1", None));
        assert_eq!(split_host_port("::1"), ("::1", None));
        // Not a valid `Host` header, but still an IP address rather than a name.
        assert!(host_is_local_address("::1"));
    }
}
