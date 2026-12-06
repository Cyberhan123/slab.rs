use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::Engine as _;
use slab_app_core::context::AppState;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

/// The subprotocol every Slab WebSocket negotiates.
pub const SLAB_WS_PROTOCOL: &str = "slab";
/// Prefix of the subprotocol entry that carries the admin token as unpadded base64url.
const WS_TOKEN_PROTOCOL_PREFIX: &str = "slab.auth.";

/// The `/v1` routes that answer without the token, named by the pattern the
/// router matched. A client asks for the setup status before there is anything
/// to authorize against. `/health` sits outside `/v1` and is not gated either.
const TOKENLESS_ROUTES: &[&str] = &["/v1/setup/status"];

pub async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    // Judged by the matched route, so no spelling of a request path can
    // let another route out.
    let tokenless = req
        .extensions()
        .get::<MatchedPath>()
        .is_some_and(|path| TOKENLESS_ROUTES.contains(&path.as_str()));
    if tokenless {
        return next.run(req).await;
    }

    let websocket_token = websocket_token(req.headers());
    let provided = bearer_token(req.headers()).or(websocket_token.as_deref());

    let settings = state.context.pmid.config();
    let is_authorized = is_authorized(
        settings.server.admin.token.as_deref(),
        settings.server.address.as_str(),
        provided,
    );

    if is_authorized { next.run(req).await } else { StatusCode::UNAUTHORIZED.into_response() }
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")
}

/// The admin token a WebSocket client offered among its subprotocols, if it did.
///
/// Browsers cannot put a header on a WebSocket handshake. The Slab apps
/// therefore offer `slab` — the protocol itself — and `slab.auth.<token>` and
/// the gateway reads the token from there. A query parameter would do the same
/// job, but it would put the token into the request line, which the trace
/// middleware logs.
pub(crate) fn websocket_token(headers: &HeaderMap) -> Option<String> {
    let encoded = headers
        .get_all(header::SEC_WEBSOCKET_PROTOCOL)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|protocol| protocol.trim().strip_prefix(WS_TOKEN_PROTOCOL_PREFIX))
        .filter(|encoded| !encoded.is_empty())
        .find_map(|encoded| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(encoded).ok()
        })?;
    String::from_utf8(encoded).ok()
}

fn is_authorized(
    configured_token: Option<&str>,
    bind_address: &str,
    provided_token: Option<&str>,
) -> bool {
    match configured_token {
        Some(raw_expected) => {
            let expected = raw_expected.trim();
            !expected.is_empty()
                && provided_token
                    .map(|provided| constant_time_token_eq(provided, expected))
                    .unwrap_or(false)
        }
        None => is_loopback_bind_address(bind_address),
    }
}

fn constant_time_token_eq(provided: &str, expected: &str) -> bool {
    if provided.is_empty() || provided.len() != expected.len() {
        return false;
    }

    provided
        .as_bytes()
        .iter()
        .zip(expected.as_bytes())
        .fold(0u8, |diff, (provided, expected)| diff | (provided ^ expected))
        == 0
}

/// Refuse to serve a gateway that other machines can reach with no token
/// configured. Without one, every request is refused anyway (see
/// [`is_authorized`]), so starting would only leave a server that answers 401 to
/// everything; better to say why at startup.
pub(crate) fn token_required_off_loopback(
    address: &str,
    token: Option<&str>,
) -> Result<(), String> {
    let has_token = token.is_some_and(|token| !token.trim().is_empty());
    if is_loopback_bind_address(address) || has_token {
        return Ok(());
    }

    Err(format!(
        "server.address `{address}` is not a loopback address, so other machines can reach this gateway; \
         set `server.admin.token` (and enter the same token in every client) or bind to a loopback address such as 127.0.0.1"
    ))
}

