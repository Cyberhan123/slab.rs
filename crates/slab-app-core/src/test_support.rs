use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::Utc;
use futures::StreamExt;
use futures::stream::{self, BoxStream};
use slab_config::{
    ApiStyle, LaunchProfile, PluginJsRuntimeTransport, PluginPythonRuntimeTransport,
    ProviderFamily, ProviderRegistryEntry, ResolvedLaunchSpec, ResolvedRuntimeEndpoints,
    RuntimeTransportMode, SettingsDocument,
};
use slab_types::{Capability, RuntimeBackendId, RuntimeBackendLoadSpec, sqlite_url_for_path};
use tempfile::TempDir;

use crate::config::Config;
use crate::context::{ModelState, OperationManager, WorkerState};
use crate::domain::models::{
    CreateModelCommand, ManagedModelBackendId, ModelSpec, TaskStatus, UnifiedModelKind,
    UnifiedModelStatus,
};
use crate::domain::ports::{
    RuntimeBackendStatus, RuntimeDiffusionImageRequest, RuntimeDiffusionImageResult,
    RuntimeDiffusionVideoRequest, RuntimeDiffusionVideoResult, RuntimeInferenceGateway,
    RuntimeQuantizeRequest, RuntimeQuantizeResult, RuntimeTextGenerationChunk,
    RuntimeTextGenerationRequest, RuntimeTextGenerationResponse, RuntimeTranscriptionRequest,
    RuntimeTranscriptionResult,
};
use crate::domain::services::{ModelService, PmidService};
use crate::error::AppCoreError;
use crate::infra::db::{AnyStore, ModelDownloadRecord, ModelDownloadStore, ModelStore, TaskRecord};
use crate::infra::rpc::gateway::GrpcGateway;
use crate::model_auto_unload::ModelAutoUnloadManager;
use crate::runtime_supervisor::RuntimeSupervisorStatus;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub(crate) const TEST_PROVIDER_ID: &str = "openai-main";
pub(crate) const TEST_REPO_ID: &str = "slab/test-llama";
pub(crate) const TEST_FILENAME: &str = "test-model.gguf";
pub(crate) const TEST_HUB_PROVIDER: &str = "hf_hub";

pub(crate) async fn migrated_test_store() -> AnyStore {
    // Mirror the production `SqlxStore::connect` SQLite concurrency pragmas
    // (WAL + busy_timeout), not just `foreign_keys`. The backfill-lease CAS
    // tests exercise writer serialization: a pool of connections (or, for the
    // in-memory store, the single shared connection) must apply the
    // `busy_timeout` so a contending writer waits instead of erroring, and WAL
    // documents the production journal mode. Without these the test store
    // diverges from production and the CAS serialization invariant is exercised
    // against a pragmatically different DB. (H1.)
    let options = sqlx::sqlite::SqliteConnectOptions::from_str("sqlite::memory:")
        .expect("sqlite test url")
        .foreign_keys(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_millis(5_000));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("connect migrated in-memory db");
    sqlx::migrate!("./migrations").run(&pool).await.expect("run migrations");
    AnyStore { pool }
}

pub(crate) async fn migrated_test_pool() -> sqlx::Pool<sqlx::Sqlite> {
    migrated_test_store().await.pool
}

#[derive(Debug, Default)]
pub(crate) struct RecordingRuntimeGateway {
    available_backends: Mutex<HashSet<RuntimeBackendId>>,
    loads: Mutex<Vec<RuntimeBackendLoadSpec>>,
    unloads: Mutex<Vec<RuntimeBackendId>>,
    /// Every text-generation request observed via `chat` / `chat_stream`, in
    /// arrival order. Lets offline tests assert what the caller dispatched
    /// (e.g. the agent kv-cache `session_key` invariant).
    chat_requests: Mutex<Vec<RuntimeTextGenerationRequest>>,
    /// Optional canned response returned by `chat` (default: `BackendNotReady`).
    /// Lets offline tests exercise runtime → agent usage propagation with no model.
    scripted_chat: Mutex<Option<RuntimeTextGenerationResponse>>,
    /// Optional canned chunk sequence yielded by `chat_stream` (default: empty).
    scripted_stream: Mutex<Option<Vec<RuntimeTextGenerationChunk>>>,
    /// Optional canned status returned by `load_model` (default: ready with no
    /// resolved context). Lets offline tests script the engine-resolved
    /// `n_ctx`/chat template the lifecycle path reports.
    scripted_load_status: Mutex<Option<RuntimeBackendStatus>>,
    /// When set, `load_model` still records the spec but fails with the error
    /// the function builds. Mirrors the runtime, which unloads the previous
    /// model before loading the new one — a failed load leaves its slot empty.
    scripted_load_error: Mutex<Option<fn() -> AppCoreError>>,
    /// When set, `unload_model` still records the backend but fails with the
    /// error the function builds (e.g. an empty runtime slot answering
    /// `ModelNotLoaded`).
    scripted_unload_error: Mutex<Option<fn() -> AppCoreError>>,
    /// When set, `load_model` records the spec and then stays in flight until
    /// the gate is opened — a load that is still running in the runtime.
    load_gate: Mutex<Option<Arc<RuntimeGate>>>,
    /// When set, `unload_model` records the backend and then stays in flight
    /// until the gate is opened — an unload still running in the runtime.
    unload_gate: Mutex<Option<Arc<RuntimeGate>>>,
}

