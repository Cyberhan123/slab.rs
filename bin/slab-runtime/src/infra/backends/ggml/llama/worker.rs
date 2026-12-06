//! Backend worker for `ggml.llama`.
//!
//! Provides [`spawn_backend`] and [`spawn_backend_with_path`] which start a
//! Tokio worker whose `#[backend_handler]` routes translate typed event and
//! control handlers into llama inference calls.
//!
//! # Supported ops
//!
//! | Op string            | Event variant    | Description                                    |
//! |----------------------|------------------|------------------------------------------------|
//! | `"model.load"`       | `LoadModel`      | Load a GGUF model from the engine.             |
//! | `"model.unload"`     | `UnloadModel`    | Drop the model handle; call model.load to restore. |
//! | `"inference"`        | `Inference`      | Unary text generation; input is UTF-8 prompt.  |
//! | `"inference.stream"` | `InferenceStream`| Streaming text generation.                     |
//! | `"quantize"`         | `Quantize`       | Quantize a GGUF file; does not hold the worker. |
//!
//! ### `model.load` input payload
//! Uses a typed runtime-owned `GgmlLlamaLoadConfig` payload.
//!
//! ### `inference` / `inference.stream` options payload
//! Uses a typed runtime-owned `TextGenerationOptions` payload. Grammar and chat
//! message normalization are resolved before the backend receives the request.
//!
//! Runtime and peer control hooks are also routed through typed extractor
//! arguments, but remain fire-and-forget because the control bus has no reply
//! channel.

use std::sync::Arc;

use tokio::sync::{broadcast, oneshot};

use super::engine::{GGMLLlamaEngine, LlamaDispatchOutput, LlamaDispatchRequest};
use super::error::GGMLLlamaWorkerError;
use crate::domain::models::{
    GgmlLlamaLoadConfig, GgmlLlamaLoadMetadata, GgmlLlamaQuantizeInput, GgmlLlamaQuantizeOutput,
    TextGenerationOptions, TextGenerationResponse,
};
use slab_runtime_core::Payload;
use slab_runtime_core::backend::{
    BackendReply, BackendRequest, CancelRx, ControlOpId, Input, Options, StreamHandle, Typed,
    WorkerCommand,
};
use slab_runtime_core::backend::{SharedIngressRx, extract_event_input, spawn_runtime_worker};
use slab_runtime_macros::backend_handler;

// ── Configurations ────────────────────────────────────────────────────────────

struct InferenceOptions {
    max_tokens: usize,
    session_key: Option<String>,
    gbnf: Option<String>,
    temperature: Option<f32>,
    top_p: Option<f32>,
    top_k: Option<i32>,
    min_p: Option<f32>,
    repetition_penalty: Option<f32>,
    presence_penalty: Option<f32>,
    ignore_eos: bool,
    logit_bias: Option<serde_json::Value>,
    stop_sequences: Vec<String>,
    agent_trace: Option<slab_agent_tracing::AgentTraceContext>,
    image_parts: Vec<crate::domain::models::TextGenerationImagePart>,
    thinking_budget: Option<u32>,
}

impl InferenceOptions {
    fn from_options(params: TextGenerationOptions) -> Self {
        Self {
            max_tokens: params
                .max_tokens
                .and_then(|value| usize::try_from(value).ok())
                .filter(|value| *value > 0)
                .unwrap_or(256),
            session_key: params.session_key,
            gbnf: params.gbnf,
            temperature: params.temperature,
            top_p: params.top_p,
            top_k: params.top_k,
            min_p: params.min_p,
            repetition_penalty: params.repetition_penalty,
            presence_penalty: params.presence_penalty,
            ignore_eos: params.ignore_eos,
            logit_bias: params.logit_bias,
            stop_sequences: params.stop_sequences,
            agent_trace: params.agent_trace,
            image_parts: params.image_parts,
            thinking_budget: params.thinking_budget,
        }
    }
}

// ── Worker ────────────────────────────────────────────────────────────────────

/// The synchronous call behind a `quantize` request. It gives the text of the
/// error reply when the quantize fails.
type Quantize =
    Arc<dyn Fn(GgmlLlamaQuantizeInput) -> Result<GgmlLlamaQuantizeOutput, String> + Send + Sync>;

