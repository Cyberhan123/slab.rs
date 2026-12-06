//! Typed request handlers — the "body" of each harness method.
//!
//! Each function takes the [`HarnessSession`] **by value** plus typed params
//! and returns a typed result (or `String` error). The host (see `host.rs`)
//! registers them into the `Router` as default typed handlers. Each handler
//! currently does cross-cutting work (binding resolution, fan-out establishment)
//! inline, preserving the prior behavior exactly.

use chrono::Utc;
use slab_agent::port::ThreadListFilter;
use slab_agent::protocol::{Thread, Turn, TurnCompletedParams};
use slab_app_core::domain::models::ModelLoadCommand;
use slab_app_core::domain::services::ModelLoadProgress;
use slab_cloud_provider::default_models_for_provider;
use slab_proto::harness::messages::{
    ApprovalPolicy, ApprovalResolveParams, ApprovalResolveResult, QuestionnaireResolveParams,
    QuestionnaireResolveResult, SandboxPolicy, ShutdownParams, ShutdownResult, ThreadArchiveParams,
    ThreadArchiveResult, ThreadCompactStartParams, ThreadCompactStartResult, ThreadForkParams,
    ThreadForkResult, ThreadListParams, ThreadListResult, ThreadResumeParams, ThreadResumeResult,
    ThreadRollbackParams, ThreadRollbackResult, ThreadStartParams, ThreadStartResult,
    TurnInterruptParams, TurnInterruptResult, TurnStartParams, TurnStartResult,
    WorkspaceMigrateParams, WorkspaceMigrateResult,
};
use slab_proto::harness::method;
use slab_proto::harness::notification::ErrorParams;
use slab_proto::harness::{
    CommandInfo, CommandKind as ProtoCommandKind, CommandListParams, CommandListResult,
    CommandSource as ProtoCommandSource, ModelInfo, ModelListParams, ModelListResult,
    ModelLoadCompletedParams, ModelLoadDeltaParams, ModelLoadError, ModelLoadPhase, SkillInfo,
    SkillSource as ProtoSkillSource, SkillsListParams, SkillsListResult,
};
use tokio::sync::mpsc;

use super::session::{HarnessSession, TurnPreparationSkip};
use super::transform::Established;
use super::{
    build_user_message_from_input, chat_reasoning_effort_from_proto, messages_from_input,
    model_info_from_local, model_info_from_spec, scan_known_skills, thread_from_snapshot,
    thread_from_snapshot_with_id, thread_from_timeline,
};
use crate::api::v1::agent::schema::AgentConfigInput;

pub(crate) async fn thread_start(
    session: HarnessSession,
    params: ThreadStartParams,
) -> Result<ThreadStartResult, String> {
    let thread_id = session.mint_thread_id();
    let model_provider =
        params.model_provider.clone().or_else(|| params.model.clone()).unwrap_or_default();
    session.bind_empty(&thread_id);

    let cwd =
        params.cwd.as_ref().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    let thread = Thread {
        id: thread_id.clone(),
        preview: String::new(),
        model_provider: model_provider.clone(),
        created_at: Utc::now().timestamp_millis(),
        cwd: (!cwd.is_empty()).then_some(cwd.clone()),
        ..Default::default()
    };
    Ok(ThreadStartResult {
        thread,
        model: params.model.clone().unwrap_or_default(),
        model_provider,
        cwd,
        approval_policy: params.approval_policy.unwrap_or(ApprovalPolicy::OnRequest),
        sandbox: SandboxPolicy::default(),
        reasoning_effort: None,
    })
}

pub(crate) async fn turn_start(
    session: HarnessSession,
    params: TurnStartParams,
) -> Result<TurnStartResult, String> {
    // A model that still has to be downloaded or loaded must not hold this
    // reply: clients time every harness request out long before a load ends.
    // Answer first, prepare the model in the background (`model/load/*` as
    // before), then start the turn — see `prepare_turn_model_then_start`.
    if turn_model_needs_preparation(&session, &params).await? {
        session.begin_turn_preparation(&params.thread_id).await;
        tokio::spawn(prepare_turn_model_then_start(session.clone(), params.clone()));
        return Ok(TurnStartResult {
            turn: Turn {
                id: "0".to_owned(),
                items: vec![],
                status: "queued".to_owned(),
                error: None,
            },
            // Whether the thread is mid-run (steering) is only known once the
            // turn starts.
            queued: None,
            // A fresh session's thread only gets its real id when the turn
            // starts.
            real_thread_id: session.existing_real(&params.thread_id),
        });
    }

    // Server-driven model load: the selected local model is already resident
    // here (announced through `model/load/completed`), so this returns at
    // once. Models selected implicitly (no `params.model`) skip it — the agent
    // picks a default/cloud model itself.
    ensure_turn_model_loaded(&session, &params).await?;
    start_turn(session, params).await
}

