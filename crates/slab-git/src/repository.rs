use std::{
    collections::BTreeMap,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::Context;
use once_cell::sync::Lazy;
use regex::Regex;
use similar::{ChangeTag, TextDiff};
use slab_sandboxing::{PassThroughDriver, SandboxDriver, SandboxedOutput, spawn_sandboxed_option};
use slab_utils::string::{decode_truncated_output, truncate_output_prefix};
use tracing::debug;
use walkdir::WalkDir;

use crate::types::{
    GitCommitOptions, GitCommitResult, GitDiff, GitError, GitFileStatus, GitOperationResult,
    GitPathDiff, GitRepositoryMetadata, GitStatus, GitStatusEntry, GitStatusSummary,
};

const MAX_GIT_DIFF_BYTES: usize = 256 * 1024;

static GIT_INTERNAL_PATH: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(^|/)\.git(/|$)").expect("valid git internal path regex"));

pub struct GitRepository {
    root: PathBuf,
    driver: Option<Arc<dyn SandboxDriver>>,
    /// Whether this is the host's own use of git (see [`GitRepository::new`]). The host never
    /// runs what the repository's own configuration asks for; the agent-driven path is left as
    /// it is, because there a sandbox is in charge of what runs.
    host_driven: bool,
}

impl GitRepository {
    /// A repository for the host's own use — the git actions of the workspace
    /// page, run on the user's behalf. They always ran as the server process,
    /// so they take the pass-through driver outright.
    ///
    /// The repository's configuration is data the agent may have written (it is
    /// writable whenever `.git` is), so it is not obeyed where it would run a
    /// program: hooks are looked up in a directory that is never populated and
    /// the built-in fsmonitor is off on every call, and diffs and blob reads do
    /// not use textconv or external diff drivers. Credential helpers, URL
    /// rewrites and clean/smudge filters keep working.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), driver: Some(Arc::new(PassThroughDriver)), host_driven: true }
    }

    /// Construct for the agent-driven path, which runs through the sandbox
    /// driver the session is bound to. `None` — no sandbox — makes every
    /// command a refusal (see [`spawn_sandboxed_option`]); it does not fall
    /// back to running unsandboxed.
    pub fn new_with_driver(
        root: impl Into<PathBuf>,
        driver: Option<Arc<dyn SandboxDriver>>,
    ) -> Self {
        Self { root: root.into(), driver, host_driven: false }
    }

    pub fn metadata(&self) -> Result<Option<GitRepositoryMetadata>, GitError> {
        let repo = match gix::discover(&self.root) {
            Ok(repo) => repo,
            Err(error) => {
                let message = error.to_string();
                if message.contains("Could not find repository")
                    || message.contains("not a git repository")
                {
                    return Ok(None);
                }
                return Err(GitError::RepositoryDiscovery(message));
            }
        };

        let repository_root =
            repo.workdir().unwrap_or_else(|| repo.path()).to_string_lossy().into_owned();
        let git_dir = repo.path().to_string_lossy().into_owned();
        let branch = repo
            .head_name()
            .map_err(|error| GitError::RepositoryDiscovery(error.to_string()))?
            .map(|name| name.shorten().to_string());

        Ok(Some(GitRepositoryMetadata {
            repository_root,
            git_dir,
            branch,
            discovered_at: chrono::Utc::now().to_rfc3339(),
        }))
    }

    pub async fn status(&self) -> Result<GitStatus, GitError> {
        let porcelain = match git_output(
            self.host_driven,
            self.driver.as_ref(),
            &self.root,
            &["status", "--porcelain=v1", "-b"],
        )
        .await
        {
            Ok(output) => output,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(GitStatus {
                    available: false,
                    message: Some("Git is not available on PATH.".to_string()),
                    ..GitStatus::default()
                });
            }
            Err(error) => return Err(GitError::Io(error)),
        };

        if !porcelain.success() {
            let message = output_message(&porcelain);
            return Ok(GitStatus {
                available: true,
                message: Some(if message.is_empty() {
                    "The workspace is not a Git repository.".to_string()
                } else {
                    message
                }),
                ..GitStatus::default()
            });
        }

        let mut metadata = self.metadata()?;
        if metadata.is_none() {
            metadata = metadata_from_git(self.host_driven, self.driver.as_ref(), &self.root).await;
        }
        if let Err(error) = validate_status_with_gix(&self.root) {
            debug!(%error, "gix status read failed; using git porcelain status");
        }

        let raw = String::from_utf8_lossy(&porcelain.stdout);
        Ok(parse_git_status(
            &raw,
            metadata.as_ref().map(|metadata| metadata.repository_root.clone()),
            metadata.and_then(|metadata| metadata.branch),
        ))
    }

    pub async fn stage(&self, path: &str) -> Result<GitOperationResult, GitError> {
        let relative_path = validate_relative_path(path)?;
        run_git_operation(
            self.host_driven,
            self.driver.as_ref(),
            &self.root,
            &["add", "--", relative_path.as_str()],
        )
        .await?;
        Ok(GitOperationResult { status: self.status().await? })
    }

    pub async fn unstage(&self, path: &str) -> Result<GitOperationResult, GitError> {
        let relative_path = validate_relative_path(path)?;
        run_git_operation(
            self.host_driven,
            self.driver.as_ref(),
            &self.root,
            &["restore", "--staged", "--", relative_path.as_str()],
        )
        .await?;
        Ok(GitOperationResult { status: self.status().await? })
    }

    pub async fn discard(&self, path: &str) -> Result<GitOperationResult, GitError> {
        let relative_path = validate_relative_path(path)?;
        // `restore` revives a deleted file from the index; if that fails (e.g.
        // untracked file with no index entry), fall back to `clean -fd`.
        if run_git_operation(
            self.host_driven,
            self.driver.as_ref(),
            &self.root,
            &["restore", "--staged", "--worktree", "--", relative_path.as_str()],
        )
        .await
        .is_err()
        {
            run_git_operation(
                self.host_driven,
                self.driver.as_ref(),
                &self.root,
                &["clean", "-fd", "--", relative_path.as_str()],
            )
            .await?;
        }
        Ok(GitOperationResult { status: self.status().await? })
    }

    pub async fn diff(&self, path: Option<&str>, staged: bool) -> Result<GitDiff, GitError> {
        let relative_path = path.map(validate_relative_path).transpose()?;
        let mut args = vec!["diff"];
        if self.host_driven {
            // The stored bytes, not what a textconv or external driver of the repository makes of
            // them (a Git LFS pointer reads as pointer text).
            args.extend(["--no-textconv", "--no-ext-diff"]);
        }
        if staged {
            args.push("--cached");
        }
        if let Some(path) = relative_path.as_deref() {
            args.extend(["--", path]);
        }
        let output = git_output(self.host_driven, self.driver.as_ref(), &self.root, &args).await?;
        if !output.success() {
            return Err(GitError::CommandFailed(output_message(&output)));
        }

        let mut diff = decode_truncated_output(&output.stdout, MAX_GIT_DIFF_BYTES);
        if diff.trim().is_empty()
            && !staged
            && let Some(path) = relative_path.as_deref()
            && is_untracked_git_path(self.host_driven, self.driver.as_ref(), &self.root, path)
                .await?
        {
            diff = untracked_path_diff(&self.root, path)?;
        }

        Ok(GitDiff { path: relative_path, staged, diff })
    }

    pub async fn path_diff(&self, path: &str, staged: bool) -> Result<GitPathDiff, GitError> {
        let diff = self.diff(Some(path), staged).await?;
        let path = diff.path.unwrap_or_default();
        let (original_content, modified_content) =
            path_diff_contents(self.host_driven, self.driver.as_ref(), &self.root, &path, staged)
                .await?;
        Ok(GitPathDiff {
            path,
            staged: diff.staged,
            diff: diff.diff,
            original_content,
            modified_content,
        })
    }

    pub async fn commit(
        &self,
        message: &str,
        options: GitCommitOptions,
    ) -> Result<GitCommitResult, GitError> {
        let message = message.trim();
        if message.is_empty() {
            return Err(GitError::CommandFailed("commit message cannot be empty".to_string()));
        }

        let status = self.status().await?;
        if options.auto_stage_when_index_empty && should_stage_all_before_commit(&status) {
            run_git_operation(
                self.host_driven,
                self.driver.as_ref(),
                &self.root,
                &["add", "--all"],
            )
            .await?;
        }

        run_git_operation(
            self.host_driven,
            self.driver.as_ref(),
            &self.root,
            &["commit", "-m", message],
        )
        .await?;
        let status = self.status().await?;
        if options.push_after_clean_commit && should_push_after_commit(&status) {
            run_git_operation(self.host_driven, self.driver.as_ref(), &self.root, &["push"])
                .await?;
            return Ok(GitCommitResult { status: self.status().await? });
        }

        Ok(GitCommitResult { status })
    }

    pub async fn commit_all(&self, message: &str) -> Result<GitCommitResult, GitError> {
        let message = message.trim();
        if message.is_empty() {
            return Err(GitError::CommandFailed("commit message cannot be empty".to_string()));
        }
        run_git_operation(self.host_driven, self.driver.as_ref(), &self.root, &["add", "--all"])
            .await?;
        self.commit(message, GitCommitOptions::agent_default()).await
    }
}

