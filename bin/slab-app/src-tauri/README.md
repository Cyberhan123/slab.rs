# slab-app (Tauri backend)

Rust backend for the Slab desktop application, built with [Tauri v2](https://tauri.app/).

## Role

This crate is the native host process for the Slab desktop shell. It:

- Launches `bin/slab-server` as a local sidecar and waits for its HTTP health endpoint before the frontend starts issuing product API requests.
- Bundles `slab-server`, `slab-runtime`, `slab-js-runtime`, and `slab-python-runtime` sidecars; `slab-server` owns runtime supervision after launch.
- Bundles built-in web workspace LSP assets under `resources/libs/language-servers/web`; native LSP tools are resolved from the user's machine and are not bundled.
- Mounts local plugin webviews from the repo `plugins/` directory in development, and reads installed plugins from the writable app-data `plugins/` directory in packaged apps.
- Listens to `slab-server` plugin event WebSocket messages and hands each `plugin://{id}/event` to that plugin's own WebView only: as a DOM event, dispatched by a script run in that WebView. It keeps them out of Tauri's event system, which hands an event to every page that listens without naming a target. A plugin WebView can listen for Tauri events and stop listening, not emit them.
- Serves each plugin's page from an origin of its own: `slab-plugin://<id>/<entry>`, which WebView2 loads as `http://slab-plugin.<id>/<entry>` on Windows. A plugin page may navigate only within its own origin and to the hosts its manifest allows, each on the port its `allowHosts` entry names when it names one — the reading the JS backend gives the same entries for `fetch`. A plugin whose id cannot be a host name — `localhost`, or anything but lowercase letters, numbers, `-` and `_` — is not mounted.
- Grants plugin WebViews their commands through the `plugin-webview` capability, for local pages and for the Windows address `http://slab-plugin.<id>/`: Tauri counts only `http://<protocol>.localhost/` as local, so without that `remote` entry a plugin page on Windows could not call anything. The entry takes one label after `slab-plugin.`, all that a plugin id can be.
- Presents the admin token on its own requests to `slab-server` (plugin RPC and events, the diagnostics export). It reads `server.admin.token` from the same settings files it started the server with — the workspace overlay first — on every request, so a token changed in the settings page applies at once (`src/setup/admin_token.rs`).
- Keeps product API traffic on HTTP; Tauri commands are reserved for host-only features such as plugin runtime integration.
- Enforces Tauri capability and permission boundaries defined in `tauri.conf.json`.

## Type

Rust binary (Tauri application host).

## License

AGPL-3.0-only. See [LICENSE](../../../LICENSE).
