//! Concrete `slab-exec-policy` wiring for the app host: a DB-backed rule store
//! (filesystem rules + a SQLite `hash-<workspace>.rules → path` mapping) and a
//! builder that constructs the [`ExecPolicyEngine`] injected into `AgentControl`.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use slab_exec_policy::{
    ApprovalScope, ExecPolicyEngine, ExecPolicyPort, FsRuleStore, PermissionBaseline, Rule,
    RuleSet, RuleStore, RuleStoreError,
};
use tracing::warn;

use crate::infra::db::repository::{AnyStore, ExecRuleWorkspaceStore};

/// DB-backed rule store: filesystem rules (`default.rules` +
/// `hash-<workspace>.rules`) plus a SQLite mapping from per-workspace rules
/// filenames to absolute workspace paths.
pub struct DbRuleStore {
    fs: FsRuleStore,
    db: Arc<AnyStore>,
}

impl DbRuleStore {
    pub fn new(rules_dir: PathBuf, db: Arc<AnyStore>) -> Self {
        Self { fs: FsRuleStore::new(rules_dir), db }
    }
}

#[async_trait]
impl RuleStore for DbRuleStore {
    async fn load(
        &self,
        workspace_root: Option<&std::path::Path>,
    ) -> Result<RuleSet, RuleStoreError> {
        self.fs.load(workspace_root).await
    }

    async fn store(
        &self,
        workspace_root: Option<&std::path::Path>,
        rule: &Rule,
        scope: ApprovalScope,
    ) -> Result<(), RuleStoreError> {
        self.fs.store(workspace_root, rule, scope).await?;
        // Record the workspace mapping so the engine can resolve the hashed
        // rules file back to an absolute workspace path later.
        if scope == ApprovalScope::AlwaysInWorkspace
            && let Some(root) = workspace_root
        {
            let filename = slab_exec_policy::workspace_rules_filename(root);
            if let Err(error) = self.db.remember_workspace(&filename, root).await {
                warn!(error = %error, "failed to record workspace rule mapping");
            }
        }
        Ok(())
    }

    async fn remember_workspace(
        &self,
        rules_filename: &str,
        workspace_path: &std::path::Path,
    ) -> Result<(), RuleStoreError> {
        self.db
            .remember_workspace(rules_filename, workspace_path)
            .await
            .map_err(|error| RuleStoreError::Other(error.to_string()))
    }
}

/// Convert the config-side baseline enum into the runtime policy baseline.
pub fn baseline_from_config(baseline: slab_config::AgentPermissionBaseline) -> PermissionBaseline {
    match baseline {
        slab_config::AgentPermissionBaseline::ReadOnly => PermissionBaseline::ReadOnly,
        slab_config::AgentPermissionBaseline::WorkspaceWrite => PermissionBaseline::WorkspaceWrite,
        slab_config::AgentPermissionBaseline::FullAccess => PermissionBaseline::FullAccess,
    }
}

/// Convert the wire `ApprovalScope` (from `slab-proto`) into the runtime type.
pub fn approval_scope_from_proto(scope: slab_proto::harness::ApprovalScope) -> ApprovalScope {
    match scope {
        slab_proto::harness::ApprovalScope::RunOnce => ApprovalScope::RunOnce,
        slab_proto::harness::ApprovalScope::AlwaysInWorkspace => ApprovalScope::AlwaysInWorkspace,
        slab_proto::harness::ApprovalScope::Always => ApprovalScope::Always,
        slab_proto::harness::ApprovalScope::Deny => ApprovalScope::Deny,
    }
}

/// Convert the wire `PermissionMode` (from `slab-proto`) into the runtime type.
pub fn permission_mode_from_proto(
    mode: slab_proto::harness::PermissionMode,
) -> slab_exec_policy::PermissionMode {
    match mode {
        slab_proto::harness::PermissionMode::RequestApproval => {
            slab_exec_policy::PermissionMode::RequestApproval
        }
        slab_proto::harness::PermissionMode::ApproveForMe => {
            slab_exec_policy::PermissionMode::ApproveForMe
        }
        slab_proto::harness::PermissionMode::FullControl => {
            slab_exec_policy::PermissionMode::FullControl
        }
        slab_proto::harness::PermissionMode::Custom => slab_exec_policy::PermissionMode::Custom,
    }
}

