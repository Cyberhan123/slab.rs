use std::path::{Path, PathBuf};

use slab_types::load_config::{
    CandleDiffusionLoadConfig, CandleLlamaLoadConfig, CandleWhisperLoadConfig,
    GgmlDiffusionLoadConfig, GgmlLlamaLoadConfig, GgmlWhisperLoadConfig,
};
use slab_types::runtime::DiffusionLoadOptions;
use slab_types::{ContextLengthSpec, RuntimeBackendId, RuntimeBackendLoadSpec};
use tracing::info;

use crate::context::{ModelState, WorkerState};
use crate::domain::models::{
    ModelLoadCommand, ModelRuntimeState, ModelStatus, UnifiedModel, UnifiedModelKind,
};
use crate::domain::ports::RuntimeBackendStatus;
use crate::error::{AppCoreError, AppCoreErrorData, RuntimeEngineAttemptError};
use crate::infra::db::{ModelConfigStateStore, ModelStore};
use crate::infra::model_packs;

use super::{ModelService, catalog, pack};

const DEFAULT_MODEL_NUM_WORKERS: u32 = 1;

#[derive(Debug, Clone)]
pub(crate) struct LocalLlamaPromptProfile {
    pub(crate) backend_id: RuntimeBackendId,
    pub(crate) chat_template_source: Option<String>,
    pub(crate) default_gbnf: Option<String>,
    /// Model-provided developer instruction template (raw jinja), threaded to
    /// `slab-agent-context` to render the developer instruction. `None` for
    /// models whose pack ships no `instruction_template.jinja`.
    pub(crate) instruction_template_source: Option<String>,
}

#[derive(Debug, Clone)]
struct ResolvedModelLoadTarget {
    model_id: Option<String>,
    candidates: Vec<ResolvedModelLoadCandidate>,
    persist_selected_engine_id: bool,
}

#[derive(Debug, Clone)]
struct ResolvedModelLoadCandidate {
    backend_id: RuntimeBackendId,
    model_path: String,
    pack_load_defaults: Option<slab_model_pack::ModelPackLoadDefaults>,
}

impl ModelService {
    pub async fn load_model(&self, command: ModelLoadCommand) -> Result<ModelStatus, AppCoreError> {
        self.load_model_command("load_model", "loading model", command).await
    }

    pub async fn unload_model(
        &self,
        command: ModelLoadCommand,
    ) -> Result<ModelStatus, AppCoreError> {
        let backend_id = resolve_unload_backend(&self.model_state, &command).await?;
        info!(backend = %backend_id, model_id = ?command.model_id, "unloading model");

        self.model_state.auto_unload().ensure_backend_idle(backend_id).await?;
        self.model_state
            .gpu_scheduler()
            .hooks()
            .dispatch_before_unload(&slab_gpu_memory_scheduler::UnloadContext {
                backend: backend_id,
                reason: slab_gpu_memory_scheduler::UnloadReason::Manual,
            })
            .await;
        let response = match self.model_state.runtime().unload_model(backend_id).await {
            Ok(response) => response,
            // The runtime's slot is already empty (a failed switch unloaded the
            // previous model): nothing to unload, but the state update below
            // still applies.
            Err(error) if is_runtime_model_not_loaded(&error) => RuntimeBackendStatus {
                backend: backend_id,
                status: "unloaded".to_owned(),
                context_length: None,
                training_context_length: None,
                chat_template: None,
            },
            Err(error) => return Err(error),
        };
        self.model_state.auto_unload().notify_model_unloaded(backend_id).await;

        decode_model_status(response)
    }

    pub async fn switch_model(
        &self,
        command: ModelLoadCommand,
    ) -> Result<ModelStatus, AppCoreError> {
        self.load_model_command("switch_model", "switching model", command).await
    }

    pub async fn runtime_state_for_model(&self, model: &UnifiedModel) -> Option<ModelRuntimeState> {
        self.model_state.auto_unload().sync_runtime_restart_states().await;
        let backend_id = resolve_model_selected_engine(&self.model_state, model)
            .await
            .or_else(|| model.backend_id.map(Into::into))?;
        let snapshot =
            self.model_state.auto_unload().snapshot_for_model(backend_id, &model.id).await;

        Some(match snapshot {
            Some(snapshot) => ModelRuntimeState {
                backend_id: snapshot.backend_id,
                loaded: snapshot.loaded,
                active: snapshot.active_refs > 0,
                active_refs: snapshot.active_refs,
                chat_template: snapshot.chat_template,
            },
            None => ModelRuntimeState {
                backend_id,
                loaded: false,
                active: false,
                active_refs: 0,
                chat_template: None,
            },
        })
    }

