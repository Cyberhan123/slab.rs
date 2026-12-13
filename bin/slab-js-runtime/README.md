# slab-js-runtime

> Some of the code comes from https://github.com/rscarson/rustyscript, but for easier dependency management and upgrades, I've moved it to src/infra/deno.

`slab-js-runtime` is the supervised JavaScript execution sidecar owned by
`slab-server`. Its default mode communicates over line-delimited JSON-RPC 2.0
on stdio for JS plugin calls and keeps Deno crate API churn out of
`slab-app-core`, `slab-server`, and `slab-plugin`.

The runtime now uses a unified full Deno runtime path for plugin and LSP
execution. Plugin transport can be stdio or Unix-domain-socket based, while the
runtime core stays shared.

Build requirement: the Deno dependency chain (`deno_cache` enables rusqlite's
`session` feature, which turns on `libsqlite3-sys` `buildtime_bindgen`) runs
`bindgen` at build time, so LLVM/Clang with `libclang` must be installed. See
the prerequisites section in `docs/development/guides/build.md`.

CLI modes:

- `slab-js-runtime`: plugin JSON-RPC mode for `plugin.call`.
- `slab-js-runtime --socket <path>`: plugin JSON-RPC mode over a connected UDS
  stream.
- `slab-js-runtime lsp --entry <bundle> -- <server args...>`: raw stdio LSP
  mode for built-in web language-server bundles. The runtime imports the
  bundled module, exposes the server args to it, and leaves stdin/stdout owned
  by the language server. This mode enables the Node/io runtime surface needed
  by the bundled LSP servers, but it is not used for third-party plugin calls.

In plugin JSON-RPC mode on stdio, standard output carries JSON-RPC frames and
nothing else: what a plugin prints (`console.log`, `Deno.core.print`) goes to
standard error, which `slab-server` logs, so plugin output can never be taken
for the runtime's answer.

The runtime accepts `plugin.call` requests, imports the plugin ESM entry, and
calls a named export. Entries may be `.ts`, `.tsx`, `.js`, or `.mjs`; CommonJS
`module.exports` is intentionally not supported.

Each call runs on a thread and an isolate of its own and is given 30 seconds.
A call that has not returned by then is reported as timed out and its isolate
is ended from outside the thread it runs on, so a call that sits in a loop
ends with its thread instead of keeping it, and does not hold up the calls
next to it.

Security model:

- no ambient file or network permission;
- plugin package files are readable for module loading only;
- `fetch` requires `permissions.network.mode = "allowlist"` and a matching
  host in `permissions.network.allowHosts`; an entry may carry a port
  (`example.com:8443`), and one without covers every port;
- local Slab API origins are blocked from `fetch`; use `Slab.api.request`;
- `Deno.readFile` and `Deno.writeFile` require per-call grants plus matching
  manifest file permission labels. No part of Slab issues a grant, so both
  fail in production.

Host callbacks:

- `slab.api.request` is sent back to `slab-server` and re-authorized against
  `permissions.slabApi`. The host waits 15 seconds for the API to answer and
  at most 25, whatever `timeoutMs` the plugin passes.
- `slab.ui.emit` is sent back to `slab-server`, published on
  `/v1/plugins/events`, then handed by `slab-app` to the plugin's own WebView
  as `plugin://{pluginId}/event`, and to no other.
- The host handles callbacks side by side, up to 16 at a time per sidecar, and
  refuses one more at once; two callbacks from one plugin are therefore not
  guaranteed to arrive in the order they were sent.