/// Keeps the gateway's `load_model` / `unload_model` calls in flight until
/// released, so tests can put a request in the middle of one and see what a
/// second one does.
#[derive(Debug)]
pub(crate) struct RuntimeGate {
    /// How many calls have reached the runtime and are waiting there.
    arrived: tokio::sync::watch::Sender<usize>,
    open: tokio::sync::watch::Sender<bool>,
}

impl RuntimeGate {
    /// Resolves once `count` calls have reached the runtime. Fails after ten
    /// seconds rather than hanging a test whose call never arrived.
    pub(crate) async fn wait_for_calls(&self, count: usize) {
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            self.arrived
                .subscribe()
                .wait_for(|arrived| *arrived >= count)
                .await
                .expect("runtime gate alive");
        })
        .await
        .expect("the call reached the runtime");
    }

    /// Let every waiting call — and the ones arriving later — proceed.
    pub(crate) fn release(&self) {
        self.open.send_replace(true);
    }

    async fn wait_until_open(&self) {
        self.open.subscribe().wait_for(|open| *open).await.expect("runtime gate alive");
    }

    fn record_arrival(&self) {
        self.arrived.send_modify(|arrived| *arrived += 1);
    }
}

impl RecordingRuntimeGateway {
    /// Hold every subsequent `load_model` call until the returned gate is
    /// released.
    pub(crate) fn hold_loads(&self) -> Arc<RuntimeGate> {
        self.hold(&self.load_gate)
    }

    /// Hold every subsequent `unload_model` call until the returned gate is
    /// released.
    pub(crate) fn hold_unloads(&self) -> Arc<RuntimeGate> {
        self.hold(&self.unload_gate)
    }

    fn hold(&self, slot: &Mutex<Option<Arc<RuntimeGate>>>) -> Arc<RuntimeGate> {
        let gate = Arc::new(RuntimeGate {
            arrived: tokio::sync::watch::Sender::new(0),
            open: tokio::sync::watch::Sender::new(false),
        });
        *slot.lock().unwrap_or_else(|error| error.into_inner()) = Some(Arc::clone(&gate));
        gate
    }

    /// Records the call at `slot`'s gate and waits there if the gate is held.
    async fn pass_through(&self, slot: &Mutex<Option<Arc<RuntimeGate>>>) {
        let gate = slot.lock().unwrap_or_else(|error| error.into_inner()).clone();
        if let Some(gate) = gate {
            gate.record_arrival();
            gate.wait_until_open().await;
        }
    }
    pub(crate) fn allow_backend(&self, backend_id: RuntimeBackendId) {
        self.available_backends
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(backend_id);
    }

    pub(crate) fn loads(&self) -> Vec<RuntimeBackendLoadSpec> {
        self.loads.lock().unwrap_or_else(|error| error.into_inner()).clone()
    }

    pub(crate) fn unloads(&self) -> Vec<RuntimeBackendId> {
        self.unloads.lock().unwrap_or_else(|error| error.into_inner()).clone()
    }

    /// Script a canned response returned by every subsequent `chat` call.
    pub(crate) fn with_scripted_chat(self, response: RuntimeTextGenerationResponse) -> Self {
        *self.scripted_chat.lock().unwrap_or_else(|error| error.into_inner()) = Some(response);
        self
    }

    /// In-place variant of [`Self::with_scripted_chat`] for tests that get the
    /// gateway already wrapped in an `Arc` (e.g. `TestAppCore::runtime`).
    pub(crate) fn set_scripted_chat(&self, response: RuntimeTextGenerationResponse) {
        *self.scripted_chat.lock().unwrap_or_else(|error| error.into_inner()) = Some(response);
    }

