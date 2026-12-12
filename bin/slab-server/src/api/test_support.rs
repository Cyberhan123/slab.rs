use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use slab_app_core::config::Config;
use slab_app_core::context::AppState;
use slab_app_core::domain::services::PmidService;
use slab_app_core::infra::db::AnyStore;
use slab_app_core::infra::rpc::gateway::GrpcGateway;
use slab_app_core::runtime_supervisor::RuntimeSupervisorStatus;
use slab_config::{
    LaunchProfile, PluginJsRuntimeTransport, PluginPythonRuntimeTransport, ProviderFamily,
    ProviderRegistryEntry, ResolvedLaunchSpec, ResolvedRuntimeEndpoints, RuntimeTransportMode,
    SettingsDocument,
};
use slab_types::sqlite_url_for_path;
use tempfile::TempDir;
use tower::ServiceExt;

use crate::api;

pub(crate) const TEST_PROVIDER_ID: &str = "openai-main";

pub(crate) struct TestServer {
    _temp_dir: TempDir,
    pub(crate) state: Arc<AppState>,
    pub(crate) store: Arc<AnyStore>,
}

#[derive(Default)]
pub(crate) struct TestServerOptions {
    pub(crate) bind_address: Option<String>,
    pub(crate) admin_api_token: Option<String>,
    /// Seeds `server.cors.allowed_origins` in the settings document the gateway reads.
    pub(crate) cors_allowed_origins: Vec<String>,
    pub(crate) workspace_root: Option<std::path::PathBuf>,
    /// Starts the server the way the desktop host does for a workspace opened at
    /// launch: with that workspace's settings file as the overlay every setting
    /// is read from and written to.
    pub(crate) settings_overlay_path: Option<std::path::PathBuf>,
    /// Additional providers appended to the settings `providers.registry` seed (e.g. a
    /// curated-catalog family for cloud-activation route tests).
    pub(crate) extra_providers: Vec<ProviderRegistryEntry>,
}

pub(crate) struct TestResponse {
    pub(crate) status: StatusCode,
    pub(crate) body: Value,
}

impl TestServer {
    pub(crate) async fn new() -> Self {
        Self::new_with(TestServerOptions::default()).await
    }

