use std::path::{Path, PathBuf};
use std::sync::Arc;

use slab_agent::{AgentHook, AgentRuntime, ToolRouter};
use slab_agent_rollout::RolloutFileStore;
use slab_config::AgentMemoriesConfig;

use crate::context::ModelState;
use crate::domain::services::{PluginService, workspace_root_from_config_explicit};
use crate::error::AppCoreError;

use super::rollout_store::RolloutBackedAgentStore;

#[derive(Clone)]
pub(crate) struct AgentRuntimeReloader {
    state: ModelState,
    runtime: AgentRuntime,
    tool_router: Arc<ToolRouter>,
    /// Shared rollout true source so a reloaded memory pipeline reads
    /// the SAME rollout files the live agent runtime writes. Retained for
    /// `rollout_path` stamping; the conversation itself is read via
    /// `rollout_store` (the production read path).
    rollout: Arc<RolloutFileStore>,
    /// Shared rollout-backed store (the production read path). A reloaded memory
    /// pipeline reads the conversation through this — the SAME
    /// `read_thread_messages` path the runtime uses — so the memory model and
    /// the runtime never diverge (closes the G5 orphan window for memory).
    rollout_store: Arc<RolloutBackedAgentStore>,
    /// Shared background-task registry: `refresh_workspace_tools` re-registers
    /// the shell tool against it so background execution survives a workspace
    /// switch (tasks of the OLD workspace are stopped by the migration path).
    background: Arc<slab_agent_tools::BackgroundTaskRegistry>,
    /// Shared subagent lifecycle sink: a reloaded memory pipeline launches its
    /// phase2 consolidation agent through the same chain (rollout persistence
    /// via the bound `SubagentBridge`) as the bootstrap-built pipeline.
    subagent_sink: Arc<dyn slab_agent_tools::SubagentTaskSink>,
    /// Shared MCP client (None when MCP is disabled): `reload` probes every
    /// configured server through it and gates `mcp__*` proxy visibility on
    /// per-server health (`ToolServiceKey::McpServer`).
    mcp_client: Option<Arc<slab_mcp::McpClient>>,
}

impl AgentRuntimeReloader {
    pub(crate) fn new(
        state: ModelState,
        runtime: AgentRuntime,
        rollout: Arc<RolloutFileStore>,
        rollout_store: Arc<RolloutBackedAgentStore>,
        background: Arc<slab_agent_tools::BackgroundTaskRegistry>,
        subagent_sink: Arc<dyn slab_agent_tools::SubagentTaskSink>,
        mcp_client: Option<Arc<slab_mcp::McpClient>>,
    ) -> Self {
        let tool_router = runtime.tool_router();
        Self {
            state,
            runtime,
            tool_router,
            rollout,
            rollout_store,
            background,
            subagent_sink,
            mcp_client,
        }
    }

    /// Stop every background task rooted under `old_root` — the workspace
    /// migration path sheds resident tasks so they do not carry into the new
    /// workspace.
    pub(crate) fn stop_background_tasks_for(&self, old_root: &Path) -> Vec<String> {
        self.background.stop_all_for_workspace(old_root)
    }

