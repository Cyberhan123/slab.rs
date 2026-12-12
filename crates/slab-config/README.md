# slab-config

Settings and launch configuration library for Slab.

## Role

`slab-config` owns the user settings document, PMID catalog, settings file loading and migration, typed settings views, host config defaults, and runtime launch resolution.

This crate is independent of HTTP, SQLx, Tauri, and app-core business services. Host crates may adapt its errors and migration results to their storage or transport layers.

A process started with an overlay (`--settings-overlay-path` / `SLAB_SETTINGS_OVERLAY_PATH`) reads its settings from that file on top of the base file and writes every change to it. `PmidService::set_overlay_path` moves every holder of the service to another overlay (`None`: the base file alone) and reloads at once; the host layers call it when the open workspace changes. Whether settings follow the open workspace is the caller's decision, not this crate's.

## Type

Rust library crate.

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
