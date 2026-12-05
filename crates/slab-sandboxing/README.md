# slab-sandboxing

Sandbox policy types and platform drivers for Slab.

## Role

`slab-sandboxing` defines the sandbox contract used by command and plugin hosts:

- Sandbox policy, permission, network, and execution-mode types.
- Platform driver traits and setup status reporting.
- The pass-through driver, which the agent bootstrap hands out only for the
  `FullAccess` baseline — and not even then for a workspace whose required setup
  (`windows_setup_required`) was not achieved. A missing driver is not a pass-through:
  `spawn_sandboxed_option` refuses the command when none is bound.
- Linux, macOS, and Windows driver entrypoints. The Windows driver is a shim over
  `slab-windows-sandbox`; for the elevated (AppContainer) path it adds the sandbox's own temp
  directory to the writable roots and hands it to the child as `TEMP`/`TMP`.
- The lexical guard (`guard.rs`), which reads a command before it runs. Where the OS confines
  the child it adds what the policy refuses on top of that: protected names, denied paths and
  globs. Where nothing else does — the Windows Job-only path, macOS with `sandbox-exec` turned
  off — it is the only barrier, so under `ReadOnly` only a command on the read-only whitelist
  runs, and under `WorkspaceWrite` the targets of the common file commands (`cp`, `mv`, `rm`,
  `sed -i`, `Copy-Item`, `Set-Content`, cmd's `copy` / `move` / `del`, …) are checked against
  the writable roots. It is a reading of the command line, not a sandbox: an interpreter, a
  build tool, or `git` pointed at another work tree is not read at all.
- The read-only shell whitelist (`read_only.rs`) and the sensitive-path predicate it leans on.
  `slab-exec-policy` re-exports both: it needs the whitelist to decide what "approve for me"
  may run without asking.
- The network policy (`NetworkPolicy`), which the agent bootstrap sets from the baseline:
  `FullAccess` opens the network, the other baselines keep it closed. It is enforced by the
  operating system only — bwrap's `--unshare-net` with a seccomp filter, seatbelt's deny
  default — never by reading the command line, which cannot tell a connection from a quoted
  address. The Windows Job-only path and macOS with `sandbox-exec` turned off have no network
  isolation and report so in their capabilities; the elevated Windows path stays offline under
  every baseline.

This crate should stay focused on sandbox policy evaluation and process isolation primitives. Tool routing, plugin authorization, UI approvals, and API handlers belong in higher-level host crates.

## Type

Rust library crate.

## Testing

Run focused tests with:

```sh
cargo test -p slab-sandboxing
```

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
