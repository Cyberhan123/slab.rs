use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};
use tracing::{debug, warn};

use crate::{
    LlamaBatch, LlamaContext, LlamaContextParams, LlamaError, LlamaModel, LlamaSeqId, LlamaToken,
    THINK_CLOSE_TAG, ThinkingBudget, ThinkingBudgetAction, ThinkingBudgetTracker,
};

const fn default_flash_attn_enabled() -> bool {
    true
}

pub type SessionId = u64;

#[derive(Debug, Clone)]
pub struct LlamaSessionSnapshot {
    pub worker_id: usize,
    pub n_past: i32,
    pub state: Arc<[u8]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlamaLoadConfig {
    pub model_path: PathBuf,
    pub num_workers: usize,
    pub context_length: Option<u32>,
    #[serde(default = "default_flash_attn_enabled")]
    pub flash_attn: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gbnf: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LlamaInferenceParams {
    pub max_tokens: usize,
    pub session_key: Option<String>,
    pub gbnf: Option<String>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<i32>,
    pub min_p: Option<f32>,
    pub repetition_penalty: Option<f32>,
    pub presence_penalty: Option<f32>,
    #[serde(default)]
    pub ignore_eos: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logit_bias: Option<Value>,
    #[serde(default)]
    pub stop_sequences: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LlamaLogitBias {
    pub token: LlamaToken,
    pub bias: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LlamaSamplingOptions {
    pub gbnf: Option<String>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<i32>,
    pub min_p: Option<f32>,
    pub repetition_penalty: Option<f32>,
    pub presence_penalty: Option<f32>,
    pub ignore_eos: bool,
    pub logit_bias: Vec<LlamaLogitBias>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlamaStopInfo {
    pub finish_reason: String,
    pub stop_token_id: Option<LlamaToken>,
    pub stop_token_text: Option<String>,
    pub stop_token_kind: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlamaInferenceOutput {
    pub text: String,
    pub stop: Option<LlamaStopInfo>,
}

#[derive(Debug, Error)]
pub enum LlamaRuntimeError {
    #[error("Invalid llama worker count: {num_workers} (must be > 0)")]
    InvalidWorkerCount { num_workers: usize },

    #[error("Failed to create llama context")]
    CreateContext {
        #[source]
        source: LlamaError,
    },

    #[error("Failed to tokenize prompt")]
    TokenizeFailed {
        #[source]
        source: LlamaError,
    },

    #[error("Session {session_id} is not idle and cannot be snapshotted")]
    SessionNotIdle { session_id: SessionId },

    #[error("Failed to export llama session state")]
    SnapshotState {
        #[source]
        source: LlamaError,
    },

    #[error("Failed to restore llama session state")]
    RestoreState {
        #[source]
        source: LlamaError,
    },

    #[error("Session {session_id} not found")]
    SessionNotFound { session_id: SessionId },

    #[error("Session capacity exceeded: max concurrent sessions per worker is {max_sessions}")]
    SessionCapacityExceeded { max_sessions: usize },

    #[error("Inference worker shut down unexpectedly")]
    WorkerShutdown,

    #[error("Multimodal (mtmd) prefill failed: {message}")]
    MultimodalEval { message: String },

    #[error("Failed to spawn inference worker thread")]
    SpawnWorkerFailed {
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone)]
pub enum StreamChunk {
    Token(String),
    Stop(LlamaStopInfo),
    Done,
    Error(String),
}

pub type StreamHandle = mpsc::Receiver<StreamChunk>;

/// Closure accepted by [`LlamaRuntime::run_with_context`]. Runs synchronously
/// on the worker thread; returns an error message string on failure.
pub type RunWithContextFn = Box<dyn FnOnce(&mut RunContext) -> Result<(), String> + Send>;

/// Escape-hatch context handed to a [`LlamaRuntime::run_with_context`] closure,
/// giving sibling crates (e.g. `slab-mtmd`) access to the worker-owned
/// `llama_context*` plus the target session's sequence id and prefill position.
///
/// Built by the worker on its own thread and borrowed to the closure for a
/// single call; it is never sent across threads, so the raw pointer is safe to
/// dereference for the duration of the closure.
pub struct RunContext {
    /// Raw context pointer. Valid only for the duration of the closure call.
    pub ctx: *mut slab_llama_sys::llama_context,
    /// Sequence id of the target session.
    pub seq_id: i32,
    /// Current prefill position (tokens already committed to the KV cache).
    pub n_past: i32,
    new_n_past: Option<i32>,
}

impl RunContext {
    /// Report the new prefill position after the closure advanced the context
    /// (e.g. after mtmd image-token eval). The worker updates the session state
    /// so subsequent generation continues from this position.
    pub fn set_new_n_past(&mut self, n_past: i32) {
        self.new_n_past = Some(n_past);
    }
}

#[derive(Debug, Default)]
struct Utf8PieceBuffer {
    pending_bytes: Vec<u8>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Utf8FlushResult {
    text: Option<String>,
    dropped_incomplete_tail: bool,
}

impl Utf8PieceBuffer {
    fn push(&mut self, bytes: &[u8]) -> Result<Option<String>, LlamaError> {
        self.pending_bytes.extend_from_slice(bytes);
        self.flush_partial()
    }

    fn finish(&mut self) -> Result<Utf8FlushResult, LlamaError> {
        if self.pending_bytes.is_empty() {
            return Ok(Utf8FlushResult::default());
        }

        match std::str::from_utf8(&self.pending_bytes) {
            Ok(text) => {
                let text = text.to_owned();
                self.pending_bytes.clear();
                Ok(Utf8FlushResult { text: Some(text), dropped_incomplete_tail: false })
            }
            Err(error) if error.error_len().is_none() => {
                let valid_up_to = error.valid_up_to();
                let text = if valid_up_to == 0 {
                    None
                } else {
                    Some(
                        std::str::from_utf8(&self.pending_bytes[..valid_up_to])
                            .expect("valid UTF-8 prefix reported by std::str::from_utf8")
                            .to_owned(),
                    )
                };
                self.pending_bytes.clear();
                Ok(Utf8FlushResult { text, dropped_incomplete_tail: true })
            }
            Err(error) => Err(error.into()),
        }
    }

    fn clear(&mut self) {
        self.pending_bytes.clear();
    }

    fn has_pending(&self) -> bool {
        !self.pending_bytes.is_empty()
    }

    fn flush_partial(&mut self) -> Result<Option<String>, LlamaError> {
        if self.pending_bytes.is_empty() {
            return Ok(None);
        }

        match std::str::from_utf8(&self.pending_bytes) {
            Ok(text) => {
                let text = text.to_owned();
                self.pending_bytes.clear();
                Ok(Some(text))
            }
            Err(error) if error.error_len().is_none() => {
                let valid_up_to = error.valid_up_to();
                if valid_up_to == 0 {
                    return Ok(None);
                }

                let text = std::str::from_utf8(&self.pending_bytes[..valid_up_to])
                    .expect("valid UTF-8 prefix reported by std::str::from_utf8")
                    .to_owned();
                self.pending_bytes.drain(..valid_up_to);
                Ok(Some(text))
            }
            Err(error) => Err(error.into()),
        }
    }
}

enum GlobalCommand {
    CreateSession {
        options: LlamaSamplingOptions,
        reply_tx: oneshot::Sender<Result<SessionId, LlamaRuntimeError>>,
    },
    CreateSessionFromSnapshot {
        options: LlamaSamplingOptions,
        snapshot: LlamaSessionSnapshot,
        reply_tx: oneshot::Sender<Result<SessionId, LlamaRuntimeError>>,
    },
    AppendInput {
        session_id: SessionId,
        text_delta: String,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    GenerateStream {
        session_id: SessionId,
        max_new_tokens: usize,
        thinking_budget: Option<ThinkingBudget>,
        stream_tx: mpsc::Sender<StreamChunk>,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    EndSession {
        session_id: SessionId,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    SnapshotSession {
        session_id: SessionId,
        reply_tx: oneshot::Sender<Result<LlamaSessionSnapshot, LlamaRuntimeError>>,
    },
    Cancel {
        session_id: SessionId,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    RunWithContext {
        session_id: SessionId,
        f: RunWithContextFn,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
}

struct MasterWorkerState {
    global_rx: mpsc::Receiver<GlobalCommand>,
    worker_txs: Vec<mpsc::Sender<WorkerCommand>>,
    session_map: HashMap<SessionId, usize>,
    next_worker: usize,
    next_session_id: u64,
}

impl MasterWorkerState {
    async fn run(mut self) {
        while let Some(cmd) = self.global_rx.recv().await {
            match cmd {
                GlobalCommand::CreateSession { options, reply_tx } => {
                    let session_id = self.next_session_id;
                    self.next_session_id += 1;
                    let worker_id = self.next_worker % self.worker_txs.len();
                    self.next_worker += 1;

                    let (ack_tx, ack_rx) = oneshot::channel();
                    if self.worker_txs[worker_id]
                        .send(WorkerCommand::CreateSession {
                            session_id,
                            options,
                            snapshot: None,
                            reply_tx: ack_tx,
                        })
                        .await
                        .is_err()
                    {
                        let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                        continue;
                    }
                    match ack_rx.await {
                        Ok(Ok(())) => {
                            self.session_map.insert(session_id, worker_id);
                            let _ = reply_tx.send(Ok(session_id));
                        }
                        Ok(Err(error)) => {
                            let _ = reply_tx.send(Err(error));
                        }
                        Err(_) => {
                            let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                        }
                    }
                }

                GlobalCommand::CreateSessionFromSnapshot { options, snapshot, reply_tx } => {
                    let session_id = self.next_session_id;
                    self.next_session_id += 1;
                    let worker_id = snapshot.worker_id % self.worker_txs.len();

                    let (ack_tx, ack_rx) = oneshot::channel();
                    if self.worker_txs[worker_id]
                        .send(WorkerCommand::CreateSession {
                            session_id,
                            options,
                            snapshot: Some(snapshot),
                            reply_tx: ack_tx,
                        })
                        .await
                        .is_err()
                    {
                        let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                        continue;
                    }
                    match ack_rx.await {
                        Ok(Ok(())) => {
                            self.session_map.insert(session_id, worker_id);
                            let _ = reply_tx.send(Ok(session_id));
                        }
                        Ok(Err(error)) => {
                            let _ = reply_tx.send(Err(error));
                        }
                        Err(_) => {
                            let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                        }
                    }
                }

                GlobalCommand::AppendInput { session_id, text_delta, reply_tx } => {
                    match self.session_map.get(&session_id) {
                        None => {
                            let _ = reply_tx
                                .send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                        }
                        Some(&worker_id) => {
                            let (ack_tx, ack_rx) = oneshot::channel();
                            if self.worker_txs[worker_id]
                                .send(WorkerCommand::AppendInput {
                                    session_id,
                                    text_delta,
                                    reply_tx: ack_tx,
                                })
                                .await
                                .is_err()
                            {
                                let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                continue;
                            }
                            match ack_rx.await {
                                Ok(result) => {
                                    let _ = reply_tx.send(result);
                                }
                                Err(_) => {
                                    let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                }
                            }
                        }
                    }
                }

                GlobalCommand::RunWithContext { session_id, f, reply_tx } => {
                    match self.session_map.get(&session_id) {
                        None => {
                            let _ = reply_tx
                                .send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                        }
                        Some(&worker_id) => {
                            let (ack_tx, ack_rx) = oneshot::channel();
                            if self.worker_txs[worker_id]
                                .send(WorkerCommand::RunWithContext {
                                    session_id,
                                    f,
                                    reply_tx: ack_tx,
                                })
                                .await
                                .is_err()
                            {
                                let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                continue;
                            }
                            match ack_rx.await {
                                Ok(result) => {
                                    let _ = reply_tx.send(result);
                                }
                                Err(_) => {
                                    let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                }
                            }
                        }
                    }
                }

                GlobalCommand::GenerateStream {
                    session_id,
                    max_new_tokens,
                    thinking_budget,
                    stream_tx,
                    reply_tx,
                } => match self.session_map.get(&session_id) {
                    None => {
                        let _ =
                            reply_tx.send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                    }
                    Some(&worker_id) => {
                        let (ack_tx, ack_rx) = oneshot::channel();
                        if self.worker_txs[worker_id]
                            .send(WorkerCommand::GenerateStream {
                                session_id,
                                max_new_tokens,
                                thinking_budget,
                                stream_tx,
                                reply_tx: ack_tx,
                            })
                            .await
                            .is_err()
                        {
                            let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                            continue;
                        }
                        match ack_rx.await {
                            Ok(result) => {
                                let _ = reply_tx.send(result);
                            }
                            Err(_) => {
                                let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                            }
                        }
                    }
                },

                GlobalCommand::EndSession { session_id, reply_tx } => {
                    match self.session_map.remove(&session_id) {
                        None => {
                            let _ = reply_tx
                                .send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                        }
                        Some(worker_id) => {
                            let (ack_tx, ack_rx) = oneshot::channel();
                            if self.worker_txs[worker_id]
                                .send(WorkerCommand::EndSession { session_id, reply_tx: ack_tx })
                                .await
                                .is_err()
                            {
                                let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                continue;
                            }
                            match ack_rx.await {
                                Ok(result) => {
                                    let _ = reply_tx.send(result);
                                }
                                Err(_) => {
                                    let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                }
                            }
                        }
                    }
                }

                GlobalCommand::SnapshotSession { session_id, reply_tx } => {
                    match self.session_map.get(&session_id) {
                        None => {
                            let _ = reply_tx
                                .send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                        }
                        Some(&worker_id) => {
                            let (ack_tx, ack_rx) = oneshot::channel();
                            if self.worker_txs[worker_id]
                                .send(WorkerCommand::SnapshotSession {
                                    session_id,
                                    reply_tx: ack_tx,
                                })
                                .await
                                .is_err()
                            {
                                let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                continue;
                            }
                            match ack_rx.await {
                                Ok(Ok(mut snapshot)) => {
                                    snapshot.worker_id = worker_id;
                                    let _ = reply_tx.send(Ok(snapshot));
                                }
                                Ok(Err(error)) => {
                                    let _ = reply_tx.send(Err(error));
                                }
                                Err(_) => {
                                    let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                }
                            }
                        }
                    }
                }

                GlobalCommand::Cancel { session_id, reply_tx } => {
                    match self.session_map.get(&session_id) {
                        None => {
                            let _ = reply_tx
                                .send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                        }
                        Some(&worker_id) => {
                            let (ack_tx, ack_rx) = oneshot::channel();
                            if self.worker_txs[worker_id]
                                .send(WorkerCommand::Cancel { session_id, reply_tx: ack_tx })
                                .await
                                .is_err()
                            {
                                let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                continue;
                            }
                            match ack_rx.await {
                                Ok(result) => {
                                    let _ = reply_tx.send(result);
                                }
                                Err(_) => {
                                    let _ = reply_tx.send(Err(LlamaRuntimeError::WorkerShutdown));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(super) enum WorkerCommand {
    CreateSession {
        session_id: SessionId,
        options: LlamaSamplingOptions,
        snapshot: Option<LlamaSessionSnapshot>,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    AppendInput {
        session_id: SessionId,
        text_delta: String,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    GenerateStream {
        session_id: SessionId,
        max_new_tokens: usize,
        thinking_budget: Option<ThinkingBudget>,
        stream_tx: mpsc::Sender<StreamChunk>,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    EndSession {
        session_id: SessionId,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    SnapshotSession {
        session_id: SessionId,
        reply_tx: oneshot::Sender<Result<LlamaSessionSnapshot, LlamaRuntimeError>>,
    },
    Cancel {
        session_id: SessionId,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
    RunWithContext {
        session_id: SessionId,
        f: RunWithContextFn,
        reply_tx: oneshot::Sender<Result<(), LlamaRuntimeError>>,
    },
}

/// What the sessions on one context hold together. With a unified KV cache
/// every sequence on a worker draws from the same `context_length` cells, so a
/// step has to compare what it adds with the sum over all of them, not with
/// one session's `n_past`.
struct SharedContext {
    context_length: usize,
    /// Sum over the sessions whose prompt has started of what each holds
    /// (`n_past`) and still has to feed. A session that has not fed a token
    /// holds nothing and claims nothing until a step admits it.
    held: usize,
    /// What the current step adds beyond `held`: the next token of every
    /// generating session and the whole prompt of every session it admitted.
    claimed: usize,
}

impl SharedContext {
    fn new(context_length: usize, held: usize) -> Self {
        Self { context_length, held, claimed: 0 }
    }

    /// Whether `more` tokens fit next to everything held and claimed so far.
    fn fits(&self, more: usize) -> bool {
        self.context_length == 0 || self.held + self.claimed + more <= self.context_length
    }

    /// Notes `tokens` the step is about to decode.
    fn claim(&mut self, tokens: usize) {
        self.claimed += tokens;
    }

    /// What every other session holds and has claimed next to this one's own
    /// `claim`.
    fn held_by_others(&self, own: usize) -> usize {
        self.held + self.claimed - own
    }
}

/// Where a session queues for a step: a prompt that has started feeding goes
/// before one still waiting for its first token.
fn feeding_tier(n_past: i32) -> usize {
    usize::from(n_past <= 0)
}

struct SessionState {
    seq_id: LlamaSeqId,
    n_past: i32,
    pending_tokens: Vec<LlamaToken>,
    pending_output: Utf8PieceBuffer,
    sampler: Option<crate::LlamaSampler>,
    stream_tx: Option<mpsc::Sender<StreamChunk>>,
    remaining_tokens: usize,
    last_token: Option<LlamaToken>,
    cancelled: bool,
    /// Thinking-budget tracker for the CURRENT generation only. Replaced on
    /// every `GenerateStream` (a reused session's next turn restarts counting
    /// from a fresh budget), so it is per-generation state parked on the
    /// session rather than session identity.
    thinking_budget: Option<ThinkingBudgetTracker>,
}

struct InferenceWorkerState {
    #[allow(dead_code)]
    worker_id: usize,
    model: Arc<LlamaModel>,
    ctx: LlamaContext,
    sessions: HashMap<SessionId, SessionState>,
    next_seq_id: LlamaSeqId,
    free_seq_ids: Vec<LlamaSeqId>,
    max_seq_id_exclusive: LlamaSeqId,
    context_length: usize,
    cmd_rx: mpsc::Receiver<WorkerCommand>,
}

impl InferenceWorkerState {
    fn new(
        worker_id: usize,
        model: Arc<LlamaModel>,
        ctx: LlamaContext,
        cmd_rx: mpsc::Receiver<WorkerCommand>,
    ) -> Self {
        let context_length = ctx.n_ctx_seq() as usize;
        let max_seq_id_exclusive = i32::try_from(ctx.n_seq_max()).unwrap_or(i32::MAX);

        Self {
            worker_id,
            model,
            ctx,
            sessions: HashMap::new(),
            next_seq_id: 0,
            free_seq_ids: Vec::new(),
            max_seq_id_exclusive,
            context_length,
            cmd_rx,
        }
    }

    fn fail_session_stream(session: &mut SessionState, message: impl Into<String>) {
        if let Some(tx) = session.stream_tx.take() {
            let _ = tx.blocking_send(StreamChunk::Error(message.into()));
        }
        session.pending_output.clear();
        session.remaining_tokens = 0;
        session.last_token = None;
    }

    /// Push one token's raw piece through the UTF-8 buffer and emit whatever
    /// flushes to the session stream. Returns `false` when the session was
    /// failed (buffer error) or reset (stream channel closed) and the caller
    /// must skip its normal token bookkeeping. Shared by the sampled-token
    /// path and the thinking-budget close-tag injection.
    fn emit_piece(session: &mut SessionState, piece: &[u8]) -> bool {
        let text = match session.pending_output.push(piece) {
            Ok(text) => text,
            Err(error) => {
                Self::fail_session_stream(session, error.to_string());
                return false;
            }
        };

        if let Some(tx) = session.stream_tx.as_ref()
            && let Some(text) = text
            && tx.blocking_send(StreamChunk::Token(text)).is_err()
        {
            session.stream_tx = None;
            session.pending_output.clear();
            session.remaining_tokens = 0;
            session.last_token = None;
            return false;
        }
        true
    }

    fn build_stop_info(
        model: &LlamaModel,
        token: Option<LlamaToken>,
        finish_reason: &str,
    ) -> LlamaStopInfo {
        let (stop_token_text, stop_token_kind) = match token {
            Some(token) => {
                let token_text =
                    model.token_to_piece(token, true).ok().filter(|text| !text.is_empty());
                let token_kind = model.token_stop_kind(token).map(str::to_owned);
                (token_text, token_kind)
            }
            None => (None, None),
        };

        LlamaStopInfo {
            finish_reason: finish_reason.to_owned(),
            stop_token_id: token,
            stop_token_text,
            stop_token_kind,
        }
    }

    fn finish_session_stream(
        session: &mut SessionState,
        final_text: Option<String>,
        stop: Option<LlamaStopInfo>,
    ) -> Result<(), mpsc::error::SendError<StreamChunk>> {
        session.last_token = None;
        session.remaining_tokens = 0;

        let Some(tx) = session.stream_tx.take() else {
            session.pending_output.clear();
            return Ok(());
        };

        if let Some(text) = final_text
            && !text.is_empty()
        {
            tx.blocking_send(StreamChunk::Token(text))?;
        }

        if let Some(stop) = stop {
            tx.blocking_send(StreamChunk::Stop(stop))?;
        }

        session.pending_output.clear();
        tx.blocking_send(StreamChunk::Done)
    }

    fn describe_stream_error(&self, error: &LlamaError, batch_tokens: usize) -> String {
        match error {
            LlamaError::DecodeFailed(1) => {
                let active_sessions =
                    self.sessions.values().filter(|session| session.stream_tx.is_some()).count();
                format!(
                    "llama decode could not find a KV slot for the current batch (context_length={}, batch_tokens={}, active_sessions={}); this usually means the loaded context is too small or multiple sessions have exhausted the KV cache",
                    self.context_length, batch_tokens, active_sessions
                )
            }
            _ => error.to_string(),
        }
    }

    fn ensure_window_capacity(
        context_length: usize,
        n_past: i32,
        needed_tokens: usize,
    ) -> Result<(), LlamaError> {
        if context_length == 0 || needed_tokens == 0 {
            return Ok(());
        }

        if needed_tokens > context_length {
            return Err(LlamaError::ContextCapacityExceeded {
                needed: needed_tokens,
                n_past: 0,
                context_length,
            });
        }

        let n_past = n_past.max(0) as usize;
        if n_past + needed_tokens > context_length {
            return Err(LlamaError::ContextCapacityExceeded {
                needed: needed_tokens,
                n_past,
                context_length,
            });
        }

        Ok(())
    }

    /// The error for a prompt that does not fit the context. Only prompt
    /// tokens are pending while a prompt is fed, so what has to be reported is
    /// the whole prompt — the part already in the cache and the part waiting —
    /// not the batch that happened to be refused.
    fn prompt_exceeds_context(
        n_past: i32,
        pending_tokens: usize,
        context_length: usize,
    ) -> LlamaError {
        LlamaError::PromptExceedsContext {
            prompt_tokens: n_past.max(0) as usize + pending_tokens,
            context_length,
        }
    }

    /// The sessions in the order a step feeds them: prompts that have started
    /// first, then the ones waiting for their first token, oldest first in each
    /// group. When the context runs out, the newcomer is the one refused.
    fn feeding_order(&self) -> Vec<SessionId> {
        let mut session_ids: Vec<SessionId> = self.sessions.keys().copied().collect();
        session_ids.sort_unstable_by_key(|session_id| {
            (feeding_tier(self.sessions[session_id].n_past), *session_id)
        });
        session_ids
    }

    /// What the sessions on this context hold together, for the current step.
    fn shared_context(&self) -> SharedContext {
        let held = self
            .sessions
            .values()
            .filter(|session| session.n_past > 0)
            .map(|session| session.n_past as usize + session.pending_tokens.len())
            .sum();
        SharedContext::new(self.context_length, held)
    }

    fn handle_command(&mut self, cmd: WorkerCommand) {
        match cmd {
            WorkerCommand::CreateSession { session_id, options, snapshot, reply_tx } => {
                let seq_id = if let Some(reused) = self.free_seq_ids.pop() {
                    reused
                } else if self.next_seq_id < self.max_seq_id_exclusive {
                    let id = self.next_seq_id;
                    self.next_seq_id += 1;
                    id
                } else {
                    let _ = reply_tx.send(Err(LlamaRuntimeError::SessionCapacityExceeded {
                        max_sessions: self.max_seq_id_exclusive.max(0) as usize,
                    }));
                    return;
                };

                let sampler = self.model.new_sampler_with_options(&options);
                let mut state = SessionState {
                    seq_id,
                    n_past: 0,
                    pending_tokens: Vec::new(),
                    pending_output: Utf8PieceBuffer::default(),
                    sampler: Some(sampler),
                    stream_tx: None,
                    remaining_tokens: 0,
                    last_token: None,
                    cancelled: false,
                    thinking_budget: None,
                };

                if let Some(snapshot) = snapshot {
                    if let Err(source) =
                        self.ctx.state_seq_set_data(snapshot.state.as_ref(), seq_id)
                    {
                        self.free_seq_ids.push(seq_id);
                        let _ = reply_tx.send(Err(LlamaRuntimeError::RestoreState { source }));
                        return;
                    }
                    state.n_past = snapshot.n_past;
                }

                self.sessions.insert(session_id, state);
                let _ = reply_tx.send(Ok(()));
            }

            WorkerCommand::AppendInput { session_id, text_delta, reply_tx } => {
                match self.sessions.get_mut(&session_id) {
                    None => {
                        let _ =
                            reply_tx.send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                    }
                    Some(session) => {
                        let result = self
                            .model
                            .tokenize(&text_delta, false, true)
                            .map(|tokens| {
                                session.pending_tokens.extend(tokens);
                            })
                            .map_err(|source| LlamaRuntimeError::TokenizeFailed { source });
                        let _ = reply_tx.send(result);
                    }
                }
            }

            WorkerCommand::RunWithContext { session_id, f, reply_tx } => {
                match self.sessions.get_mut(&session_id) {
                    None => {
                        let _ =
                            reply_tx.send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                    }
                    Some(session) => {
                        let mut rc = RunContext {
                            ctx: self.ctx.as_ptr(),
                            seq_id: session.seq_id,
                            n_past: session.n_past,
                            new_n_past: None,
                        };
                        let result = f(&mut rc)
                            .map_err(|message| LlamaRuntimeError::MultimodalEval { message });
                        if result.is_ok()
                            && let Some(n_past) = rc.new_n_past
                        {
                            session.n_past = n_past;
                        }
                        let _ = reply_tx.send(result);
                    }
                }
            }

            WorkerCommand::GenerateStream {
                session_id,
                max_new_tokens,
                thinking_budget,
                stream_tx,
                reply_tx,
            } => match self.sessions.get_mut(&session_id) {
                None => {
                    let _ = reply_tx.send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                }
                Some(session) => {
                    session.stream_tx = Some(stream_tx);
                    session.remaining_tokens = max_new_tokens;
                    session.cancelled = false;
                    session.thinking_budget = thinking_budget.map(ThinkingBudgetTracker::new);
                    let _ = reply_tx.send(Ok(()));
                }
            },

            WorkerCommand::EndSession { session_id, reply_tx } => {
                match self.sessions.remove(&session_id) {
                    None => {
                        let _ =
                            reply_tx.send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                    }
                    Some(session) => {
                        self.ctx.kv_cache_seq_rm(session.seq_id, 0, i32::MAX);
                        self.free_seq_ids.push(session.seq_id);
                        let _ = reply_tx.send(Ok(()));
                    }
                }
            }

            WorkerCommand::SnapshotSession { session_id, reply_tx } => match self
                .sessions
                .get(&session_id)
            {
                None => {
                    let _ = reply_tx.send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                }
                Some(session)
                    if !session.pending_tokens.is_empty()
                        || session.pending_output.has_pending()
                        || session.stream_tx.is_some()
                        || session.remaining_tokens > 0
                        || session.last_token.is_some()
                        || session.cancelled =>
                {
                    let _ = reply_tx.send(Err(LlamaRuntimeError::SessionNotIdle { session_id }));
                }
                Some(session) => {
                    let state_size = self.ctx.state_seq_get_size(session.seq_id);
                    let mut state = vec![0u8; state_size];
                    match self.ctx.state_seq_get_data(&mut state, session.seq_id) {
                        Ok(written) => {
                            state.truncate(written);
                            let _ = reply_tx.send(Ok(LlamaSessionSnapshot {
                                worker_id: self.worker_id,
                                n_past: session.n_past,
                                state: Arc::from(state),
                            }));
                        }
                        Err(source) => {
                            let _ = reply_tx.send(Err(LlamaRuntimeError::SnapshotState { source }));
                        }
                    }
                }
            },

            WorkerCommand::Cancel { session_id, reply_tx } => {
                match self.sessions.get_mut(&session_id) {
                    None => {
                        let _ =
                            reply_tx.send(Err(LlamaRuntimeError::SessionNotFound { session_id }));
                    }
                    Some(session) => {
                        session.cancelled = true;
                        let _ = reply_tx.send(Ok(()));
                    }
                }
            }
        }
    }

    fn has_work(&self) -> bool {
        self.sessions.values().any(|session| {
            !session.cancelled
                && session.stream_tx.is_some()
                && session.remaining_tokens > 0
                && (!session.pending_tokens.is_empty() || session.last_token.is_some())
        })
    }

    fn run_inference_step(&mut self) {
        let batch_capacity = self.ctx.n_batch() as usize;
        let mut batch = LlamaBatch::new(batch_capacity);
        let context_length = self.context_length;
        let mut logit_owners: Vec<(SessionId, i32)> = Vec::new();
        let mut prefill_counts: HashMap<SessionId, usize> = HashMap::new();
        let mut gen_sessions: Vec<SessionId> = Vec::new();

        let session_ids: Vec<SessionId> = self.feeding_order();
        let mut window = self.shared_context();

        for &session_id in &session_ids {
            let session = self.sessions.get_mut(&session_id).expect("session id from map keys");

            if session.cancelled {
                if Self::finish_session_stream(session, None, None).is_err() {
                    session.stream_tx = None;
                }
                continue;
            }

            if session.stream_tx.is_none() || session.remaining_tokens == 0 {
                continue;
            }

            if !session.pending_tokens.is_empty() {
                let pending_len = session.pending_tokens.len();
                let available = batch_capacity.saturating_sub(batch.n_tokens() as usize);
                if available == 0 {
                    continue;
                }

                let mut take_n = pending_len.min(available);
                if context_length > 0 {
                    take_n = take_n.min(context_length);
                }
                if take_n == 0 {
                    continue;
                }

                // This conversation on its own. The whole prompt is what the
                // error below reports, so it is also what is checked: a prompt
                // longer than the context is refused before any of it is fed.
                if Self::ensure_window_capacity(context_length, session.n_past, pending_len)
                    .is_err()
                {
                    let error =
                        Self::prompt_exceeds_context(session.n_past, pending_len, context_length);
                    Self::fail_session_stream(session, error.to_string());
                    // A refused prompt is never fed, so it must not keep
                    // counting against the other sessions.
                    session.pending_tokens.clear();
                    continue;
                }

                // It also has to fit next to what every other session on this
                // context holds.
                let fed = session.n_past.max(0) as usize;
                let needed = fed + pending_len;
                // A session still waiting for its first token claims its whole
                // prompt here; one already feeding counts as holding it.
                let (own, claim) = if session.n_past > 0 { (needed, 0) } else { (0, needed) };
                if !window.fits(claim) {
                    let error = LlamaError::SharedContextExhausted {
                        needed,
                        held_by_others: window.held_by_others(own),
                        context_length,
                    };
                    Self::fail_session_stream(session, error.to_string());
                    session.pending_tokens.clear();
                    continue;
                }

                let finishes_prefill = take_n == pending_len;

                for index in 0..take_n {
                    let token = session.pending_tokens[index];
                    let is_last = finishes_prefill && index + 1 == take_n;
                    let batch_token_index = batch.n_tokens();
                    batch
                        .add(token, session.n_past + index as i32, &[session.seq_id], is_last)
                        .expect("batch capacity verified; add cannot fail");
                    if is_last {
                        logit_owners.push((session_id, batch_token_index));
                    }
                }
                prefill_counts.insert(session_id, take_n);
                window.claim(claim);
            } else if let Some(last_token) = session.last_token
                && (batch.n_tokens() as usize) < batch_capacity
            {
                if Self::ensure_window_capacity(context_length, session.n_past, 1).is_err()
                    || !window.fits(1)
                {
                    // Context window exhausted mid-generation (prompt +
                    // generated tokens reached n_ctx, or the other sessions on
                    // the context took the rest). Mirror the max-token
                    // exhaustion path: flush the buffer and finish cleanly
                    // instead of failing the stream — an oversized cap (e.g. a
                    // budget-derived one on a small-context model) must
                    // degrade to truncation, not an error. A prompt that
                    //itself cannot fit still hard-fails in the pending-tokens
                    // branch above.
                    let flush = match session.pending_output.finish() {
                        Ok(flush) => flush,
                        Err(error) => {
                            Self::fail_session_stream(session, error.to_string());
                            continue;
                        }
                    };
                    if flush.dropped_incomplete_tail {
                        warn!(
                            session_id,
                            seq_id = session.seq_id,
                            "llama generation ended with an incomplete UTF-8 tail; dropping trailing bytes"
                        );
                    }
                    if Self::finish_session_stream(session, flush.text, None).is_err() {
                        session.stream_tx = None;
                    }
                    continue;
                }

                let batch_token_index = batch.n_tokens();
                batch
                    .add(last_token, session.n_past, &[session.seq_id], true)
                    .expect("batch capacity verified; add cannot fail");
                logit_owners.push((session_id, batch_token_index));
                gen_sessions.push(session_id);
                window.claim(1);
            }
        }

        if batch.n_tokens() == 0 {
            return;
        }

        if let Err(error) = self.ctx.decode(&mut batch) {
            let message = self.describe_stream_error(&error, batch.n_tokens() as usize);
            for session_id in session_ids {
                if let Some(session) = self.sessions.get_mut(&session_id)
                    && session.stream_tx.is_some()
                {
                    if let Some(tx) = session.stream_tx.take() {
                        let _ = tx.blocking_send(StreamChunk::Error(message.clone()));
                    }
                    session.pending_output.clear();
                    session.remaining_tokens = 0;
                    session.last_token = None;
                }
            }
            return;
        }

        for (session_id, count) in prefill_counts {
            if let Some(session) = self.sessions.get_mut(&session_id) {
                session.pending_tokens.drain(..count);
                session.n_past += i32::try_from(count).unwrap_or(i32::MAX);
            }
        }
        for session_id in gen_sessions {
            if let Some(session) = self.sessions.get_mut(&session_id) {
                session.n_past = session.n_past.saturating_add(1);
            }
        }

        for (session_id, batch_token_index) in logit_owners {
            let Some(session) = self.sessions.get_mut(&session_id) else {
                continue;
            };
            let Some(mut sampler) = session.sampler.take() else {
                Self::fail_session_stream(session, "llama sampler missing from session state");
                continue;
            };

            let token = sampler.sample(&mut self.ctx, batch_token_index);
            session.sampler = Some(sampler);

            if self.model.token_is_eog(token) || session.remaining_tokens == 0 {
                let flush = match session.pending_output.finish() {
                    Ok(flush) => flush,
                    Err(error) => {
                        Self::fail_session_stream(session, error.to_string());
                        continue;
                    }
                };
                if flush.dropped_incomplete_tail {
                    warn!(
                        session_id,
                        seq_id = session.seq_id,
                        "llama generation ended with an incomplete UTF-8 tail; dropping trailing bytes"
                    );
                }
                let stop = self
                    .model
                    .token_is_eog(token)
                    .then(|| Self::build_stop_info(&self.model, Some(token), "stop"));
                if Self::finish_session_stream(session, flush.text, stop).is_err() {
                    session.stream_tx = None;
                }
                continue;
            }

            match self.model.token_to_piece_bytes(token, true) {
                Ok(piece) => {
                    if !Self::emit_piece(session, &piece) {
                        continue;
                    }

                    // Thinking-budget enforcement (decode-loop hard cap): one
                    // tracker ingest per sampled token, on raw bytes so marker
                    // detection is independent of the UTF-8 buffer's flush
                    // timing. The budget-tripping token's piece is already
                    // emitted above; the injection queues [token, </think>
                    // tokens…] as pending input and clears `last_token`, so
                    // the next step routes through the pending-tokens branch
                    // which decodes them with logits only on the final close
                    // token — generation resumes exactly as if the model had
                    // closed its own think block.
                    let forced_close = session.thinking_budget.as_mut().is_some_and(|tracker| {
                        tracker.ingest_bytes(&piece) == ThinkingBudgetAction::InjectClose
                    });
                    if forced_close {
                        match self.model.tokenize(THINK_CLOSE_TAG, false, true) {
                            Ok(close_tokens)
                                if !close_tokens.is_empty()
                                    && session.remaining_tokens > close_tokens.len() + 1 =>
                            {
                                // Injected tokens count against the request's
                                // max-token budget like any generated token.
                                session.pending_tokens.push(token);
                                session.remaining_tokens =
                                    session.remaining_tokens.saturating_sub(1);
                                let mut aborted = false;
                                for close_token in close_tokens {
                                    // `llama_sampler_sample` already accepted
                                    // the sampled token internally; injected
                                    // tokens must be accepted explicitly so
                                    // penalty state stays in sync.
                                    if let Some(sampler) = session.sampler.as_mut() {
                                        sampler.accept(close_token);
                                    }
                                    match self.model.token_to_piece_bytes(close_token, true) {
                                        Ok(close_piece) => {
                                            if !Self::emit_piece(session, &close_piece) {
                                                aborted = true;
                                                break;
                                            }
                                        }
                                        Err(error) => {
                                            Self::fail_session_stream(session, error.to_string());
                                            aborted = true;
                                            break;
                                        }
                                    }
                                    session.pending_tokens.push(close_token);
                                    session.remaining_tokens =
                                        session.remaining_tokens.saturating_sub(1);
                                }
                                if !aborted {
                                    session.last_token = None;
                                    debug!(
                                        session_id,
                                        budget_forced_close = true,
                                        "thinking budget exhausted; forced </think> to end reasoning"
                                    );
                                }
                            }
                            _ => {
                                // Defensive only: the app-side clamp (budget
                                // <= max_tokens - 256) keeps enough headroom,
                                // but the worker must never wedge mid-injection
                                // — degrade to no enforcement instead.
                                warn!(
                                    session_id,
                                    "thinking budget close-tag injection skipped; continuing unbounded"
                                );
                            }
                        }
                        continue;
                    }

                    session.last_token = Some(token);
                    session.remaining_tokens = session.remaining_tokens.saturating_sub(1);
                    if session.remaining_tokens == 0 {
                        let flush = match session.pending_output.finish() {
                            Ok(flush) => flush,
                            Err(error) => {
                                Self::fail_session_stream(session, error.to_string());
                                continue;
                            }
                        };
                        if flush.dropped_incomplete_tail {
                            warn!(
                                session_id,
                                seq_id = session.seq_id,
                                "llama generation stopped at the token budget with an incomplete UTF-8 tail; dropping trailing bytes"
                            );
                        }
                        let stop = Some(Self::build_stop_info(&self.model, None, "length"));
                        if Self::finish_session_stream(session, flush.text, stop).is_err() {
                            session.stream_tx = None;
                        }
                    }
                }
                Err(error) => {
                    if let Some(tx) = session.stream_tx.take() {
                        let _ = tx.blocking_send(StreamChunk::Error(error.to_string()));
                    }
                    session.pending_output.clear();
                    session.remaining_tokens = 0;
                    session.last_token = None;
                }
            }
        }
    }

    fn run(mut self) {
        loop {
            while let Ok(cmd) = self.cmd_rx.try_recv() {
                self.handle_command(cmd);
            }

            if self.has_work() {
                self.run_inference_step();
                continue;
            }

            match self.cmd_rx.blocking_recv() {
                Some(cmd) => self.handle_command(cmd),
                None => break,
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct LlamaRuntime {
    global_tx: mpsc::Sender<GlobalCommand>,
    context_length: u32,
}

impl LlamaRuntime {
    pub fn start(
        num_workers: usize,
        model: Arc<LlamaModel>,
        ctx_params: LlamaContextParams,
    ) -> Result<Self, LlamaRuntimeError> {
        if num_workers == 0 {
            return Err(LlamaRuntimeError::InvalidWorkerCount { num_workers });
        }

        let mut worker_txs: Vec<mpsc::Sender<WorkerCommand>> = Vec::with_capacity(num_workers);
        let mut context_length = None;

        for worker_id in 0..num_workers {
            let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>(128);
            worker_txs.push(cmd_tx);

            let ctx = model
                .new_context(ctx_params.clone())
                .map_err(|source| LlamaRuntimeError::CreateContext { source })?;
            context_length.get_or_insert_with(|| ctx.n_ctx_seq());

            let worker_state =
                InferenceWorkerState::new(worker_id, Arc::clone(&model), ctx, cmd_rx);

            std::thread::Builder::new()
                .name(format!("llama-worker-{worker_id}"))
                .spawn(move || worker_state.run())
                .map_err(|source| LlamaRuntimeError::SpawnWorkerFailed { source })?;
        }

        let (global_tx, global_rx) = mpsc::channel::<GlobalCommand>(256);
        let master = MasterWorkerState {
            global_rx,
            worker_txs,
            session_map: HashMap::new(),
            next_worker: 0,
            next_session_id: 0,
        };

        tokio::spawn(master.run());

        Ok(Self { global_tx, context_length: context_length.unwrap_or(ctx_params.n_ctx) })
    }

    pub fn context_length(&self) -> u32 {
        self.context_length
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn create_session(&self) -> Result<SessionId, LlamaRuntimeError> {
        self.create_session_with_options(LlamaSamplingOptions::default()).await
    }

    pub async fn create_session_with_gbnf(
        &self,
        gbnf: Option<String>,
    ) -> Result<SessionId, LlamaRuntimeError> {
        self.create_session_with_options(LlamaSamplingOptions {
            gbnf,
            ..LlamaSamplingOptions::default()
        })
        .await
    }

    pub async fn create_session_with_options(
        &self,
        options: LlamaSamplingOptions,
    ) -> Result<SessionId, LlamaRuntimeError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::CreateSession { options, reply_tx })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)?
    }

    pub async fn create_session_from_snapshot(
        &self,
        snapshot: LlamaSessionSnapshot,
        options: LlamaSamplingOptions,
    ) -> Result<SessionId, LlamaRuntimeError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::CreateSessionFromSnapshot { options, snapshot, reply_tx })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)?
    }

    pub async fn append_input(
        &self,
        session_id: SessionId,
        text_delta: String,
    ) -> Result<(), LlamaRuntimeError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::AppendInput { session_id, text_delta, reply_tx })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)?
    }

    /// Run `f` on the worker thread that owns `session_id`'s `llama_context`,
    /// handing it a [`RunContext`] escape-hatch. Used by sibling crates (e.g.
    /// `slab-mtmd`) to drive multimodal/image prefill against the live context.
    /// The closure runs synchronously on the worker thread.
    pub async fn run_with_context(
        &self,
        session_id: SessionId,
        f: RunWithContextFn,
    ) -> Result<(), LlamaRuntimeError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::RunWithContext { session_id, f, reply_tx })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)?
    }

    /// Start streaming generation for a session, optionally with a
    /// thinking-token budget enforced on the `<think>` segment (see
    /// `crate::thinking_budget`).
    pub async fn generate_stream(
        &self,
        session_id: SessionId,
        max_new_tokens: usize,
        thinking_budget: Option<ThinkingBudget>,
    ) -> Result<StreamHandle, LlamaRuntimeError> {
        let (stream_tx, stream_rx) = mpsc::channel::<StreamChunk>(64);
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::GenerateStream {
                session_id,
                max_new_tokens,
                thinking_budget,
                stream_tx,
                reply_tx,
            })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)??;
        Ok(stream_rx)
    }

    pub async fn end_session(&self, session_id: SessionId) -> Result<(), LlamaRuntimeError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::EndSession { session_id, reply_tx })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)?
    }

    pub async fn snapshot_session(
        &self,
        session_id: SessionId,
    ) -> Result<LlamaSessionSnapshot, LlamaRuntimeError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::SnapshotSession { session_id, reply_tx })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)?
    }

    pub async fn cancel_generate(&self, session_id: SessionId) -> Result<(), LlamaRuntimeError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.global_tx
            .send(GlobalCommand::Cancel { session_id, reply_tx })
            .await
            .map_err(|_| LlamaRuntimeError::WorkerShutdown)?;
        reply_rx.await.map_err(|_| LlamaRuntimeError::WorkerShutdown)?
    }
}

#[cfg(test)]
mod tests {
    use super::{
        InferenceWorkerState, LlamaError, SharedContext, Utf8FlushResult, Utf8PieceBuffer,
        feeding_tier,
    };

    #[test]
    fn shared_context_counts_what_every_session_holds() {
        // The other sessions on the context hold 700 of its 1024 cells.
        let mut window = SharedContext::new(1024, 700);
        assert!(window.fits(324));
        assert!(!window.fits(325), "a third prompt does not fit next to them");

        // What a step has already taken is taken for the next session too.
        window.claim(300);
        assert!(window.fits(24));
        assert!(!window.fits(25));
        assert_eq!(window.held_by_others(300), 700);
    }

    #[test]
    fn shared_context_treats_zero_context_as_unbounded() {
        let window = SharedContext::new(0, 999_999);
        assert!(window.fits(999_999));
    }

    #[test]
    fn a_prompt_that_has_not_started_feeds_last() {
        assert!(
            feeding_tier(0) > feeding_tier(512),
            "a session already feeding goes before a new one"
        );
        assert!(feeding_tier(-1) > feeding_tier(1));
        assert_eq!(feeding_tier(3), feeding_tier(900));
    }

    #[test]
    fn ensure_window_capacity_accepts_when_it_fits() {
        // Fits with room to spare.
        assert!(InferenceWorkerState::ensure_window_capacity(8192, 100, 10).is_ok());
        // Fits exactly at the boundary (n_past + needed == context_length).
        assert!(InferenceWorkerState::ensure_window_capacity(8192, 8182, 10).is_ok());
    }

    #[test]
    fn ensure_window_capacity_errors_on_overflow() {
        match InferenceWorkerState::ensure_window_capacity(8192, 8190, 10) {
            Err(LlamaError::ContextCapacityExceeded { needed, n_past, context_length }) => {
                assert_eq!(needed, 10);
                assert_eq!(n_past, 8190);
                assert_eq!(context_length, 8192);
            }
            other => panic!("expected ContextCapacityExceeded, got {other:?}"),
        }
    }

    #[test]
    fn ensure_window_capacity_errors_when_single_chunk_exceeds_context() {
        assert!(matches!(
            InferenceWorkerState::ensure_window_capacity(8192, 0, 9000),
            Err(LlamaError::ContextCapacityExceeded { .. })
        ));
    }

    #[test]
    fn ensure_window_capacity_treats_zero_context_as_unbounded() {
        assert!(InferenceWorkerState::ensure_window_capacity(0, 99_999, 99_999).is_ok());
    }

    #[test]
    fn prompt_exceeds_context_reports_the_whole_prompt() {
        // 4096 prompt tokens are cached and 4049 are still waiting: what does
        // not fit is the prompt, and it has 8145 tokens.
        let error = InferenceWorkerState::prompt_exceeds_context(4096, 4049, 4096);
        assert_eq!(
            error.to_string(),
            "the prompt has 8145 tokens but the model's context window holds only 4096; \
             load the model with a larger context or shorten the prompt"
        );
        // Nothing cached yet is the same prompt, counted from zero.
        let error = InferenceWorkerState::prompt_exceeds_context(-1, 10, 8);
        assert!(error.to_string().starts_with("the prompt has 10 tokens"), "{error}");
    }

    #[test]
    fn shared_context_error_names_what_the_other_sessions_hold() {
        let error = LlamaError::SharedContextExhausted {
            needed: 700,
            held_by_others: 600,
            context_length: 1024,
        };
        assert_eq!(
            error.to_string(),
            "other conversations on this context hold 600 of the model's 1024-token context window, \
             leaving no room for the 700 tokens this conversation needs"
        );
    }

    #[test]
    fn utf8_piece_buffer_waits_for_multibyte_sequence_completion() {
        let mut buffer = Utf8PieceBuffer::default();

        assert_eq!(buffer.push(&[0xE4]).expect("first byte should buffer"), None);
        assert_eq!(
            buffer.push(&[0xB8, 0xAD]).expect("remaining bytes should flush"),
            Some("\u{4E2D}".to_owned())
        );
    }

    #[test]
    fn utf8_piece_buffer_emits_valid_prefix_and_keeps_partial_tail() {
        let mut buffer = Utf8PieceBuffer::default();

        assert_eq!(
            buffer.push(&[b'a', 0xE4]).expect("valid prefix should flush"),
            Some("a".to_owned())
        );
        assert_eq!(
            buffer.push(&[0xB8, 0xAD]).expect("tail should complete"),
            Some("\u{4E2D}".to_owned())
        );
    }

    #[test]
    fn utf8_piece_buffer_finish_drops_incomplete_tail() {
        let mut buffer = Utf8PieceBuffer::default();

        assert_eq!(
            buffer.push(b"a").expect("ASCII should flush immediately"),
            Some("a".to_owned())
        );
        assert_eq!(buffer.push(&[0xE4]).expect("partial UTF-8 should buffer"), None);
        assert_eq!(
            buffer.finish().expect("finish should succeed"),
            Utf8FlushResult { text: None, dropped_incomplete_tail: true }
        );
    }
}