    /// Script a canned chunk sequence yielded by every subsequent `chat_stream`
    /// call.
    pub(crate) fn with_scripted_stream(self, chunks: Vec<RuntimeTextGenerationChunk>) -> Self {
        *self.scripted_stream.lock().unwrap_or_else(|error| error.into_inner()) = Some(chunks);
        self
    }

    /// In-place variant of [`Self::with_scripted_stream`] for tests that get
    /// the gateway already wrapped in an `Arc` (e.g. `TestAppCore::runtime`).
    pub(crate) fn set_scripted_stream(&self, chunks: Vec<RuntimeTextGenerationChunk>) {
        *self.scripted_stream.lock().unwrap_or_else(|error| error.into_inner()) = Some(chunks);
    }

    /// Snapshot of every text-generation request observed via `chat` /
    /// `chat_stream` (arrival order).
    pub(crate) fn chat_requests(&self) -> Vec<RuntimeTextGenerationRequest> {
        self.chat_requests.lock().unwrap_or_else(|error| error.into_inner()).clone()
    }

    /// Script a canned status returned by every subsequent `load_model` call
    /// (e.g. an engine-resolved context length).
    pub(crate) fn set_scripted_load_status(&self, status: RuntimeBackendStatus) {
        *self.scripted_load_status.lock().unwrap_or_else(|error| error.into_inner()) = Some(status);
    }

    /// Make every subsequent `load_model` call fail with the error `error`
    /// builds (the spec is still recorded).
    pub(crate) fn set_scripted_load_error(&self, error: fn() -> AppCoreError) {
        *self.scripted_load_error.lock().unwrap_or_else(|error| error.into_inner()) = Some(error);
    }

    /// Make every subsequent `unload_model` call fail with the error `error`
    /// builds (the backend is still recorded).
    pub(crate) fn set_scripted_unload_error(&self, error: fn() -> AppCoreError) {
        *self.scripted_unload_error.lock().unwrap_or_else(|error| error.into_inner()) = Some(error);
    }

    fn record_chat_request(&self, request: RuntimeTextGenerationRequest) {
        self.chat_requests.lock().unwrap_or_else(|error| error.into_inner()).push(request);
    }

    fn unavailable() -> AppCoreError {
        AppCoreError::BackendNotReady("test runtime gateway is unavailable".to_owned())
    }

    /// The error the runtime answers when a backend's slot is already empty
    /// (`ModelNotLoaded` → `failed_precondition`, code
    /// `runtime_model_not_loaded`), in the shape the gRPC gateway hands to the
    /// model services.
    pub(crate) fn runtime_model_not_loaded() -> AppCoreError {
        AppCoreError::RuntimeFailure {
            message: "model is not loaded".to_owned(),
            data: Box::new(crate::error::AppCoreErrorData::runtime_failure(
                "runtime_model_not_loaded",
                serde_json::json!({ "message": "model is not loaded" }),
            )),
        }
    }

    /// A load failure the runtime reports after taking the request (here: the
    /// GGML engine rejecting the model file).
    pub(crate) fn runtime_load_failed() -> AppCoreError {
        AppCoreError::RuntimeFailure {
            message: "failed to load model".to_owned(),
            data: Box::new(crate::error::AppCoreErrorData::runtime_failure(
                "runtime_ggml_engine",
                serde_json::json!({ "message": "failed to load model" }),
            )),
        }
    }
}

#[async_trait]
impl RuntimeInferenceGateway for RecordingRuntimeGateway {
    fn backend_available(&self, backend_id: RuntimeBackendId) -> bool {
        self.available_backends
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .contains(&backend_id)
    }

    async fn chat(
        &self,
        request: RuntimeTextGenerationRequest,
    ) -> Result<RuntimeTextGenerationResponse, AppCoreError> {
        self.record_chat_request(request);
        match self.scripted_chat.lock().unwrap_or_else(|error| error.into_inner()).clone() {
            Some(response) => Ok(response),
            None => Err(Self::unavailable()),
        }
    }

    async fn chat_stream(
        &self,
        request: RuntimeTextGenerationRequest,
    ) -> Result<BoxStream<'static, Result<RuntimeTextGenerationChunk, AppCoreError>>, AppCoreError>
    {
        self.record_chat_request(request);
        match self.scripted_stream.lock().unwrap_or_else(|error| error.into_inner()).clone() {
            Some(chunks) => Ok(stream::iter(chunks.into_iter().map(Ok)).boxed()),
            None => Ok(stream::empty().boxed()),
        }
    }

