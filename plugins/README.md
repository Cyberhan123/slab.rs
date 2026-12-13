# Slab Plugins Workspace

Each plugin lives under:

`plugins/<plugin-id>/`

Required files:

- `plugin.json`
- `ui/index.html` or the configured `runtime.ui.entry`
- any schema/assets referenced by packaged `integrity.filesSha256`
- `wasm/plugin.wasm` or the configured `runtime.wasm.entry` when the plugin exposes WASM functions
- `dist/plugin.js` or the configured `runtime.js.entry` when the plugin exposes JS backend functions
- `python/plugin.py` or a packaged `runtime.python.bundle` when the plugin exposes Python backend functions

## Frontend build model

The default plugin UI runtime is a sandboxed Tauri child WebView. Do not use
Module Federation as the default third-party plugin model; reserve that for a
future trusted first-party path if the host can own the dependency graph.

Repository plugins can be built with Vite, React, and TypeScript. Use
`@slab/plugin-sdk` for host bridge calls and theme snapshots, and use
`@slab/plugin-ui` plus `@slab/plugin-ui/globals.css` for the stable plugin UI
ABI. `@slab/plugin-ui` intentionally exposes only a safe component subset
instead of the full `@slab/components` surface.

Use `slab-plugin-cli pack --plugin-dir <plugin> --out-dir <dist>` to package a
single third-party plugin. Run `bun run gen:plugin-packs` from the repo root to
scan `plugins/*` for built-in plugin directories that contain `plugin.json`,
delegate each package build to the CLI, write `integrity.filesSha256` only into
the staged package manifest, and emit `.plugin.slab` archives to
`plugins/dist/`. Source `plugin.json` files do not need `integrity.filesSha256`
during development.

Helper scripts now live under the repo-root `scripts/plugins/` directory.
Directories under `plugins/` without `plugin.json` are not treated as plugins.

## Built-in workspace LSP assets

`plugins/web-language-servers` is no longer a user-installable plugin. It is a
build-only Bun/Vite package that emits bundled JS language-server entries to
`bin/slab-app/src-tauri/resources/libs/language-servers/web/` for Slab's
built-in TypeScript/JavaScript, JSON, CSS/LESS/SCSS, and HTML workspace LSP
support.

`plugins/native-language-servers` is not packaged or shown as a plugin. Native
workspace LSP providers are declared in `slab-app-core` and resolve tools such
as `rust-analyzer`, `gopls`, and `pyright-langserver` from the program directory
or `PATH` — never from the opened repository's `node_modules`, which a
repository can populate. Those binaries are not shipped in plugin packs or the
installer payload.

Third-party plugins may still contribute workspace LSP providers through
`permissions.lsp` and `contributes.languageServers`; `bun run gen:plugin-packs`
skips the built-in language-server directories and only packages real plugin
manifests.

## JS Backend Runtime

Plugins can expose backend functions by providing a `runtime.js.entry` in
`plugin.json`. The JS backend runs in the supervised `bin/slab-js-runtime`
sidecar. It is Deno-based, supports ESM/TypeScript entry files, and exposes
the following host bridge at `globalThis.Slab`:

```javascript
// Available in all JS plugin backends:
Slab.pluginId      // string - the plugin's id
await Slab.api.request({ method, path, headers, body })  // JSON-RPC to slab-server
await Slab.ui.emit(topic, data)                          // emit event to host UI
```

An emitted event reaches the plugin's own page only: the desktop host
dispatches the DOM event `plugin://<id>/event` there, with the payload as
`detail`. Plugin pages take it with `events.listen` from `@slab/plugin-sdk`.

A call that is not answered within 30 seconds is reported as timed out.
`Slab.api.request` waits 15 seconds for the API to answer and at most 25,
whatever `timeoutMs` the plugin passes; `slab.api.request` in Python takes the
same limit as `timeout_ms`.

### Plugin module format

Backend JS files use ESM named exports. `runtime.js.entry` may point to
`.ts`, `.tsx`, `.js`, or `.mjs`. CommonJS `module.exports` is not supported.

```javascript
export async function myFunction(params) {
    // Use Slab.api.request() for host API calls
    const result = await Slab.api.request({
        method: "POST",
        path: "/v1/chat/completions",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ messages: [{ role: "user", content: params.text }] })
    });
    return JSON.parse(result.body);
}
```

### Runtime permissions

The runtime starts with no ambient file or network access. Module loading can
read files under the plugin package root, and that is all a plugin backend can
read: `Deno.readFile` and `Deno.writeFile` need a grant the host issues per
call together with a matching `permissions.files.read` or
`permissions.files.write` label, and no part of Slab issues such a grant, so
both always fail. The `files.read` and `files.write` labels currently only
decide which paths the host's file picker lets a plugin choose; a path chosen
that way still cannot be read by the plugin's backend. `fetch` is allowed only
when `permissions.network.mode` is `allowlist` and the target host is listed
in `permissions.network.allowHosts`, as `example.com`, `example.com:8443`, or
`https://example.com`; an entry without a port covers every port. Local Slab API
origins are blocked for `fetch`; use `Slab.api.request` so `slab-server` can
re-authorize the call against `permissions.slabApi`.

## Python Backend Runtime

Plugins can expose backend functions by providing `runtime.python.entry` in
`plugin.json`. The Python backend runs in the supervised
`bin/slab-python-runtime` sidecar. Development plugins can use a single `.py`
entry file. Packaged plugins can declare `runtime.python.bundle`, a `.slabpy`
bundle generated by the plugin packer and loaded by the runtime VFS.

