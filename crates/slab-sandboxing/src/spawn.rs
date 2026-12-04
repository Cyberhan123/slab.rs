//! Thin spawn helpers for one-shot, capture-stdout commands.
//!
//! The shell tool owns the streaming path (`OutputSink` + `ShellExecutor`). The
//! agent-driven fixed-argv spawns (`cargo check`, `git status`, …) only need a
//! captured `SandboxedOutput`, and they must not go through `ShellExecutor` —
//! their argv is already a real `[cargo, check, …]`, not a shell string, so the
//! shell launcher would wrongly wrap them. These helpers give those call sites a
//! uniform chokepoint over `SandboxDriver::run`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::driver::{SandboxDriver, SandboxedCommand, SandboxedOutput};
use crate::error::SandboxError;

/// Build a capture-only `SandboxedCommand` and run it through `driver`.
///
/// `env` is empty so the child inherits the parent environment (lets `git` /
/// `cargo` resolve on `PATH`); `output_sink` is `None` (no live streaming — the
/// caller wants the fully accumulated output); `timeout` is `None` (caller
/// controls lifetime).
pub async fn spawn_sandboxed(
    driver: &dyn SandboxDriver,
    argv: Vec<String>,
    cwd: Option<PathBuf>,
) -> Result<SandboxedOutput, SandboxError> {
    let program = argv.first().cloned().unwrap_or_default();
    let args = if argv.len() > 1 { argv[1..].join(" ") } else { String::new() };
    slab_utils::log::SandboxAudit::new(
        slab_utils::log::AuditKind::Spawned,
        "slab-sandboxing::spawn",
    )
    .decision(slab_utils::log::AuditDecision::Allow)
    .program(&program)
    .args(&args)
    .record();

    let cmd = SandboxedCommand { argv, env: HashMap::new(), cwd, timeout: None, output_sink: None };
    match driver.run(cmd).await {
        Ok(output) => {
            let kind = if output.timed_out {
                slab_utils::log::AuditKind::Killed
            } else {
                slab_utils::log::AuditKind::Exited
            };
            let decision = if output.timed_out {
                slab_utils::log::AuditDecision::Deny
            } else {
                slab_utils::log::AuditDecision::Allow
            };
            slab_utils::log::SandboxAudit::new(kind, "slab-sandboxing::spawn")
                .decision(decision)
                .program(&program)
                .exit_code(output.exit_code)
                .record();
            Ok(output)
        }
        Err(err) => {
            slab_utils::log::SandboxAudit::new(
                slab_utils::log::AuditKind::SpawnFailed,
                "slab-sandboxing::spawn",
            )
            .decision(slab_utils::log::AuditDecision::Deny)
            .program(&program)
            .error(err.to_string())
            .record();
            Err(err)
        }
    }
}

/// Why a command is refused when no sandbox driver is bound.
///
/// `None` on an agent tool means the session has no sandbox: no workspace is
/// open, or the platform sandbox is unavailable or not set up. The gate that
/// hands out `None` promises to block the shell, so nothing may run.
pub const NO_SANDBOX_DRIVER_MESSAGE: &str = "commands are refused: no sandbox is bound to this session. Open a workspace, then run the command again";

/// Like [`spawn_sandboxed`], but accepts an optional driver.
///
/// `None` refuses the command (see [`NO_SANDBOX_DRIVER_MESSAGE`]): running it
/// unsandboxed instead would turn that gate into a fail-open. This is the
/// uniform call site for agent tools that hold `Option<Arc<dyn SandboxDriver>>`.
pub async fn spawn_sandboxed_option(
    driver: Option<&Arc<dyn SandboxDriver>>,
    argv: Vec<String>,
    cwd: Option<PathBuf>,
) -> Result<SandboxedOutput, SandboxError> {
    match driver {
        Some(handle) => spawn_sandboxed(handle.as_ref(), argv, cwd).await,
        None => Err(SandboxError::PermissionDenied(NO_SANDBOX_DRIVER_MESSAGE.to_owned())),
    }
}