    async fn load_model_command(
        &self,
        action: &'static str,
        log_message: &'static str,
        command: ModelLoadCommand,
    ) -> Result<ModelStatus, AppCoreError> {
        load_model_with_state(self.model_state.clone(), action, log_message, command).await
    }
}

pub(crate) async fn resolve_local_chat_prompt_profile(
    state: &ModelState,
    model_id: &str,
) -> Result<LocalLlamaPromptProfile, AppCoreError> {
    let model = resolve_local_catalog_model(state, model_id).await?;
    let backend_id = resolve_local_backend_from_model(&model)?;
    if !matches!(backend_id, RuntimeBackendId::GgmlLlama | RuntimeBackendId::CandleLlama) {
        return Err(AppCoreError::BadRequest(format!(
            "model '{model_id}' uses backend '{}' and does not support local chat prompt rendering",
            backend_id.canonical_id()
        )));
    }

    // GGUF `tokenizer.chat_template` read from the loaded model at load time
    // (cached in the per-model runtime snapshot). Used as the default chat
    // template source when no pack template is configured, so models without a
    // pack template still render via minijinja instead of the raw `Role:` fallback.
    let gguf_chat_template = state
        .auto_unload()
        .snapshot_for_model(backend_id, &model.id)
        .await
        .and_then(|snapshot| snapshot.chat_template);

    let Some(model_path) = model.spec.local_path.as_deref() else {
        return Ok(LocalLlamaPromptProfile {
            backend_id,
            chat_template_source: gguf_chat_template,
            default_gbnf: None,
            instruction_template_source: None,
        });
    };
    if let Some(pack_target) =
        build_catalog_model_pack_load_target(state, &model, model_path).await?
    {
        return Ok(LocalLlamaPromptProfile {
            backend_id: pack_target.backend_id,
            chat_template_source: pack_target
                .load_defaults
                .chat_template_source
                .or_else(|| gguf_chat_template.clone()),
            default_gbnf: pack_target.load_defaults.gbnf_source,
            instruction_template_source: pack_target.load_defaults.instruction_template_source,
        });
    }

    Ok(LocalLlamaPromptProfile {
        backend_id,
        chat_template_source: gguf_chat_template,
        default_gbnf: None,
        instruction_template_source: None,
    })
}

/// Makes sure the backend that answers for `model_id` holds that model, and
/// returns the prompt profile to build the request from. The runtime generates
/// with whatever model is loaded, so a request naming a model the backend does
/// not hold would be answered by another one — or fail with "model is not
/// loaded" when nothing is. The weights have to be local: an inference request
/// does not start a download.
///
/// `profile` is the one resolved for the request. It comes back as is when the
/// model was already loaded. Otherwise the model goes through the explicit load
/// path and the profile is resolved again, so its chat template is the loaded
/// model's.
pub(crate) async fn ensure_local_chat_model_loaded(
    state: &ModelState,
    model_id: &str,
    profile: LocalLlamaPromptProfile,
) -> Result<LocalLlamaPromptProfile, AppCoreError> {
    let model = resolve_local_catalog_model(state, model_id).await?;
    let backend_id = profile.backend_id;

    state.auto_unload().sync_runtime_restart_states().await;
    if model_is_resident(state, backend_id, &model.id).await {
        return Ok(profile);
    }

    let status = load_model_with_state(
        state.clone(),
        "load_model",
        "loading model for a request",
        ModelLoadCommand {
            model_id: Some(model.id.clone()),
            backend_id: None,
            model_path: None,
            num_workers: None,
        },
    )
    .await?;

    // A model pack may list several backends; the one that took the model has
    // to be the one this request is sent to.
    if status.backend != backend_id.to_string() {
        return Err(AppCoreError::Internal(format!(
            "model '{model_id}' was loaded on backend '{}' but this request uses '{}'",
            status.backend,
            backend_id.canonical_id()
        )));
    }
    resolve_local_chat_prompt_profile(state, model_id).await
}

/// Whether `model_id` is the model loaded on `backend_id`, by this manager's
/// mirror of the loads and unloads.
async fn model_is_resident(
    state: &ModelState,
    backend_id: RuntimeBackendId,
    model_id: &str,
) -> bool {
    state
        .auto_unload()
        .snapshot_for_model(backend_id, model_id)
        .await
        .is_some_and(|snapshot| snapshot.loaded)
}

