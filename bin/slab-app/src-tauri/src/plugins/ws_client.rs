use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use base64::Engine;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::{Mutex, oneshot};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderValue, Request, header};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::types::{PluginCallRequest, PluginCallResponse, PluginEventPayload};
use crate::setup::{ApiEndpointConfig, server_admin_token};

/// How long one call waits for its response. The server gives up on a call
/// after five minutes; this only bounds a connection that went silent.
const CALL_TIMEOUT: Duration = Duration::from_secs(310);

/// How long establishing the connection may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

type PluginSocket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// Reads the admin token the server currently requires; asked afresh on every
/// connection, because the user can change it while the app runs.
type AdminTokenProvider = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// The handshake request for `endpoint`, with the admin token when the server
/// requires one. The host is not a browser, so it uses the ordinary header.
fn connect_request(endpoint: &str, admin_token: Option<&str>) -> Result<Request<()>, String> {
    let mut request = endpoint
        .into_client_request()
        .map_err(|error| format!("invalid websocket endpoint {endpoint}: {error}"))?;
    if let Some(admin_token) = admin_token {
        let value = HeaderValue::from_str(&format!("Bearer {admin_token}"))
            .map_err(|_| "the admin token cannot go into an Authorization header".to_owned())?;
        request.headers_mut().insert(header::AUTHORIZATION, value);
    }
    Ok(request)
}

pub struct PluginRpcWsClient {
    endpoint: String,
    admin_token: Option<AdminTokenProvider>,
    /// The connection every call shares, replaced as soon as its reader exits.
    /// The lock is held only to take it, to replace it or to send one request;
    /// waiting for the answer happens outside it.
    connection: Mutex<Option<Connection>>,
    request_id: AtomicU64,
    call_timeout: Duration,
}

struct Connection {
    sink: futures::stream::SplitSink<PluginSocket, Message>,
    in_flight: Arc<InFlight>,
    reader: tauri::async_runtime::JoinHandle<()>,
}

/// The calls waiting on one connection, shared with the task that reads it.
#[derive(Default)]
struct InFlight {
    waiters: std::sync::Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>,
    /// Set by the reader before it fails the waiters: the transport is gone.
    closed: AtomicBool,
}