    pub(crate) async fn new_with(options: TestServerOptions) -> Self {
        // Hermetic "no workspace open" preconditions: the CWD-ancestor
        // fallback in `workspace_root_from_config` would otherwise resolve
        // the repo checkout cargo-test executes from (its `.git`/`.slab`
        // marker counts as a workspace). Must run BEFORE the AppState is
        // constructed — the initial workspace slot is derived by the same
        // function. Production keeps the fallback enabled.
        slab_app_core::domain::services::WorkspaceService::set_cwd_workspace_fallback_enabled(
            false,
        );
        // Hermetic global-session artifacts: workspace-less sessions allocate
        // their artifacts dir under `<Documents>/slab` in production; route
        // tests must not touch the developer's real Documents tree. Idempotent
        // process-global pin (set BEFORE the AppState builds its services).
        if std::env::var_os("SLAB_GLOBAL_SESSIONS_DIR").is_none() {
            let root = std::env::temp_dir()
                .join(format!("slab-server-test-global-sessions-{}", std::process::id()));
            std::fs::create_dir_all(&root).expect("create test global sessions root");
            // SAFETY: tests in this process neither spawn threads that read
            // this var concurrently nor rely on its absence; set once before
            // any session-allocating service is constructed.
            unsafe { std::env::set_var("SLAB_GLOBAL_SESSIONS_DIR", root) };
        }
        let temp_dir = tempfile::tempdir().expect("test server temp dir");
        let root = temp_dir.path();
        let settings_dir = root.join("config");
        let model_config_dir = settings_dir.join("models");
        let model_cache_dir = root.join("model-cache");
        let plugins_dir = root.join("plugins");
        let session_state_dir = root.join("sessions");
        let exec_rules_dir = root.join("rules");
        let runtime_log_dir = root.join("runtime-logs");

        for dir in [
            &settings_dir,
            &model_config_dir,
            &model_cache_dir,
            &plugins_dir,
            &session_state_dir,
            &exec_rules_dir,
            &runtime_log_dir,
        ] {
            std::fs::create_dir_all(dir).expect("create test server directory");
        }

        let settings_path = settings_dir.join("settings.json");
        let bind_address = options.bind_address.clone().unwrap_or_else(|| "127.0.0.1:0".to_owned());
        write_test_settings(
            &settings_path,
            &model_cache_dir,
            &model_config_dir,
            &plugins_dir,
            &bind_address,
            &options,
        );

        let database_url = sqlite_url_for_path(&root.join("slab.db"));
        let config = Arc::new(Config {
            bind_address,
            database_url: database_url.clone(),
            log_level: "warn".to_owned(),
            log_json: false,
            log_file: None,
            cloud_http_trace: false,
            queue_capacity: 64,
            backend_capacity: 4,
            enable_swagger: false,
            cors_allowed_origins: None,
            admin_api_token: options.admin_api_token,
            transport_mode: "http".to_owned(),
            llama_grpc_endpoint: None,
            whisper_grpc_endpoint: None,
            parakeet_grpc_endpoint: None,
            diffusion_grpc_endpoint: None,
            candle_llama_grpc_endpoint: None,
            candle_whisper_grpc_endpoint: None,
            candle_diffusion_grpc_endpoint: None,
            lib_dir: None,
            session_state_dir: session_state_dir.to_string_lossy().into_owned(),
            settings_path,
            settings_overlay_path: options.settings_overlay_path.clone(),
            workspace_root: options.workspace_root,
            model_config_dir,
            plugins_dir,
            exec_rules_dir,
            plugin_js_runtime_transport: PluginJsRuntimeTransport::default(),
            plugin_python_runtime_transport: PluginPythonRuntimeTransport::default(),
        });
        let pmid = Arc::new(
            PmidService::load_from_paths(
                config.settings_path.clone(),
                config.settings_overlay_path.clone(),
            )
            .await
            .expect("load test server settings"),
        );
        let store = Arc::new(AnyStore::connect(&database_url).await.expect("connect test DB"));
        let grpc = Arc::new(GrpcGateway::default());
        let launch_spec = ResolvedLaunchSpec {
            profile: LaunchProfile::Server,
            transport: RuntimeTransportMode::Http,
            runtime_log_dir,
            runtime_ipc_dir: None,
            extra_dirs: Vec::new(),
            children: Vec::new(),
            endpoints: ResolvedRuntimeEndpoints::default(),
            gateway: None,
        };
        let runtime_status = Arc::new(RuntimeSupervisorStatus::from_launch_spec(&launch_spec));
        let state =
            Arc::new(AppState::new(config, pmid, grpc, runtime_status, None, store.clone()));
        // Mirror the real gateway bootstrap so route tests exercise the same cloud-catalog
        // activation (curated inline + background live discovery) as `main.rs`.
        state.services.model.sync_cloud_provider_catalogs().await;

        Self { _temp_dir: temp_dir, state, store }
    }

    pub(crate) fn app(&self) -> Router {
        api::build(Arc::clone(&self.state))
    }

    /// Path to the test server's plugin install directory. Tests can stage plugin
    /// manifests here to exercise the registry/dispatch paths end-to-end.
    pub(crate) fn plugins_dir(&self) -> std::path::PathBuf {
        self._temp_dir.path().join("plugins")
    }

    pub(crate) async fn get(&self, uri: &str) -> TestResponse {
        self.send_json(Method::GET, uri, None, None).await
    }

    pub(crate) async fn post_json(&self, uri: &str, body: Value) -> TestResponse {
        self.send_json(Method::POST, uri, Some(body), None).await
    }

    pub(crate) async fn put_json(&self, uri: &str, body: Value) -> TestResponse {
        self.send_json(Method::PUT, uri, Some(body), None).await
    }

    pub(crate) async fn get_with_token(&self, uri: &str, token: &str) -> TestResponse {
        self.send_json(Method::GET, uri, None, Some(token)).await
    }

    pub(crate) async fn put_json_with_token(
        &self,
        uri: &str,
        body: Value,
        token: &str,
    ) -> TestResponse {
        self.send_json(Method::PUT, uri, Some(body), Some(token)).await
    }

    pub(crate) async fn raw(&self, request: Request<Body>) -> axum::http::Response<Body> {
        self.app().oneshot(request).await.expect("route response")
    }