pub(crate) async fn resolve_worker_model_backend_or_default(
    state: &WorkerState,
    model_id: Option<&str>,
    default_backend: RuntimeBackendId,
) -> Result<RuntimeBackendId, AppCoreError> {
    let Some(model_id) = model_id.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(default_backend);
    };
    let record = state
        .store()
        .get_model(model_id)
        .await?
        .ok_or_else(|| AppCoreError::NotFound(format!("model {model_id} not found")))?;
    let model: UnifiedModel =
        record.try_into().map_err(|error: String| AppCoreError::Internal(error))?;

    if let Some(backend_id) =
        resolve_model_selected_engine_from_store(state.store(), &model).await?
    {
        return Ok(backend_id);
    }

    resolve_local_backend_from_model(&model)
}

pub(super) fn validate_and_normalize_model_workers(
    backend_id: RuntimeBackendId,
    workers: u32,
    source: &'static str,
) -> Result<(u32, &'static str), AppCoreError> {
    if workers == 0 {
        return Err(AppCoreError::BadRequest("num_workers must be at least 1".into()));
    }

    if backend_id == RuntimeBackendId::GgmlDiffusion && workers > 1 {
        tracing::warn!(
            backend = %backend_id,
            requested_workers = workers,
            worker_source = source,
            "ggml.diffusion currently supports only one effective worker; clamping num_workers to 1 to avoid inconsistent per-worker model state"
        );
        return Ok((1, source));
    }

    Ok((workers, source))
}

fn ensure_runtime_backend_available(
    state: &ModelState,
    backend_id: RuntimeBackendId,
) -> Result<(), AppCoreError> {
    let canonical_backend = backend_id.to_string();
    if !state.runtime().backend_available(backend_id) {
        return Err(AppCoreError::BackendNotReady(format!(
            "{canonical_backend} gRPC endpoint is not configured"
        )));
    }
    Ok(())
}

pub(super) async fn resolve_model_workers(
    state: &ModelState,
    backend_id: RuntimeBackendId,
    requested_workers: Option<u32>,
) -> Result<(u32, &'static str), AppCoreError> {
    if let Some(workers) = requested_workers {
        return validate_and_normalize_model_workers(backend_id, workers, "request");
    }

    let configured_workers = {
        let config = state.pmid().config();
        match backend_id {
            RuntimeBackendId::GgmlLlama => Some(config.runtime.llama.num_workers),
            RuntimeBackendId::GgmlWhisper => Some(config.runtime.whisper.num_workers),
            RuntimeBackendId::GgmlParakeet => Some(config.runtime.parakeet.num_workers),
            RuntimeBackendId::GgmlDiffusion => Some(config.runtime.diffusion.num_workers),
            _ => None,
        }
    };
    let Some(workers) = configured_workers else {
        return validate_and_normalize_model_workers(
            backend_id,
            DEFAULT_MODEL_NUM_WORKERS,
            "default",
        );
    };
    validate_and_normalize_model_workers(backend_id, workers, "settings")
}

pub(super) async fn resolve_llama_context_length(
    state: &ModelState,
    backend_id: RuntimeBackendId,
) -> Result<(ContextLengthSpec, &'static str), AppCoreError> {
    if backend_id != RuntimeBackendId::GgmlLlama {
        return Ok((ContextLengthSpec::Auto, "not_applicable"));
    }
    // The settings field is `Option<ContextLengthSpec>`; unset (None) means
    // `auto` — resolve at load to the largest context that fits in GPU VRAM.
    match state.pmid().config().runtime.llama.context_length {
        Some(spec) => Ok((spec, "settings")),
        None => Ok((ContextLengthSpec::Auto, "default")),
    }
}

fn resolve_backend_flash_attn(state: &ModelState, backend_id: RuntimeBackendId) -> bool {
    let config = state.pmid().config();
    match backend_id {
        RuntimeBackendId::GgmlLlama => config.runtime.llama.flash_attn,
        RuntimeBackendId::GgmlWhisper => config.runtime.whisper.flash_attn,
        RuntimeBackendId::GgmlDiffusion => config.diffusion.performance.flash_attn,
        _ => true,
    }
}