/// Whether the turn's model still has to be downloaded or loaded before the
/// turn can run. False with no explicit model (the agent picks one itself)
/// and in the scripted e2e stack, which never consults the runtime.
async fn turn_model_needs_preparation(
    session: &HarnessSession,
    params: &TurnStartParams,
) -> Result<bool, String> {
    #[cfg(any(test, debug_assertions))]
    {
        if slab_app_core::infra::agent::adapter::e2e_mode_enabled() {
            return Ok(false);
        }
    }

    let Some(model_id) = params.model.as_deref().map(str::trim).filter(|id| !id.is_empty()) else {
        return Ok(false);
    };
    session
        .state()
        .services
        .model
        .model_needs_preparation(model_id)
        .await
        .map_err(|e| e.to_string())
}

/// Runs once `turn_start` has answered for a turn whose model was not ready.
/// The model is prepared with the usual `model/load/*` notifications; a load
/// failure ends here — no turn is created and nothing is persisted. Once the
/// model is ready the turn starts, unless it was interrupted or the client
/// went away in the meantime.
async fn prepare_turn_model_then_start(session: HarnessSession, params: TurnStartParams) {
    let harness_thread_id = params.thread_id.clone();
    if ensure_turn_model_loaded(&session, &params).await.is_err() {
        session.abandon_turn_preparation(&harness_thread_id).await;
        return;
    }

    let started = session
        .finish_turn_preparation(&harness_thread_id, || start_turn(session.clone(), params.clone()))
        .await;
    match started {
        Ok(Ok(_)) => {}
        Ok(Err(message)) => {
            // The turn was announced to the client, so a failure this late is
            // reported instead of returned.
            session.notifier().notify(
                method::ERROR,
                &ErrorParams {
                    thread_id: Some(harness_thread_id),
                    turn_id: None,
                    item_id: None,
                    code: "turn_start_failed".to_owned(),
                    message,
                    data: None,
                },
            );
        }
        Err(TurnPreparationSkip::ClientGone) => {}
        Err(TurnPreparationSkip::Interrupted) => {
            // The turn never started, but the client was told it was queued:
            // give it a terminal event so it does not wait on it forever.
            session.notifier().notify(
                method::TURN_COMPLETED,
                &TurnCompletedParams {
                    thread_id: harness_thread_id,
                    turn: Turn {
                        id: "0".to_owned(),
                        items: vec![],
                        status: "interrupted".to_owned(),
                        error: None,
                    },
                    usage: None,
                    reason: Some("interrupted".to_owned()),
                },
            );
        }
    }
}

