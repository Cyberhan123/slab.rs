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

## Session KV Cache

A llama request that names a session key (`id` on `/v1/chat/completions`, the thread for an agent turn) ends with a snapshot of its session, so the next turn of the conversation prefills only what was added. A turn cut by a stop sequence takes no snapshot: the worker was either cancelled or generated past the cut, so the next turn prefills that turn again.

The snapshots are held twice, each with a fixed ceiling and no setting:

- In memory, by the session bindings: up to `MAX_RESIDENT_SNAPSHOT_BYTES` (1 GiB) of snapshot bytes in `engine.rs`, the least recently committed ones leaving first. A Qwen2.5-0.5B snapshot is about 12 KB per token, which keeps some eight threads of 10k tokens resident. A session that left is loaded from disk when its next turn asks for it.
- On disk, under `--kv-cache-dir`: at most 16 sessions per model (`MAX_SESSIONS_PER_MODEL`) and `MAX_KV_CACHE_BYTES` (8 GiB) for the whole root, both in `kv_cache_store.rs`; the oldest go first and the session just written stays.

Both are caches: a miss costs a full prefill and nothing else. Deleting a model or a thread removes nothing; the ceilings are what bound the disk.

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