pub(super) async fn resolve_diffusion_context_params(
    state: &ModelState,
    backend_id: RuntimeBackendId,
) -> Result<Option<DiffusionLoadOptions>, AppCoreError> {
    if !matches!(backend_id, RuntimeBackendId::GgmlDiffusion | RuntimeBackendId::CandleDiffusion) {
        return Ok(None);
    }

    let config = state.pmid().config();
    let paths = config.diffusion.paths;
    let performance = config.diffusion.performance;

    Ok(Some(DiffusionLoadOptions {
        diffusion_model_path: paths.model.map(PathBuf::from),
        vae_path: paths.vae.map(PathBuf::from),
        taesd_path: paths.taesd.map(PathBuf::from),
        lora_model_dir: paths.lora_model_dir.map(PathBuf::from),
        clip_l_path: paths.clip_l.map(PathBuf::from),
        clip_g_path: paths.clip_g.map(PathBuf::from),
        t5xxl_path: paths.t5xxl.map(PathBuf::from),
        flash_attn: performance.flash_attn,
        vae_device: performance.vae_device,
        clip_device: performance.clip_device,
        offload_params_to_cpu: performance.offload_params_to_cpu,
    }))
}

pub(super) fn decode_model_status(
    response: RuntimeBackendStatus,
) -> Result<ModelStatus, AppCoreError> {
    Ok(ModelStatus {
        backend: response.backend.to_string(),
        status: response.status,
        context_length: response.context_length,
        training_context_length: response.training_context_length,
        chat_template: response.chat_template,
    })
}

async fn load_model_with_state(
    state: ModelState,
    _action: &'static str,
    log_message: &'static str,
    command: ModelLoadCommand,
) -> Result<ModelStatus, AppCoreError> {
    let resolved_target = resolve_model_load_target(&state, &command).await?;
    let mut retryable_attempts = Vec::new();

    for candidate in &resolved_target.candidates {
        match load_model_candidate(&state, log_message, &command, &resolved_target, candidate).await
        {
            Ok(status) => return Ok(status),
            Err(error) if is_retryable_engine_load_error(&error) => {
                retryable_attempts.push(RuntimeEngineAttemptError {
                    engine: candidate.backend_id.canonical_id().to_owned(),
                    outcome: runtime_engine_attempt_outcome(&error).to_owned(),
                    message: error.to_string(),
                });
            }
            Err(error) => return Err(error),
        }
    }

    Err(AppCoreError::RuntimeFailure {
        message: format!(
            "all compatible runtime engines failed to load model{}",
            resolved_target.model_id.as_ref().map(|id| format!(" '{id}'")).unwrap_or_default()
        ),
        data: Box::new(AppCoreErrorData::runtime_failure(
            "runtime_engine_exhausted",
            serde_json::json!({
                "model_id": resolved_target.model_id,
                "attempts": retryable_attempts,
            }),
        )),
    })
}

async fn load_model_candidate(
    state: &ModelState,
    log_message: &'static str,
    command: &ModelLoadCommand,
    resolved_target: &ResolvedModelLoadTarget,
    candidate: &ResolvedModelLoadCandidate,
) -> Result<ModelStatus, AppCoreError> {
    catalog::validate_path("model_path", &candidate.model_path)?;
    catalog::validate_existing_model_file(&candidate.model_path)?;

    ensure_runtime_backend_available(state, candidate.backend_id)?;
    let (num_workers, worker_source) = if let Some(workers) = command.num_workers {
        validate_and_normalize_model_workers(candidate.backend_id, workers, "request")?
    } else if let Some(workers) =
        candidate.pack_load_defaults.as_ref().and_then(|defaults| defaults.num_workers)
    {
        validate_and_normalize_model_workers(candidate.backend_id, workers, "model_pack")?
    } else {
        resolve_model_workers(state, candidate.backend_id, None).await?
    };
    let (context_length, context_source) = if let Some(context_length) =
        candidate.pack_load_defaults.as_ref().and_then(|defaults| defaults.context_length)
    {
        (ContextLengthSpec::Fixed(context_length), "model_pack")
    } else {
        resolve_llama_context_length(state, candidate.backend_id).await?
    };
    let flash_attn = resolve_backend_flash_attn(state, candidate.backend_id);
    let diffusion = if let Some(defaults) = candidate.pack_load_defaults.as_ref() {
        model_packs::merge_diffusion_load_defaults(
            defaults.diffusion.clone(),
            resolve_diffusion_context_params(state, candidate.backend_id).await?,
        )
    } else {
        resolve_diffusion_context_params(state, candidate.backend_id).await?
    };

    info!(
        backend = %candidate.backend_id,
        model_id = ?resolved_target.model_id,
        model_path = %candidate.model_path,
        workers = num_workers,
        worker_source = worker_source,
        context_length = %context_length,
        context_source = context_source,
        flash_attn = flash_attn,
        "{log_message}"
    );

    // Snapshot free GPU VRAM so the runtime can size an `auto` context to fit,
    // and forward the scheduler's sizing tunables so the engine resolves
    // `auto` with host policy (never a divergent local default).
    let scheduler_params = state.gpu_scheduler().params();
    let free_vram_bytes = state.gpu_scheduler().free_bytes_for_load().await;
    let load_spec = build_backend_load_spec(
        candidate.backend_id,
        &candidate.model_path,
        BackendLoadSpecOptions {
            num_workers,
            context_length,
            free_vram_bytes,
            chat_template: candidate
                .pack_load_defaults
                .as_ref()
                .and_then(|defaults| defaults.chat_template_source.clone()),
            gbnf: candidate
                .pack_load_defaults
                .as_ref()
                .and_then(|defaults| defaults.gbnf_source.clone()),
            flash_attn,
            diffusion,
            vram_buffer_bytes: Some(scheduler_params.vram_buffer_bytes),
            auto_context_quantum: Some(scheduler_params.auto_context_quantum),
            auto_context_fallback: Some(scheduler_params.auto_context_fallback),
        },
    )?;

    // Full lifecycle load (shared with the replay path): before_load → load
    // under pressure control → fresh replay plan → after_load with the
    // engine-resolved n_ctx into the ledger. One load at a time per backend;
    // a failed load resets the backend to "not loaded" (both live in
    // `load_explicit`).
    let response =
        state.auto_unload().load_explicit(&load_spec, resolved_target.model_id.clone()).await?;
    let status = decode_model_status(response)?;

    if resolved_target.persist_selected_engine_id
        && let Some(model_id) = resolved_target.model_id.as_deref()
    {
        persist_selected_engine_id(state, model_id, candidate.backend_id).await?;
    }

    Ok(status)
}

