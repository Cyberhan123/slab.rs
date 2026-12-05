//! A local OpenAI-compatible server for tests of the cloud path. It listens on
//! 127.0.0.1 on a port the OS picks and answers each route with what the test
//! scripted, so a provider that ends a stream early or stops answering can be
//! reproduced offline.
//!
//! Test-only. `slab-app-core` serves no HTTP itself (see the crate README);
//! this server stands in for the cloud provider on the other end of `reqwest`.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::Response;
use axum::routing::post;
use futures::StreamExt as _;
use serde_json::json;
use tokio::net::TcpListener;

/// What one route answers.
#[derive(Clone, Debug)]
pub(crate) enum Reply {
    /// `200`, `text/event-stream`, one `data:` frame per payload and nothing
    /// else. The list goes out exactly as given: one that lacks the provider's
    /// terminal event ends the way a gateway does when its upstream dies
    /// mid-answer.
    Sse(Vec<String>),
    /// The frames go out, then the body stays open and nothing follows.
    Stall(Vec<String>),
    /// The request is accepted and never answered.
    NoAnswer,
    /// The status, with a JSON error body carrying `message`.
    Status(u16, &'static str),
}

/// A running server. `api_base` is what a provider's `api_base` is set to.
pub(crate) struct FakeCloud {
    pub(crate) api_base: String,
}

/// Starts a server whose `POST /v1/chat/completions` and `POST /v1/responses`
/// answer with the given replies. It lives as long as the test's runtime.
pub(crate) async fn spawn_fake_cloud(chat_completions: Reply, responses: Reply) -> FakeCloud {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind the fake cloud");
    let address = listener.local_addr().expect("fake cloud address");
    let router = Router::new()
        .route("/v1/chat/completions", post(answer).with_state(Arc::new(chat_completions)))
        .route("/v1/responses", post(answer).with_state(Arc::new(responses)));
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            tracing::debug!(%error, "fake cloud stopped");
        }
    });
    FakeCloud { api_base: format!("http://{address}/v1") }
}

async fn answer(State(reply): State<Arc<Reply>>) -> Response {
    let sse_headers = |response: axum::http::response::Builder| {
        response
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/event-stream")
            .header(header::CACHE_CONTROL, "no-cache")
    };
    match &*reply {
        Reply::Sse(frames) => {
            let body = frames.iter().map(|frame| format!("data: {frame}\n\n")).collect::<String>();
            sse_headers(Response::builder()).body(Body::from(body)).expect("sse response")
        }
        Reply::Stall(frames) => {
            let frames =
                frames.iter().map(|frame| format!("data: {frame}\n\n")).collect::<Vec<_>>();
            let frames = futures::stream::iter(frames).map(Ok::<_, std::convert::Infallible>);
            let body = frames
                .chain(futures::stream::pending::<Result<String, std::convert::Infallible>>());
            sse_headers(Response::builder()).body(Body::from_stream(body)).expect("sse response")
        }
        Reply::NoAnswer => std::future::pending::<Response>().await,
        Reply::Status(status, message) => Response::builder()
            .status(StatusCode::from_u16(*status).expect("status"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({ "error": { "message": message, "type": "invalid_request_error" } })
                    .to_string(),
            ))
            .expect("status response"),
    }
}
