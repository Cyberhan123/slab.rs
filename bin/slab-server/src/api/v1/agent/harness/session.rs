//! Per-connection harness session state.
//!
//! [`HarnessSession`] owns the connection-level transient state — the bound
//! `session_id`, the [`HarnessService`] handle, the outbound [`Notifier`], the
//! harness-id ↔ real-id binding table, the `initialize` handshake flag, and the
//! harness-thread-id mint. It is cheap to clone (an `Arc` inside) so it can be
//! passed **by value** to typed handlers (see [`slab_jsonrpc::router`]: context
//! must be by-value for `Send + 'static` handler futures).
//!
//! State is connection-scoped: a reconnect gets a fresh session and rebuilds
//! its transient state via `thread/resume` from the persistence layer. The
//! `session_id` is only a namespace key for [`HarnessService`], never an in-memory
//! isolation boundary.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use slab_agent::protocol::{EventMsg, TurnCompletedParams};
use slab_app_core::application::agent::projection::harness::event_msg_to_notification;
use slab_app_core::context::AppState;
use slab_app_core::domain::services::HarnessService;
use slab_jsonrpc::notifier::Notifier;
use slab_proto::harness::method;
use slab_proto::harness::notification::ErrorParams;
use tokio::sync::{Mutex as AsyncMutex, broadcast};
use tokio::task::JoinHandle;

/// harness-visible thread id → real slab thread id, set once the first turn
/// materializes the thread.
#[derive(Default)]
struct ThreadBinding {
    real_id: Option<String>,
}

/// A `turn/start` that answered before its model was ready (see
/// `body::turn_start`): the turn itself starts once the model is prepared.
#[derive(Debug, Default)]
struct TurnPreparation {
    /// `turn/interrupt` arrived while the model was being prepared. The turn
    /// must not start.
    interrupt_requested: bool,
}

/// Why a prepared turn was not started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TurnPreparationSkip {
    /// `turn/interrupt` arrived while the model was being prepared.
    Interrupted,
    /// The client's socket is gone; there is nobody left to run the turn for.
    ClientGone,
}

/// Connection-level harness state. Cheap to clone (`Arc` inside).
#[derive(Clone)]
pub(crate) struct HarnessSession {
    inner: Arc<SessionInner>,
}

struct SessionInner {
    session_id: String,
    state: Arc<AppState>,
    service: HarnessService,
    notifier: Notifier,
    bindings: StdMutex<HashMap<String, ThreadBinding>>,
    /// Live fan-out task handles, keyed by real thread id, so a re-resume on the
    /// same connection (e.g. after `/compact` or rollback) doesn't spawn a second
    /// subscriber that would double-deliver every event. See `spawn_event_fanout`.
    fanout_tasks: StdMutex<HashMap<String, JoinHandle<()>>>,
    /// Turns that answered before their model was ready, keyed by harness
    /// thread id. Async-guarded: starting the prepared turn runs under the
    /// lock (see `finish_turn_preparation`).
    turn_preparations: AsyncMutex<HashMap<String, TurnPreparation>>,
    initialized: AtomicBool,
    next_thread_id: AtomicU64,
}

impl HarnessSession {
    pub(crate) fn new(
        session_id: String,
        state: Arc<AppState>,
        service: HarnessService,
        notifier: Notifier,
    ) -> Self {
        Self {
            inner: Arc::new(SessionInner {
                session_id,
                state,
                service,
                notifier,
                bindings: StdMutex::new(HashMap::new()),
                fanout_tasks: StdMutex::new(HashMap::new()),
                turn_preparations: AsyncMutex::new(HashMap::new()),
                initialized: AtomicBool::new(false),
                next_thread_id: AtomicU64::new(1),
            }),
        }
    }

    pub(crate) fn session_id(&self) -> &str {
        &self.inner.session_id
    }

    pub(crate) fn state(&self) -> &Arc<AppState> {
        &self.inner.state
    }

    pub(crate) fn service(&self) -> &HarnessService {
        &self.inner.service
    }

    /// Surface the outbound notifier. Used by request handlers that emit
    /// notifications directly (e.g. `turn/start` emits `model/load/*` before the
    /// turn's fan-out is established).
    pub(crate) fn notifier(&self) -> &Notifier {
        &self.inner.notifier
    }