fn is_retryable_engine_load_error(error: &AppCoreError) -> bool {
    matches!(error, AppCoreError::BackendNotReady(_) | AppCoreError::RuntimeMemoryPressure(_))
        || is_runtime_memory_pressure(error)
}

/// Whether a runtime error is the runtime's `ModelNotLoaded` (status
/// `failed_precondition`, code `runtime_model_not_loaded`): the backend's slot
/// is already empty.
pub(crate) fn is_runtime_model_not_loaded(error: &AppCoreError) -> bool {
    matches!(error, AppCoreError::RuntimeFailure { data, .. }
        if data.runtime_code() == Some("runtime_model_not_loaded"))
}

fn runtime_engine_attempt_outcome(error: &AppCoreError) -> &'static str {
    match error {
        AppCoreError::BackendNotReady(_) => "backend_not_ready",
        AppCoreError::RuntimeMemoryPressure(_) => "memory_pressure",
        _ if is_runtime_memory_pressure(error) => "memory_pressure",
        _ => "failed",
    }
}

fn is_runtime_memory_pressure(error: &AppCoreError) -> bool {
    matches!(
        error,
        AppCoreError::RuntimeFailure { data, .. }
            if data.runtime_code() == Some("runtime_memory_pressure")
    )
}

async fn persist_selected_engine_id(
    state: &ModelState,
    model_id: &str,
    backend_id: RuntimeBackendId,
) -> Result<(), AppCoreError> {
    let mut record = state.store().get_model_config_state(model_id).await?.unwrap_or_else(|| {
        crate::infra::db::ModelConfigStateRecord {
            model_id: model_id.to_owned(),
            selected_preset_id: None,
            selected_variant_id: None,
            selected_engine_id: None,
            load_overrides: None,
            inference_overrides: None,
            updated_at: chrono::Utc::now(),
        }
    });
    record.selected_engine_id = Some(backend_id.canonical_id().to_owned());
    record.updated_at = chrono::Utc::now();
    state.store().upsert_model_config_state(record).await?;
    Ok(())
}

struct BackendLoadSpecOptions {
    num_workers: u32,
    context_length: ContextLengthSpec,
    free_vram_bytes: Option<u64>,
    chat_template: Option<String>,
    gbnf: Option<String>,
    flash_attn: bool,
    diffusion: Option<DiffusionLoadOptions>,
    /// Scheduler sizing tunables so the runtime's `auto` context sizing uses
    /// host policy (mirrors `SchedulerParams` 1:1; see the load request proto).
    vram_buffer_bytes: Option<u64>,
    auto_context_quantum: Option<u32>,
    auto_context_fallback: Option<u32>,
}

