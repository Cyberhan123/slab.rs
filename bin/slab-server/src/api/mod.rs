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
pub(crate) mod middleware;
#[cfg(test)]
pub(crate) mod test_support;
pub(crate) mod v1;
pub mod validation;
use crate::api::middleware::{auth, cors, origin, trace};
use axum::{Router, middleware as axum_middleware};
use slab_app_core::context::AppState;
use std::sync::Arc;
use tower::ServiceBuilder;
use utoipa_swagger_ui::SwaggerUi;
// ── Router builder ────────────────────────────────────────────────────────────

/// Build the HTTP gateway router used by supervisor mode.
pub fn build(state: Arc<AppState>) -> Router {
    // One token gate for the whole `/v1` tree: a route added below is behind
    // it by default and has to be listed in `auth::TOKENLESS_ROUTES` to opt out.
    let v1 = v1::router(state.clone())
        .layer(axum_middleware::from_fn_with_state(state.clone(), auth::auth_middleware));
    let api_router = Router::new().merge(health::router()).nest("/v1", v1);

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
    use axum::http::StatusCode;
    use tokio::time::{Duration, timeout};

    use crate::api::test_support::{
        HARNESS_ROUTE, HEALTH_ROUTE, REACHED_WEBSOCKET_EXTRACTOR, SETUP_STATUS_ROUTE,
        TEST_ADMIN_TOKEN, TestServer, TestServerOptions, existing_session, get_request,
        json_request, token_protected_server, v1_operations, websocket_upgrade,
    };

    /// The status of a harness handshake from `origin`. It names a session
    /// that exists: the handshake is refused for one that does not, before the
    /// upgrade the origin gate let through can be seen.
    async fn harness_upgrade_status(server: &TestServer, origin: Option<&str>) -> StatusCode {
        let headers: Vec<(&str, &str)> =
            origin.map(|origin| vec![("origin", origin)]).unwrap_or_default();
        let route = format!("{HARNESS_ROUTE}?session={}", existing_session(server).await);
        server.status_of(websocket_upgrade(&route, &headers)).await
    }

    /// Status of one request, `None` when it gets no answer in time, so a
    /// route that never answers fails the test instead of hanging it.
    async fn bounded_status_of(
        server: &TestServer,
        request: axum::extract::Request,
    ) -> Option<StatusCode> {
        timeout(Duration::from_secs(10), server.status_of(request)).await.ok()
    }

    #[tokio::test]
    async fn websocket_upgrade_from_an_unlisted_origin_is_rejected() {
        let server = TestServer::new().await;

        for origin in ["https://evil.example", "http://localhost:3001", "null"] {
            let status = harness_upgrade_status(&server, Some(origin)).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "origin {origin}");
        }
    }

    #[tokio::test]
    async fn websocket_upgrade_from_a_first_party_origin_or_without_one_is_accepted() {
        let server = TestServer::new().await;

        // `http://localhost:1420` is the desktop dev shell, `http://localhost:1430` the web one.
        for origin in ["http://localhost:1420", "http://localhost:1430"] {
            let status = harness_upgrade_status(&server, Some(origin)).await;
            assert_eq!(status, REACHED_WEBSOCKET_EXTRACTOR, "origin {origin}");
        }
        // Non-browser clients (the desktop host, Flutter, curl) send no `Origin` at all.
        assert_eq!(harness_upgrade_status(&server, None).await, REACHED_WEBSOCKET_EXTRACTOR);
    }

    /// Threads and turns are stored under the session. Over a socket for one
    /// that does not exist the first turn ran from memory and nothing after it
    /// was found, so the handshake is refused instead.
    #[tokio::test]
    async fn harness_upgrade_for_a_session_that_does_not_exist_is_refused() {
        let server = TestServer::new().await;

        let unknown = websocket_upgrade("/v1/agents/harness?session=no-such-session", &[]);
        assert_eq!(server.status_of(unknown).await, StatusCode::NOT_FOUND);
        // No `?session=`: the default id, which no one created either.
        assert_eq!(
            server.status_of(websocket_upgrade(HARNESS_ROUTE, &[])).await,
            StatusCode::NOT_FOUND
        );

        let known = websocket_upgrade(
            &format!("{HARNESS_ROUTE}?session={}", existing_session(&server).await),
            &[],
        );
        assert_eq!(server.status_of(known).await, REACHED_WEBSOCKET_EXTRACTOR);
    }

    #[tokio::test]
    async fn http_request_from_an_unlisted_origin_is_rejected() {
        let server = TestServer::new().await;

        let rejected = get_request("/v1/models", &[("origin", "https://evil.example")]);
        assert_eq!(server.status_of(rejected).await, StatusCode::FORBIDDEN);

        let accepted = get_request("/v1/models", &[("origin", "http://localhost:1420")]);
        assert_eq!(server.status_of(accepted).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn configured_cors_origins_extend_the_origin_allowlist_without_replacing_it() {
        let server = TestServer::new_with(TestServerOptions {
            cors_allowed_origins: vec!["https://partner.example".to_owned()],
            ..TestServerOptions::default()
        })
        .await;

        for origin in ["https://partner.example", "http://localhost:1420"] {
            let status = harness_upgrade_status(&server, Some(origin)).await;
            assert_eq!(status, REACHED_WEBSOCKET_EXTRACTOR, "origin {origin}");
        }
    }

    #[tokio::test]
    async fn request_addressing_the_server_by_dns_name_is_rejected() {
        let server = TestServer::new().await;

        let hosts = ["evil.example:3000", "127.0.0.1.nip.io:3000", "slab.localhost:3000"];
        for host in hosts {
            let request = get_request(HEALTH_ROUTE, &[("host", host)]);
            assert_eq!(server.status_of(request).await, StatusCode::FORBIDDEN, "host {host}");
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
            let request = get_request(HEALTH_ROUTE, &[("host", host)]);
            assert_eq!(server.status_of(request).await, StatusCode::OK, "host {host}");
        }
    }

    #[tokio::test]
    async fn with_a_token_configured_every_v1_route_demands_it_but_setup_status() {
        let server = token_protected_server().await;

        let operations = v1_operations();
        assert!(operations.len() > 50, "only {} operations found", operations.len());

        let mut answered_without_token = Vec::new();
        for (method, uri) in operations.iter().filter(|(_, uri)| uri != SETUP_STATUS_ROUTE) {
            let status = bounded_status_of(&server, json_request(method.clone(), uri, None)).await;
            if status != Some(StatusCode::UNAUTHORIZED) {
                answered_without_token.push(format!(
                    "{method} {uri} -> {}",
                    status.map_or("no answer".to_owned(), |status| status.to_string())
                ));
            }
        }

        assert!(
            answered_without_token.is_empty(),
            "routes that answer without the token:\n{}",
            answered_without_token.join("\n")
        );

        // The one route a client needs before it can be authorized at all.
        let status = bounded_status_of(&server, get_request(SETUP_STATUS_ROUTE, &[])).await;
        assert_eq!(status, Some(StatusCode::OK));
    }

    #[tokio::test]
    async fn the_token_opens_the_routes_that_used_to_be_open() {
        let server = token_protected_server().await;
        let bearer = format!("Bearer {TEST_ADMIN_TOKEN}");

        for uri in [
            "/v1/models",
            "/v1/plugins",
            "/v1/sessions",
            "/v1/system/diagnostics",
            "/v1/backends/status",
        ] {
            let request = get_request(uri, &[("authorization", bearer.as_str())]);
            let status = bounded_status_of(&server, request).await;
            assert_ne!(status, Some(StatusCode::UNAUTHORIZED), "{uri}");
            assert_ne!(status, Some(StatusCode::NOT_FOUND), "{uri} is not a route");
        }

        for uri in ["/v1/workspace/terminal", "/v1/workspace/lsp/typescript", "/v1/plugins/rpc"] {
            let request = websocket_upgrade(uri, &[("authorization", bearer.as_str())]);
            let status = bounded_status_of(&server, request).await;
            assert_eq!(status, Some(REACHED_WEBSOCKET_EXTRACTOR), "{uri}");
        }
    }

    #[tokio::test]
    async fn without_a_token_configured_the_v1_tree_stays_open_on_loopback() {
        let server = TestServer::new().await;

        // Routes from the groups that used to be gated and from those that
        // were not, on the tokenless loopback server the desktop and the smoke
        // suite run against.
        for uri in
            ["/v1/settings", "/v1/backends/status", "/v1/models", "/v1/plugins", SETUP_STATUS_ROUTE]
        {
            let status = server.status_of(get_request(uri, &[])).await;
            assert_ne!(status, StatusCode::UNAUTHORIZED, "{uri}");
        }
    }
}