    async fn transcribe(
        &self,
        _request: RuntimeTranscriptionRequest,
    ) -> Result<RuntimeTranscriptionResult, AppCoreError> {
        Err(Self::unavailable())
    }

    async fn generate_image(
        &self,
        _request: RuntimeDiffusionImageRequest,
    ) -> Result<RuntimeDiffusionImageResult, AppCoreError> {
        Err(Self::unavailable())
    }

    async fn generate_video(
        &self,
        _request: RuntimeDiffusionVideoRequest,
    ) -> Result<RuntimeDiffusionVideoResult, AppCoreError> {
        Err(Self::unavailable())
    }

    async fn load_model(
        &self,
        spec: &RuntimeBackendLoadSpec,
    ) -> Result<RuntimeBackendStatus, AppCoreError> {
        self.loads.lock().unwrap_or_else(|error| error.into_inner()).push(spec.clone());
        self.pass_through(&self.load_gate).await;
        if let Some(scripted_error) =
            self.scripted_load_error.lock().unwrap_or_else(|error| error.into_inner()).take()
        {
            return Err((scripted_error)());
        }
        if let Some(status) =
            self.scripted_load_status.lock().unwrap_or_else(|error| error.into_inner()).clone()
        {
            return Ok(status);
        }
        Ok(RuntimeBackendStatus {
            backend: spec.backend(),
            status: "ready".to_owned(),
            context_length: None,
            training_context_length: None,
            chat_template: None,
        })
    }

    async fn unload_model(
        &self,
        backend_id: RuntimeBackendId,
    ) -> Result<RuntimeBackendStatus, AppCoreError> {
        self.unloads.lock().unwrap_or_else(|error| error.into_inner()).push(backend_id);
        self.pass_through(&self.unload_gate).await;
        if let Some(scripted_error) =
            self.scripted_unload_error.lock().unwrap_or_else(|error| error.into_inner()).take()
        {
            return Err((scripted_error)());
        }
        Ok(RuntimeBackendStatus {
            backend: backend_id,
            status: "unloaded".to_owned(),
            context_length: None,
            training_context_length: None,
            chat_template: None,
        })
    }

    async fn quantize_model(
        &self,
        request: RuntimeQuantizeRequest,
    ) -> Result<RuntimeQuantizeResult, AppCoreError> {
        // Recording gateway stub — tests that drive quantize should assert via the task store.
        Ok(RuntimeQuantizeResult { layers_processed: 0, output_path: request.output_path })
    }
}

pub(crate) struct TestAppCore {
    _temp_dir: TempDir,
    _config: Arc<Config>,
    pub(crate) pmid: Arc<PmidService>,
    pub(crate) store: Arc<AnyStore>,
    pub(crate) runtime: Arc<RecordingRuntimeGateway>,
    pub(crate) auto_unload: Arc<ModelAutoUnloadManager>,
    pub(crate) gpu_scheduler: Arc<slab_gpu_memory_scheduler::GpuMemoryScheduler>,
    pub(crate) model_state: ModelState,
    pub(crate) model: ModelService,
    pub(crate) model_config_dir: PathBuf,
    pub(crate) model_cache_dir: PathBuf,
}

/// GPU probe stub reporting one fixed device — for tests that need a
/// deterministic free-VRAM signal (admission/pressure paths).
pub(crate) struct FixedGpuProbe {
    pub total_memory_bytes: u64,
    pub used_memory_bytes: u64,
}

#[async_trait]
impl slab_gpu_memory_scheduler::GpuProbe for FixedGpuProbe {
    fn backend_name(&self) -> &'static str {
        "fixed"
    }

    async fn probe(
        &self,
    ) -> Result<
        Vec<slab_gpu_memory_scheduler::GpuDeviceSnapshot>,
        slab_gpu_memory_scheduler::GpuMemoryError,
    > {
        Ok(vec![slab_gpu_memory_scheduler::GpuDeviceSnapshot {
            id: 0,
            uuid: Some("fixed-gpu-0".to_owned()),
            name: "Fixed GPU".to_owned(),
            device_type: "GPU".to_owned(),
            utilization_percent: 0.0,
            temperature_celsius: 0,
            used_memory_bytes: self.used_memory_bytes,
            total_memory_bytes: self.total_memory_bytes,
            memory_usage_percent: 0.0,
            power_draw_watts: 0.0,
        }])
    }
}

