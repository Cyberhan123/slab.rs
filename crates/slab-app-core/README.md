# slab-app-core

HTTP-server-free business logic library for Slab: no routes, handlers, or
listeners live here — the entire HTTP/WS surface belongs to `bin/slab-server`.

Two outbound-network seams are the sanctioned exceptions to "no HTTP here":

- `reqwest` outbound calls (runtime CAB download in `domain/services/setup.rs`,
  plugin package download in `domain/services/plugin/package.rs`, the plugin
  host `fetch` capability adapter in `infra/plugin_runtime/host_api.rs`).
- The optional `axum` feature, enabled only by `bin/slab-server`, which
  implements `FromRef` extractors for the service context (`context/mod.rs`).
  It adds no routing; it only lets axum handlers pull services out of state.

Tests only: `axum` is also a dev-dependency, used by a local fake
OpenAI-compatible server (`domain/services/llm/fake_openai.rs`) that stands in
for a cloud provider. It binds 127.0.0.1 on an OS-chosen port, is compiled
only for tests, and must stay offline.

## Role

`slab-app-core` is the shared domain layer consumed by `bin/slab-server`. It contains:

- `context/` - application context and dependency wiring.
- `domain/` - domain models and service logic.
- `infra/` - database access, file storage, and external integrations.
- `config` / `launch` - thin re-exports of shared settings and launch helpers from `crates/slab-config`.
- `model_auto_unload` - automatic model eviction to manage memory.
- `schemas/` - shared request/response DTO types used by HTTP consumers.
- Local chat prompt rendering, chat template application, and default stop-sequence inference live in domain services because they depend on Slab chat messages, tool calls, reasoning settings, and runtime prompt profiles.

Workspace LSP provider resolution, workspace-root validation, and language-server process spawning live here so `bin/slab-server` can stay limited to HTTP/WebSocket routing. Built-in web providers launch `bin/slab-js-runtime lsp --entry <bundle> -- --stdio` against bundled `resources/libs/language-servers/web/*.mjs` assets. Built-in native providers only declare commands such as `rust-analyzer`, `gopls`, and `pyright-langserver --stdio`; those binaries are resolved from the program directory or `PATH` — never from the opened repository's `node_modules`, which a repository can populate with a file of the same name — and are not shipped by the installer. Valid and enabled third-party plugins may still contribute additional providers through `contributes.languageServers`.

Plugin runtime gateway/client logic also lives here. `PluginService` dispatches JS and Python plugin calls to the supervised `bin/slab-js-runtime` and `bin/slab-python-runtime` sidecars over JSON-RPC, while `crates/slab-plugin` remains registry/WASM/frontend focused and does not depend on sidecar implementation details. A call is given 300 seconds; a sidecar that has not answered one by then is ended, the calls in flight on it fail with it, and the next call starts a new one. The callbacks a sidecar sends (`slab.api.request`, `slab.ui.emit`) are handled side by side, up to 16 at a time per sidecar and one more refused at once, so their order of arrival is not guaranteed; an API request made for one waits 15 seconds by default and at most 25.

Settings document ownership, PMID catalog behavior, settings file migration, host config defaults, and runtime launch resolution live in `crates/slab-config`. `slab-app-core` adapts that logic to app services and existing storage only.

SQLx migrations live in `migrations/`.

## Global Session Artifacts Directory (全局会话产物目录)

Chat sessions created while NO workspace is open ("global" sessions) get a
per-session artifacts directory recorded in the existing
`chat_sessions.state_path` column (no schema change):

```
{user Documents}/slab/{YYYY}-{MM}-{DD}/{hh}-{mm}-{sanitize(name)}-{sessionId 前 8 位}
```

- Allocation happens in `SessionService::create_session` only when the
  EXPLICIT workspace root (`workspace_root_from_config_explicit`: the
  configured root or a `.slab`-relative settings path) is absent — the
  CWD-ancestor fallback in `workspace_root_from_config` is reserved for LSP
  and workspace-UI resolution and never decides agent tool rooting.
- `sanitize` strips the characters illegal in Windows/Linux names
  (`/\:*?"<>|` plus control characters), collapses whitespace runs to `-`,
  caps the component at 50 chars, and falls back to `untitled`.
- The directory is created eagerly; if creation fails the session row simply
  keeps `state_path = NULL` (session creation never hard-fails on an
  unwritable Documents folder) and the thread keeps the historical
  cwd-relative degradation.
- Renaming a session never migrates the directory; the allocation runs only
  as a backfill when `state_path` is still empty (legacy rows, or sessions
  auto-created by direct chat-completions use).
- Deleting a session does not remove the directory (consistent with rollouts
  and traces, which deletion also leaves in place).
- The harness (`bin/slab-server` `turn/start`) roots a workspace-less
  session's threads at this directory: the path is seeded into
  `slab_agent::AgentConfig::workspace_root` on the first turn and re-applied
  per turn, so the file tools (`crates/slab-agent-tools`) — registered
  without a process-level root in global mode — resolve relative paths
  against the session directory instead of the process cwd. Git tools stay
  unregistered and the sandbox/shell guardrails are unchanged.
- `SLAB_GLOBAL_SESSIONS_DIR` overrides the Documents-derived root; the server
  test harnesses point it at a tempdir so spawned test servers never touch
  the developer's real Documents tree.

## FFmpeg Runtime Notes

`slab-app-core` now runs FFmpeg conversion through `ffmpeg-next` static/build mode only.
The `/v1/ffmpeg/convert` path no longer falls back to invoking an external `ffmpeg` binary.

Runtime binary resolution order is:

1. `SLAB_FFMPEG_BIN`
2. configured setup install directory
3. `SLAB_FFMPEG_DIR`
4. `FFMPEG_DIR`
5. bundled `resources/libs`
6. `PATH` (`ffmpeg`)

Feature profiles:

- `ffmpeg-next-runtime`: base integration hook (internal)
- `ffmpeg-next-static`: static link mode via `ffmpeg-next/static` (default)
- `ffmpeg-next-build`: static build-from-source mode via `ffmpeg-next/build`

Example:

```sh
cargo build -p slab-app-core --no-default-features --features ffmpeg-next-static
```

```sh
cargo build -p slab-app-core --no-default-features --features ffmpeg-next-build
```

## Type

Rust library crate.

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
