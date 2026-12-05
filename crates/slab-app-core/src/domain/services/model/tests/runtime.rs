use chrono::Utc;
use slab_types::{RuntimeBackendId, RuntimeBackendLoadSpec};
use std::path::{Path, PathBuf};

use crate::domain::models::{
    ManagedModelBackendId, ModelLoadCommand, ModelSpec, UnifiedModel, UnifiedModelKind,
    UnifiedModelStatus,
};
use crate::error::{AppCoreError, AppCoreErrorData};
use crate::infra::model_packs;
use crate::test_support::{RecordingRuntimeGateway, TestAppCore, ready_local_llama_command};

use super::super::runtime::*;

fn load_command(model_id: &str) -> ModelLoadCommand {
    ModelLoadCommand {
        model_id: Some(model_id.to_owned()),
        backend_id: None,
        model_path: None,
        num_workers: None,
    }
}

fn local_llama_model(id: &str, local_path: &str) -> UnifiedModel {
    UnifiedModel {
        id: id.to_owned(),
        display_name: id.to_owned(),
        kind: UnifiedModelKind::Local,
        backend_id: Some(ManagedModelBackendId::GgmlLlama),
        capabilities: Vec::new(),
        status: UnifiedModelStatus::Ready,
        spec: ModelSpec { local_path: Some(local_path.to_owned()), ..ModelSpec::default() },
        runtime_presets: None,
        materialized_artifacts: std::collections::BTreeMap::new(),
        selected_download_source: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

#[test]
fn catalog_model_pack_path_uses_imported_pack_for_downloaded_model_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let model = local_llama_model("Qwen3.5-9B", "C:/models/Qwen3.5-9B-Q8_0.gguf");
    let pack_path = model_packs::model_pack_file_path(dir.path(), &model.id);
    std::fs::write(&pack_path, []).expect("pack marker");

    assert_eq!(
        catalog_model_pack_path(dir.path(), &model, model.spec.local_path.as_deref().unwrap()),
        Some(pack_path)
    );
}

#[test]
fn catalog_model_pack_path_keeps_explicit_pack_path() {
    let model = local_llama_model("Qwen3.5-9B", "C:/models/Qwen3.5-9B.slab");

    assert_eq!(
        catalog_model_pack_path(
            Path::new("C:/other-models"),
            &model,
            model.spec.local_path.as_deref().unwrap()
        ),
        Some(PathBuf::from("C:/models/Qwen3.5-9B.slab"))
    );
}

#[tokio::test]
async fn model_runtime_loads_catalog_llama_by_model_id() {
    let app = TestAppCore::new().await;
    let model_path = app.write_model_file("runtime-ready.gguf");
    let model = app
        .model
        .create_model(ready_local_llama_command("runtime-load", &model_path))
        .await
        .expect("create runtime model");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);

    let status = app
        .model
        .load_model(ModelLoadCommand {
            model_id: Some(model.id.clone()),
            backend_id: None,
            model_path: None,
            num_workers: Some(2),
        })
        .await
        .expect("load catalog model");

    assert_eq!(status.backend, RuntimeBackendId::GgmlLlama.to_string());
    assert_eq!(status.status, "ready");
    let loads = app.runtime.loads();
    assert_eq!(loads.len(), 1);
    match &loads[0] {
        RuntimeBackendLoadSpec::GgmlLlama(config) => {
            assert_eq!(config.model_path, model_path);
            assert_eq!(config.num_workers, 2);
            assert!(config.chat_template.is_none());
            assert!(config.gbnf.is_none());
            // The scheduler's sizing tunables ride the spec so the engine
            // resolves `auto` with host policy.
            assert_eq!(config.vram_buffer_bytes, Some(2 * 1024 * 1024 * 1024));
            assert_eq!(config.auto_context_quantum, Some(512));
            assert_eq!(config.auto_context_fallback, Some(8192));
        }
        other => panic!("unexpected load spec: {other:?}"),
    }
}