fn build_backend_load_spec(
    backend_id: RuntimeBackendId,
    model_path: &str,
    options: BackendLoadSpecOptions,
) -> Result<RuntimeBackendLoadSpec, AppCoreError> {
    let model_path = PathBuf::from(model_path);
    let BackendLoadSpecOptions {
        num_workers,
        context_length,
        free_vram_bytes,
        chat_template,
        gbnf,
        flash_attn,
        diffusion,
        vram_buffer_bytes,
        auto_context_quantum,
        auto_context_fallback,
    } = options;

    match backend_id {
        RuntimeBackendId::GgmlLlama => Ok(RuntimeBackendLoadSpec::GgmlLlama(GgmlLlamaLoadConfig {
            model_path,
            num_workers: usize::try_from(num_workers).map_err(|error| {
                AppCoreError::Internal(format!(
                    "failed to convert num_workers into usize for ggml.llama: {error}"
                ))
            })?,
            context_length: Some(context_length),
            free_vram_bytes,
            flash_attn,
            chat_template,
            gbnf,
            mmproj_path: None,
            vram_buffer_bytes,
            auto_context_quantum,
            auto_context_fallback,
        })),
        RuntimeBackendId::GgmlWhisper => {
            Ok(RuntimeBackendLoadSpec::GgmlWhisper(GgmlWhisperLoadConfig {
                model_path,
                flash_attn,
            }))
        }
        RuntimeBackendId::GgmlDiffusion => {
            let diffusion = diffusion.unwrap_or_default();
            Ok(RuntimeBackendLoadSpec::GgmlDiffusion(Box::new(GgmlDiffusionLoadConfig {
                model_path,
                diffusion_model_path: diffusion.diffusion_model_path,
                vae_path: diffusion.vae_path,
                taesd_path: diffusion.taesd_path,
                clip_l_path: diffusion.clip_l_path,
                clip_g_path: diffusion.clip_g_path,
                t5xxl_path: diffusion.t5xxl_path,
                clip_vision_path: None,
                control_net_path: None,
                flash_attn: diffusion.flash_attn,
                vae_device: (!diffusion.vae_device.is_empty()).then_some(diffusion.vae_device),
                clip_device: (!diffusion.clip_device.is_empty()).then_some(diffusion.clip_device),
                offload_params_to_cpu: diffusion.offload_params_to_cpu,
                enable_mmap: false,
                n_threads: None,
            })))
        }
        RuntimeBackendId::CandleLlama => {
            Ok(RuntimeBackendLoadSpec::CandleLlama(CandleLlamaLoadConfig {
                model_path,
                tokenizer_path: None,
                device: None,
                seed: 0,
            }))
        }
        RuntimeBackendId::CandleWhisper => {
            Ok(RuntimeBackendLoadSpec::CandleWhisper(CandleWhisperLoadConfig {
                model_path,
                tokenizer_path: None,
                device: None,
            }))
        }
        RuntimeBackendId::CandleDiffusion => {
            let diffusion = diffusion.unwrap_or_default();
            Ok(RuntimeBackendLoadSpec::CandleDiffusion(CandleDiffusionLoadConfig {
                model_path,
                vae_path: diffusion.vae_path,
                device: None,
                sd_version: "v2-1".to_owned(),
            }))
        }
        other => Err(AppCoreError::Internal(format!(
            "unsupported backend for managed model load spec assembly: {}",
            other.canonical_id()
        ))),
    }
}

async fn resolve_model_load_target(
    state: &ModelState,
    command: &ModelLoadCommand,
) -> Result<ResolvedModelLoadTarget, AppCoreError> {
    if let Some(model_id) =
        command.model_id.as_deref().map(str::trim).filter(|value| !value.is_empty())
    {
        let model = resolve_local_catalog_model(state, model_id).await?;
        let backend_id = resolve_local_backend_from_model(&model)?;
        let model_path = resolve_local_model_path(&model)?;
        if let Some(pack_target) =
            build_catalog_model_pack_load_target(state, &model, &model_path).await?
        {
            return Ok(ResolvedModelLoadTarget {
                model_id: Some(model.id),
                candidates: resolved_candidates_from_pack_target(pack_target),
                persist_selected_engine_id: true,
            });
        }
        return Ok(ResolvedModelLoadTarget {
            model_id: Some(model.id),
            candidates: vec![ResolvedModelLoadCandidate {
                backend_id,
                model_path,
                pack_load_defaults: None,
            }],
            persist_selected_engine_id: false,
        });
    }

    let backend_id = command
        .backend_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppCoreError::BadRequest("backend_id is required when model_id is not provided".into())
        })?;
    let model_path = command
        .model_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppCoreError::BadRequest("model_path is required when model_id is not provided".into())
        })?
        .to_owned();
    let backend_id: RuntimeBackendId = backend_id
        .parse()
        .map_err(|_| AppCoreError::BadRequest(format!("unknown backend: {backend_id}")))?;

    if model_packs::is_model_pack_path(&model_path) {
        let mut pack_target =
            model_packs::build_model_pack_load_target(std::path::Path::new(&model_path))?;
        pack_target.candidates.retain(|candidate| candidate.backend_id == backend_id);
        if pack_target.candidates.is_empty() {
            return Err(AppCoreError::BadRequest(format!(
                "model pack has no candidate for requested backend '{}'",
                backend_id
            )));
        }
        sync_pack_target_primary_from_candidates(&mut pack_target);
        return Ok(ResolvedModelLoadTarget {
            model_id: None,
            candidates: resolved_candidates_from_pack_target(pack_target),
            persist_selected_engine_id: false,
        });
    }

    Ok(ResolvedModelLoadTarget {
        model_id: None,
        candidates: vec![ResolvedModelLoadCandidate {
            backend_id,
            model_path,
            pack_load_defaults: None,
        }],
        persist_selected_engine_id: false,
    })
}

