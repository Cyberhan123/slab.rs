use std::collections::HashMap;
use std::str::FromStr;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use slab_types::{PluginApiRequest, PluginApiResponse, authorize_plugin_slab_api_request};

const DEFAULT_HTTP_TIMEOUT_MS: u64 = 15_000;
/// Below the 30 seconds a runtime waits for the host's answer and the 30 it
/// gives a call, so that a request is never cut short by one of them.
const MAX_HTTP_TIMEOUT_MS: u64 = 25_000;
const MAX_API_RESPONSE_BYTES: usize = 1024 * 1024;

pub(crate) fn authorize_slab_api_request(
    allowed: &[String],
    request: &PluginApiRequest,
) -> Result<(), String> {
    authorize_plugin_slab_api_request(allowed, request)
}

pub(crate) async fn execute_plugin_api_request(
    api_base_url: &str,
    request: &PluginApiRequest,
) -> Result<PluginApiResponse, String> {
    let timeout_ms = request.timeout_ms.unwrap_or(DEFAULT_HTTP_TIMEOUT_MS).min(MAX_HTTP_TIMEOUT_MS);
    let method = reqwest::Method::from_bytes(request.method.as_bytes())
        .map_err(|error| format!("invalid HTTP method `{}`: {error}", request.method))?;
    let url = build_upstream_url(api_base_url, &request.path)?;
    let headers = sanitize_request_headers(&request.headers)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .build()
        .map_err(|error| format!("failed to create plugin API HTTP client: {error}"))?;

    let mut builder = client.request(method, url).headers(headers);
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }

    let mut response = builder.send().await.map_err(|error| {
        // The HTTP client's message leaves out that the request timed out,
        // which is the one outcome the plugin can act on.
        if error.is_timeout() {
            format!("local API request timed out after {timeout_ms}ms")
        } else {
            format!("failed to request local API: {error}")
        }
    })?;
    let status = response.status().as_u16();
    let headers = collect_response_headers(response.headers());
    let body = read_body_limited(&mut response).await?;

    Ok(PluginApiResponse { status, headers, body })
}

/// Reads an API response body and stops as soon as it is larger than
/// [`MAX_API_RESPONSE_BYTES`], instead of buffering all of it and measuring
/// afterwards.
async fn read_body_limited(response: &mut reqwest::Response) -> Result<String, String> {
    let too_large = || format!("API response body exceeds {MAX_API_RESPONSE_BYTES} bytes limit");
    if response.content_length().is_some_and(|length| length > MAX_API_RESPONSE_BYTES as u64) {
        return Err(too_large());
    }

    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("failed to read API response body: {error}"))?
    {
        if body.len() + chunk.len() > MAX_API_RESPONSE_BYTES {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&body).to_string())
}

fn build_upstream_url(base_url: &str, path: &str) -> Result<String, String> {
    if !path.starts_with('/') {
        return Err("API path must start with `/`".to_string());
    }
    if path.starts_with("//") || path.contains("://") {
        return Err("absolute URLs are not allowed".to_string());
    }
    Ok(format!("{}{}", base_url.trim_end_matches('/'), path))
}

fn sanitize_request_headers(headers: &HashMap<String, String>) -> Result<HeaderMap, String> {
    let mut clean = HeaderMap::new();
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if matches!(lower.as_str(), "host" | "connection" | "content-length" | "transfer-encoding")
        {
            continue;
        }
        let name = HeaderName::from_str(name)
            .map_err(|error| format!("invalid header name `{name}`: {error}"))?;
        let value = HeaderValue::from_str(value)
            .map_err(|error| format!("invalid header value: {error}"))?;
        clean.insert(name, value);
    }
    Ok(clean)
}

fn collect_response_headers(headers: &HeaderMap) -> HashMap<String, String> {
    let mut result = HashMap::new();
    for (name, value) in headers {
        if matches!(name.as_str(), "connection" | "transfer-encoding") {
            continue;
        }
        if let Ok(value) = value.to_str() {
            result.insert(name.to_string(), value.to_string());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::Duration;

    use slab_types::PluginApiRequest;

    use super::{authorize_slab_api_request, execute_plugin_api_request};

    fn request(method: &str, path: &str) -> PluginApiRequest {
        PluginApiRequest {
            method: method.to_owned(),
            path: path.to_owned(),
            headers: HashMap::new(),
            body: None,
            timeout_ms: None,
        }
    }

    #[tokio::test]
    async fn oversized_api_responses_are_rejected_while_reading() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("address");
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};

            // Streams without a declared length until the client goes away:
            // only the byte limit can end the read.
            let (mut socket, _) = listener.accept().await.expect("accept");
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await;
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
                .await
                .expect("response head");
            let chunk = vec![b'x'; 64 * 1024];
            while socket.write_all(&chunk).await.is_ok() {}
        });

        let error =
            execute_plugin_api_request(&format!("http://{addr}"), &request("GET", "/v1/models"))
                .await
                .expect_err("an oversized response must be rejected");

        assert!(error.contains("exceeds"), "{error}");
    }

    /// A request may not wait longer than the runtime does for its answer:
    /// past that the plugin would only see the transport give up.
    #[tokio::test]
    async fn a_request_cannot_outwait_the_runtime() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("address");
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;

            // Takes the request and never answers it.
            let (mut socket, _) = listener.accept().await.expect("accept");
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await;
            std::future::pending::<()>().await;
        });

        let mut asking_for_a_minute = request("GET", "/v1/models");
        asking_for_a_minute.timeout_ms = Some(60_000);
        let started = std::time::Instant::now();
        let error = execute_plugin_api_request(&format!("http://{addr}"), &asking_for_a_minute)
            .await
            .expect_err("a request to a server that never answers must fail");

        let elapsed = started.elapsed();
        assert!(elapsed < Duration::from_secs(29), "the request waited {elapsed:?}: {error}");
        assert!(error.contains("timed out"), "{error}");
    }

    #[test]
    fn authorizes_matching_slab_api_permission() {
        let allowed = vec!["models:read".to_owned()];

        let result = authorize_slab_api_request(&allowed, &request("GET", "/v1/models"));

        assert!(result.is_ok());
    }

    #[test]
    fn rejects_slab_api_request_without_matching_permission() {
        let allowed = vec!["models:read".to_owned()];

        let error =
            authorize_slab_api_request(&allowed, &request("POST", "/v1/audio/transcriptions"))
                .unwrap_err();

        assert!(error.contains("audio:transcribe"));
    }

    #[test]
    fn rejects_plugin_rpc_callback_paths() {
        let allowed = vec!["plugins:rpc".to_owned(), "models:read".to_owned()];

        let error =
            authorize_slab_api_request(&allowed, &request("POST", "/v1/plugins/rpc")).unwrap_err();

        assert!(error.contains("not part of the allowed plugin API surface"));
    }
}