Python functions use the same `plugin.call` semantics as JS and WASM: the
function receives the JSON `params` value and returns a JSON-serializable value.
The runtime also accepts the old JSON-string function shape during the
transition. Every call runs in a process of its own with a fresh interpreter,
so nothing a function leaves behind in the interpreter reaches another call;
a call that is not answered within 30 seconds is reported as timed out.

```python
import slab

def my_function(params):
    result = slab.api.request("GET", "/v1/models")
    slab.ui.emit("example.finished", {"modelCount": len(result["body"])})
    return {"status": result["status"], "params": params}
```

Inside the Python runtime, ambient file, network, subprocess, Windows registry,
and `ctypes` access is refused by a blacklist of CPython audit events. That
blacklist is best-effort, not a security boundary: until the sidecar itself
runs under an OS sandbox, treat a Python plugin as native code. The `files` and
`network.allowHosts` permissions a Python plugin declares grant nothing in its
backend, which has no file or network access to grant; they still apply where
Slab enforces them for every plugin (the host's file picker, the plugin page).
Use `slab.api.request` for host API calls and
`slab.ui.emit` for UI events so the host can apply the same authorization path
used by JS and WASM backends. Plugin authors can install `slab-python-sdk` for
type hints and the generated `slab_api_client`; inside Slab, `slab.api.client()`
returns that generated client backed by the host-authorized bridge rather than
direct HTTP.

### Supported backends

| Backend | Engine | Use case |
|---------|--------|----------|
| WASM | Extism (Wasmtime) | High-performance, sandboxed, polyglot (Rust, Go, C, etc.) |
| JS | slab-js-runtime (Deno crates) | TypeScript/ESM plugin logic with declared permissions |
| Python | slab-python-runtime (CPython/PyO3) | Pure Python plugin logic with embedded stdlib access |
| Frontend-only | Tauri WebView | UI-only plugins with no backend logic |

## Manifest v1

`plugin.json` v1 is the canonical declaration format. It separates runtime
assets from host-controlled extension points and agent-facing capabilities:

```json
{
  "manifestVersion": 1,
  "id": "example-plugin",
  "name": "Example Plugin",
  "version": "0.1.0",
  "compatibility": {
    "slab": ">=0.1.0",
    "pluginApi": "^1.0.0"
  },
  "runtime": {
    "ui": { "entry": "ui/index.html" },
    "js": { "entry": "dist/plugin.js" }
  },
  "integrity": {
    "filesSha256": {
      "ui/index.html": "<sha256>",
      "dist/plugin.js": "<sha256>",
      "schemas/input.schema.json": "<sha256>"
    }
  },
  "permissions": {
    "network": { "mode": "blocked", "allowHosts": [] },
    "ui": ["route:create", "sidebar:item:create", "command:create", "settings:section:create"],
    "agent": ["capability:declare", "mcpTool:expose", "hook:declare"],
    "lsp": ["languageServer:declare"],
    "slabApi": ["models:read", "tasks:read"],
    "files": {
      "read": ["video"],
      "write": ["subtitle"]
    }
  },
  "contributes": {
    "routes": [
      { "id": "example.page", "path": "/plugins/example-plugin", "title": "Example" }
    ],
    "sidebar": [
      { "id": "example.nav", "label": "Example", "route": "example.page" }
    ],
    "commands": [
      { "id": "example.open", "label": "Open Example", "action": "openRoute", "route": "example.page" }
    ],
    "settings": [
      { "id": "example.settings", "title": "Example Settings", "schema": "schemas/settings.schema.json" }
    ],
    "agentCapabilities": [
      {
        "id": "example.run",
        "kind": "workflow",
        "description": "Run the example workflow.",
        "inputSchema": "schemas/input.schema.json",
        "transport": { "type": "pluginCall", "function": "run" },
        "exposeAsMcpTool": true
      }
    ],
    "agentHooks": [
      {
        "id": "example.context",
        "description": "Inject plugin-owned context into agent lifecycle events.",
        "events": ["on_agent_start", "on_llm_start", "on_tool_start"],
        "transport": { "runtime": "javascript", "function": "onAgentHook" }
      }
    ],
    "languageServers": [
      {
        "id": "example.python",
        "languages": ["python"],
        "transport": {
          "type": "stdio",
          "command": "pyright-langserver",
          "args": ["--stdio"]
        }
      },
      {
        "id": "example.remote",
        "languages": ["rust"],
        "transport": {
          "type": "webSocket",
          "url": "ws://127.0.0.1:9257/lsp"
        }
      }
    ]
  }
}
```

Plugin IDs must use lowercase letters, numbers, `-`, or `_` with length 2..64.
IDs prefixed with `slab`, `slab-`, `slab_`, `system`, `system-`, or `system_`
are reserved for Slab-managed packages. A plugin may declare at most one
callable backend runtime: choose one of `runtime.js`, `runtime.python`, or
`runtime.wasm`. Frontend-only plugins declare only `runtime.ui`.

The first supported extension points are routes, sidebar entries, commands,
settings sections, agent capabilities, agent lifecycle hooks, and workspace
language servers. Header, footer, chat toolbar, and other shell slots are
intentionally not open yet.

`integrity.filesSha256` is required in `.plugin.slab` packages and optional in
source plugin directories. The packer writes the package copy after compiling
runtime artifacts; it does not rewrite the development manifest.

## Legacy manifests

Legacy manifests without explicit `"manifestVersion": 1` are invalid. Move
runtime declarations under `runtime.*`, move network access under
`permissions.network`, and keep only one callable backend runtime per plugin.
