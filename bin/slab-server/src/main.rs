//! slab-server entry point.
//! Runs in supervisor mode by default.

mod api;
mod error;

use std::io::ErrorKind;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::anyhow;
use clap::Parser;
use tokio::io::{AsyncBufReadExt, BufReader};
use tracing::{error, info, warn};
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

use slab_app_core::config::{
    Config, default_model_config_dir_for_settings_path, seed_settings_document_from_env_if_missing,
};
use slab_app_core::context::AppState;
use slab_app_core::domain::services::PmidService;
use slab_app_core::infra::db::{AnyStore, ModelDownloadStore, TaskStore};
use slab_app_core::infra::rpc::gateway::GrpcGateway;
use slab_app_core::infra::runtime::{ManagedRuntimeHost, ManagedRuntimeHostStartOptions};
use slab_app_core::runtime_supervisor::RuntimeSupervisorStatus;
use slab_otel::config::OtelExporter;

#[derive(Parser, Debug, Clone, Default)]
#[command(name = "slab-server", version, about = "Slab supervisor and HTTP gateway")]
struct SupervisorArgs {
    #[arg(long = "database-url")]
    database_url: Option<String>,
    #[arg(long = "settings-path")]
    settings_path: Option<PathBuf>,
    #[arg(long = "settings-overlay-path", hide = true)]
    settings_overlay_path: Option<PathBuf>,
    #[arg(long = "workspace-root", hide = true)]
    workspace_root: Option<PathBuf>,
    #[arg(long = "model-config-dir")]
    model_config_dir: Option<PathBuf>,
    #[arg(long = "session-state-dir")]
    session_state_dir: Option<PathBuf>,
    #[arg(long = "plugins-dir")]
    plugins_dir: Option<PathBuf>,
    #[arg(long = "log")]
    log_level: Option<String>,
    #[arg(long = "log-json", action = clap::ArgAction::SetTrue)]
    log_json: bool,
    #[arg(long = "log-file")]
    log_file: Option<PathBuf>,
    #[arg(long, default_value_t = false)]
    shutdown_on_stdin_close: bool,
    #[arg(long, hide = true)]
    gateway_bind: Option<String>,
    #[arg(long, hide = true)]
    whisper_bind: Option<String>,
    #[arg(long, hide = true)]
    llama_bind: Option<String>,
    #[arg(long, hide = true)]
    diffusion_bind: Option<String>,
    #[arg(long, hide = true)]
    include_diffusion: Option<bool>,
    #[arg(long = "runtime-transport", hide = true)]
    runtime_transport: Option<String>,
    #[arg(long = "runtime-ipc-dir", hide = true)]
    runtime_ipc_dir: Option<PathBuf>,
    #[arg(long = "queue-capacity", hide = true)]
    queue_capacity: Option<usize>,
    #[arg(long = "backend-capacity", hide = true)]
    backend_capacity: Option<usize>,
    #[arg(long = "lib-dir", hide = true)]
    lib_dir: Option<PathBuf>,
    #[arg(long = "print-openapi", hide = true, action = clap::ArgAction::SetTrue)]
    print_openapi: bool,
}