impl TestAppCore {
    pub(crate) async fn new() -> Self {
        Self::new_with_gpu_probe(Arc::new(slab_gpu_memory_scheduler::NoopGpuProbe)).await
    }

    /// Test app whose config carries an explicit workspace root (or `None`
    /// for the workspace-less/global shape, the default).
    pub(crate) async fn new_with_workspace_root(workspace_root: Option<PathBuf>) -> Self {
        Self::new_inner(Arc::new(slab_gpu_memory_scheduler::NoopGpuProbe), workspace_root, None)
            .await
    }

    /// Test app whose GPU scheduler probes a scripted backend instead of the
    /// disabled noop — admission/pressure tests inject a [`FixedGpuProbe`].
    pub(crate) async fn new_with_gpu_probe(
        probe: Arc<dyn slab_gpu_memory_scheduler::GpuProbe>,
    ) -> Self {
        Self::new_inner(probe, None, None).await
    }

    /// Test app whose test provider is a local fake cloud (see
    /// `domain::services::llm/fake_openai.rs`), reached with an explicit wire
    /// protocol so no capability probe is made.
    pub(crate) async fn new_with_cloud_provider(api_base: &str, api_style: ApiStyle) -> Self {
        Self::new_inner(
            Arc::new(slab_gpu_memory_scheduler::NoopGpuProbe),
            None,
            Some((api_base, api_style)),
        )
        .await
    }

    async fn new_inner(
        probe: Arc<dyn slab_gpu_memory_scheduler::GpuProbe>,
        workspace_root: Option<PathBuf>,
        cloud_provider: Option<(&str, ApiStyle)>,
    ) -> Self {
        let temp_dir = tempfile::tempdir().expect("test app-core temp dir");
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
            std::fs::create_dir_all(dir).expect("create test support directory");
        }

        let settings_path = settings_dir.join("settings.json");
        let database_url = sqlite_url_for_path(&root.join("slab.db"));
        write_test_settings(
            &settings_path,
            &model_cache_dir,
            &model_config_dir,
            &plugins_dir,
            cloud_provider,
        );

        let pmid = Arc::new(
            PmidService::load_from_path(settings_path.clone()).await.expect("load test settings"),
        );
        let store =
            Arc::new(AnyStore::connect(&database_url).await.expect("connect migrated test DB"));
        let config = Arc::new(Config {
            bind_address: "127.0.0.1:0".to_owned(),
            database_url,
            log_level: "warn".to_owned(),
            log_json: false,
            log_file: None,
            cloud_http_trace: false,
            queue_capacity: 64,
            backend_capacity: 4,
            enable_swagger: false,
            cors_allowed_origins: None,
            admin_api_token: None,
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
            settings_overlay_path: None,
            workspace_root,
            model_config_dir: model_config_dir.clone(),
            plugins_dir,
            exec_rules_dir,
            plugin_js_runtime_transport: PluginJsRuntimeTransport::default(),
            plugin_python_runtime_transport: PluginPythonRuntimeTransport::default(),
        });

        let grpc = Arc::new(GrpcGateway::default());
        let runtime = Arc::new(RecordingRuntimeGateway::default());
        let runtime_port: Arc<dyn RuntimeInferenceGateway> = runtime.clone();
        let launch_spec = disabled_launch_spec(&runtime_log_dir);
        let runtime_status = Arc::new(RuntimeSupervisorStatus::from_launch_spec(&launch_spec));
        let gpu_scheduler = slab_gpu_memory_scheduler::GpuMemoryScheduler::new(
            probe,
            slab_gpu_memory_scheduler::SchedulerParams::default(),
        );
        let auto_unload = Arc::new(ModelAutoUnloadManager::new(
            Arc::clone(&pmid),
            Arc::clone(&runtime_port),
            Arc::clone(&runtime_status),
            gpu_scheduler.clone(),
        ));
        let model_state = ModelState::new(
            Arc::clone(&config),
            Arc::clone(&pmid),
            Arc::clone(&store),
            Arc::clone(&grpc),
            Arc::clone(&runtime_port),
            Arc::clone(&runtime_status),
            Arc::clone(&auto_unload),
            Arc::clone(&gpu_scheduler),
        );
        let worker_state = WorkerState::new(
            Arc::clone(&config),
            Arc::clone(&store),
            grpc,
            runtime_port,
            runtime_status,
            Arc::clone(&auto_unload),
            Arc::new(OperationManager::new()),
        );
        let model = ModelService::new(model_state.clone(), worker_state);