    pub(crate) fn is_initialized(&self) -> bool {
        self.inner.initialized.load(Ordering::Acquire)
    }

    pub(crate) fn mark_initialized(&self) {
        self.inner.initialized.store(true, Ordering::Release);
    }

    /// Lock the thread-binding table, recovering from a poisoned lock instead
    /// of panicking.
    fn bindings(&self) -> std::sync::MutexGuard<'_, HashMap<String, ThreadBinding>> {
        self.inner.bindings.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Resolve the real slab thread id for a harness thread id, falling back to
    /// the harness id itself (so direct/external thread ids still work).
    pub(crate) fn real_id_for(&self, harness_id: &str) -> String {
        self.bindings()
            .get(harness_id)
            .and_then(|binding| binding.real_id.clone())
            .unwrap_or_else(|| harness_id.to_owned())
    }

    /// Look up an existing real thread id without inserting a fallback.
    pub(crate) fn existing_real(&self, harness_id: &str) -> Option<String> {
        self.bindings().get(harness_id).and_then(|binding| binding.real_id.clone())
    }

    /// Reverse lookup: the harness id already bound to `real_id` on this
    /// connection, if any. Lets a repeated no-arg `thread/resume` reuse the
    /// caller's existing binding instead of minting a fresh id (a fresh id
    /// makes clients misread the same thread as a switch). Invariant: at
    /// most one binding per real id — every establish path mints a distinct
    /// harness id for a distinct real thread, and re-establishing the same
    /// pair overwrites in place.
    pub(crate) fn harness_id_for_real(&self, real_id: &str) -> Option<String> {
        reuse_bound_harness_id(&self.bindings(), real_id)
    }

    pub(crate) fn bind(&self, harness_id: &str, real_id: String) {
        self.bindings().insert(harness_id.to_owned(), ThreadBinding { real_id: Some(real_id) });
    }

    /// Insert an empty binding (for `thread/start`, which mints an id before any
    /// real thread exists).
    pub(crate) fn bind_empty(&self, harness_id: &str) {
        self.bindings().insert(harness_id.to_owned(), ThreadBinding::default());
    }

    /// Record that the `turn/start` on `harness_thread_id` answered before
    /// its model was ready. A stale record from an earlier turn on the same
    /// thread (one whose follow-up never got here) is replaced.
    pub(crate) async fn begin_turn_preparation(&self, harness_thread_id: &str) {
        self.inner
            .turn_preparations
            .lock()
            .await
            .insert(harness_thread_id.to_owned(), TurnPreparation::default());
    }

    /// Remember an interrupt for a turn that is still waiting for its model —
    /// there is nothing for `service.interrupt` to stop yet. Returns whether
    /// such a turn existed.
    pub(crate) async fn request_turn_interrupt(&self, harness_thread_id: &str) -> bool {
        let mut preparations = self.inner.turn_preparations.lock().await;
        let Some(preparation) = preparations.get_mut(harness_thread_id) else {
            return false;
        };
        preparation.interrupt_requested = true;
        true
    }

    /// Drop the preparation record without starting the turn: the model could
    /// not be prepared.
    pub(crate) async fn abandon_turn_preparation(&self, harness_thread_id: &str) {
        self.inner.turn_preparations.lock().await.remove(harness_thread_id);
    }

    /// Start the turn whose model was prepared, unless it was interrupted or
    /// the client left in the meantime. The lock is held until `start` has
    /// registered the turn, so an interrupt arriving meanwhile waits for it
    /// and then finds a running turn to stop — it cannot land between the
    /// check and the registration.
    pub(crate) async fn finish_turn_preparation<F, Fut, R>(
        &self,
        harness_thread_id: &str,
        start: F,
    ) -> Result<R, TurnPreparationSkip>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = R>,
    {
        if self.inner.notifier.is_closed() {
            self.abandon_turn_preparation(harness_thread_id).await;
            return Err(TurnPreparationSkip::ClientGone);
        }
        let mut preparations = self.inner.turn_preparations.lock().await;
        let preparation = preparations.remove(harness_thread_id);
        if preparation.is_some_and(|preparation| preparation.interrupt_requested) {
            return Err(TurnPreparationSkip::Interrupted);
        }
        Ok(start().await)
    }