/// Build the [`ExecPolicyEngine`] wired with the DB-backed rule store and the
/// current workspace's rules. Loads `default.rules` + the workspace's
/// `hash-<workspace>.rules` lazily (never the whole directory). Synchronous
/// because the app-context constructor that calls bootstrap is synchronous.
pub fn build_exec_policy_engine(
    baseline: PermissionBaseline,
    rules_dir: PathBuf,
    db: Arc<AnyStore>,
    workspace_root: Option<PathBuf>,
) -> Arc<dyn ExecPolicyPort> {
    let store = Arc::new(DbRuleStore::new(rules_dir.clone(), db));
    let (workspace_rules, global_rules) =
        load_rule_partitions(&rules_dir, workspace_root.as_deref());
    let policy_rules = load_policy_rules_sync(&rules_dir);
    Arc::new(
        ExecPolicyEngine::new(baseline, global_rules, store)
            .with_workspace_rules(workspace_root.as_deref(), workspace_rules)
            .with_policy_rules(policy_rules),
    )
}

/// Read the two user rule partitions of `rules_dir` for the workspace at
/// `workspace_root`: its `hash-<workspace>.rules`, then the global
/// `default.rules`. Missing files are treated as empty; a file that does not
/// parse is skipped with a warning, the way it always was at startup. Read at
/// startup and again whenever the open workspace changes
/// (`AgentRuntimeReloader::refresh_workspace_tools`).
pub(crate) fn load_rule_partitions(
    rules_dir: &std::path::Path,
    workspace_root: Option<&std::path::Path>,
) -> (RuleSet, RuleSet) {
    let mut workspace_rules = RuleSet::default();

    if let Some(root) = workspace_root {
        let path = rules_dir.join(slab_exec_policy::workspace_rules_filename(root));
        if path.exists() {
            match RuleSet::from_file(&path) {
                Ok(rules) => workspace_rules = rules,
                Err(error) => warn!(error = %error, ?path, "failed to load workspace rules"),
            }
        }
    }

    let mut global_rules = RuleSet::default();
    let default_path = rules_dir.join("default.rules");
    if default_path.exists() {
        match RuleSet::from_file(&default_path) {
            Ok(rules) => global_rules = rules,
            Err(error) => warn!(error = %error, ?default_path, "failed to load default rules"),
        }
    }

    (workspace_rules, global_rules)
}

const POLICY_RULES_FILE: &str = "policy.rules";

/// Synchronously load the enterprise/policy rule partition — a reserved
/// `policy.rules` in the rules dir, read FIRST (highest precedence). Missing ⇒
/// empty; parse errors ⇒ warn + empty. The engine holds this in an immutable
/// partition consulted before user/workspace rules, so a policy `Block` cannot
/// be overridden. The regular loaders read only `default.rules` /
/// `hash-<workspace>.rules` by explicit name, so `policy.rules` never leaks
/// into those sets.
fn load_policy_rules_sync(rules_dir: &std::path::Path) -> RuleSet {
    let path = rules_dir.join(POLICY_RULES_FILE);
    if !path.exists() {
        return RuleSet::default();
    }
    match RuleSet::from_file(&path) {
        Ok(rules) => rules,
        Err(error) => {
            warn!(error = %error, ?path, "failed to load policy rules");
            RuleSet::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::load_policy_rules_sync;

    #[test]
    fn load_policy_rules_sync_reads_policy_file() {
        let dir = tempfile::tempdir().expect("dir");
        std::fs::write(dir.path().join("policy.rules"), "shell block contains secret\n")
            .expect("write");
        let rules = load_policy_rules_sync(dir.path());
        assert_eq!(rules.len(), 1);
    }

    #[test]
    fn load_policy_rules_sync_missing_is_empty() {
        let dir = tempfile::tempdir().expect("dir");
        assert!(load_policy_rules_sync(dir.path()).is_empty());
    }

    #[test]
    fn load_policy_rules_sync_does_not_load_default_rules() {
        // Only the reserved policy.rules is read by this loader — default.rules
        // must not bleed into the policy partition.
        let dir = tempfile::tempdir().expect("dir");
        std::fs::write(dir.path().join("default.rules"), "shell allow prefix cargo\n")
            .expect("write");
        assert!(load_policy_rules_sync(dir.path()).is_empty());
    }
}
