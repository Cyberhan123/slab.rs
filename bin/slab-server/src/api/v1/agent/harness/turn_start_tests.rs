//! `turn/start` through the real request router, on a server with no runtime
//! process: the model can never be loaded here, so these tests cover the
//! "answer first, prepare the model afterwards" path up to its failure.

use slab_agent::port::ThreadListFilter;
use slab_app_core::domain::models::{
    CreateModelCommand, ManagedModelBackendId, ModelSpec, UnifiedModelKind, UnifiedModelStatus,
};
use slab_jsonrpc::JSONRPCMessage;
use slab_jsonrpc::host::RequestHandler;
use slab_jsonrpc::notifier::Notifier;
use slab_proto::harness::method;
use tempfile::TempDir;
use tokio::sync::mpsc;

use crate::api::test_support::TestServer;

use super::host::HarnessHost;

const SESSION_ID: &str = "turn-start-tests";

/// An initialized harness host, the channel its notifications arrive on, and
/// everything that has to outlive them (the server owns the database, the
/// temp dir the model files).
struct Harness {
    host: HarnessHost,
    notifications: mpsc::UnboundedReceiver<JSONRPCMessage>,
    server: TestServer,
    models_dir: TempDir,
}

async fn harness() -> Harness {
    let server = TestServer::new().await;
    let (outbound, notifications) = mpsc::unbounded_channel();
    let host = HarnessHost::new(
        SESSION_ID.to_owned(),
        server.state.clone(),
        server.state.services.harness.clone(),
        Notifier::new(outbound),
    );
    host.handle_request(method::INITIALIZE.to_owned(), serde_json::json!({}))
        .await
        .expect("initialize");
    Harness { host, notifications, server, models_dir: tempfile::tempdir().expect("model files") }
}

impl Harness {
    /// A local llama model with a downloaded (placeholder) file.
    async fn local_model(&self, id: &str) {
        let path = self.models_dir.path().join(format!("{id}.gguf"));
        std::fs::write(&path, b"not a real gguf").expect("model file");
        self.server
            .state
            .services
            .model
            .create_model(CreateModelCommand {
                id: Some(id.to_owned()),
                display_name: id.to_owned(),
                kind: UnifiedModelKind::Local,
                backend_id: Some(ManagedModelBackendId::GgmlLlama),
                capabilities: None,
                status: Some(UnifiedModelStatus::Ready),
                spec: ModelSpec {
                    local_path: Some(path.to_string_lossy().into_owned()),
                    ..Default::default()
                },
                runtime_presets: None,
            })
            .await
            .expect("create model");
    }

    async fn turn_start(&self, params: serde_json::Value) -> Result<serde_json::Value, String> {
        self.host.handle_request(method::TURN_START.to_owned(), params).await
    }

    /// The next notification with `method`, or `None` if none arrives within
    /// `within`.
    async fn next_notification_within(
        &mut self,
        method: &str,
        within: std::time::Duration,
    ) -> Option<serde_json::Value> {
        let deadline = tokio::time::Instant::now() + within;
        loop {
            let message =
                tokio::time::timeout_at(deadline, self.notifications.recv()).await.ok()??;
            let JSONRPCMessage::Notification(notification) = message else {
                continue;
            };
            if notification.method == method {
                return notification.params;
            }
        }
    }

    /// The next notification with `method`, or `None` after ten seconds.
    async fn next_notification(&mut self, method: &str) -> Option<serde_json::Value> {
        self.next_notification_within(method, std::time::Duration::from_secs(10)).await
    }

    /// Every thread this harness session owns.
    async fn threads(&self) -> Vec<slab_agent::port::ThreadSnapshot> {
        self.server
            .state
            .services
            .harness
            .list_session_threads_filtered(SESSION_ID, &ThreadListFilter::default())
            .await
            .expect("list threads")
    }
}

fn turn_start_params(model: &str) -> serde_json::Value {
    serde_json::json!({
        "threadId": "hthread-1",
        "input": [{ "type": "text", "text": "hi" }],
        "model": model,
    })
}

/// FE-01: a turn on a model that is not loaded yet held its `turn/start`
/// reply for the whole load — far longer than any client's request timeout,
/// so the client gave up and never learned how the load ended. The reply now
/// comes first and the load is reported through `model/load/*`.
#[tokio::test]
async fn turn_start_answers_before_the_model_is_ready_and_reports_a_failed_load() {
    let mut harness = harness().await;
    harness.local_model("fe01-local").await;

    let result = harness
        .turn_start(turn_start_params("fe01-local"))
        .await
        .expect("turn/start answers without waiting for the model");

    assert_eq!(result["turn"]["status"], "queued");
    assert!(
        result.get("queued").is_none(),
        "whether the thread is mid-run is only known once the turn starts"
    );
    assert!(
        result.get("realThreadId").is_none(),
        "a fresh session's thread only gets its real id when the turn starts"
    );

    // No runtime process is configured, so the load fails right away.
    let completed = harness
        .next_notification(method::MODEL_LOAD_COMPLETED)
        .await
        .expect("the load's outcome is announced");
    assert_eq!(completed["threadId"], "hthread-1");
    assert_eq!(completed["modelId"], "fe01-local");
    assert_eq!(completed["status"], "error");
    assert!(
        completed["error"]["message"].as_str().is_some_and(|m| !m.is_empty()),
        "the failure says why: {completed}"
    );

    // A failed load leaves nothing behind: no turn, no thread.
    assert!(harness.threads().await.is_empty(), "no turn was started for the failed load");
}

/// An explicit model that is not in the catalog is refused on the spot —
/// there is nothing to prepare, so no background task is started either.
#[tokio::test]
async fn turn_start_with_an_unknown_model_is_reflected_in_the_reply() {
    let mut harness = harness().await;

    let error = harness
        .turn_start(turn_start_params("no-such-model"))
        .await
        .expect_err("an unknown model is refused");

    assert!(error.contains("no-such-model"), "{error}");
    assert!(
        harness
            .next_notification_within(
                method::MODEL_LOAD_COMPLETED,
                std::time::Duration::from_millis(200)
            )
            .await
            .is_none(),
        "no load was started for it"
    );
    assert!(harness.threads().await.is_empty());
}