async fn build_catalog_model_pack_load_target(
    state: &ModelState,
    model: &UnifiedModel,
    model_path: &str,
) -> Result<Option<model_packs::ModelPackLoadTarget>, AppCoreError> {
    let Some(pack_path) =
        catalog_model_pack_path(state.config().model_config_dir.as_path(), model, model_path)
    else {
        return Ok(None);
    };

    build_selected_model_pack_load_target(state, &model.id, &pack_path).await.map(Some)
}

fn resolved_candidates_from_pack_target(
    target: model_packs::ModelPackLoadTarget,
) -> Vec<ResolvedModelLoadCandidate> {
    target
        .candidates
        .into_iter()
        .map(|candidate| ResolvedModelLoadCandidate {
            backend_id: candidate.backend_id,
            model_path: candidate.model_path,
            pack_load_defaults: Some(candidate.load_defaults),
        })
        .collect()
}

fn sync_pack_target_primary_from_candidates(target: &mut model_packs::ModelPackLoadTarget) {
    if let Some(primary) = target.candidates.first().cloned() {
        target.backend_id = primary.backend_id;
        target.model_path = primary.model_path;
        target.load_defaults = primary.load_defaults;
    }
}

pub(super) fn catalog_model_pack_path(
    model_config_dir: &Path,
    model: &UnifiedModel,
    model_path: &str,
) -> Option<PathBuf> {
    if model_packs::is_model_pack_path(model_path) {
        return Some(PathBuf::from(model_path));
    }

    let pack_path = model_packs::model_pack_file_path(model_config_dir, &model.id);
    pack_path.exists().then_some(pack_path)
}

async fn build_selected_model_pack_load_target(
    state: &ModelState,
    model_id: &str,
    pack_path: &Path,
) -> Result<model_packs::ModelPackLoadTarget, AppCoreError> {
    let pack = model_packs::open_model_pack(pack_path)?;
    let resolved = pack.resolve().map_err(|error| {
        AppCoreError::BadRequest(format!(
            "failed to resolve model pack '{}': {error}",
            pack_path.display()
        ))
    })?;
    let persisted = pack::read_model_download_state_from_db(state, model_id)
        .await?
        .or(model_packs::read_persisted_model_config_from_pack(pack_path)?);
    let state_record = state.store().get_model_config_state(model_id).await?;
    let explicit_selection = if let Some(record) = state_record.as_ref() {
        crate::domain::models::ModelPackSelection {
            preset_id: catalog::normalize_optional_text(record.selected_preset_id.clone()),
            variant_id: catalog::normalize_optional_text(record.selected_variant_id.clone()),
        }
    } else {
        crate::domain::models::ModelPackSelection::default()
    };
    let (effective_selection, selected_preset, _) =
        pack::resolve_effective_model_pack_selection(&resolved, &explicit_selection)?;

    let mut bridge = resolved.compile_runtime_bridge(&selected_preset).map_err(|error| {
        AppCoreError::BadRequest(format!(
            "failed to compile selected pack preset for load target: {error}"
        ))
    })?;
    pack::apply_materialized_source_to_bridge(
        &mut bridge,
        persisted.as_ref(),
        selected_preset.variant.effective_sources.first(),
    );
    let load_overrides = pack::parse_overrides_map(
        state_record.as_ref().and_then(|record| record.load_overrides.as_deref()),
    );
    pack::apply_user_load_overrides_to_bridge(&mut bridge, load_overrides.as_ref());
    let preset_id = effective_selection
        .preset_id
        .clone()
        .unwrap_or_else(|| selected_preset.document.id.clone());
    let mut target =
        model_packs::model_pack_load_target_from_bridge(pack_path, &preset_id, bridge)?;
    if let Some(selected_engine_id) = state_record
        .as_ref()
        .and_then(|record| catalog::normalize_optional_text(record.selected_engine_id.clone()))
        && let Some(position) = target
            .candidates
            .iter()
            .position(|candidate| candidate.backend_id.canonical_id() == selected_engine_id)
    {
        target.candidates.swap(0, position);
        sync_pack_target_primary_from_candidates(&mut target);
    }

    Ok(target)
}

