# slab-sandboxing

Sandbox policy types and platform drivers for Slab.

## Role

`slab-sandboxing` defines the sandbox contract used by command and plugin hosts:

- Sandbox policy, permission, network, and execution-mode types.
- Platform driver traits and setup status reporting.
- The pass-through driver, which the agent bootstrap hands out only for the
  `FullAccess` baseline. A missing driver is not a pass-through:
  `spawn_sandboxed_option` refuses the command when none is bound.
- Linux, macOS, and Windows driver entrypoints.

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
