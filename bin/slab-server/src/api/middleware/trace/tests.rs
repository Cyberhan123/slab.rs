use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::Request,
    http::{Method, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use futures::StreamExt;
use tokio::sync::{Notify, oneshot};
use tower::ServiceExt;
use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;

use super::trace_middleware;
use crate::api::test_support::TestServer;

/// How long a route that never reads the request body may take to answer. The
/// route answers at once; a middleware that buffers the body first is what makes
/// it wait for the whole body.
const ROUTE_ANSWER_DEADLINE: Duration = Duration::from_secs(5);

/// A body whose second chunk is only produced once the returned sender fires.
fn gated_body(first: &'static [u8], second: &'static [u8]) -> (Body, oneshot::Sender<()>) {
    let (release, released) = oneshot::channel::<()>();
    let stream =
        futures::stream::once(
            async move { Ok::<Bytes, std::io::Error>(Bytes::from_static(first)) },
        )
        .chain(futures::stream::once(async move {
            let _ = released.await;
            Ok::<Bytes, std::io::Error>(Bytes::from_static(second))
        }));
    (Body::from_stream(stream), release)
}

fn json_request(
    method: Method,
    uri: &str,
    body: Body,
    content_length: Option<usize>,
) -> Request<Body> {
    let mut builder =
        Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json");
    if let Some(len) = content_length {
        builder = builder.header(header::CONTENT_LENGTH, len);
    }
    builder.body(body).expect("test request")
}

/// A router with `routes` behind the production trace middleware.
fn traced_router(server: &TestServer, routes: Router) -> Router {
    routes.layer(axum::middleware::from_fn_with_state(Arc::clone(&server.state), trace_middleware))
}

/// Runs `run` with a capturing subscriber at `level` on the current thread and
/// returns what it logged.
fn captured_logs<T>(level: Level, run: impl FnOnce() -> T) -> (T, String) {
    struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedBuffer {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("log buffer").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for SharedBuffer {
        type Writer = SharedBuffer;

        fn make_writer(&'a self) -> Self::Writer {
            Self(Arc::clone(&self.0))
        }
    }

    let buffer = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_writer(SharedBuffer(Arc::clone(&buffer)))
        .finish();
    let output = tracing::subscriber::with_default(subscriber, run);
    let logs = String::from_utf8(buffer.lock().expect("log buffer").clone()).expect("utf-8 logs");
    (output, logs)
}

fn current_thread_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime")
}

#[tokio::test]
async fn request_body_is_not_buffered_before_the_route_runs() {
    let server = TestServer::new().await;
    let (body, release) = gated_body(b"{\"a\":", b"1}");
    let request = json_request(Method::POST, "/health", body, Some(7));

    let response = tokio::time::timeout(ROUTE_ANSWER_DEADLINE, server.raw(request)).await;
    release.send(()).ok();

    let response = response
        .expect("a route that never reads the body must answer before the body is complete")
        .status();
    assert_eq!(response, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn request_body_reaches_the_route_byte_for_byte() {
    let server = TestServer::new().await;
    let app = traced_router(
        &server,
        Router::new().route("/echo", post(|body: Bytes| async move { body })),
    );
    // Two chunks, so the body is a stream rather than one buffer.
    let body = Body::from_stream(futures::stream::iter([
        Ok::<Bytes, std::io::Error>(Bytes::from_static(b"{\"a\":")),
        Ok(Bytes::from_static(b"1}")),
    ]));

    let response = app
        .oneshot(json_request(Method::POST, "/echo", body, Some(7)))
        .await
        .expect("route response");

    let echoed = to_bytes(response.into_body(), usize::MAX).await.expect("echoed body");
    assert_eq!(echoed, "{\"a\":1}");
}

#[tokio::test]
async fn bodies_that_are_not_logged_are_passed_through_unread() {
    let server = TestServer::new().await;
    // (path, declared length): a logged path far above the threshold, the same
    // path with no declared length, then sensitive and unknown paths with a
    // small body. None of them is read before the route answers.
    let cases = [
        ("/v1/models/load", Some(5_000_000)),
        ("/v1/models/load", None),
        ("/v1/settings/server.admin.token", Some(7)),
        ("/v1/chat/completions", Some(7)),
        ("/does-not-exist", Some(7)),
    ];

    for (path, content_length) in cases {
        let (body, release) = gated_body(b"{\"a\":", b"1}");
        // `GET` never consumes the body on these routes, whatever they answer.
        let request = json_request(Method::GET, path, body, content_length);

        let response = tokio::time::timeout(ROUTE_ANSWER_DEADLINE, server.raw(request)).await;
        release.send(()).ok();

        let response = response
            .unwrap_or_else(|_| panic!("{path} (content-length {content_length:?}) was buffered"))
            .status();
        assert!(!response.is_server_error(), "{path} answered {response}");
    }
}

#[tokio::test]
async fn a_small_declared_body_on_a_logged_path_still_reaches_the_route() {
    let server = TestServer::new().await;
    let routes = Router::new()
        .route("/v1/models/load", post(|body: Bytes| async move { body }))
        .route("/v1/models/switch", post(|body: Bytes| async move { body }));

    for path in ["/v1/models/load", "/v1/models/switch"] {
        let payload = "{\"model_id\":\"qwen-test-model\"}";
        let request = json_request(Method::POST, path, Body::from(payload), Some(payload.len()));

        let response =
            traced_router(&server, routes.clone()).oneshot(request).await.expect("route response");
        let echoed = to_bytes(response.into_body(), usize::MAX).await.expect("echoed body");
        assert_eq!(echoed, payload, "{path}");
    }
}

#[tokio::test]
async fn response_headers_are_sent_before_a_streamed_body_completes() {
    let server = TestServer::new().await;
    let release = Arc::new(Notify::new());
    let gate = Arc::clone(&release);
    let app = traced_router(
        &server,
        Router::new().route(
            "/stream",
            get(move || {
                std::future::ready(
                    Response::builder()
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from_stream(futures::stream::once(async move {
                            gate.notified().await;
                            Ok::<Bytes, std::io::Error>(Bytes::from_static(b"{\"status\":\"ok\"}"))
                        })))
                        .expect("stream response"),
                )
            }),
        ),
    );
    let request = Request::builder().uri("/stream").body(Body::empty()).expect("request");

    let response = tokio::time::timeout(ROUTE_ANSWER_DEADLINE, app.oneshot(request)).await;
    release.notify_one();

    let response = response
        .expect("response headers must not wait for the streamed body")
        .expect("route response");
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.expect("streamed body");
    assert_eq!(body, "{\"status\":\"ok\"}");
}

#[test]
fn settings_and_chat_request_bodies_never_reach_the_log() {
    let runtime = current_thread_runtime();
    let token_update = "{\"op\":\"set\",\"value\":\"admin-secret-token\"}";
    let question =
        "{\"model\":\"m\",\"messages\":[{\"role\":\"user\",\"content\":\"my-private-question\"}]}";

    let (token_update_status, logs) = captured_logs(Level::DEBUG, || {
        runtime.block_on(async {
            let server = TestServer::new().await;
            let update = server
                .raw(json_request(
                    Method::PUT,
                    "/v1/settings/server.admin.token",
                    Body::from(token_update),
                    Some(token_update.len()),
                ))
                .await
                .status();
            // `GET` on a `POST`-only route: the body stays unread by the route.
            let chat = json_request(
                Method::GET,
                "/v1/chat/completions",
                Body::from(question),
                Some(question.len()),
            );
            server.raw(chat).await;
            update
        })
    });

    assert_eq!(token_update_status, StatusCode::OK);
    assert!(logs.contains("request started"), "the capture must see request logs: {logs}");
    assert!(!logs.contains("admin-secret-token"), "a settings update must not be logged: {logs}");
    assert!(
        !logs.contains("my-private-question"),
        "a conversation body must not be logged: {logs}"
    );
}

#[test]
fn logged_paths_record_the_request_body_at_debug_only() {
    let runtime = current_thread_runtime();
    let payload = "{\"model_id\":\"qwen-test-model\"}";
    let load = |level: Level| {
        captured_logs(level, || {
            runtime.block_on(async {
                let server = TestServer::new().await;
                server
                    .raw(json_request(
                        Method::POST,
                        "/v1/models/load",
                        Body::from(payload),
                        Some(payload.len()),
                    ))
                    .await
                    .status()
            })
        })
    };

    let (_, info_logs) = load(Level::INFO);
    let (_, debug_logs) = load(Level::DEBUG);

    assert!(
        info_logs.contains("request started"),
        "the capture must see request logs: {info_logs}"
    );
    assert!(
        !info_logs.contains("qwen-test-model"),
        "request bodies are debug-level only: {info_logs}"
    );
    assert!(
        debug_logs.contains("qwen-test-model"),
        "debug logs carry allowlisted bodies: {debug_logs}"
    );
}

#[test]
fn response_body_is_not_logged_and_its_size_is_reported_at_stream_end() {
    let runtime = current_thread_runtime();
    let (health_len, logs) = captured_logs(Level::DEBUG, || {
        runtime.block_on(async {
            let server = TestServer::new().await;
            let request = Request::builder().uri("/health").body(Body::empty()).expect("request");
            let response = server.raw(request).await;
            to_bytes(response.into_body(), usize::MAX).await.expect("health body").len()
        })
    });

    assert!(logs.contains("request started"), "the capture must see request logs: {logs}");
    assert!(
        logs.contains(&format!("response Body: [Size={health_len}")),
        "size is logged at stream end: {logs}"
    );
    assert!(!logs.contains("\"status\":\"ok\""), "response bodies are not logged: {logs}");
}
