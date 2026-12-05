//! bubblewrap (`bwrap`) filesystem-namespace setup, moved out of the pre-S4 monolithic
//! `slab_sandboxing::platform::linux`. Builds the `bwrap` argv prefix from a `SpawnRequest` (this
//! crate must NOT import `slab_sandboxing::SandboxEnvironment` — cycle-free invariant).

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::request::SpawnRequest;

/// Walk `$PATH` (skipping the current directory) for an executable named `bwrap`.
pub fn find_bwrap() -> Option<PathBuf> {
    let path_var = std::env::var("PATH").ok()?;
    let cwd = std::env::current_dir().ok();

    for dir in std::env::split_paths(&path_var) {
        if let Some(ref cwd_path) = cwd
            && &dir == cwd_path
        {
            continue;
        }
        let candidate = dir.join("bwrap");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

/// How long `bwrap` gets to start its smallest sandbox.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// The `bwrap` to build with: one on `PATH` that can also start a sandbox. A host that denies
/// unprivileged user namespaces — `kernel.unprivileged_userns_clone=0`,
/// `user.max_user_namespaces=0`, Ubuntu 23.10+'s AppArmor restriction, most containers — has the
/// binary, and it fails on every start.
pub fn working_bwrap() -> Option<PathBuf> {
    let bwrap = find_bwrap()?;
    starts_a_user_namespace(&bwrap).then_some(bwrap)
}

/// Whether the `bwrap` at `path` can start its smallest sandbox — a user namespace with the root
/// mounted read-only — which is where every real spawn begins.
fn starts_a_user_namespace(path: &Path) -> bool {
    let Ok(mut child) = std::process::Command::new(path)
        .args(["--unshare-user", "--ro-bind", "/", "/", "--", "true"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = std::time::Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Build the `bwrap` argv prefix (everything before `-- <command...>`).
///
/// Invariants preserved from the pre-S4 driver:
/// - `--new-session` is load-bearing: the child becomes a session/group leader so
///   `make_kill_tree` can tear down the whole tree with `kill(-(pgid), SIGKILL)`.
/// - `--unshare-net` and the seccomp network filter share the same predicate
///   (`network_blocked && !managed_proxy_active`) — a managed proxy needs outbound.
/// - Protected metadata children (`.git`/`.slab`/`.agents`) are re-bound read-only inside writable
///   roots via `bind_protected_children`.
pub fn build_bwrap_args(req: &SpawnRequest) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--die-with-parent".into(),
        "--new-session".into(),
        "--unshare-user".into(),
        "--unshare-pid".into(),
    ];

    if req.network_enforced() {
        args.push("--unshare-net".into());
    }

    // The read-only root bind MUST precede --proc/--dev: bwrap applies mounts
    // in argv order, and a later `--ro-bind / /` covers the freshly mounted
    // /dev tmpfs with the host root's empty /dev directory, leaving /dev/null
    // (and every other device node) missing-to-EACCES inside the sandbox —
    // `2>/dev/null` then fails with "Permission denied". Verified by A/B:
    // (proc, dev, ro-bind) breaks, (ro-bind, proc, dev) works.
    args.push("--ro-bind".into());
    args.push("/".into());
    args.push("/".into());
    args.push("--proc".into());
    args.push("/proc".into());
    args.push("--dev".into());
    args.push("/dev".into());

    match req.sandbox_policy {
        crate::request::SandboxPolicyMirror::ReadOnly => {}
        crate::request::SandboxPolicyMirror::WorkspaceWrite => {
            if let Some(ref root) = req.workspace_root {
                bind_rw(&mut args, root);
                bind_protected_children(&mut args, &req.protected_path_names, root);
            }
            for writable_root in &req.writable_roots {
                bind_rw(&mut args, writable_root);
                bind_protected_children(&mut args, &req.protected_path_names, writable_root);
            }
            bind_rw(&mut args, &std::env::temp_dir());
        }
        crate::request::SandboxPolicyMirror::DangerFullAccess => {
            args.push("--bind".into());
            args.push("/".into());
            args.push("/".into());
        }
    }

    for readable in &req.readable_roots {
        bind_ro(&mut args, readable);
    }
    for denied in &req.denied_paths {
        mask_path(&mut args, denied);
    }

    args.push("--".into());
    args
}

/// bwrap requires absolute bind source/destination paths — a relative one
/// (`--bind . .`, e.g. from a caller that passed `"."` as its workspace root)
/// corrupts the mount namespace and the payload dies with a confusing
/// `execvp <argv0>: No such file or directory`. Anchor relative paths to the
/// current directory instead.
fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let joined = std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join(path);
    joined.canonicalize().unwrap_or(joined)
}

fn bind_rw(args: &mut Vec<String>, path: &Path) {
    let path = absolute(path);
    args.push("--bind".into());
    args.push(path.display().to_string());
    args.push(path.display().to_string());
}

fn bind_ro(args: &mut Vec<String>, path: &Path) {
    let path = absolute(path);
    args.push("--ro-bind".into());
    args.push(path.display().to_string());
    args.push(path.display().to_string());
}

fn bind_protected_children(args: &mut Vec<String>, protected_names: &[String], root: &Path) {
    for name in protected_names {
        let protected = root.join(name);
        if protected.exists() {
            bind_ro(args, &protected);
        }
    }
}

fn mask_path(args: &mut Vec<String>, path: &Path) {
    let path = absolute(path);
    if path.is_dir() {
        args.push("--tmpfs".into());
        args.push(path.display().to_string());
        return;
    }
    if path.exists() {
        args.push("--bind".into());
        args.push("/dev/null".into());
        args.push(path.display().to_string());
    }
}

/// Build a tree-kill closure for a Unix child: send `SIGKILL` to the child's process group so
/// backgrounded descendants die and release the pipes. The child must be a group leader — ensured
/// by bwrap's `--new-session` (bwrap path) or `process_group(0)` (landlock direct-spawn path).
/// Mirrors `slab_sandboxing::driver::unix_kill_tree`, kept local because that helper is
/// `pub(crate)` and this crate cannot depend on `slab_sandboxing`.
pub(crate) fn make_kill_tree(
    child: &tokio::process::Child,
) -> Option<Box<dyn FnOnce() + Send + 'static>> {
    child.id().map(|p| {
        Box::new(move || {
            // A negative pid targets the whole process group.
            let _ = unsafe { libc::kill(-(p as i32), libc::SIGKILL) };
        }) as Box<dyn FnOnce() + Send + 'static>
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::SandboxPolicyMirror;
    use std::path::PathBuf;

    fn req(
        policy: SandboxPolicyMirror,
        network_blocked: bool,
        managed_proxy: bool,
    ) -> SpawnRequest {
        SpawnRequest {
            argv: vec!["/bin/true".into()],
            env: Default::default(),
            cwd: None,
            network_blocked,
            managed_proxy_active: managed_proxy,
            sandbox_policy: policy,
            workspace_root: Some(PathBuf::from("/ws")),
            writable_roots: vec![],
            readable_roots: vec![],
            denied_paths: vec![],
            protected_path_names: vec![".git".into(), ".slab".into(), ".agents".into()],
        }
    }

    #[test]
    fn build_bwrap_args_includes_unshare_net_only_when_blocked_and_no_proxy() {
        let on = build_bwrap_args(&req(SandboxPolicyMirror::WorkspaceWrite, true, false));
        assert!(on.iter().any(|a| a == "--unshare-net"));

        let proxy = build_bwrap_args(&req(SandboxPolicyMirror::WorkspaceWrite, true, true));
        assert!(!proxy.iter().any(|a| a == "--unshare-net"));

        let allowed = build_bwrap_args(&req(SandboxPolicyMirror::WorkspaceWrite, false, false));
        assert!(!allowed.iter().any(|a| a == "--unshare-net"));
    }

    #[test]
    fn build_bwrap_args_always_ends_with_separator() {
        let args = build_bwrap_args(&req(SandboxPolicyMirror::ReadOnly, true, false));
        assert_eq!(args.last().unwrap(), "--");
        assert!(args.contains(&"--new-session".to_string()));
    }

    #[test]
    fn build_bwrap_args_binds_root_before_proc_and_dev() {
        // A later `--ro-bind / /` would cover the /dev tmpfs mounted by
        // `--dev`, so the root bind must come first (see build_bwrap_args).
        let args = build_bwrap_args(&req(SandboxPolicyMirror::ReadOnly, true, false));
        let root_bind = args
            .windows(3)
            .position(|w| w == ["--ro-bind", "/", "/"])
            .expect("root ro-bind present");
        let proc = args.iter().position(|a| a == "--proc").expect("--proc present");
        let dev = args.iter().position(|a| a == "--dev").expect("--dev present");
        assert!(root_bind < proc && root_bind < dev, "root bind must precede --proc/--dev");
    }

    #[test]
    fn build_bwrap_args_absolutizes_relative_workspace_bind() {
        // A relative workspace root must not reach bwrap as `--bind . .`
        // (that corrupts the namespace: execvp of the payload then fails
        // with ENOENT). It is anchored to the cwd instead.
        let mut request = req(SandboxPolicyMirror::WorkspaceWrite, true, false);
        request.workspace_root = Some(PathBuf::from("."));
        let args = build_bwrap_args(&request);

        let cwd = std::env::current_dir().expect("cwd");
        let expected = cwd.canonicalize().unwrap_or(cwd).display().to_string();
        assert!(
            args.windows(2).any(|pair| pair == ["--bind", expected.as_str()]),
            "expected an absolute --bind {expected}, got {args:?}"
        );
    }

    /// A program standing in for `bwrap`, in a directory of this test's own.
    fn stand_in(name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let dir =
            std::env::temp_dir().join(format!("slab-bwrap-probe-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory for the stand-in");
        let path = dir.join("program");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("stand-in program");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("executable stand-in");
        path
    }

    #[test]
    fn the_probe_judges_what_a_program_does_not_what_it_is_called() {
        assert!(starts_a_user_namespace(Path::new("/bin/true")), "a program that starts a sandbox");
        // What `bwrap` is on a host that denies unprivileged user namespaces: present, and
        // failing on every start.
        assert!(
            !starts_a_user_namespace(Path::new("/bin/false")),
            "a program that cannot start one"
        );
        assert!(
            !starts_a_user_namespace(Path::new("/no/such/bwrap")),
            "a program that is not there"
        );
    }

    #[test]
    fn the_probe_stops_waiting() {
        let hanging = stand_in("hanging", "sleep 30");
        let started = std::time::Instant::now();

        assert!(!starts_a_user_namespace(&hanging));
        assert!(
            started.elapsed() < PROBE_TIMEOUT + Duration::from_secs(10),
            "the probe waited for a program that never answers"
        );
        let _ = std::fs::remove_dir_all(hanging.parent().unwrap());
    }
}
