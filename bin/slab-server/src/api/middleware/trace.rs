use axum::{
    body::{Body, Bytes},
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use futures::Stream;
use http_body_util::{BodyExt, Limited};
use slab_app_core::context::AppState;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;
use tracing::{Instrument, debug, info, info_span};
use uuid::Uuid;

#[cfg(test)]
mod tests;

pub static X_TRACE_ID: &str = "x-trace-id";

/// Largest request body that may be buffered for logging. A body is only
/// buffered when the client declares a `Content-Length` below this, so the read
/// is bounded by construction.
const MAX_LOGGED_REQUEST_BODY_BYTES: usize = 1024;

/// Request paths whose JSON bodies are machine-written and carry neither
/// credentials nor user-authored content. Request bodies are logged nowhere else.
const LOGGED_REQUEST_BODY_PATHS: &[&str] =
    &["/v1/models/download", "/v1/models/load", "/v1/models/switch", "/v1/models/unload"];

pub async fn trace_middleware(
    State(_state): State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let start_time = Instant::now();

    let trace_id = req
        .headers()
        .get(X_TRACE_ID)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| Uuid::parse_str(s).ok())
        .unwrap_or_else(Uuid::new_v4);

    let method = req.method().clone();
    let path = req.uri().path().to_string();
    // Polled GPU diagnostics endpoints: exact matches only — the one-shot
    // diagnostics endpoints stay traced.
    let skip_logging = path == "/v1/system/gpu" || path == "/v1/system/gpu/ledger";

    let span = if skip_logging {
        tracing::Span::none()
    } else {
        info_span!(
            "http_request",
            trace_id = %trace_id,
            method = %method,
            path = %path,
        )
    };

    async move {
        if !skip_logging {
            info!("→ request started");
        }
        let (mut parts, body) = req.into_parts();

        // Both bodies are streamed through, never buffered whole: reading an
        // unbounded request or response into memory here would let any client
        // grow the process until it dies.
        let body = if skip_logging {
            body
        } else {
            match read_request_body(&parts, body, trace_id).await {
                Ok(RequestBody::Passthrough(body)) => body,
                Ok(RequestBody::Logged(bytes)) => {
                    debug!(id = %trace_id, "request Body: {}", String::from_utf8_lossy(&bytes));
                    Body::from(bytes)
                }
                Err(status) => return status.into_response(),
            }
        };

        // SAFETY: UUID strings consist only of ASCII hex digits and hyphens,
        // which are always valid HTTP header value bytes.
        let trace_id_value = HeaderValue::from_str(&trace_id.to_string())
            .expect("UUID is always a valid HTTP header value");
        parts.headers.insert(X_TRACE_ID, trace_id_value.clone());
        let req = Request::from_parts(parts, body);

        let response = next.run(req).await;

        let (parts, body) = response.into_parts();
        let content_type =
            parts.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
        // Event streams and protocol upgrades keep their body as it is.
        let streams = content_type.contains("text/event-stream")
            || parts.status == StatusCode::SWITCHING_PROTOCOLS;

        let mut response = if skip_logging {
            Response::from_parts(parts, body)
        } else if streams {
            info!(
                id = %trace_id,
                "response Body: [Skipped: Type={content_type}, streaming passthrough]"
            );
            Response::from_parts(parts, body)
        } else {
            Response::from_parts(parts, Body::from_stream(CountedBody::new(body, trace_id)))
        };

        let latency = start_time.elapsed();

        response.headers_mut().insert(X_TRACE_ID, trace_id_value);

        if !skip_logging {
            info!(
                status = response.status().as_u16(),
                latency_ms = latency.as_millis(),
                "← response finished"
            );
        }

        response
    }
    .instrument(span)
    .await
}

enum RequestBody {
    /// Flows to the route unread.
    Passthrough(Body),
    /// Read in full because it is small and safe to log.
    Logged(Bytes),
}

/// Reads a request body only when it is JSON on an allowlisted path with a
/// declared `Content-Length` below [`MAX_LOGGED_REQUEST_BODY_BYTES`]; every
/// other body is passed through unread. The declared length bounds the read,
/// and `Limited` enforces it should a client send more than it declared.
async fn read_request_body(
    parts: &http::request::Parts,
    body: Body,
    trace_id: Uuid,
) -> Result<RequestBody, StatusCode> {
    let content_type =
        parts.headers.get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or("");
    let Some(declared_len) = declared_length(parts) else {
        return Ok(RequestBody::Passthrough(body));
    };

    let loggable = content_type.contains("application/json")
        && declared_len < MAX_LOGGED_REQUEST_BODY_BYTES
        && LOGGED_REQUEST_BODY_PATHS.contains(&parts.uri.path());
    if !loggable {
        info!(id = %trace_id, "request Body: [Skipped: Type={content_type}, Size={declared_len}]");
        return Ok(RequestBody::Passthrough(body));
    }

    match Limited::new(body, MAX_LOGGED_REQUEST_BODY_BYTES).collect().await {
        Ok(collected) => Ok(RequestBody::Logged(collected.to_bytes())),
        Err(_) => Err(StatusCode::PAYLOAD_TOO_LARGE),
    }
}

/// The request body size the client announced, when it announced a non-empty one.
fn declared_length(parts: &http::request::Parts) -> Option<usize> {
    parts.headers.get(header::CONTENT_LENGTH)?.to_str().ok()?.parse().ok().filter(|len| *len > 0)
}

/// Streams a response body through untouched and reports its size once the
/// stream completes or fails. Nothing is buffered.
struct CountedBody {
    inner: axum::body::BodyDataStream,
    trace_id: Uuid,
    size: u64,
    reported: bool,
}

impl CountedBody {
    fn new(body: Body, trace_id: Uuid) -> Self {
        Self { inner: body.into_data_stream(), trace_id, size: 0, reported: false }
    }

    fn report(&mut self, outcome: &str) {
        if self.reported {
            return;
        }
        self.reported = true;
        info!(id = %self.trace_id, "response Body: [Size={}, {}]", self.size, outcome);
    }
}

impl Stream for CountedBody {
    type Item = Result<Bytes, axum::Error>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        match Pin::new(&mut this.inner).poll_next(cx) {
            Poll::Ready(Some(Ok(bytes))) => {
                this.size += bytes.len() as u64;
                Poll::Ready(Some(Ok(bytes)))
            }
            Poll::Ready(None) => {
                this.report("complete");
                Poll::Ready(None)
            }
            Poll::Ready(Some(Err(error))) => {
                this.report("failed");
                Poll::Ready(Some(Err(error)))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}