/// Start the turn: everything `turn/start` does once its model is usable.
async fn start_turn(
    session: HarnessSession,
    params: TurnStartParams,
) -> Result<TurnStartResult, String> {
    // Resolve a built-in agent override (e.g. `plan`) for this turn. When set,
    // the turn runs as that agent — read-only tool denylist + agent system
    // prompt. Re-applied every turn below so the thread does not stick as a
    // non-default agent after a plan is approved.
    let agent_def = session.service().resolve_agent_definition(params.agent_type.as_deref());

    // Per-run LLM-iteration budget from settings. Re-applied on every turn so
    // legacy threads persisted with the old default (`10`) are upgraded on
    // their next user message; `resume_thread` re-reads `config_json` each
    // turn, making the persisted config the chokepoint.
    let max_turns = session.state().context.pmid.config().agent.runtime.limits.clamped().max_turns;

    // Global-session fallback: with no workspace open, root the thread's file
    // tools at the session's artifacts dir (`chat_sessions.state_path`)
    // instead of letting the rootless registration degrade relative paths to
    // the process cwd.
    let session_workspace = if session.state().workspace_root().is_none() {
        session.state().services.session.global_session_dir(session.session_id()).await
    } else {
        None
    };

    let mut queued = false;
    match session.existing_real(&params.thread_id) {
        Some(real_id) => {
            // Re-apply (or clear) the agent override on the persisted config so
            // the resumed turn picks it up.
            session
                .service()
                .apply_agent_override(&real_id, agent_def.as_ref())
                .await
                .map_err(|e| e.to_string())?;
            // Re-apply (or clear) the per-turn reasoning-effort override on the
            // persisted config BEFORE the turn starts — `resume_thread` re-reads
            // `config_json` for every turn, so this is what actually reaches the
            // LLM request. `None` clears a previous override (no sticky state).
            session
                .service()
                .set_thread_reasoning_effort(
                    &real_id,
                    params.effort.map(chat_reasoning_effort_from_proto),
                )
                .await
                .map_err(|e| e.to_string())?;
            session
                .service()
                .set_thread_max_turns(&real_id, max_turns)
                .await
                .map_err(|e| e.to_string())?;
            // Re-apply the global-session root every turn: resumes re-read the
            // persisted config, so this both carries it into the next run and
            // self-heals threads created before the session dir was recorded.
            session
                .service()
                .set_thread_workspace_root(&real_id, session_workspace.clone())
                .await
                .map_err(|e| e.to_string())?;
            let known_skills = scan_known_skills(session.state().workspace_root().as_deref());
            // Structured input carries image parts (VLM) through to
            // `send_input_message`; empty input is a silent no-op, mirroring the
            // prior `join_user_text` → `send_input` text path.
            if let Some(message) = build_user_message_from_input(&params.input, &known_skills) {
                queued = session
                    .service()
                    .send_input_message(&real_id, message)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }
        None => {
            // First turn materializes the slab thread (create + run).
            let known_skills = scan_known_skills(session.state().workspace_root().as_deref());
            let mut config: slab_agent::AgentConfig = AgentConfigInput {
                model: params.model.clone(),
                max_turns: Some(max_turns),
                ..Default::default()
            }
            .into();
            // Seed the global-session root directly into the fresh config —
            // it persists with the thread and every later resume re-reads it.
            config.workspace_root = session_workspace.clone();
            if let Some(def) = &agent_def {
                config.agent_type = Some(def.agent_type.clone());
                config.system_prompt = Some(def.system_prompt.clone());
            }
            // First turn: seed the config with the requested effort directly
            // (post-into assignment — `AgentConfigInput` carries no effort field
            // from this path).
            config.reasoning_effort = params.effort.map(chat_reasoning_effort_from_proto);
            let messages = messages_from_input(&params.input, &known_skills);
            let real_id = session
                .service()
                .spawn(session.session_id().to_owned(), config, messages)
                .await
                .map_err(|e| e.to_string())?;
            session.bind(&params.thread_id, real_id.clone());
            // ⚠️ Only the first turn establishes a fan-out task; subsequent
            // turns reuse it (a second task would double-deliver every event).
            session.spawn_event_fanout(real_id, params.thread_id.clone(), 0);
        }
    }

    // Apply the per-session permission mode (if any) to the real thread id.
    // Logged because a mode that never arrives here is invisible everywhere
    // downstream (the engine falls back to the thread's previous mode).
    if let Some(mode) = params.permission_mode {
        let real_id = session.real_id_for(&params.thread_id);
        let runtime_mode =
            slab_app_core::infra::agent::exec_policy::permission_mode_from_proto(mode);
        tracing::info!(
            harness_thread_id = %params.thread_id,
            real_thread_id = %real_id,
            mode = ?runtime_mode,
            "turn/start applying permission mode"
        );
        session.service().set_thread_mode(&real_id, runtime_mode).await;
    }

    // Reviewer config for the "approve for me" mode (per-thread, re-applied
    // every turn like the permission mode; `None` clears). The reviewer's own
    // mode gate makes this inert outside `approve_for_me`.
    {
        let real_id = session.real_id_for(&params.thread_id);
        let approval_model =
            params.approval_model.as_deref().map(str::trim).filter(|value| !value.is_empty());
        if approval_model.is_some() || params.approval_prompt.is_some() {
            tracing::info!(
                harness_thread_id = %params.thread_id,
                real_thread_id = %real_id,
                approval_model = ?approval_model,
                "turn/start applying approval review config"
            );
        }
        session
            .service()
            .set_thread_approval_review(
                &real_id,
                approval_model,
                params.approval_prompt.as_deref().map(str::trim).filter(|value| !value.is_empty()),
            )
            .await;
    }

    Ok(TurnStartResult {
        turn: Turn {
            id: "0".to_owned(),
            items: vec![],
            status: if queued { "queued".to_owned() } else { "inProgress".to_owned() },
            error: None,
        },
        queued: queued.then_some(true),
        // Both branches above hold the real id (existing binding or the fresh
        // spawn) — expose it so clients can surface the rollout/trace view
        // without waiting for a resume.
        real_thread_id: Some(session.real_id_for(&params.thread_id)),
    })
}

/// Ensure the turn's selected model is downloaded + loaded, streaming
/// `model/load/delta`/`model/load/completed` notifications. Returns `Ok(())` if
/// the turn may proceed, or `Err(message)` if the load failed (the turn must not
/// start). No-op when no explicit model is selected.
async fn ensure_turn_model_loaded(
    session: &HarnessSession,
    params: &TurnStartParams,
) -> Result<(), String> {
    // Scripted e2e stack: the LlmPort short-circuits before any runtime model
    // is consulted, so skip the load gate entirely (the client-sent model id
    // is accepted as-is).
    #[cfg(any(test, debug_assertions))]
    {
        if slab_app_core::infra::agent::adapter::e2e_mode_enabled() {
            return Ok(());
        }
    }

    let Some(model_id) = params.model.as_deref().map(str::trim).filter(|id| !id.is_empty()) else {
        return Ok(());
    };
    let thread_id = params.thread_id.clone();
    let model_service = session.state().services.model.clone();
    let command = ModelLoadCommand {
        model_id: Some(model_id.to_owned()),
        backend_id: None,
        model_path: None,
        num_workers: None,
    };

    let (tx, mut rx) = mpsc::channel::<ModelLoadProgress>(64);
    // Run the load in a detached task that owns the sender; drain progress from
    // this task so notifications stream while the load is in flight.
    let load =
        tokio::spawn(
            async move { model_service.ensure_model_loaded_with_progress(command, tx).await },
        );

    let notifier = session.notifier().clone();
    while let Some(progress) = rx.recv().await {
        let delta = match progress {
            ModelLoadProgress::Download { downloaded_bytes, total_bytes } => ModelLoadDeltaParams {
                thread_id: thread_id.clone(),
                model_id: Some(model_id.to_owned()),
                phase: ModelLoadPhase::Downloading,
                downloaded_bytes: Some(downloaded_bytes),
                total_bytes,
                message: None,
            },
            ModelLoadProgress::LoadPhase => ModelLoadDeltaParams {
                thread_id: thread_id.clone(),
                model_id: Some(model_id.to_owned()),
                phase: ModelLoadPhase::Loading,
                downloaded_bytes: None,
                total_bytes: None,
                message: None,
            },
        };
        notifier.notify(method::MODEL_LOAD_DELTA, &delta);
    }

    // Sender dropped → the load finished. Recover the terminal result.
    let result = load.await.map_err(|join_error| join_error.to_string())?;
    match result {
        Ok(status) => {
            notifier.notify(
                method::MODEL_LOAD_COMPLETED,
                &ModelLoadCompletedParams {
                    thread_id,
                    model_id: model_id.to_owned(),
                    backend: Some(status.backend.clone()),
                    status: "ready".to_owned(),
                    context_length: status.context_length,
                    training_context_length: status.training_context_length,
                    error: None,
                },
            );
            Ok(())
        }
        Err(error) => {
            let message = error.to_string();
            notifier.notify(
                method::MODEL_LOAD_COMPLETED,
                &ModelLoadCompletedParams {
                    thread_id,
                    model_id: model_id.to_owned(),
                    backend: None,
                    status: "error".to_owned(),
                    context_length: None,
                    training_context_length: None,
                    error: Some(ModelLoadError {
                        code: "load_failed".to_owned(),
                        message: message.clone(),
                    }),
                },
            );
            Err(message)
        }
    }
}

/// `turn/interrupt`. A turn that answered before its model was ready has no
/// thread to stop yet: the request is remembered for its follow-up task, which
/// then does not start the turn.
pub(crate) async fn turn_interrupt(
    session: HarnessSession,
    params: TurnInterruptParams,
) -> Result<TurnInterruptResult, String> {
    let preparing = session.request_turn_interrupt(&params.thread_id).await;
    if preparing && session.existing_real(&params.thread_id).is_none() {
        return Ok(TurnInterruptResult { status: Some("interrupting".to_owned()) });
    }
    let real_id = session.real_id_for(&params.thread_id);
    session.service().interrupt(&real_id).await.map_err(|e| e.to_string())?;
    Ok(TurnInterruptResult { status: Some("interrupting".to_owned()) })
}

pub(crate) async fn approval_resolve(
    session: HarnessSession,
    real_id: String,
    params: ApprovalResolveParams,
) -> Result<ApprovalResolveResult, String> {
    let scope = slab_app_core::infra::agent::exec_policy::approval_scope_from_proto(
        params.scope.unwrap_or(slab_proto::harness::ApprovalScope::RunOnce),
    );
    let delivered =
        session.service().approve_call(&real_id, &params.item_id, params.approved, scope);
    Ok(ApprovalResolveResult { delivered: Some(delivered), status: None })
}

/// `questionnaire/resolve` — deliver the user's answers to a pending
/// `questionnaire` tool call. Same shape as `approval/resolve`: the params'
/// harness `thread_id` resolves to the real thread id via `thread_op`, and the
/// service-side ownership check refuses cross-thread delivery.
pub(crate) async fn questionnaire_resolve(
    session: HarnessSession,
    real_id: String,
    params: QuestionnaireResolveParams,
) -> Result<QuestionnaireResolveResult, String> {
    let delivered =
        session.service().resolve_questionnaire(&real_id, &params.item_id, &params.answers);
    Ok(QuestionnaireResolveResult { delivered: Some(delivered), status: None })
}

pub(crate) async fn shutdown(
    session: HarnessSession,
    real_id: String,
    params: ShutdownParams,
) -> Result<ShutdownResult, String> {
    let _ = &params;
    session.service().shutdown(&real_id).await.map_err(|e| e.to_string())?;
    Ok(ShutdownResult { status: Some("shutdown".to_owned()) })
}

pub(crate) async fn thread_list(
    session: HarnessSession,
    params: ThreadListParams,
) -> Result<ThreadListResult, String> {
    let filter = ThreadListFilter {
        limit: params.limit,
        before_updated_at: params.cursor.clone(),
        // Archived threads (soft-deleted via `thread/archive`) are hidden from
        // the default list. Callers opt in via `include_archived`.
        include_archived: false,
    };
    let snapshots = session
        .service()
        .list_session_threads_filtered(session.session_id(), &filter)
        .await
        .map_err(|e| e.to_string())?;
    let next_cursor = match (params.limit, snapshots.last()) {
        (Some(limit), Some(last)) if (snapshots.len() as u32) >= limit => {
            Some(last.updated_at.clone())
        }
        _ => None,
    };
    let data: Vec<Thread> = snapshots.iter().map(thread_from_snapshot).collect();
    Ok(ThreadListResult { data, next_cursor })
}

pub(crate) async fn model_list(
    session: HarnessSession,
    params: ModelListParams,
) -> Result<ModelListResult, String> {
    // Cloud entries come from the curated catalog of *configured* providers;
    // local entries come from the model catalog with derived effort support.
    // Local models answer to the pseudo provider id "local" for filtering,
    // mirroring the per-cloud-provider filter below.
    let providers = &session.state().context.pmid.config().chat.providers;
    let include_local =
        params.model_providers.as_ref().is_none_or(|ids| ids.iter().any(|id| id == "local"));
    let mut data: Vec<ModelInfo> = providers
        .iter()
        .filter(|provider| match params.model_providers.as_ref() {
            Some(ids) => ids.iter().any(|id| id == &provider.id),
            None => true,
        })
        .flat_map(|provider| {
            let provider_id = provider.id.clone();
            default_models_for_provider(provider)
                .into_iter()
                .map(move |spec| model_info_from_spec(&provider_id, &spec))
        })
        .collect();

    if include_local {
        let local = session
            .state()
            .services
            .model
            .list_local_chat_models_for_harness()
            .await
            .map_err(|error| error.to_string())?;
        data.extend(local.into_iter().map(model_info_from_local));
    }

    Ok(ModelListResult { data, next_cursor: None })
}

pub(crate) async fn skills_list(
    session: HarnessSession,
    _params: SkillsListParams,
) -> Result<SkillsListResult, String> {
    let workspace_root = session.state().workspace_root();
    let app_home_skills_dir = slab_utils::app_home::skills_dir();
    let skills = slab_agent_context::skill_manager::scan_skills(
        workspace_root.as_deref(),
        &app_home_skills_dir,
    );
    let data = skills
        .into_iter()
        .map(|skill| SkillInfo {
            name: skill.name,
            description: skill.description,
            path: skill.path,
            source: match skill.source {
                slab_agent_context::skill_manager::SkillSource::Workspace => {
                    ProtoSkillSource::Workspace
                }
                slab_agent_context::skill_manager::SkillSource::Global => ProtoSkillSource::Global,
            },
        })
        .collect();
    Ok(SkillsListResult { data })
}

pub(crate) async fn command_list(
    session: HarnessSession,
    _params: CommandListParams,
) -> Result<CommandListResult, String> {
    let workspace_root = session.state().workspace_root();
    let app_home_skills_dir = slab_utils::app_home::skills_dir();
    let skills = slab_agent_context::skill_manager::scan_skills(
        workspace_root.as_deref(),
        &app_home_skills_dir,
    );
    let registry = slab_app_core::domain::commands::build_command_registry(&skills);
    let data = registry
        .list()
        .into_iter()
        .map(|spec| CommandInfo {
            name: spec.name.clone(),
            aliases: spec.aliases.clone(),
            description: spec.description.clone(),
            kind: match spec.kind {
                slab_app_core::domain::commands::CommandKind::Control => ProtoCommandKind::Control,
                slab_app_core::domain::commands::CommandKind::Prompt => ProtoCommandKind::Prompt,
            },
            source: match spec.source {
                slab_app_core::domain::commands::CommandSource::Builtin => {
                    ProtoCommandSource::Builtin
                }
                slab_app_core::domain::commands::CommandSource::Skill => ProtoCommandSource::Skill,
            },
            control_action: spec.control_action.clone(),
        })
        .collect();
    Ok(CommandListResult { data })
}

pub(crate) async fn thread_fork(
    session: HarnessSession,
    params: ThreadForkParams,
) -> Result<Established<ThreadForkResult>, String> {
    // `sandbox_override` is accepted but not applied (see thread/start).
    let real_parent = session.real_id_for(&params.thread_id);
    let snapshot = session
        .service()
        .fork_thread(&real_parent, params.model_override.clone())
        .await
        .map_err(|e| e.to_string())?;
    let harness_id = session.mint_thread_id();
    // `bind` + `spawn_event_fanout` run centrally in the establish_op adapter.
    Ok(Established {
        real_id: snapshot.id.clone(),
        harness_id: harness_id.clone(),
        result: ThreadForkResult { thread: thread_from_snapshot_with_id(&harness_id, &snapshot) },
        fanout_since: 0,
    })
}

pub(crate) async fn thread_rollback(
    session: HarnessSession,
    real_id: String,
    params: ThreadRollbackParams,
) -> Result<ThreadRollbackResult, String> {
    let to_turn_index: u32 = params
        .to_turn_id
        .parse()
        .map_err(|e| format!("invalid to_turn_id `{}`: {e}", params.to_turn_id))?;
    let snapshot = session
        .service()
        .rollback_thread(&real_id, to_turn_index)
        .await
        .map_err(|e| e.to_string())?;
    Ok(ThreadRollbackResult { thread: thread_from_snapshot(&snapshot) })
}

pub(crate) async fn thread_compact_start(
    session: HarnessSession,
    real_id: String,
    params: ThreadCompactStartParams,
) -> Result<ThreadCompactStartResult, String> {
    let (snapshot, removed_messages, output_tokens) = session
        .service()
        .compact_thread(&real_id, params.model_override)
        .await
        .map_err(|e| e.to_string())?;
    Ok(ThreadCompactStartResult {
        thread: thread_from_snapshot(&snapshot),
        removed_messages,
        output_tokens,
    })
}

pub(crate) async fn thread_archive(
    session: HarnessSession,
    real_id: String,
    params: ThreadArchiveParams,
) -> Result<ThreadArchiveResult, String> {
    let _ = &params;
    let snapshot = session.service().archive_thread(&real_id).await.map_err(|e| e.to_string())?;
    Ok(ThreadArchiveResult { thread: thread_from_snapshot(&snapshot) })
}

pub(crate) async fn thread_resume(
    session: HarnessSession,
    params: ThreadResumeParams,
) -> Result<Established<ThreadResumeResult>, String> {
    // Resolve the target thread: an explicit id wins; otherwise fall back to
    // the session's most-recent root thread.
    let (harness_id, snapshot) = match params.thread_id.as_deref() {
        Some(id) => {
            let real_id = session.real_id_for(id);
            let snapshot = session
                .service()
                .thread_snapshot(&real_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("thread not found: {id}"))?;
            (id.to_owned(), snapshot)
        }
        None => {
            let restored = session
                .service()
                .restore_session(session.session_id())
                .await
                .map_err(|e| e.to_string())?;
            let snapshot =
                restored.thread.ok_or_else(|| "no thread to resume for session".to_owned())?;
            // Reuse this connection's existing binding for the same real
            // thread when present: a repeated no-arg resume (e.g. a client
            // resync on a live socket) then returns the SAME harness id, so
            // clients do not misread the thread as switched. A fresh
            // connection (empty bindings) still mints a new id.
            (
                session
                    .harness_id_for_real(&snapshot.id)
                    .unwrap_or_else(|| session.mint_thread_id()),
                snapshot,
            )
        }
    };
    // `bind` + `spawn_event_fanout` are run centrally by the establish_op
    // adapter once we return the Established thread. The history projection
    // comes from the single interleaved rollout timeline (items + messages in
    // write order) — the bucket-merge over separate reads restamped every
    // message onto the last turn and misordered the restored history.
    let turn_states =
        session.service().list_turn_states(&snapshot.id).await.map_err(|e| e.to_string())?;
    let timeline =
        session.service().list_turn_timeline(&snapshot.id).await.map_err(|e| e.to_string())?;
    // Live catch-up for a RUNNING thread: the snapshot must be taken BEFORE
    // the adapter spawns the fan-out (the establish_op adapter subscribes at
    // `fanout_since` = the snapshot watermark, so snapshot + replay cover
    // every in-flight event exactly once).
    let (live, fanout_since) = session
        .service()
        .live_state(&snapshot.id)
        .map(|(state, watermark)| (Some(state), watermark))
        .unwrap_or((None, 0));
    Ok(Established {
        real_id: snapshot.id.clone(),
        harness_id: harness_id.clone(),
        fanout_since,
        result: ThreadResumeResult {
            thread: thread_from_timeline(&harness_id, &snapshot, &turn_states, &timeline),
            live,
            // Expose the binding target so clients can reach the rollout/trace
            // endpoints (they key on the real id, not the harness id).
            real_thread_id: Some(snapshot.id.clone()),
        },
    })
}

pub(crate) async fn workspace_migrate(
    session: HarnessSession,
    params: WorkspaceMigrateParams,
) -> Result<WorkspaceMigrateResult, String> {
    let config = &session.state().context.config;
    let workspace_root = params
        .workspace_root
        .or_else(|| {
            slab_app_core::domain::services::WorkspaceService::workspace_root_from_config(config)
        })
        .ok_or_else(|| "no active workspace to migrate".to_owned())?;
    let snapshot_dir = std::path::PathBuf::from(&config.session_state_dir);
    let outcome = session
        .service()
        .prepare_workspace_migration(&workspace_root, &snapshot_dir)
        .await
        .map_err(|e| e.to_string())?;
    Ok(WorkspaceMigrateResult {
        project_id: Some(outcome.project_id),
        suspended_count: outcome.suspended_count as u32,
    })
}
