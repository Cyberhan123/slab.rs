//! Thin Windows shim. The real isolation logic lives in the `slab-windows-sandbox` sub-crate
//! (which `slab-sandboxing` depends on, cfg-gated, downward only). This shim maps
//! `SandboxedCommand` → the sub-crate's `SpawnRequest`, delegates the spawn, then feeds the result
//! into the shared `wait_for_child` (Job-only path) or `wait_for_elevated` (Low-IL path).
//!
//! S2b2: when `windows_setup_required` is set, the driver holds an `ElevatedAclTokenExecutor` and
//! `run()` takes the elevated Low-IL restricted-token path (once provisioned). Otherwise it stays
//! on the `JobOnlyExecutor` (today's behavior).

use async_trait::async_trait;

#[cfg(target_os = "windows")]
use std::sync::Arc;

#[cfg(target_os = "windows")]
use crate::driver::{OutputSink, OutputStream, command_env, wait_for_child, wait_for_elevated};
#[cfg(target_os = "windows")]
use crate::guard::{validate_command, validate_command_without_filesystem_isolation};
#[cfg(target_os = "windows")]
use crate::{IsolationStrength, SetupKind};
use crate::{
    SandboxCapabilities, SandboxDriver, SandboxEnvironment, SandboxError, SandboxIsolation,
    SandboxPlatform, SandboxSetupStatus, SandboxedCommand, SandboxedOutput,
};
#[cfg(target_os = "windows")]
use slab_windows_sandbox::{ErasedOutputSink, WindowsSandboxExecutor};

pub struct WindowsSandboxDriver {
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    env: SandboxEnvironment,
    #[cfg(target_os = "windows")]
    executor: Box<dyn WindowsSandboxExecutor>,
    #[cfg(target_os = "windows")]
    cfg: Option<slab_windows_sandbox::PrepareContext>,
}

impl WindowsSandboxDriver {
    pub fn new(env: SandboxEnvironment) -> Self {
        #[cfg(target_os = "windows")]
        {
            let setup_required = env.permissions.platform.windows_setup_required;
            let mut env = env;
            if setup_required {
                // The elevated child is an AppContainer process, which the user's temp directory
                // is not opened to, so the sandbox has a temp directory of its own. It is one of
                // the writable roots: the list that gets provisioned is the list the lexical guard
                // checks.
                env.permissions.writable_roots.push(slab_utils::app_home::sandbox_temp_dir());
            }
            let cfg = build_prepare_context(&env);
            let executor: Box<dyn WindowsSandboxExecutor> = if setup_required {
                Box::new(slab_windows_sandbox::ElevatedAclTokenExecutor::new(cfg.clone()))
            } else {
                Box::new(slab_windows_sandbox::JobOnlyExecutor::new(false))
            };
            Self { env, executor, cfg: Some(cfg) }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self { env }
        }
    }

    /// Drive the one-time elevation + ACL provisioning round-trip. Called by
    /// `create_platform_driver` (Windows, when `windows_setup_required`) BEFORE the fail-closed
    /// gate evaluates `setup_status`. No-op for the Job-only driver.
    #[cfg(target_os = "windows")]
    pub(crate) fn prepare(&self) -> Result<(), SandboxError> {
        if let Some(cfg) = &self.cfg {
            self.executor.prepare(cfg).map_err(map_win_err)?;
        }
        Ok(())
    }
}

#[async_trait]
impl SandboxDriver for WindowsSandboxDriver {
    fn name(&self) -> &str {
        "windows-sandbox"
    }

