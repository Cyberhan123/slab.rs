# slab-git

Git helpers for Slab agent and workspace integrations.

## Role

`slab-git` owns reusable Git status, diff, and commit helpers that operate on an explicit repository root.

There are two entry points. `GitRepository::new` is the host's own use — the git actions of
the workspace page, which run as the server process. `GitRepository::new_with_driver` is the
agent-driven path, which runs through the sandbox driver of the session. The host-driven path
never runs what the repository's own configuration asks for, because that configuration may
have been written by the agent: hooks are looked up in a directory that never holds any, the
built-in fsmonitor is off, and diffs and blob reads do not use textconv or external diff
drivers. Credential helpers, URL rewrites, and clean/smudge filters keep working.

It does not implement UI-specific workspace behavior, and it does not contact remote services
on its own; a commit pushes only when the caller asks for it
(`GitCommitOptions::push_after_clean_commit`).

## Type

Rust library crate.

## Testing

- Run the crate test suite with `cargo test -p slab-git` from the repo root.

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