pub fn spawn_plugin_event_listener<R: Runtime>(
    app_handle: AppHandle<R>,
    api_endpoint: ApiEndpointConfig,
) {
    let endpoint = format!("{}/v1/plugins/events", to_ws_origin(&api_endpoint.api_origin));
    tauri::async_runtime::spawn(async move {
        loop {
            let admin_token = server_admin_token(&app_handle);
            let request = connect_request(&endpoint, admin_token.as_deref());
            match request {
                Ok(request) => match connect_async(request).await {
                    Ok((mut socket, _)) => {
                        while let Some(frame) = socket.next().await {
                            let Ok(frame) = frame else {
                                break;
                            };
                            let Message::Text(text) = frame else {
                                continue;
                            };
                            match serde_json::from_str::<PluginEventPayload>(&text) {
                                Ok(payload) => {
                                    // Only to the plugin's own webview. Tauri's own
                                    // events cannot do that: they reach every page
                                    // that listens without naming a target. So the
                                    // event is dispatched by a script run in that
                                    // webview alone.
                                    let script = match plugin_event_script(&payload) {
                                        Ok(script) => script,
                                        Err(error) => {
                                            log::warn!(
                                                "failed to serialize a plugin event: {error}"
                                            );
                                            continue;
                                        }
                                    };
                                    let label =
                                        super::view::plugin_webview_label(&payload.plugin_id);
                                    if let Some(webview) = app_handle.get_webview(&label)
                                        && let Err(error) = webview.eval(&script)
                                    {
                                        log::warn!(
                                            "failed to hand a plugin event to its webview: {error}"
                                        );
                                    }
                                }
                                Err(error) => {
                                    log::warn!("failed to parse plugin event payload: {error}");
                                }
                            }
                        }
                    }
                    Err(error) => {
                        log::debug!("plugin event websocket unavailable: {error}");
                    }
                },
                Err(error) => {
                    log::debug!("plugin event websocket not attempted: {error}");
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });
}

/// The script that hands `payload` to its plugin's page as a DOM event named
/// after the plugin, which the plugin SDK's `events.listen` listens for. Both
/// parts are JSON, so nothing in a payload can end the script early.
fn plugin_event_script(payload: &PluginEventPayload) -> Result<String, serde_json::Error> {
    let event_name = serde_json::to_string(&format!("plugin://{}/event", payload.plugin_id))?;
    let detail = serde_json::to_string(payload)?;
    Ok(format!("window.dispatchEvent(new CustomEvent({event_name}, {{ detail: {detail} }}))"))
}

impl PluginRpcWsClient {
    pub fn new(api_endpoint: ApiEndpointConfig) -> Self {
        Self {
            endpoint: format!("{}/v1/plugins/rpc", to_ws_origin(&api_endpoint.api_origin)),
            admin_token: None,
            connection: Mutex::new(None),
            request_id: AtomicU64::new(1),
            call_timeout: CALL_TIMEOUT,
        }
    }

    /// Present the token `provider` returns on every connection to the server.
    pub fn with_admin_token(
        mut self,
        provider: impl Fn() -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.admin_token = Some(Arc::new(provider));
        self
    }

    #[cfg(test)]
    fn with_call_timeout(mut self, call_timeout: Duration) -> Self {
        self.call_timeout = call_timeout;
        self
    }

    pub async fn call(&self, request: &PluginCallRequest) -> Result<PluginCallResponse, String> {
        let params = if request.input.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&request.input)
                .map_err(|error| format!("failed to parse plugin call input as JSON: {error}"))?
        };

        let method = format!("{}.{}", request.plugin_id, request.function);
        let id = self.request_id.fetch_add(1, Ordering::Relaxed);
        let payload = serde_json::to_string(&RpcRequest {
            jsonrpc: "2.0",
            id: Value::from(id),
            method,
            params,
        })
        .map_err(|error| format!("failed to serialize plugin RPC request: {error}"))?;

        let response = {
            let mut connection = self.connection.lock().await;
            // No connection yet, or one whose transport has already ended.
            if connection
                .as_ref()
                .is_none_or(|connection| connection.in_flight.closed.load(Ordering::Acquire))
            {
                *connection = Some(self.connect().await?);
            }
            let connection = connection.as_mut().expect("a connection was just established");
            let (sender, response) = oneshot::channel();
            connection
                .in_flight
                .waiters
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(id, sender);
            if let Err(error) = connection.sink.send(Message::Text(payload.into())).await {
                // The request never left; the next call dials again.
                connection.in_flight.closed.store(true, Ordering::Release);
                connection
                    .in_flight
                    .waiters
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove(&id);
                return Err(format!("failed to send plugin RPC frame: {error}"));
            }
            response
        };

        match tokio::time::timeout(self.call_timeout, response).await {
            Ok(Ok(result)) => result.and_then(to_call_response),
            Ok(Err(_)) => Err("plugin RPC websocket closed unexpectedly".to_owned()),
            Err(_) => {
                self.disconnect().await;
                Err(format!("plugin RPC call timed out after {}s", self.call_timeout.as_secs()))
            }
        }
    }

    async fn connect(&self) -> Result<Connection, String> {
        let admin_token = self.admin_token.as_ref().and_then(|provider| provider());
        let request = connect_request(&self.endpoint, admin_token.as_deref())?;
        let (socket, _) = tokio::time::timeout(CONNECT_TIMEOUT, connect_async(request))
            .await
            .map_err(|_| {
                format!("timed out connecting the plugin RPC websocket at {}", self.endpoint)
            })?
            .map_err(|error| format!("failed to connect plugin RPC websocket: {error}"))?;
        let (sink, stream) = socket.split();
        let in_flight = Arc::new(InFlight::default());
        let reader = tauri::async_runtime::spawn(read_responses(stream, Arc::clone(&in_flight)));
        Ok(Connection { sink, in_flight, reader })
    }

    /// Forgets the current connection and stops its reader; the next call dials again.
    async fn disconnect(&self) {
        if let Some(connection) = self.connection.lock().await.take() {
            connection.in_flight.closed.store(true, Ordering::Release);
            connection.reader.abort();
        }
    }
}

/// Hands every response read from `stream` to the call waiting for its id.
/// When the transport ends, every call still waiting is failed, so that none
/// of them is left waiting on a connection that will not answer.
async fn read_responses(
    mut stream: futures::stream::SplitStream<PluginSocket>,
    in_flight: Arc<InFlight>,
) {
    let waiters = || in_flight.waiters.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let failure = loop {
        match stream.next().await {
            Some(Ok(Message::Text(text))) => {
                // A frame that is not a response belongs to no call.
                let Ok(response) = serde_json::from_str::<RpcResponse>(&text) else {
                    continue;
                };
                let waiter = response.id.as_u64().and_then(|id| waiters().remove(&id));
                if let Some(waiter) = waiter {
                    let _ = waiter.send(match response.error {
                        Some(error) => {
                            Err(format!("plugin RPC error {}: {}", error.code, error.message))
                        }
                        None => Ok(response.result.unwrap_or(Value::Null)),
                    });
                }
            }
            Some(Ok(_)) => continue,
            Some(Err(error)) => break format!("failed to read plugin RPC frame: {error}"),
            None => break "plugin RPC websocket closed unexpectedly".to_owned(),
        }
    };
    in_flight.closed.store(true, Ordering::Release);
    for (_, waiter) in waiters().drain() {
        let _ = waiter.send(Err(failure.clone()));
    }
}

fn to_call_response(result: Value) -> Result<PluginCallResponse, String> {
    let output_bytes = serde_json::to_vec(&result)
        .map_err(|error| format!("failed to serialize plugin RPC result: {error}"))?;
    Ok(PluginCallResponse {
        output_text: String::from_utf8_lossy(&output_bytes).to_string(),
        output_base64: base64::engine::general_purpose::STANDARD.encode(output_bytes),
    })
}

#[derive(Debug, Serialize)]
struct RpcRequest {
    jsonrpc: &'static str,
    id: Value,
    method: String,
    params: Value,
}

#[derive(Debug, Deserialize)]
struct RpcResponse {
    #[allow(dead_code)]
    jsonrpc: String,
    id: Value,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<RpcError>,
}

#[derive(Debug, Deserialize)]
struct RpcError {
    code: i64,
    message: String,
}

fn to_ws_origin(origin: &str) -> String {
    if origin.starts_with("https://") {
        return origin.replacen("https://", "wss://", 1);
    }
    origin.replacen("http://", "ws://", 1)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use futures::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpListener;
    use tokio_tungstenite::WebSocketStream;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::Message;

    use super::{PluginRpcWsClient, plugin_event_script, to_ws_origin};
    use crate::plugins::types::{PluginCallRequest, PluginEventPayload};
    use crate::setup::ApiEndpointConfig;

    type ServerSocket = WebSocketStream<tokio::net::TcpStream>;

    fn event(plugin_id: &str, topic: &str) -> PluginEventPayload {
        PluginEventPayload {
            plugin_id: plugin_id.to_owned(),
            topic: topic.to_owned(),
            data: json!({ "n": 1 }),
            ts: 7,
        }
    }

    #[test]
    fn a_plugin_event_becomes_a_dom_event_named_after_its_plugin() {
        let script = plugin_event_script(&event("demo", "ready")).expect("the payload serializes");

        assert_eq!(
            script,
            r#"window.dispatchEvent(new CustomEvent("plugin://demo/event", { detail: {"pluginId":"demo","topic":"ready","data":{"n":1},"ts":7} }))"#
        );
    }

    #[test]
    fn nothing_in_a_plugin_event_can_end_the_script_early() {
        let script = plugin_event_script(&event(r#"a"); window.pwned = true; ("#, "ready"))
            .expect("the payload serializes");

        assert_eq!(
            script,
            r#"window.dispatchEvent(new CustomEvent("plugin://a\"); window.pwned = true; (/event", { detail: {"pluginId":"a\"); window.pwned = true; (","topic":"ready","data":{"n":1},"ts":7} }))"#
        );
    }

    #[test]
    fn converts_http_and_https_origins_to_websocket() {
        assert_eq!(to_ws_origin("http://127.0.0.1:11435"), "ws://127.0.0.1:11435");
        assert_eq!(to_ws_origin("https://api.slab.local"), "wss://api.slab.local");
    }

    #[test]
    fn the_handshake_carries_the_admin_token_as_a_bearer_header() {
        use tokio_tungstenite::tungstenite::http::header;

        let request =
            super::connect_request("ws://127.0.0.1:3000/v1/plugins/rpc", Some("secret token"))
                .expect("handshake request");
        assert_eq!(request.uri().path(), "/v1/plugins/rpc");
        assert_eq!(
            request.headers().get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()),
            Some("Bearer secret token")
        );

        let request = super::connect_request("ws://127.0.0.1:3000/v1/plugins/rpc", None)
            .expect("handshake request");
        assert!(!request.headers().contains_key(header::AUTHORIZATION));
    }

    #[tokio::test]
    async fn a_call_presents_the_admin_token_the_provider_returns() {
        let (listener, endpoint) = listen().await;
        let (handshake_tx, handshake_rx) = tokio::sync::oneshot::channel::<String>();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("incoming connection");
            // Only the handshake head is read: this side never completes the upgrade.
            let mut head = Vec::new();
            let mut buffer = [0u8; 1024];
            loop {
                let read = stream.read(&mut buffer).await.expect("handshake bytes");
                head.extend_from_slice(&buffer[..read]);
                if head.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let _ = handshake_tx.send(String::from_utf8_lossy(&head).into_owned());
        });
        let client =
            PluginRpcWsClient::new(endpoint).with_admin_token(|| Some("secret token".to_owned()));

        let error = client.call(&call("fn")).await.expect_err("the handshake never completes");
        assert!(error.contains("failed to connect"), "{error}");

        let head = handshake_rx.await.expect("the handshake reached the listener");
        assert!(
            head.to_ascii_lowercase().contains("authorization: bearer secret token\r\n"),
            "{head}"
        );
    }

    /// Binds a WebSocket listener and returns it with the API endpoint pointing at it.
    async fn listen() -> (TcpListener, ApiEndpointConfig) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let api_origin = format!("http://{}", listener.local_addr().expect("address"));
        (
            listener,
            ApiEndpointConfig { gateway_bind: String::new(), api_origin, connect_src: Vec::new() },
        )
    }

    async fn accept(listener: &TcpListener) -> ServerSocket {
        let (stream, _) = listener.accept().await.expect("incoming connection");
        accept_async(stream).await.expect("websocket handshake")
    }

    /// Reads the next request and returns its id.
    async fn next_request(socket: &mut ServerSocket) -> u64 {
        match socket.next().await.expect("request frame").expect("text frame") {
            Message::Text(text) => serde_json::from_str::<Value>(&text).expect("rpc request")["id"]
                .as_u64()
                .expect("numeric id"),
            frame => panic!("unexpected frame {frame:?}"),
        }
    }

    async fn reply(socket: &mut ServerSocket, id: u64, result: Value) {
        let frame = json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string();
        socket.send(Message::Text(frame.into())).await.expect("reply");
    }

    fn call(function: &str) -> PluginCallRequest {
        PluginCallRequest {
            plugin_id: "plugin".to_owned(),
            function: function.to_owned(),
            input: String::new(),
        }
    }

    #[tokio::test]
    async fn call_redials_after_the_connection_drops_without_a_close_handshake() {
        let (listener, endpoint) = listen().await;
        tokio::spawn(async move {
            // The first connection dies the way a killed slab-server leaves it: no close frame.
            let mut first = accept(&listener).await;
            next_request(&mut first).await;
            drop(first);
            let mut second = accept(&listener).await;
            let id = next_request(&mut second).await;
            reply(&mut second, id, json!({ "round": "second" })).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let client = PluginRpcWsClient::new(endpoint);

        let error = client.call(&call("first.fn")).await.expect_err("the dropped call fails");
        assert!(!error.contains("failed to send"), "{error}");
        let response = client.call(&call("second.fn")).await.expect("the next call redials");

        assert_eq!(response.output_text, r#"{"round":"second"}"#);
    }

    #[tokio::test]
    async fn a_slow_call_does_not_block_another_call() {
        let (listener, endpoint) = listen().await;
        let (release_slow, slow_released) = tokio::sync::oneshot::channel::<()>();
        let (slow_received, received) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(async move {
            let mut socket = accept(&listener).await;
            let slow_id = next_request(&mut socket).await;
            slow_received.send(()).expect("slow request reported");
            let fast_id = next_request(&mut socket).await;
            reply(&mut socket, fast_id, json!("fast")).await;
            let _ = slow_released.await;
            reply(&mut socket, slow_id, json!("slow")).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let client = Arc::new(PluginRpcWsClient::new(endpoint));
        let slow = {
            let client = Arc::clone(&client);
            tokio::spawn(async move { client.call(&call("slow.fn")).await })
        };
        received.await.expect("the slow call is on the wire");

        let fast =
            tokio::time::timeout(Duration::from_secs(2), client.call(&call("fast.fn"))).await;
        release_slow.send(()).expect("release the slow call");

        let fast = fast.expect("a slow call must not hold up other calls").expect("fast call");
        assert_eq!(fast.output_text, "\"fast\"");
        assert_eq!(slow.await.expect("slow task join").expect("slow call").output_text, "\"slow\"");
    }

    #[tokio::test]
    async fn call_gives_up_when_the_server_stays_silent() {
        let (listener, endpoint) = listen().await;
        tokio::spawn(async move {
            let mut socket = accept(&listener).await;
            next_request(&mut socket).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let client = PluginRpcWsClient::new(endpoint).with_call_timeout(Duration::from_millis(50));

        let error = tokio::time::timeout(Duration::from_secs(2), client.call(&call("silent.fn")))
            .await
            .expect("a call does not wait for the server's own five-minute limit")
            .expect_err("an unanswered call fails");

        assert!(error.contains("timed out"), "{error}");
    }
}
