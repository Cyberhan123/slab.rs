# slab-server

HTTP gateway for the Slab inference stack, built with [axum](https://github.com/tokio-rs/axum).

## Role

`slab-server` is the thin HTTP layer that exposes the Slab API in headless mode. It uses `crates/slab-app-core` directly and keeps the HTTP gateway separate from the desktop host, which enables browser/mobile/remote clients and third-party integrations.

- Serves the `/v1` REST API (chat, models, audio, images, tasks, sessions, settings, setup, system, backend, agent, ffmpeg, video).
- Serves `/v1/workspace/lsp/{language}` WebSocket sessions for workspace LSP JSON-RPC forwarding.
- Serves `/v1/plugins/rpc` for plugin JSON-RPC calls and `/v1/plugins/events` for plugin UI event fan-out.
- Publishes an OpenAPI schema at `/api-docs/openapi.json`.
- Delegates all business logic to `crates/slab-app-core`; it adds only axum `FromRef` extractors (`state_extractors.rs`) and HTTP error mapping (`error.rs`).
- Launches and monitors `bin/slab-runtime` through the shared `crates/slab-app-core::runtime_supervisor` using a `tokio::process` adapter.
- Owns the supervised `bin/slab-js-runtime` and `bin/slab-python-runtime` sidecars through `crates/slab-app-core` for JS and Python plugin calls.
- Proxies inference requests to `bin/slab-runtime` via gRPC through `GrpcGateway`, while keeping the HTTP host alive if an individual backend runtime crashes and needs to restart.

## Type

Rust binary (axum HTTP server).

## Who may call the gateway

Every request — the WebSocket upgrades included — passes the checks in
`api/middleware/origin.rs` before it reaches a route:

- A request that carries an `Origin` (any browser page) must name a Slab app
  origin: the desktop dev shell (`http://localhost:1420`), the web dev shell
  (`http://localhost:1430`), or an entry of `server.cors.allowed_origins`.
  Any other page gets `403`, whatever CORS allows it to read. Clients that send
  no `Origin` at all (the desktop host, the Flutter app, `curl`) are not
  affected.
- The `Host` must be `localhost` or an IP address. A DNS name is refused even
  when it resolves to this machine; that is what closes DNS rebinding.

`server.cors.allowed_origins` still *replaces* the built-in list as far as CORS
is concerned. For this gate it is added to the list, because the gate also
carries the desktop app's WebSockets.

## Admin token

With `server.admin.token` set, every route under `/v1` demands the token. The
gate is one layer on the whole tree (`api/mod.rs::build`), so a route added
later is behind it by default; the only way out is `auth::TOKENLESS_ROUTES`,
which names `/v1/setup/status` — the one call a client makes before it has
the token. `/health` sits outside `/v1` and is never gated.

Clients present the token as `Authorization: Bearer <token>`. A browser
cannot put a header on a WebSocket handshake, so on a WebSocket the Slab apps
instead offer two subprotocols — `slab` and `slab.auth.<token>`, the token as
unpadded base64url — and the gateway answers `101` with
`Sec-WebSocket-Protocol: slab` (see `api/middleware/auth.rs`). The token never
goes into the URL, which the trace middleware logs.

Without a token the gateway only serves a loopback bind. Bound to any other
address it refuses to start and says why in the log, instead of coming up to
answer `401` to everything.

## Local Validation

```sh
cargo test -p slab-server
cargo check -p slab-server
bun run test:server
```

`bun run test:server` (from the repo root) builds the binary and runs the
Vitest suite in `tests/`; see `tests/README.md` for the harness behavior and
smoke coverage-map conventions.

## Boundaries

- Keep HTTP routing and error mapping here; business logic belongs in `crates/slab-app-core`.
- Keep Tauri host-only behavior in `bin/slab-app/src-tauri`.
- File logging for `--log-file` uses a redacting size-rotating writer: 50 MiB per file, 5 files total, with secret-shaped values masked before disk writes.

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