    async fn run(&self, cmd: SandboxedCommand) -> Result<SandboxedOutput, SandboxError> {
        #[cfg(not(target_os = "windows"))]
        {
            let _ = cmd;
            return Err(SandboxError::UnsupportedPlatform);
        }

        #[cfg(target_os = "windows")]
        {
            // The lexical guard: an addition to the confinement of the elevated path, and the
            // only barrier on the Job-only path, which the OS does not confine.
            let elevated = self.executor.is_elevated_capable();
            let os_confined = elevated && self.executor.capabilities().provisioned;
            guard(&self.env, &cmd, os_confined)?;

            let req = build_spawn_request(&self.env, &cmd, elevated);
            let snap = self.executor.capabilities();
            if elevated && snap.provisioned {
                // Elevated Low-IL restricted-token path: child lives in the daemon; bytes relay
                // over the named pipe. The sink is bridged via SinkAdapter (no slab-sandboxing
                // dep in the sub-crate).
                let sink = cmd
                    .output_sink
                    .clone()
                    .map(|s| Arc::new(SinkAdapter(s)) as Arc<dyn ErasedOutputSink>);
                let elevated = self.executor.spawn_elevated(&req, sink).map_err(map_win_err)?;
                wait_for_elevated(elevated, cmd.timeout).await
            } else {
                // Job-only path: shared output-capture/tree-kill loop owns the child.
                let spawned = self.executor.spawn_job_only(&req).map_err(map_win_err)?;
                wait_for_child(
                    spawned.child,
                    cmd.timeout,
                    cmd.output_sink.clone(),
                    spawned.kill_tree,
                )
                .await
            }
        }
    }

    fn capabilities(&self) -> SandboxCapabilities {
        #[cfg(target_os = "windows")]
        {
            let snap = self.executor.capabilities();
            capabilities_from_snapshot(&snap)
        }
        #[cfg(not(target_os = "windows"))]
        {
            SandboxCapabilities {
                platform: SandboxPlatform::Windows,
                isolation: SandboxIsolation::Unsupported,
                ..SandboxCapabilities::default()
            }
        }
    }

    async fn spawn_background(
        &self,
        cmd: SandboxedCommand,
        stdout: std::fs::File,
        stderr: std::fs::File,
    ) -> Result<crate::driver::BackgroundChild, SandboxError> {
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (cmd, stdout, stderr);
            return Err(SandboxError::UnsupportedPlatform);
        }

        #[cfg(target_os = "windows")]
        {
            // Background execution is Job-only (the elevated path is refused below), so the
            // lexical guard is the only barrier.
            validate_command_without_filesystem_isolation(&self.env, &cmd)?;
            let req = build_spawn_request(&self.env, &cmd, false);
            let snap = self.executor.capabilities();
            if self.executor.is_elevated_capable() && snap.provisioned {
                // The elevated daemon path relays pipes and does not support
                // file-redirected resident execution yet — fail explicitly
                // instead of degrading to a hang or a broken tree kill.
                return Err(SandboxError::SetupFailed(
                    "background execution is unavailable under the elevated Windows sandbox \
                     (windows_setup_required); run the command in the foreground or disable \
                     elevation"
                        .into(),
                ));
            }
            let mut spawned = self
                .executor
                .spawn_job_only_background(&req, stdout, stderr)
                .map_err(map_win_err)?;
            let pid = spawned.child.id();
            let wait = Box::pin(async move {
                spawned.child.wait().await.map(|status| status.code().unwrap_or(-1))
            });
            Ok(crate::driver::BackgroundChild { pid, wait, kill_tree: spawned.kill_tree })
        }
    }

    fn setup_status(&self) -> SandboxSetupStatus {
        #[cfg(target_os = "windows")]
        {
            let snap = self.executor.capabilities();
            if snap.provisioned {
                SandboxSetupStatus::ready(snap.details)
            } else {
                SandboxSetupStatus::degraded(snap.details)
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            SandboxSetupStatus::unavailable("Windows sandbox is only available on Windows")
        }
    }
}

/// Bridge `slab_sandboxing::OutputSink` → the sub-crate's `ErasedOutputSink` (the sub-crate
/// cannot depend on `slab_sandboxing`).
#[cfg(target_os = "windows")]
struct SinkAdapter(Arc<dyn OutputSink>);

#[cfg(target_os = "windows")]
impl ErasedOutputSink for SinkAdapter {
    fn on_output(&self, stream: slab_windows_sandbox::OutputStreamKind, delta: &str) {
        let mapped = match stream {
            slab_windows_sandbox::OutputStreamKind::Stdout => OutputStream::Stdout,
            slab_windows_sandbox::OutputStreamKind::Stderr => OutputStream::Stderr,
        };
        self.0.on_output(mapped, delta);
    }
}