#[tokio::test]
async fn model_runtime_state_tracks_loaded_and_active_catalog_model() {
    let app = TestAppCore::new().await;
    let model_path = app.write_model_file("runtime-state.gguf");
    let model = app
        .model
        .create_model(ready_local_llama_command("runtime-state", &model_path))
        .await
        .expect("create runtime model");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);

    let initial = app.model.runtime_state_for_model(&model).await.expect("runtime state");
    assert_eq!(initial.backend_id, RuntimeBackendId::GgmlLlama);
    assert!(!initial.loaded);
    assert!(!initial.active);
    assert_eq!(initial.active_refs, 0);

    app.model
        .load_model(ModelLoadCommand {
            model_id: Some(model.id.clone()),
            backend_id: None,
            model_path: None,
            num_workers: None,
        })
        .await
        .expect("load catalog model");

    let loaded = app.model.runtime_state_for_model(&model).await.expect("runtime state");
    assert!(loaded.loaded);
    assert!(!loaded.active);
    assert_eq!(loaded.active_refs, 0);

    let _guard = app.auto_unload.acquire(RuntimeBackendId::GgmlLlama).await;
    let active = app.model.runtime_state_for_model(&model).await.expect("runtime state");
    assert!(active.loaded);
    assert!(active.active);
    assert_eq!(active.active_refs, 1);
}

#[tokio::test]
async fn model_runtime_loads_catalog_candle_llama_by_model_id() {
    let app = TestAppCore::new().await;
    let model_path = app.write_model_file("runtime-ready-candle.gguf");
    let mut command = ready_local_llama_command("runtime-load-candle", &model_path);
    command.backend_id = Some(ManagedModelBackendId::CandleLlama);
    let model = app.model.create_model(command).await.expect("create candle runtime model");
    app.runtime.allow_backend(RuntimeBackendId::CandleLlama);

    let status = app
        .model
        .load_model(ModelLoadCommand {
            model_id: Some(model.id.clone()),
            backend_id: None,
            model_path: None,
            num_workers: None,
        })
        .await
        .expect("load candle catalog model");

    assert_eq!(status.backend, RuntimeBackendId::CandleLlama.to_string());
    assert_eq!(status.status, "ready");
    let loads = app.runtime.loads();
    assert_eq!(loads.len(), 1);
    match &loads[0] {
        RuntimeBackendLoadSpec::CandleLlama(config) => {
            assert_eq!(config.model_path, model_path);
            assert!(config.tokenizer_path.is_none());
            assert!(config.device.is_none());
        }
        other => panic!("unexpected load spec: {other:?}"),
    }
}

#[tokio::test]
async fn model_runtime_unavailable_backend_rejects_before_gateway_call() {
    let app = TestAppCore::new().await;
    let model_path = app.write_model_file("runtime-unavailable.gguf");
    let model = app
        .model
        .create_model(ready_local_llama_command("runtime-unavailable", &model_path))
        .await
        .expect("create runtime model");

    let error = app
        .model
        .load_model(ModelLoadCommand {
            model_id: Some(model.id),
            backend_id: None,
            model_path: None,
            num_workers: None,
        })
        .await
        .expect_err("unavailable backend should reject");

    let AppCoreError::RuntimeFailure { data, .. } = &error else {
        panic!("unexpected error: {error}");
    };
    let AppCoreErrorData::RuntimeFailure { detail, .. } = data.as_ref() else {
        panic!("unexpected error data: {data:?}");
    };
    assert_eq!(data.runtime_code(), Some("runtime_engine_exhausted"));
    assert_eq!(detail["model_id"], "runtime-unavailable");
    let attempts = detail["attempts"].as_array().expect("attempts array");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["engine"], RuntimeBackendId::GgmlLlama.to_string());
    assert!(
        attempts[0]["message"]
            .as_str()
            .expect("attempt message")
            .contains("gRPC endpoint is not configured")
    );
    assert!(app.runtime.loads().is_empty());
}

