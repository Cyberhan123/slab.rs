//! Git tools backed by `slab-git`.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use slab_agent::{AgentError, ToolContext, ToolOutput, TypedTool};
use slab_git::GitRepository;
#[cfg(test)]
use slab_sandboxing::PassThroughDriver;
use slab_sandboxing::SandboxDriver;

/// Arguments for the `git_diff` tool.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct GitDiffArgs {
    /// Optional relative path to diff.
    path: Option<String>,
    /// Return staged changes when true.
    #[serde(default)]
    staged: bool,
}

/// Arguments for the `git_commit` tool.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct GitCommitArgs {
    /// Commit message.
    message: String,
}

pub struct GitStatusTool {
    workspace_root: PathBuf,
    sandbox_driver: Option<Arc<dyn SandboxDriver>>,
}

impl GitStatusTool {
    pub fn new(workspace_root: PathBuf, sandbox_driver: Option<Arc<dyn SandboxDriver>>) -> Self {
        Self { workspace_root, sandbox_driver }
    }
}

#[async_trait]
impl TypedTool for GitStatusTool {
    // No-arg tool: `Value` keeps any stray arguments tolerated at parse
    // time (an empty struct would reject non-object calls), and the empty
    // object schema is the normalized default for `Value`.
    type Input = serde_json::Value;
    fn name(&self) -> &str {
        "git_status"
    }

    /// Pure read — safe to run concurrently with other read-only calls.
    fn is_concurrency_safe(&self, _arguments: &serde_json::Value) -> bool {
        true
    }

    fn description(&self) -> &str {
        "Return the current Git status for the configured workspace."
    }

    async fn execute(
        &self,
        _ctx: &ToolContext,
        _arguments: serde_json::Value,
    ) -> Result<ToolOutput, AgentError> {
        let status =
            GitRepository::new_with_driver(&self.workspace_root, self.sandbox_driver.clone())
                .status()
                .await
                .map_err(to_tool_error)?;
        Ok(json_output(&status)?)
    }
}

pub struct GitDiffTool {
    workspace_root: PathBuf,
    sandbox_driver: Option<Arc<dyn SandboxDriver>>,
}

impl GitDiffTool {
    pub fn new(workspace_root: PathBuf, sandbox_driver: Option<Arc<dyn SandboxDriver>>) -> Self {
        Self { workspace_root, sandbox_driver }
    }
}

#[async_trait]
impl TypedTool for GitDiffTool {
    type Input = GitDiffArgs;
    fn name(&self) -> &str {
        "git_diff"
    }

    /// Pure read — safe to run concurrently with other read-only calls.
    fn is_concurrency_safe(&self, _arguments: &serde_json::Value) -> bool {
        true
    }

    fn description(&self) -> &str {
        "Return a staged or unstaged Git diff for the configured workspace."
    }

    async fn execute(
        &self,
        _ctx: &ToolContext,
        args: GitDiffArgs,
    ) -> Result<ToolOutput, AgentError> {
        let diff =
            GitRepository::new_with_driver(&self.workspace_root, self.sandbox_driver.clone())
                .diff(args.path.as_deref(), args.staged)
                .await
                .map_err(to_tool_error)?;
        Ok(json_output(&diff)?)
    }
}

pub struct GitCommitTool {
    workspace_root: PathBuf,
    sandbox_driver: Option<Arc<dyn SandboxDriver>>,
}

impl GitCommitTool {
    pub fn new(workspace_root: PathBuf, sandbox_driver: Option<Arc<dyn SandboxDriver>>) -> Self {
        Self { workspace_root, sandbox_driver }
    }
}

#[async_trait]
impl TypedTool for GitCommitTool {
    type Input = GitCommitArgs;
    fn name(&self) -> &str {
        "git_commit"
    }

    fn description(&self) -> &str {
        "Stage all workspace changes and commit them with the provided message."
    }

    fn describe_operation(&self, arguments: &Value) -> Option<slab_agent::OperationDescriptor> {
        let message = arguments.get("message").and_then(Value::as_str)?;
        Some(
            slab_agent::OperationDescriptor::file_edit(format!("git_commit: {message}"))
                .with_workspace(Some(self.workspace_root.clone())),
        )
    }

    fn category(&self) -> slab_agent::OperationCategory {
        slab_agent::OperationCategory::FileEdit
    }

    async fn execute(
        &self,
        _ctx: &ToolContext,
        args: GitCommitArgs,
    ) -> Result<ToolOutput, AgentError> {
        let result =
            GitRepository::new_with_driver(&self.workspace_root, self.sandbox_driver.clone())
                .commit_all(&args.message)
                .await
                .map_err(to_tool_error)?;
        Ok(json_output(&result)?)
    }
}