        Self {
            _temp_dir: temp_dir,
            _config: config,
            pmid,
            store,
            runtime,
            auto_unload,
            gpu_scheduler,
            model_state,
            model,
            model_config_dir,
            model_cache_dir,
        }
    }

    pub(crate) fn model_pack_path(&self, id: &str) -> PathBuf {
        crate::infra::model_packs::model_pack_file_path(&self.model_config_dir, id)
    }

    pub(crate) fn write_model_file(&self, filename: &str) -> PathBuf {
        let path = self.model_cache_dir.join(filename);
        std::fs::write(&path, b"test model").expect("write test model file");
        path
    }

    pub(crate) async fn seed_model_download(
        &self,
        task_id: &str,
        model_id: &str,
        repo_id: &str,
        filename: &str,
        hub_provider: Option<&str>,
        status: TaskStatus,
    ) -> String {
        let source_key = model_download_source_key(hub_provider, repo_id, filename);
        let now = Utc::now();
        self.store
            .insert_model_download_operation(
                TaskRecord {
                    id: task_id.to_owned(),
                    task_type: "model_download".to_owned(),
                    status,
                    model_id: Some(model_id.to_owned()),
                    input_data: None,
                    result_data: None,
                    error_msg: if status == TaskStatus::Failed {
                        Some("download failed".to_owned())
                    } else {
                        None
                    },
                    core_task_id: None,
                    created_at: now,
                    updated_at: now,
                },
                ModelDownloadRecord {
                    task_id: task_id.to_owned(),
                    model_id: model_id.to_owned(),
                    source_key: source_key.clone(),
                    repo_id: repo_id.to_owned(),
                    filename: filename.to_owned(),
                    hub_provider: hub_provider.map(str::to_owned),
                    status,
                    error_msg: if status == TaskStatus::Failed {
                        Some("download failed".to_owned())
                    } else {
                        None
                    },
                    created_at: now,
                    updated_at: now,
                },
            )
            .await
            .expect("seed model download");
        source_key
    }

    pub(crate) async fn seed_downloaded_model_state(&self, model_id: &str, local_path: &str) {
        let artifacts =
            serde_json::to_string(&BTreeMap::from([("model".to_owned(), local_path.to_owned())]))
                .expect("serialize materialized artifacts");
        let selected_source = serde_json::json!({
            "source_key": model_download_source_key(Some(TEST_HUB_PROVIDER), TEST_REPO_ID, TEST_FILENAME),
            "repo_id": TEST_REPO_ID,
            "filename": TEST_FILENAME,
            "hub_provider": TEST_HUB_PROVIDER
        })
        .to_string();

        self.store
            .update_model_download_state(
                model_id,
                local_path,
                UnifiedModelStatus::Ready.as_str(),
                &artifacts,
                Some(&selected_source),
            )
            .await
            .expect("seed downloaded model state");
    }
}

pub(crate) fn local_llama_command(id: &str) -> CreateModelCommand {
    CreateModelCommand {
        id: Some(id.to_owned()),
        display_name: id.to_owned(),
        kind: UnifiedModelKind::Local,
        backend_id: Some(ManagedModelBackendId::GgmlLlama),
        capabilities: None,
        status: None,
        spec: ModelSpec::default(),
        runtime_presets: None,
    }
}

pub(crate) fn downloadable_llama_command(id: &str) -> CreateModelCommand {
    let mut command = local_llama_command(id);
    command.spec = ModelSpec {
        repo_id: Some(TEST_REPO_ID.to_owned()),
        hub_provider: Some("hf".to_owned()),
        filename: Some(TEST_FILENAME.to_owned()),
        ..ModelSpec::default()
    };
    command
}

pub(crate) fn ready_local_llama_command(id: &str, path: &Path) -> CreateModelCommand {
    let mut command = local_llama_command(id);
    command.status = Some(UnifiedModelStatus::Ready);
    command.spec.local_path = Some(path.to_string_lossy().into_owned());
    command
}

pub(crate) fn cloud_chat_model_command(id: &str, provider_id: &str) -> CreateModelCommand {
    CreateModelCommand {
        id: Some(id.to_owned()),
        display_name: id.to_owned(),
        kind: UnifiedModelKind::Cloud,
        backend_id: None,
        capabilities: Some(vec![Capability::TextGeneration, Capability::ChatGeneration]),
        status: None,
        spec: ModelSpec {
            provider_id: Some(provider_id.to_owned()),
            remote_model_id: Some("gpt-4.1-mini".to_owned()),
            ..ModelSpec::default()
        },
        runtime_presets: None,
    }
}