    /// Status of one gateway-level request: what the middleware stack and the
    /// route answered, with the body left unread.
    pub(crate) async fn status_of(&self, request: Request<Body>) -> StatusCode {
        self.raw(request).await.status()
    }

    async fn send_json(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
        bearer_token: Option<&str>,
    ) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if let Some(token) = bearer_token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = body.map_or_else(Body::empty, |value| Body::from(value.to_string()));
        let response = self.raw(builder.body(body).expect("test request")).await;
        response_json(response).await
    }
}

/// A `GET` request for `uri` carrying `headers` as given.
pub(crate) fn get_request(uri: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut builder = Request::builder().method(Method::GET).uri(uri);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder.body(Body::empty()).expect("GET request")
}

/// A request for `uri` in `method`, with an empty JSON body when the method
/// takes one and the admin token as a Bearer header when `token` is given.
pub(crate) fn json_request(method: Method, uri: &str, token: Option<&str>) -> Request<Body> {
    let with_body = !(method == Method::GET || method == Method::HEAD || method == Method::OPTIONS);
    let mut builder =
        Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json");
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = if with_body { Body::from("{}") } else { Body::empty() };
    builder.body(body).expect("request")
}

/// A gateway test server that requires the admin token `secret-token`.
pub(crate) async fn token_protected_server() -> TestServer {
    TestServer::new_with(TestServerOptions {
        admin_api_token: Some("secret-token".to_owned()),
        ..TestServerOptions::default()
    })
    .await
}

/// A WebSocket handshake for `uri`, carrying `extra` on top of the upgrade headers.
pub(crate) fn websocket_upgrade(uri: &str, extra: &[(&str, &str)]) -> Request<Body> {
    const UPGRADE: &[(&str, &str)] = &[
        ("connection", "upgrade"),
        ("upgrade", "websocket"),
        ("sec-websocket-version", "13"),
        ("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ=="),
    ];
    let mut headers = UPGRADE.to_vec();
    headers.extend_from_slice(extra);
    get_request(uri, &headers)
}

/// The harness WebSocket. Its handshake is refused for a session that does not
/// exist, so a gateway-level test that means to reach the upgrade names one
/// that does ([`existing_session`]).
pub(crate) const HARNESS_ROUTE: &str = "/v1/agents/harness";
pub(crate) const HEALTH_ROUTE: &str = "/health";
pub(crate) const SETUP_STATUS_ROUTE: &str = "/v1/setup/status";
/// The admin token `token_protected_server` requires.
pub(crate) const TEST_ADMIN_TOKEN: &str = "secret-token";

/// A session that exists, by id.
pub(crate) async fn existing_session(server: &TestServer) -> String {
    server
        .state
        .services
        .session
        .create_session(slab_app_core::domain::models::CreateSessionCommand { name: None })
        .await
        .expect("create session")
        .id
}

/// Every operation under `/v1`: those the OpenAPI document lists, with path
/// parameters replaced by `x`, plus the WebSocket routes the document leaves out.
pub(crate) fn v1_operations() -> Vec<(Method, String)> {
    let docs = crate::api::doc::get_docs();
    let mut operations = Vec::new();
    for (path, item) in &docs.paths.paths {
        if !path.starts_with("/v1/") {
            continue;
        }
        for (method, operation) in [
            (Method::GET, &item.get),
            (Method::PUT, &item.put),
            (Method::POST, &item.post),
            (Method::DELETE, &item.delete),
            (Method::PATCH, &item.patch),
        ] {
            if operation.is_some() {
                operations.push((method.clone(), with_dummy_path_parameters(path)));
            }
        }
    }
    for path in ["/v1/workspace/terminal", "/v1/workspace/lsp/{language}"] {
        operations.push((Method::GET, with_dummy_path_parameters(path)));
    }
    operations
}

/// `{parameter}` segments replaced by `x`.
fn with_dummy_path_parameters(path: &str) -> String {
    let mut concrete = String::with_capacity(path.len());
    let mut in_parameter = false;
    for character in path.chars() {
        match character {
            '{' => {
                in_parameter = true;
                concrete.push('x');
            }
            '}' => in_parameter = false,
            _ if !in_parameter => concrete.push(character),
            _ => {}
        }
    }
    concrete
}

