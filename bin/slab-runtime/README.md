# slab-runtime

Standalone gRPC worker process for Slab inference backends.

## Role

`slab-runtime` is the model execution worker. It:

- Accepts gRPC requests from `bin/slab-server` over TCP or Unix IPC.
- Acts as the backend composition root for GGML, Candle, and ONNX runtime registrations, which now live in-package under `src/infra/backends/`.
- Uses `crates/slab-runtime-core` (package: `slab-runtime-core`) for backend worker protocol, admission, worker lifecycle helpers, and dispatch contracts.
- Organizes its own worker logic into `bootstrap/`, `api/`, `application/`, `domain/`, and `infra/`, with `src/main.rs` as a thin binary entrypoint.
- Runs as a separate OS process, isolating model memory and native library state from the HTTP gateway.

## Type

Rust package with a library core and a thin gRPC worker binary.

## Request Waits

A caller waits at most 5 minutes for a unary request (a non-streaming completion, a summary, a memory extraction) and 30 seconds for a stream's handle (`DEFAULT_WAIT_TIMEOUT` and `STREAM_INIT_TIMEOUT` in `src/domain/runtime/orchestrator.rs`). When the wait ends the task is reported as timed out, but the backend is not told to stop: unary handlers receive no cancel signal and finish their work regardless.

`quantize` is the exception. It is waited on for 30 minutes (`QUANTIZE_WAIT_TIMEOUT`), and the llama backend runs it on a blocking thread and answers once it is done, so its worker loop keeps taking chats and control signals in the meantime. It cannot be cancelled either: a quantize that outlives the wait still finishes and writes its file. The quantize task holds its backend slot, and with it the shared hold on the backend's management lock, until it answers, so a load or unload of the same backend waits for it.

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