/// Bytes of a minimal but valid local `.slab` model pack (Qwen-style GGUF), for import/sync tests.
pub(crate) fn local_model_pack_bytes(id: &str) -> Vec<u8> {
    build_pack_bytes(vec![
        (
            "manifest.json",
            serde_json::json!({
                "schema_version": 3,
                "deployment": "local",
                "id": id,
                "label": id,
                "family": "llama",
                "capabilities": ["text_generation", "chat_generation"],
                "engines": [{"id": "ggml.llama", "format": "gguf"}],
                "sources": [{
                    "kind": "hugging_face",
                    "repo_id": "bartowski/Qwen2.5-7B-Instruct-GGUF",
                    "files": [{"id": "model", "path": "Qwen2.5-7B-Instruct-Q4_K_M.gguf"}]
                }],
                "variants": [{"id": "q4_k_m", "label": "Q4_K_M", "$ref": "ref://models/variants/q4.json"}],
                "presets": [{"id": "default", "label": "Default", "$ref": "ref://models/presets/default.json"}],
                "default_preset": "default"
            })
            .to_string(),
        ),
        (
            "models/variants/q4.json",
            serde_json::json!({
                "kind": "variant",
                "id": "q4_k_m",
                "label": "Q4",
                "format": "gguf"
            })
            .to_string(),
        ),
        (
            "models/presets/default.json",
            serde_json::json!({
                "kind": "preset",
                "id": "default",
                "label": "Default",
                "variant_id": "q4_k_m"
            })
            .to_string(),
        ),
    ])
}

pub(crate) fn build_pack_bytes(entries: Vec<(&str, String)>) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(&mut cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

    for (path, content) in entries {
        writer.start_file(path, options).expect("start pack entry");
        writer.write_all(content.as_bytes()).expect("write pack entry");
    }

    writer.finish().expect("finish pack archive");
    cursor.into_inner()
}

pub(crate) fn model_download_source_key(
    hub_provider: Option<&str>,
    repo_id: &str,
    filename: &str,
) -> String {
    format!(
        "{}::{}::{}",
        source_key_hub_provider_segment(hub_provider),
        repo_id.trim(),
        filename.trim()
    )
}

fn write_test_settings(
    settings_path: &Path,
    model_cache_dir: &Path,
    model_config_dir: &Path,
    plugins_dir: &Path,
    cloud_provider: Option<(&str, ApiStyle)>,
) {
    let mut document = SettingsDocument::default();
    document.models.cache_dir = Some(model_cache_dir.to_string_lossy().into_owned());
    document.models.config_dir = Some(model_config_dir.to_string_lossy().into_owned());
    document.plugin.install_dir = Some(plugins_dir.to_string_lossy().into_owned());
    let mut provider = ProviderRegistryEntry {
        id: TEST_PROVIDER_ID.to_owned(),
        family: ProviderFamily::OpenaiCompatible,
        display_name: "OpenAI Test".to_owned(),
        // Non-routable local endpoint: catalog read-reconcile may spawn a live discovery for
        // this OpenaiCompatible provider, and tests must never leave localhost.
        api_base: "http://127.0.0.1:9/v1".to_owned(),
        api_style: Default::default(),
        auth: Default::default(),
    };
    if let Some((api_base, api_style)) = cloud_provider {
        // Still localhost: the fake cloud binds 127.0.0.1. The key is never checked.
        provider.api_base = api_base.to_owned();
        provider.api_style = api_style;
        provider.auth.api_key = Some("test-key".to_owned());
    }
    document.providers.registry.push(provider);

    let raw = serde_json::to_string_pretty(&document).expect("serialize test settings");
    std::fs::write(settings_path, format!("{raw}\n")).expect("write test settings");
}

fn disabled_launch_spec(runtime_log_dir: &Path) -> ResolvedLaunchSpec {
    ResolvedLaunchSpec {
        profile: LaunchProfile::Server,
        transport: RuntimeTransportMode::Http,
        runtime_log_dir: runtime_log_dir.to_owned(),
        runtime_ipc_dir: None,
        extra_dirs: Vec::new(),
        children: Vec::new(),
        endpoints: ResolvedRuntimeEndpoints::default(),
        gateway: None,
    }
}

fn source_key_hub_provider_segment(hub_provider: Option<&str>) -> String {
    match normalized_source_key_hub_provider(hub_provider).as_deref() {
        Some("hf_hub") => "hugging_face".to_owned(),
        Some("models_cat") => "model_scope".to_owned(),
        Some(other) => other.to_owned(),
        None => "auto".to_owned(),
    }
}