    pub(crate) fn mint_thread_id(&self) -> String {
        format!("hthread-{}", self.inner.next_thread_id.fetch_add(1, Ordering::Relaxed))
    }

    /// Spawn a per-thread fan-out task: subscribe to the harness-protocol
    /// (`EventMsg`) stream, rewrite each event's real thread id to the
    /// harness-visible id, and push them as JSON-RPC notifications onto the
    /// session's outbound stream.
    ///
    /// `since` is an envelope watermark: only events AFTER it are replayed.
    /// `thread/resume` passes the live snapshot's watermark so the snapshot
    /// (returned in the resume result) plus the replay cover every event
    /// exactly once; other establish paths pass 0 (full replay).
    ///
    /// The watermark sits after any approval or questionnaire the thread is
    /// still waiting for, and a long history drops its oldest events, so the
    /// replay alone does not always carry them. The pending requests the
    /// replay left out are sent after it, as the same notifications; a client
    /// that still holds them drops the repeat by item id.
    ///
    /// slab-agent emits the harness protocol directly (`EventMsg`), so this
    /// consumes `EventMsg` only — no projection layer. The legacy
    /// `AgentEventKind` stream stays separate and feeds `/responses`.
    ///
    /// Idempotent per live real thread id: a re-resume on the same connection
    /// (e.g. `/compact` and rollback both re-resume to refresh messages) is a
    /// no-op while a fan-out task for that real thread is still running, so
    /// events are never double-delivered. A finished task (its receiver hit
    /// `Closed`) is replaced, allowing re-establishment after task death.
    pub(crate) fn spawn_event_fanout(
        &self,
        real_thread_id: String,
        harness_thread_id: String,
        since: u64,
    ) {
        let mut tasks = self.inner.fanout_tasks.lock().expect("fanout task map poisoned");
        if matches!(dedupe_fanout(&tasks, &real_thread_id), FanoutDedupe::Skip) {
            return;
        }

        let service = self.inner.service.clone();
        let notifier = self.inner.notifier.clone();
        let real_key = real_thread_id.clone();
        let handle = tokio::spawn(async move {
            // Read the pending requests before subscribing: each was emitted
            // before it was registered, so every one of them is either in the
            // replay below or falls before the watermark — never only on the
            // live receiver.
            let pending = service.pending_requests(&real_thread_id);
            let subscription = service.subscribe_event_msgs_since(&real_thread_id, since);

            let mut replayed = HashSet::new();
            for envelope in &subscription.replay {
                if let Some(item_id) = request_item_id(&envelope.msg) {
                    replayed.insert(item_id.to_owned());
                }
                let msg = rewrite_thread_id(envelope.msg.clone(), &harness_thread_id);
                push_event(&notifier, &harness_thread_id, msg);
            }
            for request in pending {
                if request_item_id(&request).is_some_and(|item_id| replayed.contains(item_id)) {
                    continue;
                }
                let msg = rewrite_thread_id(request, &harness_thread_id);
                push_event(&notifier, &harness_thread_id, msg);
            }

            let mut receiver = subscription.receiver;
            loop {
                if notifier.is_closed() {
                    // The outbound socket is gone — stop instead of spinning
                    // on dead sends until process end (the hub subscription
                    // never removes itself).
                    break;
                }
                match receiver.recv().await {
                    Ok(envelope) => {
                        let msg = rewrite_thread_id(envelope.msg, &harness_thread_id);
                        push_event(&notifier, &harness_thread_id, msg);
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        notifier.notify(
                            method::ERROR,
                            &ErrorParams {
                                thread_id: Some(harness_thread_id.clone()),
                                turn_id: None,
                                item_id: None,
                                code: "stream_lagged".to_owned(),
                                message:
                                    "agent event stream lagged; some events may have been dropped"
                                        .to_owned(),
                                data: None,
                            },
                        );
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        tasks.insert(real_key, handle);
    }
}

/// Connection teardown: abort every fan-out task so a dropped socket cannot
/// leak per-thread subscribers (their hub subscriptions never remove
/// themselves, and the detached tasks would keep swallowing events forever).
/// The tasks hold only `HarnessService`/`Notifier` clones — never this
/// session's `Arc` — so dropping here cannot deadlock.
impl Drop for SessionInner {
    fn drop(&mut self) {
        for (_, handle) in self.fanout_tasks.lock().expect("fanout task map poisoned").drain() {
            handle.abort();
        }
    }
}

/// The item an approval or questionnaire request asks about — the id its
/// pending entry is keyed by. `None` for every other event.
fn request_item_id(msg: &EventMsg) -> Option<&str> {
    match msg {
        EventMsg::CommandExecutionRequestApproval(params) => Some(&params.item_id),
        EventMsg::FileChangeRequestApproval(params) => Some(&params.item_id),
        EventMsg::QuestionnaireRequestAnswer(params) => Some(&params.item_id),
        _ => None,
    }
}

/// Rewrite the top-level `thread_id` of an [`EventMsg`] from the real slab
/// thread id to the harness-visible thread id. Nested `TurnItem`s carry no
/// `thread_id`, so only the params' `thread_id` field is rewritten; `turn_id`
/// and item ids are preserved.
fn rewrite_thread_id(mut msg: EventMsg, harness_id: &str) -> EventMsg {
    let tid = harness_id.to_owned();
    match &mut msg {
        EventMsg::ThreadStatusChanged(p) => p.thread_id = tid.clone(),
        EventMsg::TurnStarted(p) => p.thread_id = tid.clone(),
        EventMsg::TurnCompleted(p) => p.thread_id = tid.clone(),
        EventMsg::TurnAborted(p) => p.thread_id = tid.clone(),
        EventMsg::ItemStarted(p) => p.thread_id = tid.clone(),
        EventMsg::ItemCompleted(p) => p.thread_id = tid.clone(),
        EventMsg::AgentMessageDelta(p) => p.thread_id = tid.clone(),
        EventMsg::ReasoningTextDelta(p) => p.thread_id = tid.clone(),
        EventMsg::ReasoningSummaryTextDelta(p) => p.thread_id = tid.clone(),
        EventMsg::CommandExecutionOutputDelta(p) => p.thread_id = tid.clone(),
        EventMsg::FileChangeOutputDelta(p) => p.thread_id = tid.clone(),
        EventMsg::CommandExecutionRequestApproval(p) => p.thread_id = tid.clone(),
        EventMsg::FileChangeRequestApproval(p) => p.thread_id = tid.clone(),
        EventMsg::QuestionnaireRequestAnswer(p) => p.thread_id = tid.clone(),
        EventMsg::ContextCompacting(p) => p.thread_id = tid.clone(),
        EventMsg::ContextCompacted(p) => p.thread_id = tid.clone(),
        // Background-task events carry the OWNING thread's real id (the
        // registry attributes shell/subagent tasks to the thread that started
        // them). Without this arm the notification reached the client with the
        // real id and was silently dropped by the harness-id filter.
        EventMsg::BackgroundTaskUpdated(p) => p.thread_id = tid.clone(),
        // Relayed child events are re-keyed to the PARENT thread by the
        // subagent bridge: rewrite only the outer routing id. The inner
        // `child_thread_id` and item payload stay real — the client correlates
        // them against the delegate tool output envelope.
        EventMsg::SubagentChildEvent(p) => p.thread_id = tid.clone(),
        // Error carries no thread_id; leave unchanged.
        // `EventMsg` is `#[non_exhaustive]`: future slab-agent variants with no
        // known thread_id mapping pass through untouched.
        _ => {}
    }
    msg
}

/// Push one projected harness event onto the session's outbound stream as a
/// JSON-RPC notification. `Error`/`TurnAborted` are adapted (they do not lift
/// directly via `event_msg_to_notification`).
fn push_event(notifier: &Notifier, thread_id: &str, msg: EventMsg) {
    match msg {
        EventMsg::Error(error) => notifier.notify(
            method::ERROR,
            &ErrorParams {
                thread_id: Some(thread_id.to_owned()),
                turn_id: None,
                item_id: None,
                code: error.code.unwrap_or_else(|| "error".to_owned()),
                message: error.message,
                data: error.data,
            },
        ),
        EventMsg::TurnAborted(aborted) => notifier.notify(
            method::TURN_COMPLETED,
            &TurnCompletedParams {
                thread_id: aborted.thread_id,
                turn: aborted.turn,
                usage: aborted.usage,
                reason: aborted.reason,
            },
        ),
        other => {
            if let Some(notification) = event_msg_to_notification(other) {
                notifier.notify(notification.method(), &notification.payload());
            }
        }
    }
}

/// Decision returned by [`dedupe_fanout`].
enum FanoutDedupe {
    /// A live fan-out task already exists for this real thread id.
    Skip,
    /// No live task (absent, or the previous task finished) — spawn one.
    Spawn,
}

/// Guard the "at most one live fan-out task per real thread id" invariant. A
/// still-running task yields [`FanoutDedupe::Skip`]; a finished task (e.g. its
/// broadcast receiver hit `Closed`) is treated like an absent entry so a
/// re-resume after task death can re-establish the fan-out.
fn dedupe_fanout(tasks: &HashMap<String, JoinHandle<()>>, real_id: &str) -> FanoutDedupe {
    match tasks.get(real_id) {
        Some(handle) if !handle.is_finished() => FanoutDedupe::Skip,
        _ => FanoutDedupe::Spawn,
    }
}

/// Reverse lookup over the binding table: the harness id already bound to
/// `real_id`, if any. Empty bindings (`bind_empty`, pre-first-turn) never
/// match. Invariant: at most one binding per real id, so the find is
/// deterministic.
fn reuse_bound_harness_id(
    bindings: &HashMap<String, ThreadBinding>,
    real_id: &str,
) -> Option<String> {
    bindings
        .iter()
        .find(|(_, binding)| binding.real_id.as_deref() == Some(real_id))
        .map(|(harness_id, _)| harness_id.clone())
}

#[cfg(test)]
mod tests {
    use slab_agent::protocol::{ContextCompactedParams, ContextCompactingParams, ErrorEvent};
    use slab_jsonrpc::JSONRPCMessage;
    use tokio::sync::mpsc;

    use super::*;
    use crate::api::test_support::TestServer;

    /// A repeated no-arg `thread/resume` must resolve to the SAME harness id
    /// this connection already bound (clients misread a fresh id as a thread
    /// switch). Empty bindings and foreign real ids never match.
    #[test]
    fn reuse_bound_harness_id_finds_existing_binding_only() {
        let mut bindings = HashMap::new();
        bindings
            .insert("hthread-1".to_owned(), ThreadBinding { real_id: Some("real-1".to_owned()) });
        bindings.insert("hthread-2".to_owned(), ThreadBinding::default());
        // A client that passed the real id directly gets a self-mapped
        // binding — reusing it is equally idempotent.
        bindings.insert("real-9".to_owned(), ThreadBinding { real_id: Some("real-9".to_owned()) });

        assert_eq!(reuse_bound_harness_id(&bindings, "real-1").as_deref(), Some("hthread-1"));
        assert_eq!(reuse_bound_harness_id(&bindings, "real-9").as_deref(), Some("real-9"));
        // bind_empty slots (no real thread yet) must not match anything.
        assert_eq!(reuse_bound_harness_id(&bindings, "hthread-2"), None);
        // Unknown real id → caller mints a fresh harness id.
        assert_eq!(reuse_bound_harness_id(&bindings, "real-x"), None);
    }

    #[test]
    fn error_event_pushes_error_notification_with_thread_and_code() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let notifier = Notifier::new(tx);
        push_event(
            &notifier,
            "t1",
            EventMsg::Error(ErrorEvent::new("boom").with_code("turn_failed")),
        );
        let JSONRPCMessage::Notification(n) = rx.blocking_recv().expect("notification queued")
        else {
            panic!("expected notification");
        };
        assert_eq!(n.method, "error");
        let params = n.params.expect("params");
        assert_eq!(params["threadId"], "t1");
        assert_eq!(params["code"], "turn_failed");
    }

    #[test]
    fn rewrite_thread_id_rewrites_compaction_events() {
        let compacting = rewrite_thread_id(
            EventMsg::ContextCompacting(ContextCompactingParams { thread_id: "real-1".to_owned() }),
            "hthread-1",
        );
        match compacting {
            EventMsg::ContextCompacting(p) => assert_eq!(p.thread_id, "hthread-1"),
            other => panic!("unexpected variant: {other:?}"),
        }

        let compacted = rewrite_thread_id(
            EventMsg::ContextCompacted(ContextCompactedParams {
                thread_id: "real-1".to_owned(),
                status: Some("compacted".to_owned()),
                removed_messages: Some(2),
                stubbed_messages: None,
                output_tokens: Some(80),
            }),
            "hthread-1",
        );
        match compacted {
            EventMsg::ContextCompacted(p) => assert_eq!(p.thread_id, "hthread-1"),
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    /// Regression: background-task events used to pass through with the REAL
    /// thread id — the client dropped them via its harness-id filter, so
    /// background task transitions were invisible on the WS.
    #[test]
    fn rewrite_thread_id_rewrites_background_task_events() {
        let rewritten = rewrite_thread_id(
            EventMsg::BackgroundTaskUpdated(slab_agent::protocol::BackgroundTaskUpdatedParams {
                thread_id: "real-1".to_owned(),
                task_id: "bg-1".to_owned(),
                status: "running".to_owned(),
                kind: Some("subagent".to_owned()),
                result_summary: None,
                exit_code: None,
                pid: None,
                command: Some("summarize".to_owned()),
            }),
            "hthread-1",
        );
        match rewritten {
            EventMsg::BackgroundTaskUpdated(p) => {
                assert_eq!(p.thread_id, "hthread-1");
                assert_eq!(p.kind.as_deref(), Some("subagent"));
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    /// Relayed child events route on the PARENT's harness id while their inner
    /// correlation ids stay real.
    #[test]
    fn rewrite_thread_id_rewrites_subagent_child_event_outer_id_only() {
        let rewritten = rewrite_thread_id(
            EventMsg::SubagentChildEvent(slab_agent::protocol::SubagentChildEventParams {
                thread_id: "real-parent".to_owned(),
                child_thread_id: "real-child".to_owned(),
                phase: "completed".to_owned(),
                turn_id: "tu-1".to_owned(),
                item: slab_agent::protocol::TurnItem::ToolCall {
                    id: "item-1".to_owned(),
                    tool: "read_file".to_owned(),
                    arguments: serde_json::json!({ "path": "README.md" }),
                    status: "completed".to_owned(),
                    result: None,
                    error: None,
                    duration_ms: None,
                },
            }),
            "hthread-1",
        );
        match rewritten {
            EventMsg::SubagentChildEvent(p) => {
                assert_eq!(p.thread_id, "hthread-1");
                assert_eq!(p.child_thread_id, "real-child");
                assert_eq!(p.turn_id, "tu-1");
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[tokio::test]
    async fn dedupe_fanout_spawns_when_absent_and_skips_when_live() {
        use tokio::sync::mpsc;

        let tasks: HashMap<String, JoinHandle<()>> = HashMap::new();
        // Absent real id → Spawn (also exercises the finished/`_` arm).
        assert!(matches!(dedupe_fanout(&tasks, "real-1"), FanoutDedupe::Spawn));

        // A task parked on a channel stays live for the whole test.
        let (block_tx, mut block_rx) = mpsc::channel::<()>(1);
        let mut tasks = tasks;
        tasks.insert(
            "real-live".to_owned(),
            tokio::spawn(async move {
                let _ = block_rx.recv().await;
            }),
        );

        // Live real id → Skip; any other id still → Spawn.
        assert!(matches!(dedupe_fanout(&tasks, "real-live"), FanoutDedupe::Skip));
        assert!(matches!(dedupe_fanout(&tasks, "real-other"), FanoutDedupe::Spawn));

        // Unblock so the parked task can finish before the runtime shuts down.
        let _ = block_tx.send(()).await;
    }

    /// A harness session whose outbound notifications arrive on the returned
    /// channel. The server keeps the database alive.
    async fn session() -> (HarnessSession, mpsc::UnboundedReceiver<JSONRPCMessage>, TestServer) {
        let server = TestServer::new().await;
        let (outbound, notifications) = mpsc::unbounded_channel();
        let session = HarnessSession::new(
            "turn-preparation-tests".to_owned(),
            server.state.clone(),
            server.state.services.harness.clone(),
            Notifier::new(outbound),
        );
        (session, notifications, server)
    }

    /// Collect the first approval notification that reaches the session's
    /// outbound channel; `None` when nothing arrives in time.
    async fn first_approval_notification(
        notifications: &mut mpsc::UnboundedReceiver<JSONRPCMessage>,
    ) -> Option<slab_jsonrpc::JSONRPCNotification> {
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                match notifications.recv().await {
                    Some(JSONRPCMessage::Notification(notification))
                        if notification.method == "item/commandExecution/requestApproval" =>
                    {
                        break Some(notification);
                    }
                    Some(_) => continue,
                    None => break None,
                }
            }
        })
        .await
        .ok()
        .flatten()
    }

    /// A thread waiting for a decision on `call-1`, with output still in
    /// flight after the request — the way a concurrent tool leaves it.
    async fn stage_pending_approval(
        hub: &slab_app_core::infra::agent::event_hub::AgentEventHub,
        real: &str,
    ) -> tokio::task::JoinHandle<slab_agent::port::ApprovalDecision> {
        use slab_agent::port::AgentNotifyPort as _;
        use slab_agent::protocol::{
            AgentMessageDeltaParams, CommandExecutionRequestApprovalParams,
            ThreadStatusChangedParams,
        };

        // Every real thread has announced itself before its first request.
        hub.on_event_msg(
            real,
            &EventMsg::ThreadStatusChanged(ThreadStatusChangedParams {
                thread_id: real.to_owned(),
                status: "running".to_owned(),
                reason: None,
            }),
        )
        .await;
        hub.on_event_msg(
            real,
            &EventMsg::CommandExecutionRequestApproval(CommandExecutionRequestApprovalParams {
                thread_id: real.to_owned(),
                turn_id: "0".to_owned(),
                item_id: "call-1".to_owned(),
                command: "sleep 30".to_owned(),
                cwd: String::new(),
                reason: None,
                category: None,
                allowed_scopes: Vec::new(),
                plan_snapshot: None,
            }),
        )
        .await;
        let waiter = {
            let hub = hub.clone();
            let real = real.to_owned();
            let descriptor = slab_agent::OperationDescriptor::read_only("shell".to_owned());
            tokio::spawn(async move {
                use slab_agent::ApprovalPort as _;
                hub.request_approval(&real, "call-1", "shell", &descriptor, None).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        hub.on_event_msg(
            real,
            &EventMsg::AgentMessageDelta(AgentMessageDeltaParams {
                thread_id: real.to_owned(),
                turn_id: "0".to_owned(),
                item_id: "a1".to_owned(),
                delta: "working".to_owned(),
            }),
        )
        .await;
        waiter
    }

    // MB-02: output still in flight moves the replay watermark past an
    // approval the thread is waiting for. The connection resuming the thread
    // must still be told about it.
    #[tokio::test]
    async fn resume_resends_a_pending_approval_the_replay_starts_after() {
        let (session, mut notifications, server) = session().await;
        let real = "real-pending";
        let hub = server.state.services.harness.event_hub().clone();
        let waiter = stage_pending_approval(&hub, real).await;
        let (_, watermark) =
            server.state.services.harness.live_state(real).expect("output in flight");

        session.spawn_event_fanout(real.to_owned(), "hthread-9".to_owned(), watermark);

        let approval = first_approval_notification(&mut notifications)
            .await
            .expect("the resumed connection must be told about the pending approval");
        let params = approval.params.expect("params");
        assert_eq!(params["threadId"], "hthread-9");
        assert_eq!(params["itemId"], "call-1");
        assert_eq!(params["command"], "sleep 30");
        waiter.abort();
    }

    // One the replay already carries is not sent twice.
    #[tokio::test]
    async fn resume_does_not_repeat_a_pending_approval_the_replay_carries() {
        let (session, mut notifications, server) = session().await;
        let real = "real-replayed";
        let hub = server.state.services.harness.event_hub().clone();
        let waiter = stage_pending_approval(&hub, real).await;

        session.spawn_event_fanout(real.to_owned(), "hthread-9".to_owned(), 0);

        let first = first_approval_notification(&mut notifications)
            .await
            .expect("the replay carries the request");
        assert_eq!(first.params.expect("params")["threadId"], "hthread-9");
        assert!(
            first_approval_notification(&mut notifications).await.is_none(),
            "the same request must not arrive twice"
        );
        waiter.abort();
    }

    /// FE-01: the interrupt arrives while the model is still being prepared.
    /// There is no turn to stop yet, so it is remembered — and the turn never
    /// starts.
    #[tokio::test]
    async fn an_interrupt_during_preparation_skips_the_turn() {
        let (session, _notifications, _server) = session().await;
        session.begin_turn_preparation("hthread-1").await;
        assert!(session.request_turn_interrupt("hthread-1").await);

        let started = session.finish_turn_preparation("hthread-1", || async { "started" }).await;

        assert_eq!(started, Err(TurnPreparationSkip::Interrupted));
        // Nothing is left to remember once the preparation is over.
        assert!(!session.request_turn_interrupt("hthread-1").await);
    }

    #[tokio::test]
    async fn a_prepared_turn_starts_unless_it_was_interrupted() {
        let (session, _notifications, _server) = session().await;
        session.begin_turn_preparation("hthread-1").await;

        let started = session.finish_turn_preparation("hthread-1", || async { "started" }).await;

        assert_eq!(started, Ok("started"));
    }

    /// A later turn on the same thread does not inherit the interrupt aimed
    /// at the one before it.
    #[tokio::test]
    async fn a_new_preparation_does_not_inherit_an_earlier_interrupt() {
        let (session, _notifications, _server) = session().await;
        session.begin_turn_preparation("hthread-1").await;
        assert!(session.request_turn_interrupt("hthread-1").await);
        session.begin_turn_preparation("hthread-1").await;

        let started = session.finish_turn_preparation("hthread-1", || async { "started" }).await;

        assert_eq!(started, Ok("started"));
    }

    /// The lock is held while the turn is being registered: an interrupt
    /// arriving meanwhile waits for it and then finds nothing left to
    /// remember — at which point the registered turn is what the caller's
    /// `service.interrupt` stops.
    #[tokio::test]
    async fn an_interrupt_during_turn_registration_waits_for_it() {
        let (session, _notifications, _server) = session().await;
        session.begin_turn_preparation("hthread-1").await;
        let (registered, wait_for_registration) = tokio::sync::oneshot::channel::<()>();
        let starting = tokio::spawn({
            let session = session.clone();
            async move {
                session
                    .finish_turn_preparation("hthread-1", || async {
                        let _ = wait_for_registration.await;
                        "started"
                    })
                    .await
            }
        });
        tokio::task::yield_now().await;

        let interrupting = tokio::spawn({
            let session = session.clone();
            async move { session.request_turn_interrupt("hthread-1").await }
        });
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(
            !interrupting.is_finished(),
            "the interrupt waits while the turn is being registered"
        );

        let _ = registered.send(());
        assert_eq!(starting.await.expect("starting task joins").unwrap(), "started");
        assert!(!interrupting.await.expect("interrupting task joins"));
    }

    /// Nobody is left to run the turn for when the client's socket is gone.
    #[tokio::test]
    async fn a_prepared_turn_is_not_started_for_a_closed_socket() {
        let (session, notifications, _server) = session().await;
        drop(notifications);
        session.begin_turn_preparation("hthread-1").await;

        let started = session.finish_turn_preparation("hthread-1", || async { "started" }).await;

        assert_eq!(started, Err(TurnPreparationSkip::ClientGone));
    }

    /// A preparation whose model could not be made ready leaves no record
    /// behind for a later interrupt to hit.
    #[tokio::test]
    async fn an_abandoned_preparation_is_forgotten() {
        let (session, _notifications, _server) = session().await;
        session.begin_turn_preparation("hthread-1").await;
        session.abandon_turn_preparation("hthread-1").await;

        assert!(!session.request_turn_interrupt("hthread-1").await);
    }
}