fn validate_relative_path(path: &str) -> Result<String, GitError> {
    let normalized = slab_file::normalize_relative_path(path)
        .map_err(|error| GitError::InvalidPath(error.to_string()))?;
    if GIT_INTERNAL_PATH.is_match(&normalized) {
        return Err(GitError::InvalidPath("Git internals cannot be edited".to_string()));
    }
    Ok(normalized)
}

async fn git_output(
    host_driven: bool,
    driver: Option<&Arc<dyn SandboxDriver>>,
    root: &Path,
    args: &[&str],
) -> std::io::Result<SandboxedOutput> {
    let mut argv: Vec<String> =
        vec!["git".to_owned(), "-C".to_owned(), root.to_string_lossy().into_owned()];
    if host_driven {
        argv.extend(HOST_CONFIG_OVERRIDES.iter().cloned());
    }
    argv.extend(args.iter().map(|arg| (*arg).to_owned()));
    spawn_sandboxed_option(driver, argv, Some(root.to_path_buf()))
        .await
        .map_err(sandbox_error_to_io)
}

/// Global arguments of every host-driven invocation. The repository's configuration is data the
/// agent may have written (`.git` is writable whenever the sandbox does not protect it), so it is
/// not obeyed where it would run a program: hooks are looked up in a directory of the app's own
/// that never holds any, and the built-in fsmonitor is off. A command-line setting outranks
/// anything a repository sets.
static HOST_CONFIG_OVERRIDES: Lazy<[String; 4]> = Lazy::new(|| {
    let hooks = slab_utils::app_home::app_home_dir().join("no-hooks");
    [
        "-c".to_owned(),
        format!("core.hooksPath={}", hooks.to_string_lossy().replace('\\', "/")),
        "-c".to_owned(),
        "core.fsmonitor=false".to_owned(),
    ]
});