/// What a WebSocket handshake the gateway lets through answers when the router
/// is driven through `oneshot`: there is no hyper, so axum's `WebSocketUpgrade`
/// extractor refuses it for want of the upgrade hook. Any other status means
/// the gateway itself turned the handshake away.
pub(crate) const REACHED_WEBSOCKET_EXTRACTOR: StatusCode = StatusCode::UPGRADE_REQUIRED;

pub(crate) async fn response_json(response: axum::http::Response<Body>) -> TestResponse {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.expect("response body");
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            json!({
                "raw": String::from_utf8_lossy(&bytes).into_owned()
            })
        })
    };
    TestResponse { status, body }
}

/// Collect an SSE response body into a list of parsed JSON `data:` payloads.
///
/// Splits the body on `"\n\n"`, looks for a `data:` line in each chunk, trims
/// the `data:` prefix, skips the OpenAI terminal `"[DONE]"` sentinel, and
/// parses the remainder as a JSON [`Value`]. Non-`data:` chunks (e.g. keep-alive
/// comments) and empty chunks are skipped. The status code is ignored — callers
/// that need it should inspect the [`axum::http::Response`] before calling this.
pub(crate) async fn collect_sse(response: axum::http::Response<Body>) -> Vec<Value> {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.expect("sse body");
    let body = String::from_utf8_lossy(&bytes);

    body.split("\n\n")
        .filter_map(|chunk| {
            let data_line = chunk
                .lines()
                .find_map(|line| {
                    line.strip_prefix("data:").or_else(|| line.strip_prefix("data: "))
                })?
                .trim();
            if data_line.is_empty() || data_line == "[DONE]" {
                return None;
            }
            serde_json::from_str::<Value>(data_line).ok()
        })
        .collect()
}

fn write_test_settings(
    settings_path: &std::path::Path,
    model_cache_dir: &std::path::Path,
    model_config_dir: &std::path::Path,
    plugins_dir: &std::path::Path,
    bind_address: &str,
    options: &TestServerOptions,
) {
    let mut document = SettingsDocument::default();
    document.server.address = bind_address.to_owned();
    document.server.admin.token = options.admin_api_token.clone();
    document.server.cors.allowed_origins = options.cors_allowed_origins.clone();
    document.models.cache_dir = Some(model_cache_dir.to_string_lossy().into_owned());
    document.models.config_dir = Some(model_config_dir.to_string_lossy().into_owned());
    document.plugin.install_dir = Some(plugins_dir.to_string_lossy().into_owned());
    document.providers.registry.push(ProviderRegistryEntry {
        id: TEST_PROVIDER_ID.to_owned(),
        family: ProviderFamily::OpenaiCompatible,
        display_name: "OpenAI Test".to_owned(),
        // Non-routable local endpoint: catalog read-reconcile may spawn a live discovery for
        // this OpenaiCompatible provider, and tests must never leave localhost.
        api_base: "http://127.0.0.1:9/v1".to_owned(),
        api_style: Default::default(),
        auth: Default::default(),
    });
    document.providers.registry.extend(options.extra_providers.iter().cloned());

    let raw = serde_json::to_string_pretty(&document).expect("serialize test settings");
    std::fs::write(settings_path, format!("{raw}\n")).expect("write test settings");
}

#[cfg(test)]
mod tests {
    use super::collect_sse;
    use axum::body::Body;
    use axum::http::Response;

    #[tokio::test]
    async fn collect_sse_parses_data_frames_and_skips_done() {
        let body = "data: {\"a\":1}\n\ndata:{\"b\":2}\n\ndata: [DONE]\n\n\n\n";
        let response = Response::new(Body::from(body));
        let values = collect_sse(response).await;

        assert_eq!(values.len(), 2);
        assert_eq!(values[0]["a"], 1);
        assert_eq!(values[1]["b"], 2);
    }

    #[tokio::test]
    async fn collect_sse_ignores_non_data_lines() {
        let body = ": keep-alive\n\nevent: response.created\ndata: {\"x\":42}\n\n";
        let response = Response::new(Body::from(body));
        let values = collect_sse(response).await;

        assert_eq!(values.len(), 1);
        assert_eq!(values[0]["x"], 42);
    }
}