impl SupervisorArgs {
    fn apply_bootstrap_config(&mut self, cfg: &mut Config) {
        let previous_settings_path = cfg.settings_path.clone();
        let previous_default_model_config_dir =
            default_model_config_dir_for_settings_path(&previous_settings_path);

        if let Some(database_url) = &self.database_url {
            cfg.database_url = database_url.clone();
        }
        if let Some(settings_path) = &self.settings_path {
            cfg.settings_path = settings_path.clone();

            if self.model_config_dir.is_none()
                && cfg.model_config_dir == previous_default_model_config_dir
            {
                cfg.model_config_dir = default_model_config_dir_for_settings_path(settings_path);
            }
        }
        if let Some(settings_overlay_path) = &self.settings_overlay_path {
            cfg.settings_overlay_path = Some(settings_overlay_path.clone());
        }
        if let Some(workspace_root) = &self.workspace_root {
            cfg.workspace_root = Some(workspace_root.clone());
        }
        if let Some(model_config_dir) = &self.model_config_dir {
            cfg.model_config_dir = model_config_dir.clone();
        }
        if let Some(session_state_dir) = &self.session_state_dir {
            cfg.session_state_dir = session_state_dir.to_string_lossy().into_owned();
        }
        if let Some(plugins_dir) = &self.plugins_dir {
            cfg.plugins_dir = plugins_dir.clone();
        }
        if let Some(log_level) = &self.log_level {
            cfg.log_level = log_level.clone();
        }
        if self.log_json {
            cfg.log_json = true;
        }
        if let Some(log_file) = &self.log_file {
            cfg.log_file = Some(log_file.clone());
        }
        if let Some(lib_dir) = &self.lib_dir {
            cfg.lib_dir = Some(lib_dir.clone());
        }
        if !self.log_json && cfg.log_json {
            self.log_json = true;
        }
        if self.database_url.is_none() {
            self.database_url = Some(cfg.database_url.clone());
        }
        if self.log_level.is_none() {
            self.log_level = Some(cfg.log_level.clone());
        }
        if self.log_file.is_none() {
            self.log_file = cfg.log_file.clone();
        }
        if self.settings_path.is_none() {
            self.settings_path = Some(cfg.settings_path.clone());
        }
        if self.settings_overlay_path.is_none() {
            self.settings_overlay_path = cfg.settings_overlay_path.clone();
        }
        if self.workspace_root.is_none() {
            self.workspace_root = cfg.workspace_root.clone();
        }
        if self.model_config_dir.is_none() {
            self.model_config_dir = Some(cfg.model_config_dir.clone());
        }
        if self.session_state_dir.is_none() {
            self.session_state_dir = Some(PathBuf::from(&cfg.session_state_dir));
        }
        if self.plugins_dir.is_none() {
            self.plugins_dir = Some(cfg.plugins_dir.clone());
        }
        if self.lib_dir.is_none() {
            self.lib_dir = cfg.lib_dir.clone();
        }
    }