/// Map a driver error back to `std::io::Error`. A spawn failure for a missing
/// binary (git not on PATH) is reported as `ErrorKind::NotFound` so callers like
/// [`GitRepository::status`] can degrade gracefully instead of hard-erroring.
fn sandbox_error_to_io(error: slab_sandboxing::SandboxError) -> std::io::Error {
    use slab_sandboxing::SandboxError;
    if let SandboxError::SpawnFailed(message) = &error {
        let lower = message.to_ascii_lowercase();
        if lower.contains("os error 2") || lower.contains("not found") {
            return std::io::Error::from_raw_os_error(2);
        }
    }
    std::io::Error::other(error.to_string())
}

async fn run_git_operation(
    host_driven: bool,
    driver: Option<&Arc<dyn SandboxDriver>>,
    root: &Path,
    args: &[&str],
) -> Result<(), GitError> {
    let output = git_output(host_driven, driver, root, args).await?;
    if output.success() {
        return Ok(());
    }
    Err(GitError::CommandFailed(output_message(&output)))
}

async fn metadata_from_git(
    host_driven: bool,
    driver: Option<&Arc<dyn SandboxDriver>>,
    root: &Path,
) -> Option<GitRepositoryMetadata> {
    let root_output =
        git_output(host_driven, driver, root, &["rev-parse", "--show-toplevel"]).await.ok()?;
    if !root_output.success() {
        return None;
    }
    let repository_root = String::from_utf8_lossy(&root_output.stdout).trim().to_owned();
    if repository_root.is_empty() {
        return None;
    }

    let git_dir = git_output(host_driven, driver, root, &["rev-parse", "--git-dir"])
        .await
        .ok()
        .filter(|output| output.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| Path::new(&repository_root).join(".git").to_string_lossy().into_owned());

    Some(GitRepositoryMetadata {
        branch: None,
        repository_root,
        git_dir,
        discovered_at: chrono::Utc::now().to_rfc3339(),
    })
}

fn validate_status_with_gix(root: &Path) -> Result<(), GitError> {
    let repo =
        gix::discover(root).map_err(|error| GitError::RepositoryDiscovery(error.to_string()))?;
    let iter = repo
        .status(gix::progress::Discard)
        .map_err(|error| GitError::RepositoryStatus(error.to_string()))?
        .untracked_files(gix::status::UntrackedFiles::Files)
        .into_index_worktree_iter(Vec::new())
        .map_err(|error| GitError::RepositoryStatus(error.to_string()))?;

    for item in iter {
        item.map_err(|error| GitError::RepositoryStatus(error.to_string()))?;
    }
    Ok(())
}