fn json_output<T: serde::Serialize>(value: &T) -> Result<ToolOutput, AgentError> {
    Ok(ToolOutput {
        content: serde_json::to_string(value)
            .map_err(|error| AgentError::ToolExecution(error.to_string()))?,
        metadata: None,
    })
}

fn to_tool_error(error: slab_git::GitError) -> AgentError {
    AgentError::ToolExecution(error.to_string())
}

#[cfg(test)]
mod tests {
    use slab_agent::ToolHandler;
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };

    use serde_json::{Value, json};

    use super::*;

    fn ctx() -> ToolContext {
        ToolContext::for_thread("thread").build()
    }

    #[test]
    fn git_commit_describes_file_edit_operation() {
        let tool = GitCommitTool::new(PathBuf::from("."), None);

        let desc = ToolHandler::describe_operation(&tool, &json!({"message": "fix quoted path"}))
            .expect("descriptor");

        assert_eq!(desc.category, slab_agent::OperationCategory::FileEdit);
        assert_eq!(desc.subject, "git_commit: fix quoted path");
        assert!(ToolHandler::describe_operation(&tool, &json!({"message": false})).is_none());
    }

    #[tokio::test]
    async fn git_commit_requires_message_before_touching_repository() {
        let tool = GitCommitTool::new(PathBuf::from("missing-workspace"), None);

        let error =
            ToolHandler::execute(&tool, &ctx(), &json!({})).await.expect_err("missing message");

        assert_eq!(error.to_string(), "tool execution error: missing 'message' argument");
    }

    #[tokio::test]
    async fn git_diff_rejects_escape_and_git_internal_paths() {
        let root = temp_root("diff_paths");
        let tool = GitDiffTool::new(root.clone(), None);

        let escape = ToolHandler::execute(&tool, &ctx(), &json!({"path": "../outside.txt"}))
            .await
            .expect_err("parent escape rejected");
        assert!(escape.to_string().contains("invalid path"));

        let internal = ToolHandler::execute(&tool, &ctx(), &json!({"path": ".git/config"}))
            .await
            .expect_err("git internals rejected");
        assert!(internal.to_string().contains("Git internals cannot be edited"));

        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn git_status_tool_returns_json_for_non_repository() {
        let root = temp_root("status_non_repo");
        // The driver a session with a sandbox hands the tool; `None` is refused.
        let tool = GitStatusTool::new(root.clone(), Some(Arc::new(PassThroughDriver)));

        let output = ToolHandler::execute(&tool, &ctx(), &json!({})).await.expect("status output");
        let value: Value = serde_json::from_str(&output.content).expect("json output");

        assert!(value["available"].is_boolean());
        assert_eq!(value["entries"], json!([]));
        assert!(value["message"].is_string() || value["message"].is_null());

        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn git_tools_refuse_to_run_without_a_sandbox_driver() {
        // `None` is what the agent bootstrap hands out when no sandbox is bound
        // to the session. It used to mean "run unsandboxed"; git must not start.
        let root = temp_root("status_no_sandbox");
        let tool = GitStatusTool::new(root.clone(), None);

        let error = ToolHandler::execute(&tool, &ctx(), &json!({}))
            .await
            .expect_err("refused without a sandbox driver");

        assert!(error.to_string().contains("no sandbox is bound"), "{error}");

        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn git_diff_tool_reports_untracked_file_diff_when_git_is_available() {
        let root = temp_root("diff_untracked");
        if run_git(&root, &["init"]).is_none() {
            let _ = fs::remove_dir_all(root);
            return;
        }
        fs::write(root.join("note.txt"), "hello\n").expect("write untracked file");
        let tool = GitDiffTool::new(root.clone(), Some(Arc::new(PassThroughDriver)));

        let output =
            ToolHandler::execute(&tool, &ctx(), &json!({"path": "note.txt", "staged": false}))
                .await
                .expect("diff output");
        let value: Value = serde_json::from_str(&output.content).expect("json output");

        assert_eq!(value["path"], "note.txt");
        assert_eq!(value["staged"], false);
        assert!(value["diff"].as_str().expect("diff").contains("+hello"));

        let _ = fs::remove_dir_all(root);
    }

    fn temp_root(name: &str) -> PathBuf {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!(
            "slab_agent_tools_git_{name}_{}_{}",
            std::process::id(),
            nonce
        ));
        fs::create_dir_all(&root).expect("create temp root");
        root
    }

    fn run_git(root: &Path, args: &[&str]) -> Option<std::process::Output> {
        Command::new("git").arg("-C").arg(root).args(args).output().ok()
    }
}