struct LlamaWorker {
    /// The engine: wraps both the library handle and inference workers.
    /// - `None` → library not loaded.
    /// - `Some(e)` where `e.inference_engine` is None → lib loaded, no model.
    /// - `Some(e)` where `e.inference_engine` is Some → lib + model loaded.
    engine: Option<Arc<GGMLLlamaEngine>>,
    /// What a `quantize` request runs: the engine's call, or a failure while
    /// there is no engine. Tests install one they can hold open, as they load
    /// no llama library.
    quantize: Quantize,
}

#[backend_handler]
impl LlamaWorker {
    fn new(engine: Option<Arc<GGMLLlamaEngine>>) -> Self {
        let quantize: Quantize = match &engine {
            Some(engine) => {
                let engine = Arc::clone(engine);
                Arc::new(move |input| {
                    engine.quantize(input).map_err(|error| quantize_failed(&error))
                })
            }
            None => Arc::new(|_| {
                Err(GGMLLlamaWorkerError::internal("engine not initialized").to_string())
            }),
        };
        Self { engine, quantize }
    }

    #[on_event(LoadModel)]
    async fn on_load_model(
        &mut self,
        config: Input<GgmlLlamaLoadConfig>,
    ) -> Result<Typed<GgmlLlamaLoadMetadata>, GGMLLlamaWorkerError> {
        self.handle_load_model(config.0).await
    }

    #[on_event(UnloadModel)]
    async fn on_unload_model(&mut self) -> Result<(), GGMLLlamaWorkerError> {
        self.handle_unload_model().await
    }

    #[on_event(Inference)]
    async fn on_inference(
        &mut self,
        prompt: String,
        options: Options<TextGenerationOptions>,
    ) -> Result<Typed<TextGenerationResponse>, GGMLLlamaWorkerError> {
        let options = InferenceOptions::from_options(options.0);
        self.handle_inference(prompt, options).await
    }

    #[on_event(InferenceStream)]
    async fn on_inference_stream(
        &mut self,
        prompt: String,
        options: Options<TextGenerationOptions>,
        cancel: CancelRx,
    ) -> Result<StreamHandle, GGMLLlamaWorkerError> {
        let options = InferenceOptions::from_options(options.0);
        self.handle_inference_stream(prompt, options, cancel).await
    }

    /// `quantize` is the one request the loop does not wait for. The engine's
    /// call is synchronous and can run for many minutes, so it goes to a
    /// blocking thread and the reply follows when it is done; chats and control
    /// signals are served meanwhile.
    #[on_event(Quantize)]
    async fn on_quantize(&mut self, req: BackendRequest) {
        let input = match extract_event_input::<GgmlLlamaQuantizeInput>(&req) {
            Ok(Input(input)) => input,
            Err(error) => {
                let _ = req.reply_tx.send(BackendReply::error(error));
                return;
            }
        };
        let quantize = Arc::clone(&self.quantize);
        answer_when_done(req.reply_tx, move || quantize(input));
    }

    fn cleanup_runtime_state(&mut self) {
        if let Some(engine) = self.engine.as_ref() {
            let _ = engine.unload();
        }
    }

    #[on_runtime_control(GlobalUnload)]
    #[on_runtime_control(GlobalLoad)]
    async fn apply_runtime_control(
        &mut self,
        op_id: ControlOpId,
    ) -> Result<(), GGMLLlamaWorkerError> {
        tracing::debug!(op_id = op_id.0, "llama runtime control pre-cleanup");
        // Runtime-level GlobalLoad is treated as a pre-load cleanup signal.
        // The actual model.load request is still driven by the management path.
        self.cleanup_runtime_state();
        Ok(())
    }

    #[on_control_lagged]
    async fn on_control_lagged_cleanup(&mut self) -> Result<(), GGMLLlamaWorkerError> {
        self.cleanup_runtime_state();
        Ok(())
    }

    // ── model.load ────────────────────────────────────────────────────────────

    async fn handle_load_model(
        &mut self,
        config: GgmlLlamaLoadConfig,
    ) -> Result<Typed<GgmlLlamaLoadMetadata>, GGMLLlamaWorkerError> {
        let engine = match self.engine.as_ref() {
            Some(e) => Arc::clone(e),
            None => {
                return Err(GGMLLlamaWorkerError::load("engine not initialized"));
            }
        };

        if config.engine_workers == 0 {
            return Err(GGMLLlamaWorkerError::contract("engine_workers must be > 0"));
        }

        // Model loading is CPU/blocking; use block_in_place to avoid stalling
        // the async runtime without the Send constraint of spawn_blocking.
        let result = tokio::task::block_in_place(|| engine.load_model_from_config(&config));

        result.map(Typed).map_err(|error| GGMLLlamaWorkerError::load(error.to_string()))
    }

