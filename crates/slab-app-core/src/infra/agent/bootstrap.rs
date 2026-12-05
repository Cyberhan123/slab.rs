use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use slab_agent::{
    AgentControl, AgentRuntime, AgentThreadContext, PlanStorePort, ToolRouter, WorkspaceRef,
};
use slab_agent_tracing::{AgentTraceSink, BundleAgentTraceSink, NoopAgentTraceSink};
use slab_sandboxing::{
    SandboxEnvironment, SandboxPermissions, SandboxPlatformConfig, create_platform_driver,
};

use crate::context::AppContext;
use crate::domain::services::agent::AgentCore;
use crate::domain::services::{
    HarnessService, ImageService, ModelService, PluginService, ResponseService, WorkspaceLspService,
};
use crate::infra::db::AnyStore;

use super::event_hub::AgentEventHub;
use super::runtime::AgentRuntimeReloader;

pub(crate) struct AgentBootstrap {
    pub(crate) harness: HarnessService,
    pub(crate) response: ResponseService,
    pub(crate) runtime: AgentRuntimeReloader,
}

pub(crate) fn build_agent_bootstrap(ctx: &AppContext, store: Arc<AnyStore>) -> AgentBootstrap {
    let settings = ctx.pmid.config();
    // Compute the trace directory ONCE from `agent.debug`. The
    // trace sink + (future) trace bundle depend on `agent.debug` ALONE (no
    // longer on `telemetry.enabled`); OTel provider assembly is a separate
    // switch still gated by `telemetry.enabled` in the binary init. This dir is
    // also threaded into the rollout store so a root thread's SessionMeta carries
    // it as `trace_path` (rollout ↔ trace coordination).
    //
    // The decision goes through the pure `agent_trace_enabled` gate so the
    // independence contract (agent.debug alone, telemetry.enabled ignored) is
    // unit-tested — see `agent_trace_gate_is_independent_of_telemetry_enabled`.
    let trace_dir: Option<PathBuf> =
        if agent_trace_enabled(settings.agent.debug, settings.telemetry.enabled) {
            Some(agent_trace_log_dir(ctx))
        } else {
            None
        };
    // Rollout JSONL true source. One shared file store for the whole
    // process; one recorder per thread, files under the configured session
    // state dir (default `<app_home>/sessions`) in the date-partitioned layout
    // `YYYY/MM/DD/rollout-<ts>-<thread_id>.jsonl`. MUST come from the resolved
    // config — embedding it to app_home would ignore `--session-state-dir`
    // (e2e passes a per-run dir and asserts the rollout files there) and would
    // cross-contaminate concurrent servers sharing one app-home.
    let rollout = Arc::new(slab_agent_rollout::RolloutFileStore::new(PathBuf::from(
        ctx.config.session_state_dir.clone(),
    )));
    // One-shot startup migration of pre-migration FLAT rollout
    // files (`<thread_id>.rollout.jsonl` at the sessions root) into the new
    // date-partitioned layout. Runs synchronously BEFORE any recorder is spawned
    // (the adapter below spawns recorders lazily on first write), so there is no
    // race between a live writer and the rename. Idempotent + crash-safe: a
    // second boot finds no flat files; a crash mid-rename leaves the file at one
    // of the two paths and the next boot picks it up.
    let migrated = rollout.migrate_flat_rollouts();
    if migrated > 0 {
        tracing::info!(migrated, "rollout flat files migrated to date-partitioned layout");
    }
    // The ONLY AgentStorePort wired into the runtime: rollout-backed, with
    // metadata delegated to the SQL store. The same SQL store also backs the
    // rollout-session index (list ghost-gate + new-thread mark). The legacy
    // conversation + audit tables and the startup backfill were dropped:
    // rollout is the sole conversation/turn-state/item source, so there is no
    // backfill to schedule.
    let rollout_store = Arc::new(super::rollout_store::RolloutBackedAgentStore::new(
        Arc::clone(&store) as Arc<dyn slab_agent::port::AgentStorePort>,
        Arc::clone(&store) as Arc<dyn crate::infra::db::repository::rollout_index::RolloutIndex>,
        Arc::clone(&rollout),
        trace_dir.clone(),
    ));
    let store_for_agent: Arc<dyn slab_agent::port::AgentStorePort> =
        rollout_store.clone() as Arc<dyn slab_agent::port::AgentStorePort>;
    let event_hub = Arc::new(AgentEventHub::new());
    // Only the event hub is wired as a notify port now. response_json
    // persistence was removed — the rollout true source plus SQL metadata
    // remain the store of record (see AgentCore / AgentStorePort).
    let composite_notify: Arc<dyn slab_agent::AgentNotifyPort> =
        Arc::new(super::event_hub::CompositeNotifyPort::new(vec![
            Arc::clone(&event_hub) as Arc<dyn slab_agent::AgentNotifyPort>
        ]));
    // One shared compaction policy (LLM-summarizing + trim fallback) for the
    // harness turn loop, manual `thread/compact/start`, and the HTTP paths.
    let compact: Arc<dyn slab_agent::CompactPort> = Arc::new(
        crate::domain::services::agent::SummarizingCompactPort::new((*ctx.model_state).clone()),
    );
    // Shared background-task registry: the tool router registrations (shell +
    // task_* tools, here and in the runtime workspace refresh) and the host
    // event bridge all see the SAME tasks. Lifecycle events bridge into the
    // harness `EventMsg` stream so the UI (and a reconnecting client) sees
    // task transitions even after the starting turn ended.
    let background_tasks = Arc::new(slab_agent_tools::BackgroundTaskRegistry::new(Some(Arc::new(
        BackgroundEventBridge(Arc::clone(&event_hub)),
    ))));
    // Subagent lifecycle bridge: attaches child rollout persistence and
    // delivers background-delegation completions to the parent. Bound into
    // the delegate tool below; the AgentCore is late-bound once it exists.
    let subagent_bridge = Arc::new(super::subagent_bridge::SubagentBridge::new());
    // Built once here and shared: `build_agent_control` registers the initial
    // tool suite against it, the runtime reloader probes it on every reload,
    // and the connection scheduler below re-syncs proxies once the async
    // connects settle (bootstrap registration runs before they do).
    let (mcp_client, mcp_launchers) = match build_agent_mcp_client(ctx) {
        Some((client, launchers)) => (Some(client), launchers),
        None => (None, Vec::new()),
    };
    let control = build_agent_control(
        ctx,
        Arc::clone(&store),
        Arc::clone(&event_hub),
        composite_notify,
        Arc::clone(&compact),
        rollout_store.clone() as Arc<dyn slab_agent::port::AgentStorePort>,
        Arc::clone(&rollout),
        Arc::clone(&rollout_store),
        trace_dir.clone(),
        Arc::clone(&background_tasks),
        Arc::clone(&subagent_bridge),
        mcp_client.clone(),
    );
    let agent_runtime = AgentRuntime::new(control);
    let core = AgentCore::new(
        agent_runtime.clone(),
        store_for_agent,
        Arc::clone(&event_hub),
        compact,
        Arc::clone(&rollout),
        Arc::clone(&rollout_store)
            as Arc<dyn crate::domain::services::agent::RolloutConversationStore>,
        trace_dir,
        Arc::clone(&background_tasks),
    );
    subagent_bridge.set_core(Arc::new(core.clone()));
    let runtime = AgentRuntimeReloader::new(
        (*ctx.model_state).clone(),
        core.runtime(),
        rollout,
        rollout_store,
        background_tasks,
        Arc::clone(&subagent_bridge) as Arc<dyn slab_agent_tools::SubagentTaskSink>,
        mcp_client.clone(),
    );
    schedule_agent_runtime_reload(runtime.clone());
    schedule_agent_mcp_connections(mcp_client, mcp_launchers, Some(runtime.clone()));
    let harness = HarnessService::new(core.clone());
    let response = ResponseService::new(core, (*ctx.model_state).clone());

    AgentBootstrap { harness, response, runtime }
}