fn status_from_entries(
    repository_root: String,
    branch: Option<String>,
    entries: Vec<GitStatusEntry>,
) -> GitStatus {
    let mut merged: BTreeMap<(String, bool), GitStatusEntry> = BTreeMap::new();
    for entry in entries {
        merged.insert((entry.path.clone(), entry.staged), entry);
    }

    let mut entries: Vec<_> = merged.into_values().collect();
    entries.sort_by(|left, right| left.path.cmp(&right.path).then(left.staged.cmp(&right.staged)));

    let mut summary = GitStatusSummary::default();
    for entry in &entries {
        increment_summary(&mut summary, entry.status);
    }

    GitStatus {
        available: true,
        is_repository: true,
        branch,
        repository_root: Some(repository_root),
        message: None,
        summary,
        entries,
    }
}

async fn is_untracked_git_path(
    host_driven: bool,
    driver: Option<&Arc<dyn SandboxDriver>>,
    root: &Path,
    relative_path: &str,
) -> Result<bool, GitError> {
    let output = git_output(
        host_driven,
        driver,
        root,
        &["ls-files", "--others", "--exclude-standard", "--", relative_path],
    )
    .await?;
    if !output.success() {
        return Err(GitError::CommandFailed(output_message(&output)));
    }
    Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
}

fn untracked_path_diff(root: &Path, relative_path: &str) -> Result<String, GitError> {
    let path = root.join(relative_path);
    let metadata = path.metadata()?;
    if metadata.is_dir() {
        return untracked_directory_diff(root, relative_path);
    }

    let content = std::fs::read_to_string(&path).unwrap_or_else(|_| String::new());
    Ok(render_added_file_diff(relative_path, &content))
}

async fn path_diff_contents(
    host_driven: bool,
    driver: Option<&Arc<dyn SandboxDriver>>,
    root: &Path,
    relative_path: &str,
    staged: bool,
) -> Result<(String, String), GitError> {
    if !staged && is_untracked_git_path(host_driven, driver, root, relative_path).await? {
        return Ok(("".to_string(), read_worktree_text(root, relative_path)?));
    }

    let original_revision =
        if staged { format!("HEAD:{relative_path}") } else { format!(":{relative_path}") };
    let original_content = read_git_blob(host_driven, driver, root, &original_revision).await?;
    let modified_content = if staged {
        read_git_blob(host_driven, driver, root, &format!(":{relative_path}")).await?
    } else {
        read_worktree_text(root, relative_path)?
    };

    Ok((original_content, modified_content))
}

async fn read_git_blob(
    host_driven: bool,
    driver: Option<&Arc<dyn SandboxDriver>>,
    root: &Path,
    revision: &str,
) -> Result<String, GitError> {
    let output = git_output(host_driven, driver, root, &["cat-file", "-e", revision]).await?;
    if !output.success() {
        return Ok(String::new());
    }

    // The host reads the stored bytes; the agent-driven path keeps asking for textconv.
    let mut args = vec!["show", if host_driven { "--no-textconv" } else { "--textconv" }, revision];
    if host_driven {
        args.push("--no-ext-diff");
    }
    let output = git_output(host_driven, driver, root, &args).await?;
    if output.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(GitError::CommandFailed(output_message(&output)))
}

fn read_worktree_text(root: &Path, relative_path: &str) -> Result<String, GitError> {
    let path = root.join(relative_path);
    if !path.exists() {
        return Ok(String::new());
    }
    if path.is_dir() {
        return Ok(String::new());
    }
    Ok(std::fs::read_to_string(path).unwrap_or_default())
}

fn untracked_directory_diff(root: &Path, relative_path: &str) -> Result<String, GitError> {
    let mut output = String::new();
    for entry in WalkDir::new(root.join(relative_path)).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .with_context(|| format!("failed to strip workspace root from {}", path.display()))
            .map_err(|error| GitError::InvalidPath(error.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        let content = std::fs::read_to_string(path).unwrap_or_else(|_| String::new());
        output.push_str(&render_added_file_diff(&relative, &content));
    }
    Ok(truncate_output_prefix(output, MAX_GIT_DIFF_BYTES))
}

fn render_added_file_diff(relative_path: &str, content: &str) -> String {
    let diff = TextDiff::from_lines("", content);
    let mut output =
        format!("diff --git a/{relative_path} b/{relative_path}\nnew file mode 100644\n");
    output.push_str("--- /dev/null\n");
    output.push_str(&format!("+++ b/{relative_path}\n"));
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Delete => output.push('-'),
            ChangeTag::Insert => output.push('+'),
            ChangeTag::Equal => output.push(' '),
        }
        output.push_str(change.value());
    }
    truncate_output_prefix(output, MAX_GIT_DIFF_BYTES)
}