    // ── model.unload ──────────────────────────────────────────────────────────

    async fn handle_unload_model(&mut self) -> Result<(), GGMLLlamaWorkerError> {
        let engine = match self.engine.as_ref() {
            Some(e) => Arc::clone(e),
            None => {
                return Err(GGMLLlamaWorkerError::unload("engine not initialized"));
            }
        };

        engine.unload().map_err(|error| GGMLLlamaWorkerError::unload(error.to_string()))
    }

    // ── inference ─────────────────────────────────────────────────────────────

    async fn handle_inference(
        &mut self,
        prompt: String,
        options: InferenceOptions,
    ) -> Result<Typed<TextGenerationResponse>, GGMLLlamaWorkerError> {
        let InferenceOptions {
            max_tokens,
            session_key,
            gbnf,
            temperature,
            top_p,
            top_k,
            min_p,
            repetition_penalty,
            presence_penalty,
            ignore_eos,
            logit_bias,
            stop_sequences,
            agent_trace,
            image_parts,
            thinking_budget,
        } = options;
        let engine = self
            .engine
            .as_ref()
            .map(Arc::clone)
            .ok_or_else(|| GGMLLlamaWorkerError::inference("model not loaded"))?;
        let request = LlamaDispatchRequest {
            prompt,
            max_tokens,
            session_key,
            gbnf,
            temperature,
            top_p,
            top_k,
            min_p,
            repetition_penalty,
            presence_penalty,
            ignore_eos,
            logit_bias,
            stop_sequences,
            agent_trace,
            image_parts,
            thinking_budget,
        };
        let LlamaDispatchOutput { text, usage, finish_reason, metadata } = engine
            .dispatch_inference(request)
            .await
            .map_err(|error| GGMLLlamaWorkerError::inference(error.to_string()))?;
        Ok(Typed(TextGenerationResponse { text, finish_reason, usage, metadata }))
    }

    // ── inference.stream ──────────────────────────────────────────────────────

    async fn handle_inference_stream(
        &mut self,
        prompt: String,
        options: InferenceOptions,
        cancel: CancelRx,
    ) -> Result<StreamHandle, GGMLLlamaWorkerError> {
        let InferenceOptions {
            max_tokens,
            session_key,
            gbnf,
            temperature,
            top_p,
            top_k,
            min_p,
            repetition_penalty,
            presence_penalty,
            ignore_eos,
            logit_bias,
            stop_sequences,
            agent_trace,
            image_parts,
            thinking_budget,
        } = options;
        let engine = self
            .engine
            .as_ref()
            .map(Arc::clone)
            .ok_or_else(|| GGMLLlamaWorkerError::inference("model not loaded"))?;
        let request = LlamaDispatchRequest {
            prompt,
            max_tokens,
            session_key,
            gbnf,
            temperature,
            top_p,
            top_k,
            min_p,
            repetition_penalty,
            presence_penalty,
            ignore_eos,
            logit_bias,
            stop_sequences,
            agent_trace,
            image_parts,
            thinking_budget,
        };
        engine.dispatch_inference_stream(request, cancel.0).await.map_err(
            |error: crate::infra::backends::ggml::EngineError| {
                GGMLLlamaWorkerError::inference(error.to_string())
            },
        )
    }
}

// ── quantize ──────────────────────────────────────────────────────────────────

/// The error reply for a failed quantize, in the worker's own error format.
fn quantize_failed(error: &crate::infra::backends::ggml::EngineError) -> String {
    GGMLLlamaWorkerError::internal(error.to_string()).to_string()
}

/// Runs `quantize` on a blocking thread and answers the request with what it
/// returns, once it is done. The caller gets control back at once, so the worker
/// loop takes its next request meanwhile. A panic inside the quantize is answered
/// as an error instead of taking the worker loop down with it.
fn answer_when_done(
    reply_tx: oneshot::Sender<BackendReply>,
    quantize: impl FnOnce() -> Result<GgmlLlamaQuantizeOutput, String> + Send + 'static,
) {
    tokio::spawn(async move {
        let reply = match tokio::task::spawn_blocking(quantize).await {
            Ok(Ok(output)) => BackendReply::value(Payload::typed(output)),
            Ok(Err(message)) => BackendReply::error(message),
            Err(error) => BackendReply::error(
                GGMLLlamaWorkerError::internal(format!("quantize did not finish: {error}"))
                    .to_string(),
            ),
        };
        let _ = reply_tx.send(reply);
    });
}