fn schedule_agent_runtime_reload(agent_runtime: AgentRuntimeReloader) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return;
    };
    handle.spawn(async move {
        if let Err(error) = agent_runtime.reload().await {
            tracing::warn!(%error, "failed to reload agent runtime settings at startup");
        }
    });
}

/// Bridges background-task lifecycle events into the harness `EventMsg`
/// stream. The registry's sink trait is SYNC (called from detached watcher
/// tasks and the stop path) while the hub emit is async — spawn the emit;
/// both call sites run inside the tokio runtime.
struct BackgroundEventBridge(Arc<AgentEventHub>);

impl slab_agent_tools::BackgroundTaskEventSink for BackgroundEventBridge {
    fn on_task_event(&self, event: slab_agent_tools::BackgroundTaskEvent) {
        use slab_agent::AgentNotifyPort as _;

        let msg = slab_agent::protocol::EventMsg::BackgroundTaskUpdated(
            slab_agent::protocol::BackgroundTaskUpdatedParams {
                thread_id: event.thread_id.clone(),
                task_id: event.task_id,
                status: event.status.as_str().to_owned(),
                kind: Some(event.kind.as_str().to_owned()),
                result_summary: event.result_summary,
                exit_code: event.exit_code,
                pid: event.pid,
                command: event.command,
            },
        );
        let hub = Arc::clone(&self.0);
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            tracing::warn!("background task event dropped: no tokio runtime");
            return;
        };
        handle.spawn(async move {
            hub.on_event_msg(&event.thread_id, &msg).await;
        });
    }
}