pub(crate) fn is_loopback_bind_address(bind_address: &str) -> bool {
    if let Ok(address) = bind_address.parse::<SocketAddr>() {
        return address.ip().is_loopback();
    }

    let Some((host, _port)) = bind_address.rsplit_once(':') else {
        return false;
    };
    let host = host.trim_matches(['[', ']']);

    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, StatusCode, header};

    use super::{is_authorized, token_required_off_loopback, websocket_token};
    use crate::api::test_support::{
        HARNESS_ROUTE, REACHED_WEBSOCKET_EXTRACTOR, existing_session, token_protected_server,
        websocket_upgrade,
    };

    #[test]
    fn unauthenticated_management_access_stays_local_only_without_configured_token() {
        assert!(is_authorized(None, "127.0.0.1:3000", None));
        assert!(is_authorized(None, "localhost:3000", None));
        assert!(is_authorized(None, "[::1]:3000", None));

        assert!(!is_authorized(None, "0.0.0.0:3000", None));
        assert!(!is_authorized(None, "[::]:3000", None));
        assert!(!is_authorized(None, "192.168.0.42:3000", None));
    }

    #[test]
    fn configured_admin_token_must_be_non_empty_and_match() {
        assert!(is_authorized(
            Some("vitest-admin-token"),
            "0.0.0.0:3000",
            Some("vitest-admin-token")
        ));
        assert!(is_authorized(
            Some(" vitest-admin-token "),
            "0.0.0.0:3000",
            Some("vitest-admin-token")
        ));

        assert!(!is_authorized(Some("vitest-admin-token"), "127.0.0.1:3000", None));
        assert!(!is_authorized(Some("vitest-admin-token"), "127.0.0.1:3000", Some("wrong")));
        assert!(!is_authorized(
            Some("vitest-admin-token"),
            "127.0.0.1:3000",
            Some("vitest-admin-token ")
        ));
        assert!(!is_authorized(Some(""), "127.0.0.1:3000", Some("anything")));
        assert!(!is_authorized(Some("   "), "127.0.0.1:3000", Some("anything")));
    }

    #[test]
    fn a_gateway_on_a_non_loopback_address_needs_an_admin_token() {
        assert_eq!(token_required_off_loopback("127.0.0.1:3000", None), Ok(()));
        assert_eq!(token_required_off_loopback("localhost:3000", Some("  ")), Ok(()));
        assert_eq!(token_required_off_loopback("[::1]:3000", None), Ok(()));

        for address in ["0.0.0.0:3000", "[::]:3000", "192.168.0.42:3000"] {
            let error =
                token_required_off_loopback(address, None).expect_err("no token configured");
            assert!(error.contains(address), "{error}");
            assert!(error.contains("server.admin.token"), "{error}");
            assert_eq!(token_required_off_loopback(address, Some(" token ")), Ok(()));
        }
    }

    fn protocols(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::SEC_WEBSOCKET_PROTOCOL, value.parse().expect("header value"));
        headers
    }

    #[test]
    fn the_websocket_token_is_read_from_the_slab_auth_subprotocol_entry() {
        // `c2VjcmV0LXRva2Vu` is base64url("secret-token").
        assert_eq!(
            websocket_token(&protocols("slab, slab.auth.c2VjcmV0LXRva2Vu")).as_deref(),
            Some("secret-token")
        );
        // Spread over several header lines, with other protocols around it.
        let mut headers = protocols("slab.responses");
        headers.append(
            header::SEC_WEBSOCKET_PROTOCOL,
            "slab.auth.c2VjcmV0LXRva2Vu".parse().expect("header value"),
        );
        assert_eq!(websocket_token(&headers).as_deref(), Some("secret-token"));

        for none in ["", "slab", "slab.auth", "slab.auth.", "slab.auth.%%%"] {
            assert_eq!(websocket_token(&protocols(none)), None, "protocols {none:?}");
        }
    }

    #[tokio::test]
    async fn websocket_upgrade_can_present_the_admin_token_as_a_subprotocol() {
        let server = token_protected_server().await;

        // The handshake only reaches the upgrade for a session that exists.
        let route = format!("{HARNESS_ROUTE}?session={}", existing_session(&server).await);
        // `c2VjcmV0LXRva2Vu` is base64url("secret-token").
        let protocols = "slab, slab.auth.c2VjcmV0LXRva2Vu";
        let request = websocket_upgrade(&route, &[("sec-websocket-protocol", protocols)]);
        assert_eq!(server.status_of(request).await, REACHED_WEBSOCKET_EXTRACTOR);

        // No token, a wrong one (`d3Jvbmc` is "wrong"), and one that is not UTF-8 (`__8`).
        for protocols in ["slab", "slab, slab.auth.d3Jvbmc", "slab.auth.__8"] {
            let request =
                websocket_upgrade(HARNESS_ROUTE, &[("sec-websocket-protocol", protocols)]);
            let status = server.status_of(request).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "protocols {protocols}");
        }
    }

    #[tokio::test]
    async fn websocket_upgrade_can_present_the_admin_token_as_a_bearer_header() {
        // Clients that can set headers — the desktop host, `curl` — need no subprotocol.
        let server = token_protected_server().await;

        let route = format!("{HARNESS_ROUTE}?session={}", existing_session(&server).await);
        let request = websocket_upgrade(&route, &[("authorization", "Bearer secret-token")]);
        assert_eq!(server.status_of(request).await, REACHED_WEBSOCKET_EXTRACTOR);
    }
}