/// Build the `PrepareContext` (session path set + runtime paths) the elevated executor needs to
/// provision. Runtime paths match the daemon (`app_home_dir` for key/marker; helper exe beside
/// `current_exe`).
#[cfg(target_os = "windows")]
fn build_prepare_context(env: &SandboxEnvironment) -> slab_windows_sandbox::PrepareContext {
    use crate::policy::NetworkPolicy;
    use std::path::PathBuf;

    let app_home = slab_utils::app_home::app_home_dir();
    let mut writable_roots = env.permissions.writable_roots.clone();
    if let Some(root) = &env.workspace_root {
        writable_roots.push(root.clone());
    }
    let helper_exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("slab-sandbox-helper.exe").to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("slab-sandbox-helper.exe"));

    slab_windows_sandbox::PrepareContext {
        workspace_root: env.workspace_root.clone(),
        denied_paths: env.permissions.denied_paths.clone(),
        denied_globs: env.permissions.denied_globs.clone(),
        writable_roots,
        protected_path_names: env.permissions.protected_path_names.clone(),
        network_blocked: matches!(env.permissions.network, NetworkPolicy::Blocked),
        helper_exe,
        key_path: app_home.join("sandbox-helper.key"),
        ipc_dir: app_home.join("sandbox-ipc"),
        marker_path: app_home.join("sandbox-marker.json"),
    }
}

/// `elevated` selects the AppContainer path, whose child gets the sandbox's own temp directory as
/// `TEMP` / `TMP` (the user's is not opened to it).
#[cfg(target_os = "windows")]
fn build_spawn_request(
    env: &SandboxEnvironment,
    cmd: &SandboxedCommand,
    elevated: bool,
) -> slab_windows_sandbox::SpawnRequest {
    use crate::policy::NetworkPolicy;

    let mut writable_roots = env.permissions.writable_roots.clone();
    if let Some(root) = &env.workspace_root {
        writable_roots.push(root.clone());
    }
    let mut spawn_env = command_env(env, cmd);
    if elevated {
        let temp = slab_utils::app_home::sandbox_temp_dir().to_string_lossy().into_owned();
        spawn_env.insert("TEMP".into(), temp.clone());
        spawn_env.insert("TMP".into(), temp);
    }
    slab_windows_sandbox::SpawnRequest {
        argv: cmd.argv.clone(),
        env: spawn_env,
        cwd: cmd.cwd.clone(),
        denied_paths: env.permissions.denied_paths.clone(),
        denied_globs: env.permissions.denied_globs.clone(),
        writable_roots,
        workspace_root: env.workspace_root.clone(),
        network_blocked: matches!(env.permissions.network, NetworkPolicy::Blocked),
        // Opt-in ConPTY (S6a). Meaningful only on the elevated AppContainer path; the job-only
        // executor ignores it. Default false keeps the working piped-stdio path.
        use_conpty: env.permissions.platform.windows_use_conpty,
    }
}

/// Translate the sub-crate's decoupled snapshot into slab-sandboxing's honest capability report.
#[cfg(target_os = "windows")]
fn capabilities_from_snapshot(
    snap: &slab_windows_sandbox::CapabilitySnapshot,
) -> SandboxCapabilities {
    use slab_windows_sandbox::{FsIsolationStrength, WindowsSetupKind};

    let (filesystem_isolation, filesystem) = match snap.filesystem_isolation {
        FsIsolationStrength::OsEnforced => (IsolationStrength::OsEnforced, true),
        FsIsolationStrength::Lexical => (IsolationStrength::Lexical, false),
        FsIsolationStrength::None => (IsolationStrength::None, false),
    };
    let (network_isolation, network) = match snap.network_isolation {
        FsIsolationStrength::OsEnforced => (IsolationStrength::OsEnforced, true),
        FsIsolationStrength::Lexical => (IsolationStrength::Lexical, false),
        FsIsolationStrength::None => (IsolationStrength::None, false),
    };
    let setup_kind = match snap.setup_kind {
        WindowsSetupKind::None => SetupKind::None,
        WindowsSetupKind::JobObject => SetupKind::JobObject,
        WindowsSetupKind::ElevatedAclToken => SetupKind::ElevatedAclToken,
        WindowsSetupKind::ElevatedAclTokenWfp => SetupKind::ElevatedAclTokenWfp,
    };
    let fs_enforced = matches!(snap.filesystem_isolation, FsIsolationStrength::OsEnforced);
    let net_enforced = matches!(snap.network_isolation, FsIsolationStrength::OsEnforced);
    // Both dimensions OS-enforced (S3: Low-IL ACL fs + AppContainer/WFP net) ⇒ Full. FS-only
    // OS-enforced (S2b) ⇒ Elevated. Otherwise Degraded.
    let isolation = if snap.provisioned && fs_enforced && net_enforced {
        SandboxIsolation::Full
    } else if snap.provisioned && fs_enforced {
        SandboxIsolation::Elevated
    } else {
        SandboxIsolation::Degraded
    };
    SandboxCapabilities {
        platform: SandboxPlatform::Windows,
        isolation,
        filesystem,
        network,
        network_isolation,
        process_cleanup: true,
        setup_required: snap.setup_required,
        filesystem_isolation,
        setup_kind,
    }
}