    fn validate_no_legacy_launch_overrides(&self) -> anyhow::Result<()> {
        let mut rejected = Vec::new();

        if self.gateway_bind.is_some() {
            rejected.push("--gateway-bind");
        }
        if self.whisper_bind.is_some() {
            rejected.push("--whisper-bind");
        }
        if self.llama_bind.is_some() {
            rejected.push("--llama-bind");
        }
        if self.diffusion_bind.is_some() {
            rejected.push("--diffusion-bind");
        }
        if self.include_diffusion.is_some() {
            rejected.push("--include-diffusion");
        }
        if self.runtime_transport.is_some() {
            rejected.push("--runtime-transport");
        }
        if self.runtime_ipc_dir.is_some() {
            rejected.push("--runtime-ipc-dir");
        }
        if self.queue_capacity.is_some() {
            rejected.push("--queue-capacity");
        }
        if self.backend_capacity.is_some() {
            rejected.push("--backend-capacity");
        }
        if rejected.is_empty() {
            return Ok(());
        }

        anyhow::bail!(
            "legacy startup override(s) {} are no longer supported. Update settings.json runtime.* or server.address instead.",
            rejected.join(", ")
        );
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = SupervisorArgs::parse();
    if args.print_openapi {
        let docs = api::doc::get_docs();
        serde_json::to_writer_pretty(std::io::stdout(), &docs)?;
        println!();
        return Ok(());
    }

    let mut cfg = Config::from_env();
    args.validate_no_legacy_launch_overrides()?;
    args.apply_bootstrap_config(&mut cfg);
    seed_settings_document_from_env_if_missing(&cfg.settings_path)?;

    let telemetry_settings = load_telemetry_settings(&cfg).await.unwrap_or_else(|error| {
        eprintln!("WARN: failed to load telemetry settings ({error}); using defaults");
        telemetry_settings_from_config(&cfg, slab_otel::config::OtelSettings::default())
    });
    let _tracing_runtime =
        init_tracing(&cfg.log_level, cfg.log_json, cfg.log_file.as_deref(), &telemetry_settings)?;
    run_supervisor(args, cfg).await
}

#[derive(Debug)]
struct TracingRuntime {
    _otel_provider: Option<slab_otel::OtelProvider>,
    _file_guard: Option<WorkerGuard>,
}

struct FileLogging {
    writer: NonBlocking,
    guard: WorkerGuard,
}

fn init_tracing(
    log_level: &str,
    log_json: bool,
    log_file: Option<&Path>,
    settings: &slab_otel::config::OtelSettings,
) -> anyhow::Result<TracingRuntime> {
    let env_filter = match tracing_subscriber::EnvFilter::try_from_default_env() {
        Ok(f) => f,
        Err(_) => match log_level.parse::<tracing_subscriber::EnvFilter>() {
            Ok(f) => f,
            Err(e) => {
                eprintln!("WARN: log level '{}' is invalid ({}); fallback to info", log_level, e);
                tracing_subscriber::EnvFilter::new("info")
            }
        },
    };

    let mut settings = settings.clone();
    let file_log_path = effective_file_log_path(log_file, &settings);
    if file_log_path.is_some() {
        settings.exporter = OtelExporter::None;
    }
    let file_logging = file_log_path.map(init_file_logging).transpose()?;
    let provider = slab_otel::OtelProvider::from(&settings)?;

    match (provider.as_ref(), file_logging.as_ref()) {
        (Some(provider), Some(file_logging)) => tracing_subscriber::registry()
            .with(env_filter)
            .with(provider.tracing_layer())
            .with(redacted_fmt_layer(file_logging.writer.clone(), log_json))
            .init(),
        (Some(provider), None) => tracing_subscriber::registry()
            .with(env_filter)
            .with(provider.logger_layer())
            .with(provider.tracing_layer())
            .init(),
        (None, Some(file_logging)) => tracing_subscriber::registry()
            .with(env_filter)
            .with(console_fmt_layer(log_json))
            .with(redacted_fmt_layer(file_logging.writer.clone(), log_json))
            .init(),
        (None, None) => init_console_tracing(env_filter, log_json),
    }

    Ok(TracingRuntime {
        _otel_provider: provider,
        _file_guard: file_logging.map(|file_logging| file_logging.guard),
    })
}

fn init_console_tracing(env_filter: tracing_subscriber::EnvFilter, log_json: bool) {
    if log_json {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(tracing_subscriber::fmt::layer().json().with_target(true).with_thread_ids(true))
            .init();
    } else {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(tracing_subscriber::fmt::layer().with_target(true).with_thread_ids(true))
            .init();
    }
}

fn init_file_logging(path: PathBuf) -> anyhow::Result<FileLogging> {
    let writer = slab_utils::log::RedactingSizeRotatingWriter::new(
        path,
        slab_utils::log::DEFAULT_MAX_LOG_BYTES,
        slab_utils::log::DEFAULT_MAX_LOG_FILES,
    )?;
    let (writer, guard) = tracing_appender::non_blocking(writer);
    Ok(FileLogging { writer, guard })
}

fn effective_file_log_path(
    log_file: Option<&Path>,
    settings: &slab_otel::config::OtelSettings,
) -> Option<PathBuf> {
    log_file.map(Path::to_path_buf).or_else(|| {
        settings.exporter.local_directory().map(|directory| directory.join("slab-server.log"))
    })
}

fn console_fmt_layer<S>(log_json: bool) -> Box<dyn Layer<S> + Send + Sync + 'static>
where
    S: tracing::Subscriber + for<'span> LookupSpan<'span> + Send + Sync + 'static,
{
    if log_json {
        Box::new(fmt::layer().json().with_target(true).with_thread_ids(true))
    } else {
        Box::new(fmt::layer().with_target(true).with_thread_ids(true))
    }
}

fn redacted_fmt_layer<S>(
    writer: NonBlocking,
    log_json: bool,
) -> Box<dyn Layer<S> + Send + Sync + 'static>
where
    S: tracing::Subscriber + for<'span> LookupSpan<'span> + Send + Sync + 'static,
{
    if log_json {
        Box::new(
            fmt::layer()
                .json()
                .with_ansi(false)
                .with_target(true)
                .with_thread_ids(true)
                .with_writer(writer),
        )
    } else {
        Box::new(
            fmt::layer()
                .with_ansi(false)
                .with_target(true)
                .with_thread_ids(true)
                .with_writer(writer),
        )
    }
}

async fn load_telemetry_settings(cfg: &Config) -> anyhow::Result<slab_otel::config::OtelSettings> {
    let pmid =
        PmidService::load_from_paths(cfg.settings_path.clone(), cfg.settings_overlay_path.clone())
            .await?;
    Ok(telemetry_settings_from_config(cfg, pmid.config().telemetry))
}

fn telemetry_settings_from_config(
    cfg: &Config,
    mut settings: slab_otel::config::OtelSettings,
) -> slab_otel::config::OtelSettings {
    if settings.service_name == "slab" {
        settings.service_name = "slab-server".to_owned();
    }
    if settings.service_version.is_none() {
        settings.service_version = Some(env!("CARGO_PKG_VERSION").to_owned());
    }
    if let Some(log_file) = cfg.log_file.as_deref() {
        apply_log_file_directory_override(&mut settings, log_file);
    }
    settings
}

fn apply_log_file_directory_override(
    settings: &mut slab_otel::config::OtelSettings,
    log_file: &Path,
) {
    let Some(parent) = log_file.parent() else {
        return;
    };
    settings.exporter =
        slab_otel::config::OtelExporter::LocalFile { directory: parent.to_path_buf() };
    if settings.trace_exporter.local_directory().is_some() {
        settings.trace_exporter =
            slab_otel::config::OtelExporter::LocalFile { directory: parent.to_path_buf() };
    }
}

async fn run_gateway<F>(
    cfg: Config,
    runtime_status: Arc<RuntimeSupervisorStatus>,
    runtime_host: Option<Arc<ManagedRuntimeHost>>,
    store: Arc<AnyStore>,
    shutdown: F,
) -> anyhow::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    info!(version = env!("CARGO_PKG_VERSION"), "slab-server gateway starting");

