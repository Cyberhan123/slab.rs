# slab-windows-sandbox

Windows OS-enforced sandbox for slab.rs — the platform implementation that sits beneath
[`slab-sandboxing`](../slab-sandboxing). It produces restricted-token, integrity-label-isolated
child processes via an elevated helper (`slab-sandbox-helper`), opt-in through UAC.

## Role

- Holds the Windows-specific isolation mechanism: Job Object tree-cleanup, restricted token
  (`CreateRestrictedToken` + Low integrity label), SACL mandatory-label ACEs, **AppContainer
  network isolation** (S3 — the child runs as an AppContainer without `internetClient`, so the OS
  default WFP rule blocks outbound traffic, plus a session-scoped user-mode WFP filter keyed on the
  package SID), and the elevated helper IPC (HMAC-signed payload/result files,
  `ShellExecuteExW("runas")`). `JobHandle` (re-exported, `new_kill_on_close()` +
  `assign_process()`) is the public Job Object seam — `slab-sandboxing`'s pass-through driver
  uses it for tree-kill on Windows.
- Owns the `SpawnedChild` seam: returns a raw `tokio::process::Child` + `kill_tree` closure to
  `slab-sandboxing`, which feeds it into the **shared** `wait_for_child` output loop. The elevated
  path's `kill_tree` aborts the connection-reader task (a tokio `JoinHandle` drop merely detaches —
  without the explicit abort the daemon never sees the disconnect and its Job stays alive).
- **ConPTY (S6a, opt-in):** `conpty.rs` can spawn the elevated child under a Windows pseudoconsole
  (`CreatePseudoConsole` + `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE` combined with the AppContainer
  `SECURITY_CAPABILITIES` attribute) for terminal-aware output (ANSI/TUI fidelity) instead of piped
  stdio. Default off (`windows_use_conpty` config knob); the piped path remains the safe default.
  The AppContainer+ConPTY combination is not a documented Win32 scenario and must be empirically
  validated via the gated `os_conpty_*` test before it is relied on; fail-closed on attach failure.
- **Daemon lifetime (owner watchdog):** `owner.rs` ties the daemon to the orchestrator that
  launched it (slab-server threads `--owner-pid` into both launch paths in `elevation.rs`). The
  watchdog waits on the owner's process handle and shuts the daemon down the moment it is signaled
  (clean shutdown, crash, or taskkill), aborting every connection so each Job's
  `KILL_ON_JOB_CLOSE` tears the sandboxed children down too. Consequence: each slab-server start
  pays one UAC when the sandbox is enabled on a non-elevated host. Known edge: a second
  slab-server instance reusing a live daemon inherits the first instance's owner, so the daemon
  dies under it when the first instance exits (next spawn fails until that server restarts).
- **Grants follow the current workspace:** the package SID is derived from the key alone, so it
  is the same for every workspace of the user. Every `Provision` first takes the package-SID
  grant back from the roots the previous provisioning recorded in the marker and that are not
  provisioned now (`acl::revoke_appcontainer_write`, the mirror of the grant), then grants the
  new ones. Grants older than the marker's record, and the Low integrity label, stay in place.
- **Child environment:** the daemon builds the child's environment block from its own
  environment with the request's `env` applied on top — the append/override semantics of the
  job-only path, so a command runs in one environment whether or not it passed variables.
- **Temp directory:** the elevated child gets `<app_home>/sandbox-temp` as `TEMP`/`TMP`; the
  user's own temp directory is not opened to an AppContainer. `slab-sandboxing` adds that
  directory to the elevated driver's writable roots, so provisioning and the lexical guard
  share one list.
- **Protected directories:** every `Provision` puts an explicit deny-write ACE for the package
  SID on each existing `<root>/<name>` of a protected name (`.git`, `.slab`, `.agents`) —
  evaluated ahead of the inherited grant, and inherited by the directory's children in that
  order. A name that does not exist yet cannot be protected this way; the lexical guard in
  `slab-sandboxing` refuses to create it. (The older `deny_write_low_sid` on `denied_paths`
  names the Low integrity SID, which the AppContainer child does not carry.)
- **Network:** the Job-only path has no network isolation at all; its capability snapshot says
  so (`network_isolation: None`). The elevated path is held by two OS layers — the child is an
  AppContainer without `internetClient`, and a session-scoped WFP filter keyed on the package
  SID — and neither reads the request's `network_blocked`: the elevated sandbox is offline
  under every baseline, `FullAccess` included.

## Hard boundaries

- **MUST NOT depend on `slab-sandboxing`.** The dependency direction is one-way:
  `slab-sandboxing` depends downward (cfg-gated `cfg(target_os = "windows")`) on this crate.
  The cycle is broken by keeping every seam type (`SpawnRequest`, `SpawnedChild`,
  `CapabilitySnapshot`, `WindowsSandboxError`, …) defined here as decoupled mirrors.
- **Windows-only.** Every module is `#[cfg(target_os = "windows")]`-gated; on Linux/macOS the
  crate compiles to an empty shell so `cargo check --workspace` stays green in cross-OS CI.
- `wait_for_child` (the load-bearing output-capture/tree-kill loop) stays in `slab-sandboxing`
  and is never moved or forked into this crate.

## Local validation

```sh
cargo test -p slab-windows-sandbox
cargo clippy -p slab-windows-sandbox --all-targets -- -D warnings
```

The OS-enforced isolation tests (`tests/os_isolation.rs`) are `#[ignore]` and also need
`SLAB_SANDBOX_ELEVATED=1`; they require the whole test process to run from an administrator
terminal and a freshly built `slab-sandbox-helper.exe` next to the test binary. A plain
`cargo test -p slab-windows-sandbox` never executes them (the suite never requires an admin
shell). To run them:

```sh
SLAB_SANDBOX_ELEVATED=1 cargo test -p slab-windows-sandbox --test os_isolation -- --ignored --nocapture
```

The DACL side of provisioning (grant and revoke of the package-SID ACE) is covered by ordinary
unit tests on temporary directories, which need no elevation.

## Status

Part of the slab permission + sandbox hardening mega-plan (Track S). **S2 (Low-IL restricted token +
ACL filesystem isolation), S3 (AppContainer + WFP network isolation), and S6a (opt-in ConPTY
pseudoconsole) are implemented.** See `~/.claude/plans/delightful-coalescing-diffie.md` (Track S),
the S2 sub-plan (`slab-mega-plan-snuggly-beacon.md`), the S3 sub-plan
(`slab-mega-plan-hashed-fountain.md`), and the S5/S6 plan
(`ultracode-slab-unified-crystal.md`).

Honest capability once provisioned: `filesystem=true (OsEnforced)`,
`network=true (OsEnforced)`, `setup_kind=ElevatedAclTokenWfp`, `isolation=Full`.