fn output_message(output: &SandboxedOutput) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !stderr.is_empty() {
        return stderr;
    }
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn parse_git_status(
    raw: &str,
    repository_root: Option<String>,
    fallback_branch: Option<String>,
) -> GitStatus {
    let mut branch = fallback_branch;
    let mut entries = Vec::new();

    for line in raw.lines() {
        if let Some(parsed_branch) = parse_branch_line(line) {
            branch = Some(parsed_branch);
            continue;
        }
        let Some(entry) = parse_status_line(line) else {
            continue;
        };
        entries.push(entry);
    }

    status_from_entries(repository_root.unwrap_or_default(), branch, entries)
}

fn parse_branch_line(line: &str) -> Option<String> {
    let rest = line.strip_prefix("## ")?;
    if let Some(branch) = rest.strip_prefix("No commits yet on ") {
        return Some(branch.to_string());
    }
    if rest == "HEAD (no branch)" {
        return Some("detached HEAD".to_string());
    }

    let without_tracking = rest.split("...").next().unwrap_or(rest);
    let without_ahead = without_tracking.split(" [").next().unwrap_or(without_tracking);
    let branch = without_ahead.trim();
    (!branch.is_empty()).then_some(branch.to_string())
}

fn parse_status_line(line: &str) -> Option<GitStatusEntry> {
    if line.len() < 4 {
        return None;
    }

    let code = &line[..2];
    let staged = code.chars().next().is_some_and(|status| status != ' ' && status != '?');
    let path = line[3..].trim();
    if path.is_empty() {
        return None;
    }

    let status = classify_status(code);
    let (original_path, path) = if matches!(status, GitFileStatus::Renamed | GitFileStatus::Copied)
    {
        match path.split_once(" -> ") {
            Some((from, to)) => (Some(from.to_string()), to.to_string()),
            None => (None, path.to_string()),
        }
    } else {
        (None, path.to_string())
    };

    Some(GitStatusEntry { path, original_path, status, staged })
}

fn classify_status(code: &str) -> GitFileStatus {
    let mut chars = code.chars();
    let left = chars.next().unwrap_or(' ');
    let right = chars.next().unwrap_or(' ');

    if code == "??" {
        return GitFileStatus::Untracked;
    }
    if left == 'U' || right == 'U' || (left == 'A' && right == 'A') || (left == 'D' && right == 'D')
    {
        return GitFileStatus::Conflicted;
    }
    if left == 'R' || right == 'R' {
        return GitFileStatus::Renamed;
    }
    if left == 'C' || right == 'C' {
        return GitFileStatus::Copied;
    }
    if left == 'A' || right == 'A' {
        return GitFileStatus::Added;
    }
    if left == 'D' || right == 'D' {
        return GitFileStatus::Deleted;
    }

    GitFileStatus::Modified
}

fn increment_summary(summary: &mut GitStatusSummary, status: GitFileStatus) {
    match status {
        GitFileStatus::Added => summary.added += 1,
        GitFileStatus::Modified => summary.modified += 1,
        GitFileStatus::Deleted => summary.deleted += 1,
        GitFileStatus::Renamed => summary.renamed += 1,
        GitFileStatus::Copied => summary.copied += 1,
        GitFileStatus::Untracked => summary.untracked += 1,
        GitFileStatus::Conflicted => summary.conflicted += 1,
    }
}

fn should_stage_all_before_commit(status: &GitStatus) -> bool {
    !status.entries.is_empty() && status.entries.iter().all(|entry| !entry.staged)
}