    if let Err(e) = tokio::fs::create_dir_all(&cfg.session_state_dir).await {
        warn!(
            path = %cfg.session_state_dir,
            error = %e,
            "failed to create session state dir"
        );
    }

    info!(database_url = %cfg.database_url, "database ready");
    let pmid = Arc::new(
        PmidService::load_from_paths(cfg.settings_path.clone(), cfg.settings_overlay_path.clone())
            .await?,
    );
    if let Some(settings_overlay_path) = &cfg.settings_overlay_path {
        info!(
            settings_path = %cfg.settings_path.display(),
            settings_overlay_path = %settings_overlay_path.display(),
            "settings service ready"
        );
    } else {
        info!(settings_path = %cfg.settings_path.display(), "settings service ready");
    }
    info!(
        model_config_dir = %cfg.model_config_dir.display(),
        "model config directory ready"
    );
    info!("typed PMID config ready");
    // A gateway that other machines can reach has to be protected by the admin
    // token. Refuse to start otherwise, with the reason in the log, rather than
    // come up only to answer 401 to everything.
    let settings = pmid.config();
    api::middleware::auth::token_required_off_loopback(
        settings.server.address.as_str(),
        settings.server.admin.token.as_deref(),
    )
    .map_err(anyhow::Error::msg)?;
    let grpc = GrpcGateway::connect_from_config_best_effort(&cfg).await;
    info!(?grpc, "shared gRPC gateway services initialized");

    // Before anything can serve or reuse a task.
    reconcile_interrupted_tasks(&store).await;