    pub(crate) async fn reload(&self) -> Result<(), AppCoreError> {
        let settings = self.state.pmid().config();
        let memory_config = settings.agent.memories.clone();
        let memory_root = memory_root(&memory_config);
        self.refresh_memory_tools(&memory_config, &memory_root);

        let plugin_service = PluginService::new(self.state.clone());

        let mut hooks = self.internal_memory_hooks(memory_config, memory_root);
        if settings.agent.hooks.enabled {
            let mut scripts =
                crate::infra::agent::hooks::legacy_hook_scripts(&settings.agent.hooks);
            // Hooks need the synced plugin state (scan_and_sync), gated on
            // hooks.enabled so a background reload never scans when hooks are off.
            let plugins = plugin_service.enabled_agent_hook_plugins().await?;
            scripts.extend(crate::infra::agent::hooks::plugin_hook_scripts(&plugins));
            if let Some(script_hook) = crate::infra::agent::hooks::registered_hook_from_scripts(
                scripts,
                self.state.config(),
            ) {
                hooks.push(script_hook);
            }
        }
        self.runtime.replace_hooks(hooks);

        // B-7: sync `plugin__<id>__<cap>` proxies with the installed + enabled
        // plugin sets. Uses a READ-ONLY manifest scan (no state upsert) so the
        // background reload cannot race a host/test-seeded plugin state.
        // Enabled plugins' proxies are active; disabled ones stay registered
        // but PENDING (projection-gated on `ToolServiceKey::PluginEnabled`);
        // uninstalled ones are swept.
        let (capability_sources, enabled_plugin_ids) =
            plugin_service.capability_sources_with_enablement_readonly().await?;
        let capability_port: Arc<dyn slab_agent::PluginToolPort> =
            Arc::new(crate::infra::agent::plugin_capability::PluginServiceCapabilityPort::new(
                plugin_service,
            ));
        crate::infra::agent::plugin_capability::sync_plugin_capability_tools(
            &self.tool_router,
            capability_port,
            &capability_sources,
            &enabled_plugin_ids,
        );
        self.sync_mcp_tools().await;
        Ok(())
    }

    /// Re-sync the `mcp__*` proxy registrations with the MCP client:
    ///
    /// - Probe every configured server (tolerant refresh — a dead server no
    ///   longer fails the whole refresh) and flip each server's
    ///   [`slab_agent::ToolServiceKey::McpServer`] dep to its health, so a
    ///   dead server's proxies go PENDING (hidden from the projections,
    ///   healing on a later probe) instead of staying discoverable-but-erroring.
    /// - Register proxies for tools that entered the cache since the last sync
    ///   (bootstrap's synchronous registration runs before the async connects
    ///   settle, so this is where `mcp__*` proxies normally appear).
    async fn sync_mcp_tools(&self) {
        use slab_agent::ToolHandler as _;

        let Some(client) = &self.mcp_client else {
            return;
        };
        let health = client.refresh_and_probe_servers().await;
        for (server, healthy) in health {
            self.tool_router
                .set_dep_satisfied(slab_agent::ToolServiceKey::McpServer(server), healthy);
        }
        for spec in client.cached_tools().await {
            let tool = slab_agent_tools::McpProxyTool::new(Arc::clone(client), spec);
            if self.tool_router.get(tool.name()).is_some() {
                // Same conflict-skip as the bootstrap registration.
                continue;
            }
            self.tool_router.register(Box::new(tool));
        }
    }

    fn refresh_memory_tools(&self, config: &AgentMemoriesConfig, memory_root: &Path) {
        let workspace_root = workspace_root_from_config_explicit(self.state.config());
        self.refresh_memory_tools_at(config, memory_root, workspace_root);
    }