async fn resolve_unload_backend(
    state: &ModelState,
    command: &ModelLoadCommand,
) -> Result<RuntimeBackendId, AppCoreError> {
    if let Some(model_id) =
        command.model_id.as_deref().map(str::trim).filter(|value| !value.is_empty())
    {
        let model = resolve_local_catalog_model(state, model_id).await?;
        let backend_id = resolve_model_selected_engine(state, &model)
            .await
            .or_else(|| model.backend_id.map(Into::into))
            .ok_or_else(|| {
                AppCoreError::BadRequest(format!(
                    "model '{}' is local but is missing backend_id",
                    model.id
                ))
            })?;
        ensure_runtime_backend_available(state, backend_id)?;
        return Ok(backend_id);
    }

    let backend_id = command
        .backend_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppCoreError::BadRequest("backend_id is required when model_id is not provided".into())
        })?;
    let backend_id: RuntimeBackendId = backend_id
        .parse()
        .map_err(|_| AppCoreError::BadRequest(format!("unknown backend: {backend_id}")))?;
    ensure_runtime_backend_available(state, backend_id)?;
    Ok(backend_id)
}

async fn resolve_model_selected_engine(
    state: &ModelState,
    model: &UnifiedModel,
) -> Option<RuntimeBackendId> {
    resolve_model_selected_engine_from_store(state.store(), model).await.ok().flatten()
}

async fn resolve_model_selected_engine_from_store(
    store: &std::sync::Arc<crate::infra::db::AnyStore>,
    model: &UnifiedModel,
) -> Result<Option<RuntimeBackendId>, AppCoreError> {
    let Some(record) = store.get_model_config_state(&model.id).await? else {
        return Ok(None);
    };
    let Some(engine_id) = catalog::normalize_optional_text(record.selected_engine_id)
        .and_then(|value| value.parse::<RuntimeBackendId>().ok())
    else {
        return Ok(None);
    };
    Ok(Some(engine_id))
}

async fn resolve_local_catalog_model(
    state: &ModelState,
    model_id: &str,
) -> Result<UnifiedModel, AppCoreError> {
    let record = state
        .store()
        .get_model(model_id)
        .await?
        .ok_or_else(|| AppCoreError::NotFound(format!("model {model_id} not found")))?;
    let model: UnifiedModel =
        record.try_into().map_err(|error: String| AppCoreError::Internal(error))?;
    resolve_local_backend_from_model(&model)?;
    Ok(model)
}

/// Best-effort lookup of a model's runtime sampling presets by id (works for
/// local and cloud models). Returns `None` when the model is absent or carries
/// no presets — callers fall back to request params + built-in effort presets.
pub(crate) async fn runtime_presets_for(
    state: &ModelState,
    model_id: &str,
) -> Option<crate::domain::models::RuntimePresets> {
    let record = state.store().get_model(model_id).await.ok().flatten()?;
    let model: UnifiedModel = record.try_into().ok()?;
    model.runtime_presets
}

pub(super) fn resolve_local_backend_from_model(
    model: &UnifiedModel,
) -> Result<RuntimeBackendId, AppCoreError> {
    if model.kind != UnifiedModelKind::Local {
        return Err(AppCoreError::BadRequest(format!(
            "model '{}' is '{}' and cannot be managed with local runtime lifecycle endpoints",
            model.id,
            model.kind.as_str()
        )));
    }

    let backend_id = model.backend_id.ok_or_else(|| {
        AppCoreError::BadRequest(format!("model '{}' is local but is missing backend_id", model.id))
    })?;

    Ok(backend_id.into())
}

fn resolve_local_model_path(model: &UnifiedModel) -> Result<String, AppCoreError> {
    model
        .spec
        .local_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            AppCoreError::BadRequest(format!(
                "model '{}' has no local_path yet; download it before loading",
                model.id
            ))
        })
}