    let grpc = Arc::new(grpc);
    let state = Arc::new(AppState::new(
        Arc::new(cfg.clone()),
        pmid,
        grpc,
        runtime_status,
        runtime_host,
        Arc::clone(&store),
    ));
    state.services.model.sync_model_packs_from_disk().await?;
    // Best-effort cloud catalog activation (curated inline + background live discovery) so
    // models of configured cloud providers are listed without waiting for a settings save.
    state.services.model.sync_cloud_provider_catalogs().await;

    let app = api::build(Arc::clone(&state));
    let addr: SocketAddr = cfg.bind_address.parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!(%addr, "HTTP gateway listening");
    axum::serve(listener, app).with_graceful_shutdown(shutdown).await?;

    info!("slab-server gateway stopped");
    Ok(())
}

/// Marks the tasks a previous process left `pending` / `running` as
/// interrupted, then lets the model download rows follow.
///
/// Only a graceful shutdown used to do this, after every connection had gone:
/// a crash, a kill or the desktop host closing a window never got there, and
/// the supervisor abandons the gateway after a few seconds anyway. The rows
/// then stayed `running` forever, and a dead model download kept its source
/// reserved, so the same model could not be downloaded again. The database
/// belongs to this one gateway, so nothing else can be running when it starts.
async fn reconcile_interrupted_tasks(store: &AnyStore) {
    match store.interrupt_running_tasks().await {
        Ok(0) => {}
        Ok(count) => info!(count, "marked tasks interrupted that the previous run left active"),
        Err(error) => {
            warn!(error = %error, "failed to interrupt tasks left active by a previous run")
        }
    }
    if let Err(error) = store.reconcile_model_downloads().await {
        warn!(error = %error, "failed to reconcile model downloads after restart");
    }
}

async fn run_supervisor(args: SupervisorArgs, mut gateway_cfg: Config) -> anyhow::Result<()> {
    info!("slab-server supervisor starting");
    let store = Arc::new(AnyStore::connect(&gateway_cfg.database_url).await?);
    info!(database_url = %gateway_cfg.database_url, "database ready");
    let runtime_host = Arc::new(
        ManagedRuntimeHost::start_server(
            &gateway_cfg,
            ManagedRuntimeHostStartOptions {
                log_level: args.log_level.clone(),
                log_json: args.log_json,
                ..Default::default()
            },
        )
        .await
        .map_err(anyhow::Error::from)?,
    );
    runtime_host.apply_to_config(&mut gateway_cfg);

    if let Some(error) = runtime_host.startup_error().await {
        warn!(
            error = %error,
            child_count = runtime_host.launch_spec().children.len(),
            gateway_bind = %runtime_host.launch_spec().gateway.as_ref().map(|gateway| gateway.bind_address.as_str()).unwrap_or(""),
            runtime_transport = %runtime_host.launch_spec().transport.as_str(),
            "runtime supervisor unavailable; booting HTTP gateway without managed children"
        );
    } else {
        info!(
            child_count = runtime_host.launch_spec().children.len(),
            gateway_bind = %runtime_host.launch_spec().gateway.as_ref().map(|gateway| gateway.bind_address.as_str()).unwrap_or(""),
            runtime_transport = %runtime_host.launch_spec().transport.as_str(),
            "supervisor started backend children and is booting HTTP gateway"
        );
    }

    let (gateway_shutdown_tx, gateway_shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let mut gateway_shutdown_tx = Some(gateway_shutdown_tx);
    let runtime_status = runtime_host.status_registry();
    let runtime_host_for_gateway = Arc::clone(&runtime_host);
    let store_for_gateway = Arc::clone(&store);
    let mut gateway_join = tokio::spawn(async move {
        run_gateway(
            gateway_cfg,
            runtime_status,
            Some(runtime_host_for_gateway),
            store_for_gateway,
            async move {
                let _ = gateway_shutdown_rx.await;
            },
        )
        .await
    });
    let mut gateway_result_observed = false;
    let shutdown = shutdown_signal(args.shutdown_on_stdin_close);
    tokio::pin!(shutdown);

    let mut result = tokio::select! {
        _ = &mut shutdown => {
            info!("supervisor received shutdown signal");
            Ok(())
        }
        gateway_res = &mut gateway_join => {
            gateway_result_observed = true;
            let result = map_gateway_join_result(gateway_res);
            if let Err(e) = &result {
                error!(
                    error = %e,
                    error_chain = %format_error_chain(e),
                    "HTTP gateway task exited with error"
                );
            }
            result
        }
    };

    if let Some(tx) = gateway_shutdown_tx.take() {
        let _ = tx.send(());
    }

    if !gateway_result_observed {
        match tokio::time::timeout(Duration::from_secs(5), &mut gateway_join).await {
            Ok(gateway_res) => {
                let gateway_outcome = map_gateway_join_result(gateway_res);
                if result.is_ok() {
                    result = gateway_outcome;
                } else if let Err(e) = gateway_outcome {
                    warn!(error = %e, "gateway shutdown also failed");
                }
            }
            Err(_) => {
                warn!("timed out waiting for gateway graceful shutdown; aborting gateway task");
                gateway_join.abort();
                let _ = gateway_join.await;
            }
        }
    }

    runtime_host.shutdown().await;
    info!("supervisor stopped");
    result
}

fn map_gateway_join_result(
    gateway_res: Result<anyhow::Result<()>, tokio::task::JoinError>,
) -> anyhow::Result<()> {
    match gateway_res {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e),
        Err(e) => Err(anyhow!("gateway task join error: {e}")),
    }
}