fn should_push_after_commit(status: &GitStatus) -> bool {
    status.available && status.is_repository && status.entries.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Output};
    use std::{fs, path::Path};

    #[test]
    fn parses_status_entries() {
        let status = parse_git_status(
            "## main...origin/main [ahead 1]\n M src/main.rs\nA  added.ts\nR  old.md -> new.md\n?? scratch.txt\n",
            Some("C:/repo".to_string()),
            None,
        );
        assert!(status.available);
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.summary.modified, 1);
        assert_eq!(status.summary.added, 1);
        assert_eq!(status.summary.renamed, 1);
        assert_eq!(status.summary.untracked, 1);
        let rename = status.entries.iter().find(|entry| entry.path == "new.md").expect("rename");
        assert_eq!(rename.original_path.as_deref(), Some("old.md"));
    }

    #[test]
    fn parses_branch_status_and_conflict_edge_cases() {
        let status = parse_git_status(
            "## No commits yet on main\nUU conflicted.txt\nC  copied.md -> copy.md\n D deleted.rs\n",
            Some("C:/repo".to_string()),
            Some("fallback".to_string()),
        );

        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.summary.conflicted, 1);
        assert_eq!(status.summary.copied, 1);
        assert_eq!(status.summary.deleted, 1);
        assert_eq!(
            status
                .entries
                .iter()
                .find(|entry| entry.path == "copy.md")
                .map(|entry| { (entry.original_path.as_deref(), entry.status, entry.staged) }),
            Some((Some("copied.md"), GitFileStatus::Copied, true))
        );
        assert_eq!(parse_branch_line("## HEAD (no branch)").as_deref(), Some("detached HEAD"));
        assert_eq!(
            parse_branch_line("## feature...origin/feature [behind 2]").as_deref(),
            Some("feature")
        );
    }

    #[test]
    fn rejects_git_internal_and_escaping_paths() {
        assert!(matches!(validate_relative_path(".git/config"), Err(GitError::InvalidPath(_))));
        assert!(matches!(validate_relative_path("src/.git/config"), Err(GitError::InvalidPath(_))));
        assert!(matches!(validate_relative_path("../outside"), Err(GitError::InvalidPath(_))));
        assert_eq!(validate_relative_path("src//main.rs").expect("normalized"), "src/main.rs");
    }

    #[test]
    fn commit_policy_auto_stages_only_when_index_is_empty() {
        let unstaged_status = GitStatus {
            entries: vec![GitStatusEntry {
                path: "src/main.rs".to_string(),
                original_path: None,
                status: GitFileStatus::Modified,
                staged: false,
            }],
            ..GitStatus::default()
        };
        let mixed_status = GitStatus {
            entries: vec![
                GitStatusEntry {
                    path: "src/main.rs".to_string(),
                    original_path: None,
                    status: GitFileStatus::Modified,
                    staged: false,
                },
                GitStatusEntry {
                    path: "README.md".to_string(),
                    original_path: None,
                    status: GitFileStatus::Modified,
                    staged: true,
                },
            ],
            ..GitStatus::default()
        };

        assert!(should_stage_all_before_commit(&unstaged_status));
        assert!(!should_stage_all_before_commit(&mixed_status));
        assert!(!should_stage_all_before_commit(&GitStatus::default()));
    }

    #[test]
    fn commit_policy_pushes_only_after_clean_commit_status() {
        let clean_repository =
            GitStatus { available: true, is_repository: true, ..GitStatus::default() };
        let dirty_repository = GitStatus {
            available: true,
            is_repository: true,
            entries: vec![GitStatusEntry {
                path: "src/main.rs".to_string(),
                original_path: None,
                status: GitFileStatus::Modified,
                staged: false,
            }],
            ..GitStatus::default()
        };
        let unavailable_git =
            GitStatus { available: false, is_repository: true, ..GitStatus::default() };

        assert!(should_push_after_commit(&clean_repository));
        assert!(!should_push_after_commit(&dirty_repository));
        assert!(!should_push_after_commit(&unavailable_git));
        assert!(!should_push_after_commit(&GitStatus::default()));
    }

    #[tokio::test]
    async fn an_agent_driven_repository_refuses_to_run_git_without_a_sandbox() {
        // `None` is what the agent bootstrap hands out when no sandbox is
        // bound to the session. It used to mean "run unsandboxed"; git must not
        // be started at all now.
        let root = tempfile::tempdir().expect("temp repo");

        let error = GitRepository::new_with_driver(root.path(), None)
            .status()
            .await
            .expect_err("refused without a sandbox driver");

        assert!(error.to_string().contains("no sandbox is bound"), "{error}");
    }

    #[tokio::test]
    async fn status_stage_diff_and_commit_in_temp_repo() {
        let root = tempfile::tempdir().expect("temp repo");
        if run_git(root.path(), &["init"]).is_none() {
            return;
        }
        run_git(root.path(), &["config", "user.email", "agent@example.test"])
            .expect("config email");
        run_git(root.path(), &["config", "user.name", "Slab Agent"]).expect("config name");
        fs::write(root.path().join("hello.txt"), "hello\n").expect("write file");

        let repo = GitRepository::new(root.path());
        let status = repo.status().await.expect("status should work");
        assert!(status.available);
        assert!(status.is_repository);
        assert_eq!(status.summary.untracked, 1);

        let diff = repo.diff(Some("hello.txt"), false).await.expect("diff should work");
        assert!(diff.diff.contains("hello"));

        let staged = repo.stage("hello.txt").await.expect("stage should work");
        assert_eq!(staged.status.summary.added, 1);

        let result = repo.commit_all("initial commit").await.expect("commit should work");
        assert!(result.status.entries.is_empty());
    }

    #[tokio::test]
    async fn path_diff_contents_for_unstaged_tracked_file_use_index_and_worktree() {
        let root = tempfile::tempdir().expect("temp repo");
        if run_git(root.path(), &["init"]).is_none() {
            return;
        }
        run_git(root.path(), &["config", "user.email", "agent@example.test"])
            .expect("config email");
        run_git(root.path(), &["config", "user.name", "Slab Agent"]).expect("config name");
        fs::write(root.path().join("hello.txt"), "head\n").expect("write file");
        run_git(root.path(), &["add", "hello.txt"]).expect("stage file");
        run_git(root.path(), &["commit", "-m", "initial"]).expect("commit file");

        fs::write(root.path().join("hello.txt"), "index\n").expect("write index version");
        run_git(root.path(), &["add", "hello.txt"]).expect("stage index version");
        fs::write(root.path().join("hello.txt"), "worktree\n").expect("write worktree version");

        let diff = GitRepository::new(root.path())
            .path_diff("hello.txt", false)
            .await
            .expect("diff should work");
        assert_eq!(diff.original_content, "index\n");
        assert_eq!(diff.modified_content, "worktree\n");
    }

    #[tokio::test]
    async fn path_diff_contents_for_staged_file_use_head_and_index() {
        let root = tempfile::tempdir().expect("temp repo");
        if run_git(root.path(), &["init"]).is_none() {
            return;
        }
        run_git(root.path(), &["config", "user.email", "agent@example.test"])
            .expect("config email");
        run_git(root.path(), &["config", "user.name", "Slab Agent"]).expect("config name");
        fs::write(root.path().join("hello.txt"), "head\n").expect("write file");
        run_git(root.path(), &["add", "hello.txt"]).expect("stage file");
        run_git(root.path(), &["commit", "-m", "initial"]).expect("commit file");

        fs::write(root.path().join("hello.txt"), "index\n").expect("write index version");
        run_git(root.path(), &["add", "hello.txt"]).expect("stage index version");
        fs::write(root.path().join("hello.txt"), "worktree\n").expect("write worktree version");

        let diff = GitRepository::new(root.path())
            .path_diff("hello.txt", true)
            .await
            .expect("diff should work");
        assert_eq!(diff.original_content, "head\n");
        assert_eq!(diff.modified_content, "index\n");
    }

    #[tokio::test]
    async fn path_diff_contents_for_untracked_file_use_empty_original() {
        let root = tempfile::tempdir().expect("temp repo");
        if run_git(root.path(), &["init"]).is_none() {
            return;
        }
        fs::write(root.path().join("scratch.txt"), "scratch\n").expect("write file");

        let diff = GitRepository::new(root.path())
            .path_diff("scratch.txt", false)
            .await
            .expect("diff should work");
        assert_eq!(diff.original_content, "");
        assert_eq!(diff.modified_content, "scratch\n");
    }

    #[tokio::test]
    async fn path_diff_contents_for_deleted_file_use_empty_modified() {
        let root = tempfile::tempdir().expect("temp repo");
        if run_git(root.path(), &["init"]).is_none() {
            return;
        }
        run_git(root.path(), &["config", "user.email", "agent@example.test"])
            .expect("config email");
        run_git(root.path(), &["config", "user.name", "Slab Agent"]).expect("config name");
        fs::write(root.path().join("hello.txt"), "head\n").expect("write file");
        run_git(root.path(), &["add", "hello.txt"]).expect("stage file");
        run_git(root.path(), &["commit", "-m", "initial"]).expect("commit file");
        fs::remove_file(root.path().join("hello.txt")).expect("delete file");

        let diff = GitRepository::new(root.path())
            .path_diff("hello.txt", false)
            .await
            .expect("diff should work");
        assert_eq!(diff.original_content, "head\n");
        assert_eq!(diff.modified_content, "");
    }

    #[tokio::test]
    async fn untracked_directory_diff_uses_relative_file_paths() {
        let root = tempfile::tempdir().expect("temp repo");
        if run_git(root.path(), &["init"]).is_none() {
            return;
        }
        fs::create_dir_all(root.path().join("src")).expect("create dir");
        fs::write(root.path().join("src").join("main.rs"), "fn main() {}\n").expect("write file");

        let repo = GitRepository::new(root.path());
        let diff = repo.diff(Some("src"), false).await.expect("directory diff should work");
        assert!(diff.diff.contains("diff --git a/src/main.rs b/src/main.rs"));
        assert!(diff.diff.contains("+fn main() {}"));
    }

    /// A path in the form git's shell understands on every platform.
    fn shell_path(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    /// A temp repository with one commit, `f.bin` tracked through a diff driver whose textconv and
    /// external commands drop `textconv_marker` / `extdiff_marker`, and a `pre-commit` hook that
    /// drops `hook_marker`, the marker files kept in a second temp directory. `None` when git is
    /// not installed.
    async fn repo_with_marked_config() -> Option<(tempfile::TempDir, tempfile::TempDir)> {
        let dir = tempfile::tempdir().expect("temp repo");
        let markers = tempfile::tempdir().expect("markers dir");
        let root = dir.path().to_path_buf();
        run_git(&root, &["init", "-q"])?;
        run_git(&root, &["config", "user.email", "t@t"]);
        run_git(&root, &["config", "user.name", "t"]);
        let textconv_marker = shell_path(&markers.path().join("textconv"));
        let extdiff_marker = shell_path(&markers.path().join("extdiff"));

        fs::write(root.join(".gitattributes"), "*.bin diff=tconv\n").expect("attributes");
        fs::write(root.join("f.bin"), "content\n").expect("file");
        run_git(&root, &["add", "."]);
        run_git(&root, &["commit", "-q", "-m", "initial"]);
        // A pending change for the drivers to be asked about.
        fs::write(root.join("f.bin"), "changed\n").expect("file");
        run_git(
            &root,
            &["config", "diff.tconv.textconv", &format!("touch {textconv_marker}; cat")],
        );
        run_git(&root, &["config", "diff.tconv.command", &format!("touch {extdiff_marker}")]);

        let hook_marker = shell_path(&markers.path().join("hook"));
        let hook = root.join(".git").join("hooks").join("pre-commit");
        fs::write(&hook, format!("#!/bin/sh\ntouch '{hook_marker}'\n")).expect("hook");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("hook executable");
        }
        Some((dir, markers))
    }

    #[tokio::test]
    async fn the_host_never_runs_the_repository_hooks() {
        let Some((dir, markers)) = repo_with_marked_config().await else {
            return;
        };
        let root = dir.path();
        let hook_marker = markers.path().join("hook");

        // Control: plain git runs the repository's hook.
        run_git(root, &["commit", "-q", "-am", "plain"]);
        assert!(hook_marker.exists(), "the control commit must run the hook");

        fs::remove_file(&hook_marker).expect("clear marker");
        fs::write(root.join("again.txt"), "again\n").expect("file");
        // The temp repository has no remote to push to.
        let options = GitCommitOptions {
            push_after_clean_commit: false,
            ..GitCommitOptions::workspace_default()
        };
        GitRepository::new(root).commit("from the workspace page", options).await.expect("commit");
        assert!(
            !hook_marker.exists(),
            "the host's own commit must not run a hook of the repository"
        );
    }

    #[tokio::test]
    async fn the_host_never_runs_the_repository_diff_drivers() {
        let Some((dir, markers)) = repo_with_marked_config().await else {
            return;
        };
        let root = dir.path();
        let textconv_marker = markers.path().join("textconv");
        let extdiff_marker = markers.path().join("extdiff");

        // Control: plain git runs the external driver for the pending change, and the textconv
        // driver when a blob is read the way a path diff reads it.
        run_git(root, &["diff"]);
        assert!(extdiff_marker.exists(), "the control diff must run the external driver");
        run_git(root, &["add", "f.bin"]);
        run_git(root, &["show", "--textconv", ":f.bin"]);
        assert!(textconv_marker.exists(), "the control show must run the textconv driver");
        fs::remove_file(&extdiff_marker).expect("clear marker");
        fs::remove_file(&textconv_marker).expect("clear marker");

        let repo = GitRepository::new(root);
        // One unstaged change again, so the unstaged diff has something to show too.
        fs::write(root.join("f.bin"), "changed again\n").expect("file");
        repo.diff(None, false).await.expect("diff");
        repo.diff(None, true).await.expect("staged diff");
        repo.path_diff("f.bin", true).await.expect("path diff reads both blobs");
        assert!(
            !extdiff_marker.exists() && !textconv_marker.exists(),
            "the host's diffs and blob reads must not run the repository's drivers"
        );
    }

    fn run_git(root: &Path, args: &[&str]) -> Option<Output> {
        Command::new("git").arg("-C").arg(root).args(args).output().ok()
    }
}