// ── Public entry points ───────────────────────────────────────────────────────

/// Spawn a llama backend worker with a pre-loaded engine handle.
///
/// Used by runtime construction to separate library loading (phase 1) from
/// worker spawning (phase 2) so that no tasks are started if any library fails.
pub fn spawn_backend_with_engine(
    shared_ingress_rx: SharedIngressRx,
    control_tx: broadcast::Sender<WorkerCommand>,
    engine: Option<Arc<GGMLLlamaEngine>>,
) {
    let worker = LlamaWorker::new(engine);
    spawn_runtime_worker(shared_ingress_rx, control_tx.subscribe(), 0, worker);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;

    use tokio::sync::{Notify, broadcast, oneshot, watch};
    use tokio::task::JoinHandle;

    use super::{InferenceOptions, LlamaWorker};
    use crate::domain::models::{
        GgmlLlamaQuantizeInput, GgmlLlamaQuantizeOutput, TextGenerationOptions,
    };
    use slab_runtime_core::Payload;
    use slab_runtime_core::backend::{
        BackendOp, BackendReply, BackendRequest, ControlOpId, WorkerCommand,
    };
    use slab_runtime_core::backend::{shared_ingress, spawn_runtime_worker};

    const WAIT: Duration = Duration::from_secs(5);

    // ── infer_add_assistant_prompt ────────────────────────────────────────────

    // ── LlamaWorker session management ────────────────────────────────────────

    #[tokio::test]
    async fn runtime_global_unload_is_safe_without_engine() {
        let mut worker = LlamaWorker::new(None);

        worker.apply_runtime_control(ControlOpId(1)).await.expect("control cleanup should succeed");

        assert!(worker.engine.is_none(), "global unload should remain safe without an engine");
    }

    #[tokio::test]
    async fn runtime_global_load_is_safe_without_engine() {
        let mut worker = LlamaWorker::new(None);

        worker.apply_runtime_control(ControlOpId(2)).await.expect("control cleanup should succeed");

        assert!(worker.engine.is_none(), "global load pre-cleanup should remain safe");
    }

    #[test]
    fn inference_options_preserve_ignore_eos_and_logit_bias() {
        let options = InferenceOptions::from_options(TextGenerationOptions {
            max_tokens: Some(32),
            ignore_eos: true,
            logit_bias: Some(serde_json::json!({ "42": false })),
            thinking_budget: Some(1024),
            ..Default::default()
        });

        assert!(options.ignore_eos);
        assert_eq!(options.logit_bias, Some(serde_json::json!({ "42": false })));
        assert_eq!(options.thinking_budget, Some(1024));
    }

    // ── quantize on the worker loop ────────────────────────────────────────────

    /// Runs `worker` on a real worker loop and gives its ingress, the control
    /// bus that keeps the loop alive, and the loop's task.
    fn start_worker(
        worker: LlamaWorker,
    ) -> (flume::Sender<BackendRequest>, broadcast::Sender<WorkerCommand>, JoinHandle<()>) {
        let (ingress_tx, ingress_rx) = flume::bounded(8);
        let (control_tx, control_rx) = broadcast::channel(8);
        let loop_task = spawn_runtime_worker(shared_ingress(ingress_rx), control_rx, 0, worker);
        (ingress_tx, control_tx, loop_task)
    }

    /// Sends `op` with `input` and `options` to the worker and returns its reply receiver.
    fn send(
        ingress_tx: &flume::Sender<BackendRequest>,
        op: &str,
        input: Payload,
        options: Payload,
    ) -> oneshot::Receiver<BackendReply> {
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let (reply_tx, reply_rx) = oneshot::channel();
        ingress_tx
            .send(BackendRequest::inference(
                BackendOp::new(op, options),
                input,
                cancel_rx,
                reply_tx,
            ))
            .expect("the ingress is open");
        reply_rx
    }

    /// An `inference` request the worker can decode, sent to a worker without a model.
    fn inference_without_model(
        ingress_tx: &flume::Sender<BackendRequest>,
    ) -> oneshot::Receiver<BackendReply> {
        send(
            ingress_tx,
            "inference",
            Payload::from("hello"),
            Payload::typed(TextGenerationOptions::default()),
        )
    }

    fn quantize(ingress_tx: &flume::Sender<BackendRequest>) -> oneshot::Receiver<BackendReply> {
        send(ingress_tx, "quantize", quantize_input(), Payload::default())
    }

    fn quantize_input() -> Payload {
        Payload::typed(GgmlLlamaQuantizeInput {
            input_path: "in.gguf".to_owned(),
            output_path: "out.gguf".to_owned(),
            ftype: 15,
            ..Default::default()
        })
    }

    async fn receive(reply: oneshot::Receiver<BackendReply>, what: &str) -> BackendReply {
        tokio::time::timeout(WAIT, reply)
            .await
            .expect(what)
            .expect("the reply channel must stay open")
    }

    async fn stop_loop(
        ingress_tx: flume::Sender<BackendRequest>,
        control_tx: broadcast::Sender<WorkerCommand>,
        loop_task: JoinHandle<()>,
    ) {
        drop(control_tx);
        drop(ingress_tx);
        tokio::time::timeout(WAIT, loop_task)
            .await
            .expect("the loop must end once its channels are closed")
            .expect("the worker loop must not panic");
    }

    // More than one thread: a worker that runs the quantize inside its own loop
    // blocks the thread of that loop, and the test still has to be able to fail.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_quantize_in_progress_does_not_hold_the_worker() {
        let started = Arc::new(Notify::new());
        let (release, released) = mpsc::channel::<()>();
        // The closure has to be `Sync`; only the quantize ever touches the receiver.
        let released = std::sync::Mutex::new(released);
        let taken = Arc::clone(&started);
        let worker = LlamaWorker {
            engine: None,
            quantize: Arc::new(move |input: GgmlLlamaQuantizeInput| {
                taken.notify_one();
                // Returns once the test releases the quantize, or gives up and drops the sender.
                let _ = released.lock().expect("the receiver is not held elsewhere").recv();
                Ok(GgmlLlamaQuantizeOutput { layers_processed: 3, output_path: input.output_path })
            }),
        };
        let (ingress_tx, control_tx, loop_task) = start_worker(worker);

        let quantize_reply = quantize(&ingress_tx);
        tokio::time::timeout(WAIT, started.notified()).await.expect("the quantize must start");

        // No model sits behind this worker, so inference is refused. What matters
        // is that it is answered while the quantize is still running.
        let inference_reply = inference_without_model(&ingress_tx);
        match receive(inference_reply, "the worker must keep answering while a quantize runs").await
        {
            BackendReply::Error(message) => {
                assert!(message.contains("model not loaded"), "{message}");
            }
            other => panic!("inference without a model must be refused, got {other:?}"),
        }

        drop(release);
        let reply =
            receive(quantize_reply, "the quantize must be answered once its work is done").await;
        let BackendReply::Value(payload) = reply else {
            panic!("the quantize must return its output, got {reply:?}");
        };
        assert_eq!(
            payload.to_typed::<GgmlLlamaQuantizeOutput>(),
            Ok(GgmlLlamaQuantizeOutput { layers_processed: 3, output_path: "out.gguf".to_owned() })
        );

        stop_loop(ingress_tx, control_tx, loop_task).await;
    }

    #[tokio::test]
    async fn a_quantize_without_an_engine_is_refused() {
        let (ingress_tx, control_tx, loop_task) = start_worker(LlamaWorker::new(None));

        let reply = receive(quantize(&ingress_tx), "the quantize must be answered").await;

        let BackendReply::Error(message) = reply else {
            panic!("a quantize without an engine must be refused, got {reply:?}");
        };
        assert_eq!(message, "internal error: engine not initialized");

        stop_loop(ingress_tx, control_tx, loop_task).await;
    }

    #[tokio::test]
    async fn a_quantize_that_panics_is_answered_with_an_error() {
        let worker =
            LlamaWorker { engine: None, quantize: Arc::new(|_| panic!("quantize exploded")) };
        let (ingress_tx, control_tx, loop_task) = start_worker(worker);

        let reply = receive(quantize(&ingress_tx), "the quantize must be answered").await;

        let BackendReply::Error(message) = reply else {
            panic!("a failed quantize must be answered with an error, got {reply:?}");
        };
        assert!(message.contains("quantize exploded"), "{message}");

        // The worker must still be there afterwards.
        let reply = receive(
            inference_without_model(&ingress_tx),
            "the worker must outlive a failed quantize",
        )
        .await;
        assert!(matches!(reply, BackendReply::Error(_)), "{reply:?}");

        stop_loop(ingress_tx, control_tx, loop_task).await;
    }
}