    /// The memory file-tool overlay (extra roots) registered against an
    /// EXPLICIT workspace root — `refresh_workspace_tools` passes the root the
    /// UI just opened/closed instead of the config-derived one.
    fn refresh_memory_tools_at(
        &self,
        config: &AgentMemoriesConfig,
        memory_root: &Path,
        workspace_root: Option<PathBuf>,
    ) {
        let extra_roots = if config.enabled { vec![memory_root.to_path_buf()] } else { Vec::new() };
        self.tool_router.register(Box::new(slab_agent_tools::ReadFileTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        self.tool_router.register(Box::new(slab_agent_tools::WriteFileTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        self.tool_router.register(Box::new(slab_agent_tools::ListDirTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        self.tool_router.register(Box::new(slab_agent_tools::FileGlobTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots.clone(),
        )));
        self.tool_router.register(Box::new(slab_agent_tools::GrepTool::new_with_extra_roots(
            workspace_root.clone(),
            extra_roots,
        )));
        // The memory_note tool has no plain fallback — register it at the
        // current project's notes dir, or retire it outright when memory is
        // off (same retirement pattern as the workspace git tools above).
        if config.enabled {
            self.tool_router.register(Box::new(
                slab_agent_memories::note_tool::MemoryNoteTool::new(
                    super::memory_project::memory_notes_dir(memory_root, workspace_root.as_deref()),
                ),
            ));
        } else {
            self.tool_router.unregister(slab_agent_memories::note_tool::MEMORY_NOTE_TOOL_NAME);
        }
    }

    /// Re-point the live agent at a new workspace root (UI open/close):
    /// swap the exec-policy rules to the new root, rebuild the sandbox driver
    /// and the workspace-bound registrations (shell / verify / git / the memory
    /// file-tool overlay; apply_patch re-registers rooted-or-cwd-degraded like
    /// the other file tools), and swap the thread context future threads spawn
    /// with. Already-running threads keep their frozen `ToolContext` — the
    /// workspace-migration path interrupts them before the switch. The
    /// exec-policy engine itself is NOT rebuilt (rebuilding mid-flight would
    /// churn the per-thread modes and the approval state): only its two rule
    /// partitions are replaced, read from the rules dir for the new root.
    pub(crate) fn refresh_workspace_tools(&self, root: Option<PathBuf>) {
        let rules_dir = self.state.config().exec_rules_dir.clone();
        let (workspace_rules, global_rules) =
            super::exec_policy::load_rule_partitions(&rules_dir, root.as_deref());
        self.runtime.control().exec_policy().replace_rules(
            root.as_deref(),
            workspace_rules,
            global_rules,
        );

        let settings = self.state.pmid().config();
        let permissions = settings.agent.permissions.clone();
        let offline = settings.agent.offline;
        let shell_config = settings.agent.tools.shell.clone();
        let memory_config = settings.agent.memories.clone();
        drop(settings);

        let driver =
            super::bootstrap::build_workspace_sandbox_driver(&permissions, root.as_deref());
        let launcher = match shell_config.launcher {
            slab_config::ShellLauncherKind::Auto => slab_agent_tools::ShellLauncher::Auto,
            slab_config::ShellLauncherKind::Bash => slab_agent_tools::ShellLauncher::Bash,
            slab_config::ShellLauncherKind::PowerShell => {
                slab_agent_tools::ShellLauncher::PowerShell
            }
            slab_config::ShellLauncherKind::Cmd => slab_agent_tools::ShellLauncher::Cmd,
        };

        self.tool_router.register(Box::new(
            slab_agent_tools::ShellTool::new(
                root.clone(),
                driver.clone(),
                launcher,
                shell_config.bash_path,
            )
            .with_background(Arc::clone(&self.background)),
        ));
        self.tool_router.register(Box::new(slab_agent_tools::VerifyTool::new(driver.clone())));
        // apply_patch re-registers on every refresh (rooted, or cwd-degraded
        // when unbound) so a retired root never lingers in the router.
        self.tool_router.register(Box::new(slab_agent_tools::ApplyPatchTool::new(root.clone())));
        match root.clone() {
            Some(root) => {
                self.tool_router.register(Box::new(slab_agent_tools::GitStatusTool::new(
                    root.clone(),
                    driver.clone(),
                )));
                self.tool_router.register(Box::new(slab_agent_tools::GitDiffTool::new(
                    root.clone(),
                    driver.clone(),
                )));
                self.tool_router
                    .register(Box::new(slab_agent_tools::GitCommitTool::new(root, driver)));
            }
            None => {
                // Closed: the workspace-bound git tools must not keep
                // operating on the retired root.
                for name in ["git_status", "git_diff", "git_commit"] {
                    self.tool_router.unregister(name);
                }
            }
        }

        // Memory file-tool overlay at the new root (same replay as reload()).
        let memory_root = memory_root(&memory_config);
        self.refresh_memory_tools_at(&memory_config, &memory_root, root.clone());

        // Swap the thread context for future spawns (workspace ref + offline).
        let thread_context = match root {
            Some(root) => {
                let workspace = slab_agent::WorkspaceRef { root, session_id: None };
                slab_agent::AgentThreadContext::new()
                    .with_workspace(workspace)
                    .with_offline(offline)
            }
            None => slab_agent::AgentThreadContext::new().with_offline(offline),
        };
        self.runtime.control().replace_thread_context(thread_context);
    }

    fn internal_memory_hooks(
        &self,
        memory_config: AgentMemoriesConfig,
        memory_root: PathBuf,
    ) -> Vec<Arc<dyn AgentHook>> {
        let memory_pipeline = crate::infra::agent::memory::AgentMemoryPipeline::new(
            Arc::clone(self.state.store()),
            Arc::clone(&self.rollout),
            Arc::clone(&self.rollout_store),
            Arc::new(self.state.clone()),
            memory_config.clone(),
            memory_root.clone(),
            Arc::clone(&self.background),
            Arc::clone(&self.subagent_sink),
        );
        memory_pipeline.set_control(self.runtime.control());
        let shell_config = self.state.pmid().config().agent.tools.shell.clone();
        let shell = crate::infra::agent::context::shell_kind(
            shell_config.launcher,
            shell_config.bash_path.clone(),
        );
        let exec_policy = self.runtime.control().exec_policy();
        // The memory read-side instruction is folded into the context hook
        // (AppContextSources::memory_context); only the write-side pipeline stays.
        vec![
            Arc::new(crate::infra::agent::memory::AgentMemoryStartupHook::new(memory_pipeline)),
            Arc::new(slab_agent_context::ContextInstructionHook::new(Arc::new(
                crate::infra::agent::context::AppContextSources::new(
                    self.state.clone(),
                    shell,
                    exec_policy,
                    memory_config,
                    memory_root,
                    Arc::clone(&self.tool_router),
                ),
            ))),
        ]
    }
}

fn memory_root(config: &AgentMemoriesConfig) -> PathBuf {
    config
        .memory_root
        .as_deref()
        .and_then(normalize_non_empty_path)
        .unwrap_or_else(|| slab_utils::app_home::app_home_dir().join("memories"))
}

fn normalize_non_empty_path(value: &str) -> Option<PathBuf> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use slab_config::{
        LaunchProfile, ResolvedLaunchSpec, ResolvedRuntimeEndpoints, RuntimeTransportMode,
    };
    use slab_exec_policy::{ApprovalScope, ExecDecision, ExecPolicyPort, OperationDescriptor};

    use super::AgentRuntimeReloader;
    use crate::context::AppContext;
    use crate::infra::rpc::gateway::GrpcGateway;
    use crate::runtime_supervisor::RuntimeSupervisorStatus;
    use crate::test_support::TestAppCore;

    /// A workspace-less agent (startup root `None`) with its reloader and exec
    /// policy, plus two existing workspace directories to switch between.
    async fn workspace_less_agent()
    -> (AgentRuntimeReloader, Arc<dyn ExecPolicyPort>, PathBuf, PathBuf) {
        let app = TestAppCore::new_with_workspace_root(None).await;
        let base = app.model_state.config().session_state_dir.clone();
        let workspace_a = PathBuf::from(&base).join("ws-a");
        let workspace_b = PathBuf::from(&base).join("ws-b");
        std::fs::create_dir_all(&workspace_a).expect("workspace a");
        std::fs::create_dir_all(&workspace_b).expect("workspace b");

        let context = AppContext::new(
            Arc::clone(app.model_state.config()),
            Arc::clone(&app.pmid),
            Arc::new(GrpcGateway::default()),
            Arc::new(RuntimeSupervisorStatus::from_launch_spec(&ResolvedLaunchSpec {
                profile: LaunchProfile::Server,
                transport: RuntimeTransportMode::Http,
                runtime_log_dir: PathBuf::from(&base).join("runtime-logs"),
                runtime_ipc_dir: None,
                extra_dirs: Vec::new(),
                children: Vec::new(),
                endpoints: ResolvedRuntimeEndpoints::default(),
                gateway: None,
            })),
            Arc::clone(&app.store),
        );
        let agent =
            crate::infra::agent::bootstrap::build_agent_bootstrap(&context, Arc::clone(&app.store));
        let reloader = agent.runtime;
        let exec_policy = reloader.runtime.control().exec_policy();
        std::mem::forget(app);
        (reloader, exec_policy, workspace_a, workspace_b)
    }

    fn shell_in(command: &str, workspace: &std::path::Path) -> OperationDescriptor {
        OperationDescriptor::shell(command).with_workspace(Some(workspace.to_path_buf()))
    }

    fn write_rule(path: &std::path::Path, line: &str) {
        std::fs::write(path, format!("{line}\n")).expect("write rule file");
    }

    // POL-01: the engine is built once, so rules of a workspace opened at run
    // time (startup root `None`) must be loaded when it is opened.
    #[tokio::test]
    async fn refresh_workspace_tools_loads_the_rules_of_the_opened_workspace() {
        let (reloader, exec_policy, workspace_a, _workspace_b) = workspace_less_agent().await;
        let rules_dir = reloader.state.config().exec_rules_dir.clone();
        write_rule(
            &rules_dir.join(slab_exec_policy::workspace_rules_filename(&workspace_a)),
            "shell allow prefix cargo test",
        );

        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("cargo test -p x", &workspace_a)).await,
            ExecDecision::RequireApproval
        );

        reloader.refresh_workspace_tools(Some(workspace_a.clone()));

        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("cargo test -p x", &workspace_a)).await,
            ExecDecision::Allow
        );
    }