/// Construct the [`slab_agent::AgentControl`] singleton, wiring up the port
/// adapters and registering built-in tools.
#[allow(clippy::too_many_arguments)]
fn build_agent_control(
    ctx: &AppContext,
    store: Arc<AnyStore>,
    event_hub: Arc<AgentEventHub>,
    notify_port: Arc<dyn slab_agent::AgentNotifyPort>,
    compact: Arc<dyn slab_agent::CompactPort>,
    store_adapter: Arc<dyn slab_agent::port::AgentStorePort>,
    rollout: Arc<slab_agent_rollout::RolloutFileStore>,
    rollout_store: Arc<super::rollout_store::RolloutBackedAgentStore>,
    trace_dir: Option<PathBuf>,
    background_tasks: Arc<slab_agent_tools::BackgroundTaskRegistry>,
    subagent_bridge: Arc<super::subagent_bridge::SubagentBridge>,
    mcp_client: Option<Arc<slab_mcp::McpClient>>,
) -> Arc<AgentControl> {
    let llm: Arc<dyn slab_agent::LlmPort> =
        Arc::new(super::adapter::ServerLlmAdapter::new(Arc::clone(&ctx.model_state)));
    // memory_store / exec_db stay on the original SQL store (metadata +
    // memory pipeline); only the conversation/turn-state/item surface is backed
    // by rollout via store_adapter.
    let memory_store = Arc::clone(&store);
    let exec_db = Arc::clone(&store);
    // Explicit-only root: the agent tool suite must not adopt the checkout
    // the process cwd sits in (that fallback stays LSP/workspace-UI only).
    // Workspace-less processes register the file tools rootless; global chat
    // sessions then root each thread at their per-session artifacts dir via
    // `AgentConfig::workspace_root`.
    let workspace_root = crate::domain::services::workspace_root_from_config_explicit(&ctx.config);
    // Derive the sandbox policy from the configured permission baseline so the
    // two guardrail systems agree (a ReadOnly baseline yields a ReadOnly
    // sandbox). Previously this was hardcoded to `WorkspaceWrite`, which left the
    // sandbox permissive even when the baseline was `ReadOnly`.
    let exec_baseline =
        super::exec_policy::baseline_from_config(ctx.pmid.config().agent.permissions.baseline);
    let sandbox_driver = build_workspace_sandbox_driver(
        &ctx.pmid.config().agent.permissions,
        workspace_root.as_deref(),
    );
    let mut tool_router = ToolRouter::new();
    let web_search_config = ctx.pmid.config().agent.tools.websearch;
    let shell_config = ctx.pmid.config().agent.tools.shell;
    let shell_launcher = match shell_config.launcher {
        slab_config::ShellLauncherKind::Auto => slab_agent_tools::ShellLauncher::Auto,
        slab_config::ShellLauncherKind::Bash => slab_agent_tools::ShellLauncher::Bash,
        slab_config::ShellLauncherKind::PowerShell => slab_agent_tools::ShellLauncher::PowerShell,
        slab_config::ShellLauncherKind::Cmd => slab_agent_tools::ShellLauncher::Cmd,
    };
    slab_agent_tools::register_all_tools(
        &mut tool_router,
        sandbox_driver,
        workspace_root.clone(),
        mcp_client,
        // Git tools ship with the production suite: the plan agent's prompt
        // names `git_status`/`git_diff` (read-only category, visible even in
        // read-only exposure) and `git_commit` is FileEdit-gated by the
        // exec-policy engine, so registration is safe by construction.
        true,
        web_search_config,
        shell_launcher,
        shell_config.bash_path.clone(),
        Arc::clone(&background_tasks),
    );
    tool_router.register(Box::new(super::code_tools::CodeLspStatusTool::new(
        WorkspaceLspService::new(
            Arc::clone(&ctx.config),
            PluginService::new((*ctx.model_state).clone()),
        ),
    )));
    tool_router.register(Box::new(
        super::image_tool::GenerateImageTool::new(ImageService::new((*ctx.worker_state).clone()))
            .with_model_service(ModelService::new(
                (*ctx.model_state).clone(),
                (*ctx.worker_state).clone(),
            )),
    ));

    let tool_router = Arc::new(tool_router);
    let approval_port: Arc<dyn slab_agent::ApprovalPort> = event_hub.clone();
    let settings = ctx.pmid.config();
    // Trace sink decouple: the trace sink gate is `agent.debug` ONLY (computed
    // upstream in `build_agent_bootstrap`, which is why `trace_dir` is already
    // an Option here). Two INDEPENDENT diagnostic switches:
    //   - `agent.debug`       → this trace sink + trace bundle (`slab-agent-tracing`,
    //                           decoupled from `slab-otel`). When on,
    //                           a `BundleAgentTraceSink` records every slab-agent
    //                           event into a per-root-thread bundle AND keeps the
    //                           legacy per-session JSONL + `slab_otel::session`
    //                           telemetry wire alive (the sink composes a
    //                           `FileAgentTraceSink` internally).
    //   - `telemetry.enabled` → OTel PROVIDER assembly + export, gated separately
    //                           in the server/app/runtime init (intentionally
    //                           untouched here). On `agent.debug` alone the user
    //                           now gets the trace bundle even with OTel off.
    let (trace, trace_dir): (Arc<dyn AgentTraceSink>, Option<PathBuf>) = match trace_dir {
        Some(dir) => (BundleAgentTraceSink::shared(dir.clone()), Some(dir)),
        None => (Arc::new(NoopAgentTraceSink), None),
    };

    let memory_config = ctx.pmid.config().agent.memories.clone();
    let memory_root = memory_config
        .memory_root
        .as_deref()
        .and_then(normalize_non_empty_path)
        .unwrap_or_else(|| slab_utils::app_home::app_home_dir().join("memories"));
    if memory_config.enabled {
        let extra_roots = vec![memory_root.clone()];
        tool_router.register(Box::new(slab_agent_tools::ReadFileTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        tool_router.register(Box::new(slab_agent_tools::WriteFileTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        tool_router.register(Box::new(slab_agent_tools::ListDirTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        tool_router.register(Box::new(slab_agent_tools::FileGlobTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        tool_router.register(Box::new(slab_agent_tools::GrepTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        // The explicit-request memory-update path (see the read-side `memory`
        // fragment): one tool, baked to the current project's notes dir.
        tool_router.register(Box::new(slab_agent_memories::note_tool::MemoryNoteTool::new(
            super::memory_project::memory_notes_dir(&memory_root, workspace_root.as_deref()),
        )));
    }
    let memory_pipeline = super::memory::AgentMemoryPipeline::new(
        memory_store,
        Arc::clone(&rollout),
        Arc::clone(&rollout_store),
        Arc::clone(&ctx.model_state),
        memory_config.clone(),
        memory_root.clone(),
        Arc::clone(&background_tasks),
        Arc::clone(&subagent_bridge) as Arc<dyn slab_agent_tools::SubagentTaskSink>,
    );
    let exec_policy = super::exec_policy::build_exec_policy_engine(
        exec_baseline,
        ctx.config.exec_rules_dir.clone(),
        exec_db,
        workspace_root.clone(),
    );
    // The memory read-side instruction is now folded into the context hook
    // (AppContextSources::memory_context); only the write-side pipeline stays.
    let mut hooks: Vec<Arc<dyn slab_agent::AgentHook>> = vec![
        Arc::new(super::memory::AgentMemoryStartupHook::new(memory_pipeline.clone())),
        Arc::new(slab_agent_context::ContextInstructionHook::new(Arc::new(
            super::context::AppContextSources::new(
                (*ctx.model_state).clone(),
                super::context::shell_kind(shell_config.launcher, shell_config.bash_path.clone()),
                Arc::clone(&exec_policy),
                memory_config.clone(),
                memory_root.clone(),
                Arc::clone(&tool_router),
            ),
        ))),
    ];
    hooks.push(Arc::new(super::sleep_inhibitor_hook::SleepInhibitorHook::new(Arc::clone(
        &ctx.pmid,
    ))));
    if let Some(script_hook) =
        super::hooks::registered_script_hook(&ctx.pmid.config().agent.hooks, &ctx.config)
    {
        hooks.push(script_hook);
    }

    let thread_context = workspace_root
        .clone()
        .map(|root| WorkspaceRef { root, session_id: None })
        .map(|workspace| {
            AgentThreadContext::new().with_workspace(workspace).with_offline(settings.agent.offline)
        })
        .unwrap_or_else(|| AgentThreadContext::new().with_offline(settings.agent.offline));
    // ADR-013: concurrency limits are configurable via settings
    // (agent.runtime.limits), defaulting to the historical 32/4 ceiling.
    let runtime_limits = ctx.pmid.config().agent.runtime.limits.clamped();
    // "Approve for me" model delegation: the reviewer shares the LLM adapter
    // (arbitrary model ids) and gates on the exec policy's per-thread mode.
    let approval_reviewer = Arc::new(super::approval_reviewer::ModelApprovalReviewer::new(
        Arc::clone(&llm),
        Arc::clone(&exec_policy),
    ));
    let control = AgentControl::new_with_hooks_and_tracing(
        llm,
        store_adapter,
        notify_port,
        approval_port,
        Arc::clone(&tool_router),
        slab_agent::AgentControlLimits {
            max_threads: runtime_limits.max_threads as usize,
            max_depth: runtime_limits.max_depth,
        },
        hooks,
        trace,
        trace_dir,
    )
    .with_thread_context(thread_context)
    .with_exec_policy(exec_policy)
    // Approval review for the "approve for me" mode (inert until a turn
    // carries approval_model — see TurnStartParams).
    .with_approval_reviewer(approval_reviewer)
    // Questionnaire user-answer gate: the same event hub backs the pending
    // entry map the harness `questionnaire/resolve` request routes back to.
    .with_questionnaire(Arc::clone(&event_hub) as Arc<dyn slab_agent::QuestionnairePort>)
    // Plan agent: disk-backed plan store (durable JSON under `<app_home>/plans`,
    // hot in-memory copy for live queries) — the source of truth for the
    // `plan` / `update_plan` / `present_plan` tools.
    .with_plan_store(
        Arc::new(super::plan_store::DiskBackedPlanStore::default()) as Arc<dyn PlanStorePort>
    )
    // Slice 4: built-in agent registry (claude-style fixed agents). Hosts the
    // showcase read-only `plan` agent; `delegate_subagent` resolves agent_type
    // here and `allowed_tool_specs` applies each definition's tool constraint.
    .with_agent_registry(Arc::new(super::agent_registry::BuiltinAgentRegistry::with_builtins())
        as Arc<dyn slab_agent::AgentRegistry>)
    // INFRA-05: FIFO wait queue for agent spawns (0 ⇒ legacy reject-at-cap).
    .with_queue_capacity(runtime_limits.queue_capacity as usize)
    .with_compact(compact);
    // INFRA-05: optional memory circuit breaker. When an RSS threshold is
    // configured, sample the host process and pause spawns while tripped.
    let control = if let Some(threshold_mb) = runtime_limits.rss_threshold_mb {
        let breaker = Arc::new(super::memory_breaker::MemoryCircuitBreaker::new(
            threshold_mb as u64,
            std::time::Duration::from_secs(runtime_limits.cooldown_secs as u64),
        ));
        super::memory_breaker::spawn_memory_sampler(Arc::clone(&breaker));
        control.with_memory_pressure(Arc::new(super::memory_breaker::BreakerPressurePort::new(
            breaker,
        )))
    } else {
        control
    };
    let control = Arc::new(control);
    tool_router.register(Box::new(slab_agent_tools::DelegateSubagentTool::new(
        Arc::clone(&control),
        Arc::clone(&background_tasks),
        Arc::clone(&subagent_bridge) as Arc<dyn slab_agent_tools::SubagentTaskSink>,
    )));
    // Background-subagent controls (same registry as the delegation itself).
    tool_router.register(Box::new(slab_agent_tools::SubagentStatusTool::new(Arc::clone(
        &background_tasks,
    ))));
    tool_router.register(Box::new(slab_agent_tools::SubagentMessageTool::new(
        Arc::clone(&background_tasks),
        Arc::clone(&control),
    )));
    tool_router
        .register(Box::new(slab_agent_tools::SubagentStopTool::new(Arc::clone(&background_tasks))));
    memory_pipeline.set_control(Arc::clone(&control));
    control
}

/// Build the sandbox driver a session's shell, verify and git tools run
/// through, mirroring the permission baseline and platform knobs exactly as the
/// bootstrap wiring does (a ReadOnly baseline yields a ReadOnly sandbox; the
/// fail-closed gate in `available_sandbox_driver` refuses a platform driver
/// when elevation is required but not yet provisioned). Shared by the bootstrap
/// and the runtime workspace refresh.
///
/// `None` means "this session must not run commands": no workspace is open, or
/// the platform sandbox could not be provided, under a baseline that asks for
/// isolation. The tools read it as a refusal; nothing falls back to running
/// unsandboxed. `FullAccess` is the one baseline that asks for no isolation, so
/// it is handed the pass-through driver whenever no platform driver is bound —
/// running as the server process is what that baseline selects — except for a
/// setup the user explicitly required (see [`pass_through_allowed`]).
pub(crate) fn build_workspace_sandbox_driver(
    permissions: &slab_config::AgentPermissionsConfig,
    root: Option<&Path>,
) -> Option<Arc<dyn slab_sandboxing::SandboxDriver>> {
    let sandbox_policy =
        super::exec_policy::baseline_from_config(permissions.baseline).to_sandbox_policy();
    let sandbox_permissions = workspace_sandbox_permissions(permissions);
    let full_access =
        matches!(permissions.baseline, slab_config::AgentPermissionBaseline::FullAccess);
    let platform = root.and_then(|root| {
        let env = SandboxEnvironment::with_permissions(
            Some(root.to_path_buf()),
            sandbox_policy,
            sandbox_permissions,
        );
        match create_platform_driver(env) {
            Ok(driver) => available_sandbox_driver(driver),
            Err(error) => {
                tracing::warn!(%error, "platform sandbox driver is unavailable");
                None
            }
        }
    });
    platform.or_else(|| {
        if !pass_through_allowed(
            full_access,
            root.is_some(),
            permissions.platform.windows_setup_required,
        ) {
            return None;
        }
        tracing::warn!("no sandbox is bound; the FullAccess baseline runs commands unsandboxed");
        Some(Arc::new(slab_sandboxing::PassThroughDriver) as Arc<dyn slab_sandboxing::SandboxDriver>)
    })
}

/// What a workspace command is allowed to reach. `FullAccess` opens the network along with the
/// files — bwrap keeps the parent's, seccomp installs no filter, seatbelt allows it — and the
/// other baselines keep it closed. The setting is only as good as the path's network isolation:
/// the Windows Job-only path has none, and the elevated Windows path stays offline under every
/// baseline, held by its AppContainer and WFP filter.
fn workspace_sandbox_permissions(
    permissions: &slab_config::AgentPermissionsConfig,
) -> slab_sandboxing::SandboxPermissions {
    let full_access =
        matches!(permissions.baseline, slab_config::AgentPermissionBaseline::FullAccess);
    let network = if full_access {
        slab_sandboxing::NetworkPolicy::Allowed
    } else {
        slab_sandboxing::NetworkPolicy::Blocked
    };
    SandboxPermissions {
        platform: SandboxPlatformConfig {
            windows_setup_required: permissions.platform.windows_setup_required,
            linux_allow_landlock_fallback: permissions.platform.linux_allow_landlock_fallback,
            macos_use_sandbox_exec: permissions.platform.macos_use_sandbox_exec,
            windows_use_conpty: permissions.platform.windows_use_conpty,
        },
        network,
        ..SandboxPermissions::default()
    }
}

/// Whether the tools may run as the server process because no platform driver is bound. Only the
/// `FullAccess` baseline selects that — and not for a workspace whose setup the user explicitly
/// required (`windows_setup_required`): when that setup was not achieved, refusing is what the
/// requirement asked for, while falling through would silently run unisolated.
fn pass_through_allowed(full_access: bool, has_root: bool, setup_required: bool) -> bool {
    full_access && !(has_root && setup_required)
}

/// Decouple contract: the agent trace directory (and therefore the
/// trace sink + trace bundle) is gated by `agent.debug` ALONE. `telemetry_enabled`
/// is accepted as an explicit parameter purely so the independence is
/// unit-testable. Returning `agent_debug` and intentionally ignoring
/// `telemetry_enabled` IS the contract — do not AND the two here: the bundle
/// must be recorded even when the OTel provider/export is off.
fn agent_trace_enabled(agent_debug: bool, telemetry_enabled: bool) -> bool {
    let _ = telemetry_enabled;
    agent_debug
}

fn agent_trace_log_dir(ctx: &AppContext) -> PathBuf {
    let settings = ctx.pmid.config();
    settings
        .telemetry
        .exporter
        .local_directory()
        .cloned()
        .or_else(|| settings.telemetry.trace_exporter.local_directory().cloned())
        .or_else(|| settings.logging.path.as_deref().and_then(normalize_non_empty_path))
        .or_else(|| {
            ctx.config.log_file.as_ref().and_then(|path| path.parent()).map(Path::to_path_buf)
        })
        .unwrap_or_else(slab_utils::app_home::logs_dir)
}

fn normalize_non_empty_path(value: &str) -> Option<PathBuf> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

/// Build the shared MCP client plus the configured server launchers, without
/// connecting. The caller owns when connections start (see
/// [`schedule_agent_mcp_connections`]) so the runtime reloader can be wired to
/// the same client handle first.
fn build_agent_mcp_client(
    ctx: &AppContext,
) -> Option<(Arc<slab_mcp::McpClient>, Vec<slab_mcp::McpServerLauncher>)> {
    let settings = ctx.pmid.config().agent.tools.mcp;
    if !settings.enabled {
        return None;
    }

    let client = Arc::new(slab_mcp::McpClient::new());
    let launchers = agent_mcp_client_config(&settings).servers;
    Some((client, launchers))
}

/// Connect the configured MCP servers in the background. Once the connect
/// loop settles, trigger one agent-runtime reload: bootstrap's synchronous
/// proxy registration runs before these async connects complete, so the
/// reload's MCP sync is where `mcp__*` proxies actually appear (and where
/// per-server health gating is initialized).
fn schedule_agent_mcp_connections(
    client: Option<Arc<slab_mcp::McpClient>>,
    launchers: Vec<slab_mcp::McpServerLauncher>,
    on_settled: Option<AgentRuntimeReloader>,
) {
    if launchers.is_empty() {
        return;
    }
    let Some(client) = client else {
        return;
    };
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        tracing::warn!("agent MCP server launchers are configured, but no Tokio runtime is active");
        return;
    };
    handle.spawn(async move {
        for launcher in launchers {
            let server_name = launcher.name.clone();
            match client.connect_stdio(launcher).await {
                Ok(()) => {
                    tracing::info!(server = %server_name, "connected configured MCP stdio server");
                }
                Err(error) => {
                    tracing::warn!(
                        server = %server_name,
                        error = %error,
                        "failed to connect configured MCP stdio server"
                    );
                }
            }
        }
        if let Some(reloader) = on_settled
            && let Err(error) = reloader.reload().await
        {
            tracing::warn!(%error, "failed to reload agent runtime after MCP connections settled");
        }
    });
}

fn agent_mcp_client_config(settings: &slab_config::AgentMcpConfig) -> slab_mcp::McpClientConfig {
    agent_mcp_client_config_with_env(settings, |name| std::env::var(name))
}

fn agent_mcp_client_config_with_env<F>(
    settings: &slab_config::AgentMcpConfig,
    mut env_lookup: F,
) -> slab_mcp::McpClientConfig
where
    F: FnMut(&str) -> Result<String, std::env::VarError>,
{
    let mut servers = Vec::new();
    for server in &settings.servers {
        if !server.enabled {
            continue;
        }
        let name = server.name.trim();
        let command = server.command.trim();
        if name.is_empty() || command.is_empty() {
            tracing::warn!("skipping MCP server with empty name or command");
            continue;
        }

        let mut env = HashMap::new();
        for (target_name, env_value) in &server.env {
            let target_name = target_name.trim();
            let env_var = env_value.env_var.trim();
            if target_name.is_empty() || env_var.is_empty() {
                tracing::warn!(server = %name, "skipping MCP env mapping with empty name");
                continue;
            }
            match env_lookup(env_var) {
                Ok(value) => {
                    env.insert(target_name.to_owned(), value);
                }
                Err(error) => {
                    tracing::warn!(
                        server = %name,
                        env = %target_name,
                        env_var = %env_var,
                        error = %error,
                        "skipping unresolved MCP env var reference"
                    );
                }
            }
        }

        servers.push(slab_mcp::McpServerLauncher {
            name: name.to_owned(),
            command: command.to_owned(),
            args: server.args.clone(),
            env,
            cwd: server
                .cwd
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
        });
    }

    slab_mcp::McpClientConfig { servers }
}

fn available_sandbox_driver(
    driver: Arc<dyn slab_sandboxing::SandboxDriver>,
) -> Option<Arc<dyn slab_sandboxing::SandboxDriver>> {
    let status = driver.setup_status();
    if !status.available {
        tracing::warn!(details = %status.details, "sandbox driver is unavailable");
        return None;
    }
    // Fail-closed: when the platform requires elevated sandbox setup
    // (`capabilities().setup_required`, e.g. `windows_setup_required`) but the
    // driver only reached `degraded` (setup not actually achieved), do NOT
    // silently accept it — refuse the driver rather than run unisolated. Until
    // elevation is provisioned (later phases) the driver stays `degraded`, so an
    // opt-in `setup_required` refuses it rather than degrading quietly. What
    // the refusal then means for the tools is decided by
    // [`build_workspace_sandbox_driver`].
    if driver.capabilities().setup_required && status.degraded {
        tracing::warn!(
            details = %status.details,
            "sandbox setup is required but not achieved; refusing the degraded driver (fail-closed)"
        );
        return None;
    }
    if status.degraded {
        tracing::warn!(details = %status.details, "sandbox driver is degraded");
    }
    Some(driver)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use async_trait::async_trait;
    use slab_config::{AgentMcpConfig, AgentMcpEnvValueConfig, AgentMcpServerConfig};
    use slab_sandboxing::{
        SandboxCapabilities, SandboxDriver, SandboxError, SandboxSetupStatus, SandboxedCommand,
    };

    use super::{agent_mcp_client_config_with_env, agent_trace_enabled, available_sandbox_driver};

    struct StatusDriver {
        status: SandboxSetupStatus,
        setup_required: bool,
    }

    #[async_trait]
    impl SandboxDriver for StatusDriver {
        async fn run(
            &self,
            _cmd: SandboxedCommand,
        ) -> Result<slab_sandboxing::SandboxedOutput, SandboxError> {
            unreachable!("status tests do not execute the sandbox driver")
        }

        fn name(&self) -> &str {
            "status"
        }

        fn setup_status(&self) -> SandboxSetupStatus {
            self.status.clone()
        }

        fn capabilities(&self) -> SandboxCapabilities {
            SandboxCapabilities { setup_required: self.setup_required, ..Default::default() }
        }
    }

    #[test]
    fn agent_trace_gate_is_independent_of_telemetry_enabled() {
        // The critical independence assertion: `agent.debug` alone must enable the
        // trace directory/sink/bundle even when `telemetry.enabled` is OFF. If a
        // future change re-couples the gate to `agent.debug && telemetry.enabled`,
        // this case flips to false and the assertion fails.
        assert!(
            agent_trace_enabled(true, false),
            "agent.debug must enable the trace bundle even when telemetry.enabled is off"
        );
        assert!(agent_trace_enabled(true, true));
        // `telemetry.enabled` alone must NOT enable the agent trace bundle.
        assert!(
            !agent_trace_enabled(false, true),
            "telemetry.enabled must not enable the agent trace bundle"
        );
        assert!(!agent_trace_enabled(false, false));
    }

    #[test]
    fn unavailable_sandbox_driver_is_rejected() {
        let driver = Arc::new(StatusDriver {
            status: SandboxSetupStatus::unavailable("missing sandbox runtime"),
            setup_required: false,
        });

        assert!(available_sandbox_driver(driver).is_none());
    }

    #[test]
    fn workspace_sandbox_driver_follows_root() {
        // No root → no driver, which the default baseline's tools read as a
        // refusal, mirroring the bootstrap behavior for workspace-less runs.
        assert!(super::build_workspace_sandbox_driver(&Default::default(), None).is_none());
        // A root with default permissions yields a real platform driver.
        let dir = tempfile::tempdir().expect("tempdir");
        let driver = super::build_workspace_sandbox_driver(&Default::default(), Some(dir.path()));
        assert!(driver.is_some(), "a rooted workspace must produce a sandbox driver");
    }

    #[test]
    fn a_full_access_baseline_is_handed_the_pass_through_driver() {
        // `FullAccess` asks for no isolation, so it is the one baseline that
        // runs without a sandbox. Every other one gets `None` here, which the
        // tools read as a refusal rather than as "run unsandboxed".
        let permissions = slab_config::AgentPermissionsConfig {
            baseline: slab_config::AgentPermissionBaseline::FullAccess,
            ..Default::default()
        };
        let driver = super::build_workspace_sandbox_driver(&permissions, None)
            .expect("FullAccess runs without a sandbox");
        assert_eq!(driver.name(), "passthrough");

        for baseline in [
            slab_config::AgentPermissionBaseline::ReadOnly,
            slab_config::AgentPermissionBaseline::WorkspaceWrite,
        ] {
            let permissions =
                slab_config::AgentPermissionsConfig { baseline, ..permissions.clone() };
            assert!(
                super::build_workspace_sandbox_driver(&permissions, None).is_none(),
                "{baseline:?} without a workspace must not run unsandboxed"
            );
        }
    }

    #[test]
    fn full_access_opens_the_network_and_the_other_baselines_keep_it_closed() {
        use slab_config::AgentPermissionBaseline;
        use slab_sandboxing::NetworkPolicy;

        let expected = [
            (AgentPermissionBaseline::ReadOnly, NetworkPolicy::Blocked),
            (AgentPermissionBaseline::WorkspaceWrite, NetworkPolicy::Blocked),
            (AgentPermissionBaseline::FullAccess, NetworkPolicy::Allowed),
        ];
        for (baseline, network) in expected {
            let permissions =
                slab_config::AgentPermissionsConfig { baseline, ..Default::default() };
            assert_eq!(
                super::workspace_sandbox_permissions(&permissions).network,
                network,
                "{baseline:?}"
            );
        }
    }

    #[test]
    fn a_setup_the_user_required_blocks_full_access_when_it_was_not_achieved() {
        use super::pass_through_allowed;
        // `windows_setup_required` opted in, a workspace, no ready driver: refusing is
        // what the requirement asked for; running as the server process would undo it.
        assert!(!pass_through_allowed(true, true, true));
        // Without that requirement FullAccess keeps running as the server process when the
        // platform has no sandbox at all, or its driver could not be created.
        assert!(pass_through_allowed(true, true, false));
        // No workspace: nothing is protected either way; unchanged.
        assert!(pass_through_allowed(true, false, true));
        // The other baselines never get the pass-through driver.
        assert!(!pass_through_allowed(false, true, false));
        assert!(!pass_through_allowed(false, false, false));
    }

    #[test]
    fn degraded_available_sandbox_driver_is_allowed_when_setup_not_required() {
        // Degraded (e.g. Windows lexical+Job mode) is acceptable as long as the
        // user has not required elevated setup — this is the default path.
        let driver = Arc::new(StatusDriver {
            status: SandboxSetupStatus::degraded("guard-only mode"),
            setup_required: false,
        });

        assert!(available_sandbox_driver(driver).is_some());
    }

    #[test]
    fn degraded_sandbox_driver_is_rejected_when_setup_required() {
        // Fail-closed: setup is required but only degraded was reached → block
        // the shell instead of silently accepting an unisolated driver.
        let driver = Arc::new(StatusDriver {
            status: SandboxSetupStatus::degraded("elevation not provisioned"),
            setup_required: true,
        });

        assert!(
            available_sandbox_driver(driver).is_none(),
            "required-but-undeclined setup must block the shell"
        );
    }

    #[test]
    fn agent_mcp_config_maps_enabled_servers_and_env_refs() {
        let mut env = BTreeMap::new();
        env.insert(
            "GITHUB_PERSONAL_ACCESS_TOKEN".to_owned(),
            AgentMcpEnvValueConfig { env_var: "GITHUB_TOKEN".to_owned() },
        );
        let settings = AgentMcpConfig {
            enabled: true,
            servers: vec![
                AgentMcpServerConfig {
                    enabled: true,
                    name: " github ".to_owned(),
                    command: " npx ".to_owned(),
                    args: vec!["-y".to_owned(), "@modelcontextprotocol/server-github".to_owned()],
                    cwd: Some(" C:/workspace ".to_owned()),
                    env,
                },
                AgentMcpServerConfig {
                    enabled: false,
                    name: "disabled".to_owned(),
                    command: "node".to_owned(),
                    args: Vec::new(),
                    cwd: None,
                    env: BTreeMap::new(),
                },
            ],
        };

        let config = agent_mcp_client_config_with_env(&settings, |name| match name {
            "GITHUB_TOKEN" => Ok("secret".to_owned()),
            _ => Err(std::env::VarError::NotPresent),
        });

        assert_eq!(config.servers.len(), 1);
        assert_eq!(config.servers[0].name, "github");
        assert_eq!(config.servers[0].command, "npx");
        assert_eq!(config.servers[0].cwd.as_deref(), Some("C:/workspace"));
        assert_eq!(config.servers[0].env["GITHUB_PERSONAL_ACCESS_TOKEN"], "secret");
    }

    #[test]
    fn agent_mcp_config_omits_missing_env_refs() {
        let mut env = BTreeMap::new();
        env.insert(
            "TOKEN".to_owned(),
            AgentMcpEnvValueConfig { env_var: "MISSING_TOKEN".to_owned() },
        );
        let settings = AgentMcpConfig {
            enabled: true,
            servers: vec![AgentMcpServerConfig {
                enabled: true,
                name: "server".to_owned(),
                command: "node".to_owned(),
                args: Vec::new(),
                cwd: None,
                env,
            }],
        };

        let config =
            agent_mcp_client_config_with_env(&settings, |_| Err(std::env::VarError::NotPresent));

        assert_eq!(config.servers.len(), 1);
        assert!(config.servers[0].env.is_empty());
    }
}