#[cfg(target_os = "windows")]
fn map_win_err(e: slab_windows_sandbox::WindowsSandboxError) -> SandboxError {
    use slab_windows_sandbox::WindowsSandboxError;
    match e {
        WindowsSandboxError::EmptyCommand => SandboxError::EmptyCommand,
        WindowsSandboxError::SpawnFailed(s) => SandboxError::SpawnFailed(s),
        WindowsSandboxError::SetupFailed(s) => SandboxError::SetupFailed(s),
        WindowsSandboxError::UnsupportedPlatform => SandboxError::UnsupportedPlatform,
        WindowsSandboxError::PermissionDenied(s) => SandboxError::PermissionDenied(s),
        other => SandboxError::SetupFailed(other.to_string()),
    }
}

/// The lexical guard at the strictness the path about to run needs: a child the elevated
/// sandbox confines is checked for what the policy adds to the OS's confinement; a Job-only
/// child, which the OS does not confine, is checked for every write the policy forbids.
#[cfg(target_os = "windows")]
fn guard(
    env: &SandboxEnvironment,
    cmd: &SandboxedCommand,
    os_confined: bool,
) -> Result<(), SandboxError> {
    if os_confined {
        validate_command(env, cmd)
    } else {
        validate_command_without_filesystem_isolation(env, cmd)
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::{SandboxPermissions, SandboxPolicy};

    fn command(cwd: &str, text: &str) -> SandboxedCommand {
        SandboxedCommand {
            argv: vec!["cmd".into(), "/c".into(), text.into()],
            env: Default::default(),
            cwd: Some(PathBuf::from(cwd)),
            timeout: None,
            output_sink: None,
        }
    }

    #[test]
    fn the_elevated_driver_treats_the_sandbox_temp_dir_as_writable() {
        let mut permissions = SandboxPermissions::default();
        permissions.platform.windows_setup_required = true;
        let env = SandboxEnvironment::with_permissions(
            Some(PathBuf::from("workspace")),
            SandboxPolicy::WorkspaceWrite,
            permissions,
        );
        let driver = WindowsSandboxDriver::new(env);
        let temp = slab_utils::app_home::sandbox_temp_dir();
        assert!(
            driver.env.permissions.writable_roots.iter().any(|root| root == &temp),
            "the sandbox temp dir must be one of the elevated driver's writable roots"
        );
        // One list feeds the provisioning and the lexical guard alike.
        assert!(
            build_prepare_context(&driver.env).writable_roots.contains(&temp),
            "the provisioned roots must include the sandbox temp dir"
        );
        let text = format!("echo x > \"{}\"", temp.join("out.txt").display());
        guard(&driver.env, &command("workspace", &text), false)
            .expect("a write into the sandbox temp dir passes the lexical guard");
    }

    #[test]
    fn a_child_the_os_confines_is_checked_for_what_the_policy_adds() {
        // `copy a ..\b` leaves the workspace: the OS stops it on the elevated path, so the guard
        // need not; on the Job-only path the guard is what stops it.
        let env = SandboxEnvironment::new(
            Some(PathBuf::from("workspace")),
            SandboxPolicy::WorkspaceWrite,
        );
        let command = command("workspace", "copy a ..\\b");

        guard(&env, &command, true).expect("the OS confines this child");
        assert!(guard(&env, &command, false).is_err(), "nothing else confines this one");
    }

    #[test]
    fn the_job_only_driver_keeps_the_users_temp_dir() {
        let env = SandboxEnvironment::new(
            Some(PathBuf::from("workspace")),
            SandboxPolicy::WorkspaceWrite,
        );
        let driver = WindowsSandboxDriver::new(env);
        assert!(
            driver.env.permissions.writable_roots.is_empty(),
            "the job-only path has no OS isolation and needs no directory of its own"
        );
    }

    #[test]
    fn an_elevated_child_gets_the_sandbox_temp_dir_as_its_temp() {
        let env = SandboxEnvironment::new(
            Some(PathBuf::from("workspace")),
            SandboxPolicy::WorkspaceWrite,
        );
        let mut cmd = command("workspace", "echo hi");
        cmd.env.insert("TEMP".into(), r"C:\Users\me\AppData\Local\Temp".into());
        let temp = slab_utils::app_home::sandbox_temp_dir().to_string_lossy().into_owned();

        let elevated = build_spawn_request(&env, &cmd, true);
        assert_eq!(elevated.env["TEMP"], temp);
        assert_eq!(elevated.env["TMP"], temp);

        let job_only = build_spawn_request(&env, &cmd, false);
        assert_eq!(
            job_only.env["TEMP"], r"C:\Users\me\AppData\Local\Temp",
            "the job-only child keeps the temp directory it asked for"
        );
        assert!(!job_only.env.contains_key("TMP"));
    }

    /// A workspace holding `a.txt`, inside a directory that plays the outside for the tests
    /// that run a command for real. It sits under the crate's `target` directory, not under the
    /// temp directory — which is one of the writable roots, so a write there is no violation.
    /// Whatever a refused command would have written disappears with the directory.
    fn workspace_with_file() -> (tempfile::TempDir, PathBuf) {
        let parent = std::env::current_dir().unwrap().join("target");
        std::fs::create_dir_all(&parent).expect("target directory");
        let outside = tempfile::Builder::new()
            .prefix("slab-guard-")
            .tempdir_in(&parent)
            .expect("directory outside the workspace");
        let root = outside.path().join("ws");
        std::fs::create_dir_all(&root).expect("workspace");
        std::fs::write(root.join("a.txt"), "a").expect("a.txt");
        (outside, root)
    }

    fn ran_instead(result: &Result<SandboxedOutput, SandboxError>) -> String {
        match result {
            Ok(output) => format!("the command ran and exited with {}", output.exit_code),
            Err(error) => error.to_string(),
        }
    }

    #[tokio::test]
    async fn the_job_only_driver_refuses_a_copy_under_read_only() {
        let (_outside, root) = workspace_with_file();
        let driver = WindowsSandboxDriver::new(SandboxEnvironment::new(
            Some(root.clone()),
            SandboxPolicy::ReadOnly,
        ));

        let result = driver.run(command(&root.to_string_lossy(), "copy a.txt b.txt")).await;

        assert!(
            matches!(result, Err(SandboxError::PermissionDenied(_))),
            "a copy writes a file: {}",
            ran_instead(&result)
        );
        assert!(!root.join("b.txt").exists(), "the copy ran under the read-only policy");
    }

    #[tokio::test]
    async fn the_job_only_driver_keeps_a_copy_inside_the_workspace() {
        let (outside, root) = workspace_with_file();
        let driver = WindowsSandboxDriver::new(SandboxEnvironment::new(
            Some(root.clone()),
            SandboxPolicy::WorkspaceWrite,
        ));

        let result = driver.run(command(&root.to_string_lossy(), "copy a.txt ..\\b.txt")).await;

        assert!(
            matches!(result, Err(SandboxError::PermissionDenied(_))),
            "the copy leaves the workspace: {}",
            ran_instead(&result)
        );
        assert!(!outside.path().join("b.txt").exists(), "the copy ran outside the workspace");
    }

    #[tokio::test]
    async fn the_job_only_driver_still_runs_a_copy_inside_the_workspace() {
        let (_outside, root) = workspace_with_file();
        let driver = WindowsSandboxDriver::new(SandboxEnvironment::new(
            Some(root.clone()),
            SandboxPolicy::WorkspaceWrite,
        ));

        let output = driver
            .run(command(&root.to_string_lossy(), "copy a.txt b.txt"))
            .await
            .unwrap_or_else(|error| panic!("a copy inside the workspace must run: {error}"));

        assert_eq!(output.exit_code, 0, "stderr={}", output.stderr_str());
        assert_eq!(std::fs::read_to_string(root.join("b.txt")).unwrap(), "a");
    }
}