fn format_error_chain(error: &anyhow::Error) -> String {
    error
        .chain()
        .enumerate()
        .map(|(index, cause)| format!("[{index}] {cause}"))
        .collect::<Vec<_>>()
        .join(" -> ")
}

async fn wait_for_stdin_shutdown_signal() {
    let mut reader = BufReader::new(tokio::io::stdin());
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line).await {
            Ok(0) => {
                info!("stdin closed; starting graceful shutdown");
                break;
            }
            Ok(_) => {
                let cmd = line.trim();
                if cmd.eq_ignore_ascii_case("shutdown")
                    || cmd.eq_ignore_ascii_case("exit")
                    || cmd.eq_ignore_ascii_case("quit")
                {
                    info!(command = %cmd, "received shutdown command from stdin");
                    break;
                }
            }
            Err(e) => {
                if e.kind() != ErrorKind::Interrupted {
                    warn!(
                        error = %e,
                        "failed reading stdin for shutdown command; starting shutdown"
                    );
                    break;
                }
            }
        }
    }
}

/// Returns a future that resolves when SIGINT, SIGTERM or optional stdin shutdown signal is received.
async fn shutdown_signal(listen_stdin: bool) {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            warn!(error = %e, "failed to install CTRL+C signal handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => warn!(error = %e, "failed to install SIGTERM handler"),
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    let stdin_signal = async {
        if listen_stdin {
            wait_for_stdin_shutdown_signal().await;
        } else {
            std::future::pending::<()>().await;
        }
    };

    tokio::select! {
        _ = ctrl_c   => {}
        _ = terminate => {}
        _ = stdin_signal => {}
    }
    info!("shutdown signal received; starting graceful shutdown");
}

#[cfg(test)]
mod tests {
    use super::*;
    use slab_app_core::config::{Config, default_model_config_dir_for_settings_path};
    use slab_app_core::domain::models::{
        CURRENT_STORED_MODEL_CONFIG_POLICY_VERSION, CURRENT_STORED_MODEL_CONFIG_SCHEMA_VERSION,
        TaskStatus, UnifiedModelKind, UnifiedModelStatus,
    };
    use slab_app_core::infra::db::{
        ModelDownloadRecord, ModelStore, TaskRecord, UnifiedModelRecord,
    };
    use slab_utils::app_home;
    use std::path::PathBuf;

    #[tokio::test]
    async fn startup_reconciliation_interrupts_what_a_killed_process_left_running() {
        let server = crate::api::test_support::TestServer::new().await;
        let store = &server.store;
        let now = chrono::Utc::now();
        store
            .upsert_model(UnifiedModelRecord {
                id: "ghost-model".to_owned(),
                display_name: "Ghost model".to_owned(),
                kind: UnifiedModelKind::Local.as_str().to_owned(),
                backend_id: None,
                capabilities: "[]".to_owned(),
                status: UnifiedModelStatus::NotDownloaded.as_str().to_owned(),
                spec: "{}".to_owned(),
                runtime_presets: None,
                materialized_artifacts: "{}".to_owned(),
                selected_download_source: None,
                config_schema_version: CURRENT_STORED_MODEL_CONFIG_SCHEMA_VERSION as i64,
                config_policy_version: CURRENT_STORED_MODEL_CONFIG_POLICY_VERSION as i64,
                created_at: now,
                updated_at: now,
            })
            .await
            .expect("seed model");
        let task = TaskRecord {
            id: "ghost-download".to_owned(),
            task_type: "model_download".to_owned(),
            status: TaskStatus::Running,
            model_id: Some("ghost-model".to_owned()),
            input_data: None,
            result_data: None,
            error_msg: None,
            core_task_id: None,
            created_at: now,
            updated_at: now,
        };
        // Inserts the task row together with the download row.
        store
            .insert_model_download_operation(
                task,
                ModelDownloadRecord {
                    task_id: "ghost-download".to_owned(),
                    model_id: "ghost-model".to_owned(),
                    source_key: "hugging_face::repo/ghost::ghost.gguf".to_owned(),
                    repo_id: "repo/ghost".to_owned(),
                    filename: "ghost.gguf".to_owned(),
                    hub_provider: Some("hf_hub".to_owned()),
                    status: TaskStatus::Running,
                    error_msg: None,
                    created_at: now,
                    updated_at: now,
                },
            )
            .await
            .expect("seed the running download");

        reconcile_interrupted_tasks(store).await;

        let task = store
            .get_task("ghost-download")
            .await
            .expect("load the task")
            .expect("the task still exists");
        assert_eq!(task.status, TaskStatus::Interrupted);
        assert!(
            store
                .get_active_model_download_for_source(
                    "ghost-model",
                    "hugging_face::repo/ghost::ghost.gguf"
                )
                .await
                .expect("look up the source")
                .is_none(),
            "the source is free to be downloaded again"
        );
    }

    #[test]
    fn bootstrap_args_accept_settings_and_database_parameters() {
        let args = SupervisorArgs {
            database_url: Some("sqlite:///tmp/slab.db?mode=rwc".to_owned()),
            settings_path: Some(PathBuf::from("C:/Slab/settings.json")),
            plugins_dir: Some(PathBuf::from("C:/Slab/plugins")),
            lib_dir: Some(PathBuf::from("C:/Slab/resources/libs")),
            ..SupervisorArgs::default()
        };

        assert!(args.validate_no_legacy_launch_overrides().is_ok());
    }

    #[test]
    fn bootstrap_args_apply_cli_overrides_to_runtime_config() {
        let mut args = SupervisorArgs {
            database_url: Some("sqlite:///tmp/api.db?mode=rwc".to_owned()),
            settings_path: Some(PathBuf::from("D:/Slab/api-settings.json")),
            ..SupervisorArgs::default()
        };
        let mut cfg = Config::from_env();

        cfg.database_url = "sqlite:///tmp/default.db?mode=rwc".to_owned();
        cfg.settings_path = PathBuf::from("C:/Slab/settings.json");
        cfg.model_config_dir = default_model_config_dir_for_settings_path(&cfg.settings_path);
        cfg.plugins_dir = PathBuf::from("C:/Slab/plugins");

        args.apply_bootstrap_config(&mut cfg);

        assert_eq!(cfg.database_url, "sqlite:///tmp/api.db?mode=rwc");
        assert_eq!(cfg.settings_path, PathBuf::from("D:/Slab/api-settings.json"));
        assert_eq!(cfg.model_config_dir, app_home::models_dir());
        assert_eq!(cfg.plugins_dir, PathBuf::from("C:/Slab/plugins"));
        assert_eq!(args.model_config_dir, Some(app_home::models_dir()));
    }

    #[test]
    fn bootstrap_args_apply_workspace_overlay_to_runtime_config() {
        let mut args = SupervisorArgs {
            settings_path: Some(app_home::settings_path()),
            settings_overlay_path: Some(PathBuf::from("D:/Workspace/.slab/settings.json")),
            workspace_root: Some(PathBuf::from("D:/Workspace")),
            ..SupervisorArgs::default()
        };
        let mut cfg = Config::from_env();

        args.apply_bootstrap_config(&mut cfg);

        assert_eq!(cfg.settings_path, app_home::settings_path());
        assert_eq!(
            cfg.settings_overlay_path,
            Some(PathBuf::from("D:/Workspace/.slab/settings.json"))
        );
        assert_eq!(cfg.workspace_root, Some(PathBuf::from("D:/Workspace")));
    }

    #[test]
    fn bootstrap_args_apply_cli_plugins_dir_override_to_runtime_config() {
        let mut args = SupervisorArgs {
            settings_path: Some(PathBuf::from("D:/Workspace/.slab/settings.json")),
            plugins_dir: Some(PathBuf::from("C:/Slab/global-plugins")),
            ..SupervisorArgs::default()
        };
        let mut cfg = Config::from_env();

        cfg.settings_path = PathBuf::from("C:/Slab/settings.json");
        cfg.plugins_dir = PathBuf::from("D:/Workspace/.slab/plugins");

        args.apply_bootstrap_config(&mut cfg);

        assert_eq!(cfg.settings_path, PathBuf::from("D:/Workspace/.slab/settings.json"));
        assert_eq!(cfg.plugins_dir, PathBuf::from("C:/Slab/global-plugins"));
        assert_eq!(args.plugins_dir, Some(PathBuf::from("C:/Slab/global-plugins")));
    }

    #[test]
    fn bootstrap_args_preserve_explicit_model_config_override() {
        let mut args = SupervisorArgs {
            settings_path: Some(PathBuf::from("D:/Slab/api-settings.json")),
            model_config_dir: Some(PathBuf::from("E:/custom-models")),
            ..SupervisorArgs::default()
        };
        let mut cfg = Config::from_env();

        cfg.settings_path = PathBuf::from("C:/Slab/settings.json");
        cfg.model_config_dir = default_model_config_dir_for_settings_path(&cfg.settings_path);

        args.apply_bootstrap_config(&mut cfg);

        assert_eq!(cfg.settings_path, PathBuf::from("D:/Slab/api-settings.json"));
        assert_eq!(cfg.model_config_dir, PathBuf::from("E:/custom-models"));
    }

    #[test]
    fn bootstrap_args_apply_cli_lib_dir_override_to_runtime_config() {
        let mut args = SupervisorArgs {
            lib_dir: Some(PathBuf::from("C:/Slab/resources/libs")),
            ..SupervisorArgs::default()
        };
        let mut cfg = Config::from_env();

        cfg.lib_dir = Some(PathBuf::from("D:/legacy/libs"));

        args.apply_bootstrap_config(&mut cfg);

        assert_eq!(cfg.lib_dir, Some(PathBuf::from("C:/Slab/resources/libs")));
        assert_eq!(args.lib_dir, Some(PathBuf::from("C:/Slab/resources/libs")));
    }

    #[test]
    fn legacy_launch_overrides_are_rejected() {
        let args = SupervisorArgs {
            gateway_bind: Some("127.0.0.1:9000".to_owned()),
            queue_capacity: Some(32),
            ..SupervisorArgs::default()
        };

        let error = args.validate_no_legacy_launch_overrides().expect_err("legacy args must fail");
        let message = error.to_string();
        assert!(message.contains("--gateway-bind"));
        assert!(message.contains("--queue-capacity"));
    }
}