fn normalized_source_key_hub_provider(hub_provider: Option<&str>) -> Option<String> {
    hub_provider.map(str::trim).filter(|value| !value.is_empty()).map(|value| {
        match value.to_ascii_lowercase().replace('-', "_").as_str() {
            "hf" | "hf_hub" | "huggingface" | "hugging_face" => "hf_hub".to_owned(),
            "models_cat" | "modelscope" | "model_scope" => "models_cat".to_owned(),
            other => other.to_owned(),
        }
    })
}

#[cfg(test)]
mod recording_gateway_tests {
    //! Offline seam: the `RecordingRuntimeGateway` can now synthesize
    //! text-generation responses and record the dispatched requests, so tests can
    //! verify usage propagation and the agent kv-cache `session_key` without a
    //! real model or runtime process.
    use super::*;
    use crate::domain::ports::{
        RuntimeInferenceGateway, RuntimeTextGenerationChunk, RuntimeTextGenerationRequest,
        RuntimeTextGenerationResponse, RuntimeTextGenerationUsage, RuntimeTextPromptTokensDetails,
    };
    use futures::StreamExt;

    fn usage(prompt: u32, completion: u32) -> RuntimeTextGenerationUsage {
        RuntimeTextGenerationUsage {
            prompt_tokens: prompt,
            completion_tokens: completion,
            total_tokens: prompt + completion,
            prompt_tokens_details: RuntimeTextPromptTokensDetails { cached_tokens: 0 },
            estimated: false,
        }
    }

    #[tokio::test]
    async fn scripted_chat_surfaces_usage_and_records_session_key() {
        let gateway =
            RecordingRuntimeGateway::default().with_scripted_chat(RuntimeTextGenerationResponse {
                text: "pong".to_owned(),
                usage: Some(usage(12, 3)),
                ..Default::default()
            });

        let request = RuntimeTextGenerationRequest {
            model: "fixture".to_owned(),
            prompt: "ping".to_owned(),
            session_key: Some("agent:thread-1".to_owned()),
            ..Default::default()
        };

        let response = gateway.chat(request).await.expect("scripted chat responds");
        assert_eq!(response.text, "pong");
        let surfaced = response.usage.expect("usage should be surfaced");
        assert_eq!(surfaced.prompt_tokens, 12);
        assert_eq!(surfaced.completion_tokens, 3);
        assert!(!surfaced.estimated);

        let recorded = gateway.chat_requests();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].prompt, "ping");
        assert_eq!(recorded[0].session_key.as_deref(), Some("agent:thread-1"));
    }

    #[tokio::test]
    async fn scripted_stream_emits_chunks_usage_and_records_session_key() {
        let chunks = vec![
            RuntimeTextGenerationChunk { delta: "hel".to_owned(), ..Default::default() },
            RuntimeTextGenerationChunk {
                delta: "lo".to_owned(),
                done: true,
                usage: Some(usage(8, 2)),
                ..Default::default()
            },
        ];
        let gateway = RecordingRuntimeGateway::default().with_scripted_stream(chunks);

        let request = RuntimeTextGenerationRequest {
            model: "fixture".to_owned(),
            prompt: "hi".to_owned(),
            session_key: Some("agent:thread-2".to_owned()),
            ..Default::default()
        };

        let mut stream = gateway.chat_stream(request).await.expect("scripted stream starts");
        let mut text = String::new();
        let mut terminal_usage: Option<RuntimeTextGenerationUsage> = None;
        while let Some(item) = stream.next().await {
            let chunk = item.expect("chunk is ok");
            text.push_str(&chunk.delta);
            if chunk.done {
                terminal_usage = chunk.usage;
            }
        }
        assert_eq!(text, "hello");
        let terminal_usage = terminal_usage.expect("terminal chunk carried usage");
        assert_eq!(terminal_usage.completion_tokens, 2);

        let recorded = gateway.chat_requests();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].session_key.as_deref(), Some("agent:thread-2"));
    }

    #[tokio::test]
    async fn unscripted_chat_is_unavailable_and_still_recorded() {
        let gateway = RecordingRuntimeGateway::default();
        let request = RuntimeTextGenerationRequest {
            model: "fixture".to_owned(),
            prompt: "hi".to_owned(),
            ..Default::default()
        };

        let result = gateway.chat(request).await;
        assert!(result.is_err(), "unscripted chat should be unavailable");

        // The request is still recorded even when no scripted response exists.
        assert_eq!(gateway.chat_requests().len(), 1);
    }
}
