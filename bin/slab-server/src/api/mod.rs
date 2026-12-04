//! Axum router construction.
//!
//! [`build`] assembles the complete application router, including:
//! - Middleware layers (per-request trace-ID injection, the `Origin`/`Host` gate
//!   of [`middleware::origin`], CORS)
//! - Optional Swagger UI / OpenAPI spec endpoint (disable with `SLAB_ENABLE_SWAGGER=false`)
//! - Health / heartbeat route
//! - OpenAI-compatible `/v1` routes

pub mod doc;
pub mod health;
mod middleware;
#[cfg(test)]
pub(crate) mod test_support;
pub(crate) mod v1;
pub mod validation;
use crate::api::middleware::{cors, origin, trace};
use axum::{Router, middleware as axum_middleware};
use slab_app_core::context::AppState;
use std::sync::Arc;
use tower::ServiceBuilder;
use utoipa_swagger_ui::SwaggerUi;
// ── Router builder ────────────────────────────────────────────────────────────

/// Build the HTTP gateway router used by supervisor mode.
pub fn build(state: Arc<AppState>) -> Router {
    let api_router = Router::new().merge(health::router()).nest("/v1", v1::router(state.clone()));

    let mut app = Router::new().merge(api_router);
    let api_doc = doc::get_docs();

    if state.context.pmid.config().server.swagger.enabled {
        app = app.merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", api_doc));
    }

    // Outermost first: trace ids, then who may talk to us at all, then CORS.
    // The origin gate sits in front of every route, the WebSocket upgrades
    // included — they are ordinary HTTP requests up to the 101.
    app.layer(ServiceBuilder::new().layer(cors::cors_layer(state.clone())))
        .layer(axum_middleware::from_fn_with_state(state.clone(), origin::origin_middleware))
        .layer(axum_middleware::from_fn_with_state(state.clone(), trace::trace_middleware))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use slab_app_core::context::AppState;
    use std::sync::Arc;
    use tower::ServiceExt;

    use crate::api::test_support::{TestServer, TestServerOptions};

    const HARNESS: &str = "/v1/agents/harness";
    const HEALTH: &str = "/health";
    const ORIGIN: &str = "origin";
    const HOST: &str = "host";

    fn request(method: Method, uri: &str, headers: &[(&str, &str)]) -> Request<Body> {
        let mut builder = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        builder.body(Body::empty()).expect("test request")
    }

    /// A WebSocket handshake for `uri`, carrying `extra` on top of the upgrade headers.
    fn upgrade(uri: &str, extra: &[(&str, &str)]) -> Request<Body> {
        const UPGRADE: &[(&str, &str)] = &[
            ("connection", "upgrade"),
            ("upgrade", "websocket"),
            ("sec-websocket-version", "13"),
            ("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ=="),
        ];
        let mut headers = UPGRADE.to_vec();
        headers.extend_from_slice(extra);
        request(Method::GET, uri, &headers)
    }

    async fn status(state: Arc<AppState>, request: Request<Body>) -> StatusCode {
        super::build(Arc::clone(&state)).oneshot(request).await.expect("route response").status()
    }

    async fn harness_upgrade_status(state: &Arc<AppState>, origin: Option<&str>) -> StatusCode {
        let headers: Vec<(&str, &str)> =
            origin.map(|origin| vec![(ORIGIN, origin)]).unwrap_or_default();
        status(Arc::clone(state), upgrade(HARNESS, &headers)).await
    }

    /// `api::build` driven through `oneshot` has no hyper, so a handshake the
    /// gateway lets through ends at axum's `WebSocketUpgrade` extractor, which
    /// answers 426 for want of the upgrade hook. Any other status means the
    /// gateway itself turned the handshake away.
    const REACHED_WEBSOCKET_EXTRACTOR: StatusCode = StatusCode::UPGRADE_REQUIRED;

    #[tokio::test]
    async fn websocket_upgrade_from_an_unlisted_origin_is_rejected() {
        let server = TestServer::new().await;

        for origin in ["https://evil.example", "http://localhost:3001", "null"] {
            let status = harness_upgrade_status(&server.state, Some(origin)).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "origin {origin}");
        }
    }

    #[tokio::test]
    async fn websocket_upgrade_from_a_first_party_origin_or_without_one_is_accepted() {
        let server = TestServer::new().await;

        // `http://localhost:1420` is the desktop dev shell, `http://localhost:1430` the web one.
        for origin in ["http://localhost:1420", "http://localhost:1430"] {
            let status = harness_upgrade_status(&server.state, Some(origin)).await;
            assert_eq!(status, REACHED_WEBSOCKET_EXTRACTOR, "origin {origin}");
        }
        // Non-browser clients (the desktop host, Flutter, curl) send no `Origin` at all.
        assert_eq!(harness_upgrade_status(&server.state, None).await, REACHED_WEBSOCKET_EXTRACTOR);
    }

    #[tokio::test]
    async fn http_request_from_an_unlisted_origin_is_rejected() {
        let server = TestServer::new().await;

        let state = Arc::clone(&server.state);
        let rejected = request(Method::GET, "/v1/models", &[(ORIGIN, "https://evil.example")]);
        assert_eq!(status(Arc::clone(&state), rejected).await, StatusCode::FORBIDDEN);

        let accepted = request(Method::GET, "/v1/models", &[(ORIGIN, "http://localhost:1420")]);
        assert_eq!(status(state, accepted).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn configured_cors_origins_extend_the_origin_allowlist_without_replacing_it() {
        let server = TestServer::new_with(TestServerOptions {
            cors_allowed_origins: vec!["https://partner.example".to_owned()],
            ..TestServerOptions::default()
        })
        .await;

        for origin in ["https://partner.example", "http://localhost:1420"] {
            let status = harness_upgrade_status(&server.state, Some(origin)).await;
            assert_eq!(status, REACHED_WEBSOCKET_EXTRACTOR, "origin {origin}");
        }
    }

    #[tokio::test]
    async fn request_addressing_the_server_by_dns_name_is_rejected() {
        let server = TestServer::new().await;

        let hosts = ["evil.example:3000", "127.0.0.1.nip.io:3000", "slab.localhost:3000"];
        for host in hosts {
            let request = request(Method::GET, HEALTH, &[(HOST, host)]);
            let status = status(Arc::clone(&server.state), request).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "host {host}");
        }
    }

    #[tokio::test]
    async fn request_addressing_the_server_by_localhost_or_ip_is_accepted() {
        let server = TestServer::new().await;

        let hosts = [
            "localhost",
            "localhost:10000",
            "LOCALHOST:10000",
            "127.0.0.1:10000",
            "[::1]:10000",
            "192.168.0.42:10000",
        ];
        for host in hosts {
            let request = request(Method::GET, HEALTH, &[(HOST, host)]);
            let status = status(Arc::clone(&server.state), request).await;
            assert_eq!(status, StatusCode::OK, "host {host}");
        }
    }
}