#[tokio::test]
async fn model_runtime_unloads_catalog_model_by_model_id() {
    let app = TestAppCore::new().await;
    let model_path = app.write_model_file("runtime-unload.gguf");
    let model = app
        .model
        .create_model(ready_local_llama_command("runtime-unload", &model_path))
        .await
        .expect("create runtime model");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);

    let status = app
        .model
        .unload_model(ModelLoadCommand {
            model_id: Some(model.id),
            backend_id: None,
            model_path: None,
            num_workers: None,
        })
        .await
        .expect("unload catalog model");

    assert_eq!(status.backend, RuntimeBackendId::GgmlLlama.to_string());
    assert_eq!(status.status, "unloaded");
    assert_eq!(app.runtime.unloads(), vec![RuntimeBackendId::GgmlLlama]);
}

#[tokio::test]
async fn model_runtime_rejects_manual_unload_while_inference_active() {
    let app = TestAppCore::new().await;
    let model_path = app.write_model_file("runtime-unload-busy.gguf");
    let model = app
        .model
        .create_model(ready_local_llama_command("runtime-unload-busy", &model_path))
        .await
        .expect("create runtime model");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);
    let _guard = app.auto_unload.acquire(RuntimeBackendId::GgmlLlama).await;

    let error = app
        .model
        .unload_model(ModelLoadCommand {
            model_id: Some(model.id),
            backend_id: None,
            model_path: None,
            num_workers: None,
        })
        .await
        .expect_err("active inference should block manual unload");

    assert!(
        matches!(&error, AppCoreError::Conflict(message) if message.contains("active inference")),
        "unexpected error: {error}"
    );
    assert!(app.runtime.unloads().is_empty());
}

/// RUN-05: the runtime replaces its engine on every load, so a load onto a
/// backend with requests in flight cuts their generation off. It is refused
/// the same way a manual unload is, and nothing is loaded over the running
/// requests.
#[tokio::test]
async fn model_runtime_rejects_load_and_switch_while_inference_active() {
    let app = TestAppCore::new().await;
    let x_path = app.write_model_file("busy-load-x.gguf");
    let y_path = app.write_model_file("busy-load-y.gguf");
    let x = app
        .model
        .create_model(ready_local_llama_command("busy-load-x", &x_path))
        .await
        .expect("create x");
    let y = app
        .model
        .create_model(ready_local_llama_command("busy-load-y", &y_path))
        .await
        .expect("create y");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);
    app.model.load_model(load_command(&x.id)).await.expect("load x");
    let _guard = app.auto_unload.acquire(RuntimeBackendId::GgmlLlama).await;

    let load = app
        .model
        .load_model(load_command(&y.id))
        .await
        .expect_err("a load onto a busy backend is refused");
    let switch = app
        .model
        .switch_model(load_command(&y.id))
        .await
        .expect_err("a switch onto a busy backend is refused");
    // The `turn/start` preload takes the same path.
    let (tx, _rx) = tokio::sync::mpsc::channel(4);
    let preload = app
        .model
        .ensure_model_loaded_with_progress(load_command(&y.id), tx)
        .await
        .expect_err("a preload onto a busy backend is refused");
    for error in [&load, &switch, &preload] {
        assert!(
            matches!(error, AppCoreError::Conflict(message)
                if message.contains("active inference") && message.contains("ggml.llama")),
            "unexpected error: {error}"
        );
    }

    assert_eq!(app.runtime.loads().len(), 1, "nothing was loaded over the running requests");
    assert!(
        app.model.runtime_state_for_model(&x).await.expect("runtime state").loaded,
        "x stays resident"
    );
}