    // POL-01: a rule remembered in workspace A must stop applying once another
    // workspace is opened, and come back when A is reopened (from its file).
    #[tokio::test]
    async fn rules_of_a_workspace_stop_applying_after_switching_away() {
        let (reloader, exec_policy, workspace_a, workspace_b) = workspace_less_agent().await;

        reloader.refresh_workspace_tools(Some(workspace_a.clone()));
        exec_policy
            .remember(
                "t1",
                &shell_in("cargo test -p x", &workspace_a),
                ApprovalScope::AlwaysInWorkspace,
            )
            .await;
        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("cargo test -p x", &workspace_a)).await,
            ExecDecision::Allow
        );

        // Another workspace: the same command asks again, for a thread of the
        // new workspace and for a lingering thread of the old one alike.
        reloader.refresh_workspace_tools(Some(workspace_b.clone()));
        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("cargo test -p x", &workspace_b)).await,
            ExecDecision::RequireApproval
        );
        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("cargo test -p x", &workspace_a)).await,
            ExecDecision::RequireApproval
        );

        // Back in A: the rule was persisted to A's file, so it applies again.
        reloader.refresh_workspace_tools(Some(workspace_a.clone()));
        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("cargo test -p x", &workspace_a)).await,
            ExecDecision::Allow
        );
    }

    // POL-01: closing the workspace leaves only the global rules.
    #[tokio::test]
    async fn closing_the_workspace_leaves_only_the_global_rules() {
        let (reloader, exec_policy, workspace_a, _workspace_b) = workspace_less_agent().await;
        let rules_dir = reloader.state.config().exec_rules_dir.clone();
        write_rule(
            &rules_dir.join(slab_exec_policy::workspace_rules_filename(&workspace_a)),
            "shell allow prefix cargo test",
        );
        write_rule(&rules_dir.join("default.rules"), "shell allow prefix git status");

        reloader.refresh_workspace_tools(Some(workspace_a.clone()));
        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("cargo test -p x", &workspace_a)).await,
            ExecDecision::Allow
        );
        assert_eq!(
            exec_policy.evaluate("t1", &shell_in("git status", &workspace_a)).await,
            ExecDecision::Allow
        );

        reloader.refresh_workspace_tools(None);
        assert_eq!(
            exec_policy.evaluate("t1", &OperationDescriptor::shell("cargo test -p x")).await,
            ExecDecision::RequireApproval
        );
        assert_eq!(
            exec_policy.evaluate("t1", &OperationDescriptor::shell("git status")).await,
            ExecDecision::Allow
        );
    }
}