/// FE-01: `turn/start` answers first and prepares the model afterwards, but
/// only when there is something to prepare — the decision has to match what
/// `ensure_model_loaded_with_progress` would do.
#[tokio::test]
async fn model_needs_preparation_only_while_a_local_model_is_not_resident() {
    use crate::test_support::cloud_chat_model_command;

    let app = TestAppCore::new().await;
    let model_path = app.write_model_file("needs-preparation.gguf");
    let model = app
        .model
        .create_model(ready_local_llama_command("needs-preparation", &model_path))
        .await
        .expect("create model");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);

    assert!(
        app.model.model_needs_preparation(&model.id).await.expect("preparation check"),
        "a local model that was never loaded has to be loaded"
    );
    app.model.load_model(load_command(&model.id)).await.expect("load model");
    assert!(
        !app.model.model_needs_preparation(&model.id).await.expect("preparation check"),
        "a resident model is ready"
    );
    app.auto_unload.notify_model_unloaded(RuntimeBackendId::GgmlLlama).await;
    assert!(
        app.model.model_needs_preparation(&model.id).await.expect("preparation check"),
        "an unloaded model has to be loaded again"
    );

    let cloud = app
        .model
        .create_model(cloud_chat_model_command("needs-preparation-cloud", "openai-main"))
        .await
        .expect("create cloud model");
    assert!(
        !app.model.model_needs_preparation(&cloud.id).await.expect("preparation check"),
        "a cloud model is never loaded locally"
    );
    assert!(matches!(
        app.model.model_needs_preparation("no-such-model").await,
        Err(AppCoreError::NotFound(_))
    ));
}

/// RUN-06: the runtime loads "unload old, then load new", so a failed switch
/// leaves its slot empty. The backend must stop claiming the previous model
/// is resident, and the next conversation must load it again through the
/// normal path instead of taking the "already loaded" fast path.
#[tokio::test]
async fn model_runtime_failed_switch_resets_backend_to_not_loaded() {
    let app = TestAppCore::new().await;
    let x_path = app.write_model_file("switch-x.gguf");
    let y_path = app.write_model_file("switch-y.gguf");
    let x = app
        .model
        .create_model(ready_local_llama_command("switch-x", &x_path))
        .await
        .expect("create x");
    let y = app
        .model
        .create_model(ready_local_llama_command("switch-y", &y_path))
        .await
        .expect("create y");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);

    app.model.load_model(load_command(&x.id)).await.expect("load x");
    assert!(
        app.model.runtime_state_for_model(&x).await.expect("runtime state").loaded,
        "x is resident before the switch"
    );

    app.runtime.set_scripted_load_error(RecordingRuntimeGateway::runtime_load_failed);
    app.model.switch_model(load_command(&y.id)).await.expect_err("switch to y must fail");

    let after = app.model.runtime_state_for_model(&x).await.expect("runtime state");
    assert!(!after.loaded, "the runtime slot is empty after the failed switch");

    let (tx, _rx) = tokio::sync::mpsc::channel(4);
    app.model
        .ensure_model_loaded_with_progress(load_command(&x.id), tx)
        .await
        .expect("the next conversation reloads x");
    assert_eq!(app.runtime.loads().len(), 3, "x, the failed y, then x again");
    assert!(
        app.model.runtime_state_for_model(&x).await.expect("runtime state").loaded,
        "x is resident again after the reload"
    );
}

/// RUN-06: once the slot is empty the runtime answers `ModelNotLoaded` to a
/// manual unload. That means "nothing was loaded", not a failure — the state
/// update still has to happen instead of being skipped by `?`.
#[tokio::test]
async fn model_runtime_manual_unload_treats_model_not_loaded_as_already_unloaded() {
    let app = TestAppCore::new().await;
    let x_path = app.write_model_file("unload-empty-slot.gguf");
    let x = app
        .model
        .create_model(ready_local_llama_command("unload-empty-slot", &x_path))
        .await
        .expect("create x");
    app.runtime.allow_backend(RuntimeBackendId::GgmlLlama);
    app.model.load_model(load_command(&x.id)).await.expect("load x");

    app.runtime.set_scripted_unload_error(RecordingRuntimeGateway::runtime_model_not_loaded);
    let status = app
        .model
        .unload_model(load_command(&x.id))
        .await
        .expect("unloading an empty slot is not an error");

    assert_eq!(status.status, "unloaded");
    assert_eq!(status.backend, RuntimeBackendId::GgmlLlama.to_string());
    assert!(
        !app.model.runtime_state_for_model(&x).await.expect("runtime state").loaded,
        "the manual unload still updates the state"
    );
    assert_eq!(app.runtime.unloads(), vec![RuntimeBackendId::GgmlLlama]);
}
