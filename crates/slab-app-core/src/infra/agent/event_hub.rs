//! Agent event hub for real-time agent event streaming.
//!
//! [`AgentEventHub`] implements both [`AgentNotifyPort`] (for status changes and
//! harness-protocol event messages) and [`ApprovalPort`] (for interactive
//! command approval).
//!
//! # Design
//!
//! - One replaying event channel per thread, stored in a [`DashMap`]. Calling
//!   `subscribe_event_msgs()` returns recent events plus a live receiver. The
//!   channel carries slab-agent's harness protocol [`EventMsg`] (turn lifecycle
//!   / text / reasoning / tool items). A channel is kept for a grace period
//!   after its thread went idle so that a reconnecting client can still
//!   replay the tail; once that has passed and nobody listens, it is dropped.
//! - Pending approvals are stored as `oneshot::Sender<ApprovalDecision>` keyed
//!   by `"approval:<call_id>"` (the entry carries the owning thread id for
//!   cross-thread refusal and teardown clearing). The approve handler must
//!   supply the thread ID and the call_id to prevent cross-thread approval.
//!   Requests that receive no decision within `APPROVAL_TIMEOUT_SECS` are
//!   automatically rejected; a request whose future is dropped (turn
//!   cancelled) removes its own entry.

use std::collections::HashMap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

use async_trait::async_trait;
use dashmap::DashMap;
use slab_agent::{
    ToolRiskAssessment,
    port::{AgentNotifyPort, ApprovalDecision, ApprovalPort, QuestionnairePort, ThreadStatus},
    protocol::EventMsg,
};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::time::Instant;
use tracing::{debug, warn};

const CHANNEL_CAPACITY: usize = 256;

/// How long a thread's channel outlives its last activity before it is dropped
/// with its replay history, provided nobody is subscribed by then. Every
/// subagent is a thread of its own, so without this the hub keeps one history
/// per thread for the life of the process.
const IDLE_CHANNEL_GRACE: Duration = Duration::from_secs(600);

/// Accumulation caps for the live catch-up snapshot: per-item text and patch
/// depth. Past the cap the snapshot stops growing (the completed item carries
/// the full text from the rollout on the next resync anyway).
const LIVE_TEXT_CAP_BYTES: usize = 128 * 1024;
const LIVE_PATCH_LINES_CAP: usize = 1024;

/// Returns true for the STRUCTURAL persistence-grade event subset — the
/// variants the observer maps to dedicated rollout line kinds
/// (`TurnItem` / `TurnContext::MessageAppend` / `TurnContext::TurnState` /
/// `Compacted`) ahead of the `should_persist` fallback. UI-only deltas
/// (text/reasoning deltas, approvals) are NOT structural.
///
/// NOTE: this NO LONGER gates routing. `on_event_msg` routes EVERY
/// event to the dedicated unbounded persistence channel; the observer's
/// `EventPersistenceMode::should_persist` fallback decides which non-structural
/// variants (Error under Limited, deltas/approvals under Extended)
/// become `RolloutItem::EventMsg` lines. Routing only the structural subset
/// would make that fallback unreachable and silently drop Error from
/// the rollout under the default Limited mode. This helper is retained as a
/// structural classifier for test sanity assertions (e.g. Test C confirms its
/// chosen flood event is a real structural event).
#[cfg(test)]
fn is_persistence_grade(msg: &EventMsg) -> bool {
    matches!(
        msg,
        EventMsg::ItemCompleted(_)
            | EventMsg::ContextCompacting(_)
            | EventMsg::ContextCompacted(_)
            | EventMsg::TurnStarted(_)
            | EventMsg::TurnCompleted(_)
            | EventMsg::TurnAborted(_)
            | EventMsg::MessageAppended(_)
            | EventMsg::TurnStateChanged(_)
    )
}

/// How long (in seconds) to wait for an operator approval before auto-rejecting.
const APPROVAL_TIMEOUT_SECS: u64 = 300;

/// How long (in seconds) to wait for questionnaire answers before returning
/// the timeout payload. Unlike approvals (auto-REJECT on timeout), a timeout
/// here is a valid result the model reads and acts on.
const QUESTIONNAIRE_TIMEOUT_SECS: u64 = 300;

/// Shared state used by both the notify path and the HTTP handlers.
#[derive(Clone, Default)]
pub struct AgentEventHub {
    /// Per-thread event channels with a bounded replay history.
    channels: Arc<DashMap<String, EventChannel>>,
    /// Pending approval requests: `approval:<thread_id>:<call_id>` →
    /// [`PendingApproval`]. The thread is part of the key: the call id is the
    /// model's tool-call id, which a model may write again in another thread,
    /// and without the thread in the key the second request would replace the
    /// first. The VALUE carries the thread id for teardown clearing.
    approvals: Arc<DashMap<String, PendingApproval>>,
    /// Pending questionnaire answers: `questionnaire:<thread_id>:<call_id>` →
    /// [`PendingQuestionnaire`]. Same key scheme as `approvals`.
    questionnaires: Arc<DashMap<String, PendingQuestionnaire>>,
    /// Approval and questionnaire requests as they were emitted, by the key
    /// their registration uses. A turn broadcasts the request before it
    /// registers, so the registration takes its request from here — that is
    /// what lets a resumed connection be told about it again.
    requests: Arc<DashMap<String, EventMsg>>,
    /// Per-thread DEDICATED UNBOUNDED persistence channel.
    /// Replaces the bounded broadcast for the rollout persistence observer so
    /// a flood of persistence-grade events CANNOT `Lagged`-drop conversation
    /// data (the #1 false-green hole). The sender is registered when the
    /// observer subscribes (`persistence_subscribe`); routing pushes
    /// persistence-grade events here instead of relying on the UI broadcast.
    /// Also carries cross-turn BARRIER sentinels (FIFO-ordered after the events
    /// they must fence) — see [`AgentEventHub::persistence_barrier`].
    persistence_senders: Arc<DashMap<String, mpsc::UnboundedSender<PersistenceMessage>>>,
    /// Spawn-race replay buffer: persistence-grade events emitted BEFORE the
    /// observer subscribed are buffered here (under the per-thread lock) and
    /// drained atomically with the sender registration in `persistence_subscribe`.
    /// After subscribe, routing sends directly to the mpsc (no replay push) so
    /// the buffer does not grow unbounded for a live thread.
    persistence_replay: Arc<DashMap<String, Arc<Mutex<Vec<EventMsg>>>>>,
}

/// What travels on the dedicated persistence channel.
///
/// `Event` is a persistence-grade [`EventMsg`] the observer lands in the rollout.
/// `Barrier` is a FIFO fence: when the observer reaches it (after every prior
/// `Event`), it flushes the recorder and replies on the oneshot, proving every
/// earlier event is durable. `fork` / `compact` / `rollback` / `restore` enqueue
/// a `Barrier` before re-reading the rollout — this is the cross-turn barrier
/// (deterministic, zero-latency when the observer is caught up, no timing window).
pub(crate) enum PersistenceMessage {
    // Boxed: `EventMsg` is large (carries `TurnItem` / message vecs); without
    // boxing the `Barrier` variant (a single oneshot sender) would inflate to
    // `EventMsg`'s size (clippy::large_enum_variant).
    Event(Box<EventMsg>),
    Barrier(oneshot::Sender<()>),
}

/// Replay plus live receiver for the harness-protocol event stream.
///
/// Carries the slab-agent harness protocol [`EventMsg`] (turn lifecycle / text /
/// reasoning / tool items) consumed by the harness WS fan-out and turn-item
/// persistence.
pub struct AgentEventMsgSubscription {
    pub replay: Vec<AgentEventMsgEnvelope>,
    pub receiver: broadcast::Receiver<AgentEventMsgEnvelope>,
}

/// Envelope for a harness-protocol [`EventMsg`]. `id` is the per-thread
/// monotonic counter used for replay ordering.
#[derive(Clone)]
pub struct AgentEventMsgEnvelope {
    pub id: u64,
    pub msg: EventMsg,
}

#[derive(Clone)]
struct EventChannel {
    msg_sender: broadcast::Sender<AgentEventMsgEnvelope>,
    state: Arc<Mutex<EventChannelState>>,
}

#[derive(Default)]
struct EventChannelState {
    next_id: u64,
    msg_history: Vec<AgentEventMsgEnvelope>,
    /// In-flight accumulated output per open item, for the resume-time live
    /// catch-up snapshot. Entries appear on the first delta of an item and are
    /// removed at the item's `ItemCompleted` (or the turn's terminal event).
    live_items: HashMap<String, LiveItemAccumulation>,
    /// Turn id of the most recent delta/turn-start seen, for the snapshot.
    last_turn_id: Option<String>,
    /// When the thread last went idle (a turn ended or its status left the
    /// running states). `None` while a turn may be in progress, and until the
    /// channel has seen any lifecycle event at all.
    idle_since: Option<Instant>,
}

/// Which stream an item's accumulated text belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiveItemKind {
    AgentMessage,
    Reasoning,
    CommandOutput,
    FileChangePatch,
}

/// Per-open-item accumulated output backing the live catch-up snapshot.
#[derive(Clone)]
pub(crate) struct LiveItemAccumulation {
    pub kind: LiveItemKind,
    pub text: String,
    pub patch_lines: Vec<String>,
}

/// Resume-time live catch-up snapshot for one thread: everything in flight at
/// a known event watermark, taken under the channel lock.
pub(crate) struct ThreadLiveSnapshot {
    /// The envelope id of the last event reflected in this snapshot. A
    /// subscription created with `since = last_event_id` replays exactly the
    /// events after it — no loss, no duplication.
    pub last_event_id: u64,
    pub turn_id: String,
    pub items: Vec<ThreadLiveSnapshotItem>,
}

pub(crate) struct ThreadLiveSnapshotItem {
    pub item_id: String,
    pub kind: LiveItemKind,
    pub text: String,
    pub patch_lines: Vec<String>,
}

/// Fold one event into the live accumulation, under the channel lock.
fn accumulate_live(state: &mut EventChannelState, msg: &EventMsg) {
    match msg {
        EventMsg::AgentMessageDelta(p) => {
            accumulate_text(state, &p.item_id, &p.turn_id, LiveItemKind::AgentMessage, &p.delta);
        }
        EventMsg::ReasoningTextDelta(p) => {
            accumulate_text(state, &p.item_id, &p.turn_id, LiveItemKind::Reasoning, &p.delta);
        }
        EventMsg::CommandExecutionOutputDelta(p) => {
            accumulate_text(state, &p.item_id, &p.turn_id, LiveItemKind::CommandOutput, &p.delta);
        }
        EventMsg::FileChangeOutputDelta(p) => {
            state.last_turn_id = Some(p.turn_id.clone());
            let Some(entry) = state.live_items.get_mut(&p.item_id) else {
                let patch_lines = delta_to_lines(&p.delta);
                if patch_lines.len() >= LIVE_PATCH_LINES_CAP {
                    return;
                }
                state.live_items.insert(
                    p.item_id.clone(),
                    LiveItemAccumulation {
                        kind: LiveItemKind::FileChangePatch,
                        text: String::new(),
                        patch_lines,
                    },
                );
                return;
            };
            for line in delta_to_lines(&p.delta) {
                if entry.patch_lines.len() >= LIVE_PATCH_LINES_CAP {
                    break;
                }
                entry.patch_lines.push(line);
            }
        }
        EventMsg::ItemCompleted(p) => {
            state.live_items.remove(p.item.id());
        }
        EventMsg::TurnStarted(p) => {
            state.live_items.clear();
            state.last_turn_id = Some(p.turn.id.clone());
            state.idle_since = None;
        }
        // Terminal events close every in-flight item (interrupted items get
        // no ItemCompleted of their own).
        EventMsg::TurnCompleted(_) | EventMsg::TurnAborted(_) => {
            state.live_items.clear();
            state.idle_since = Some(Instant::now());
        }
        EventMsg::ThreadStatusChanged(p) => {
            state.idle_since = (!is_thread_active(&p.status)).then(Instant::now);
        }
        _ => {}
    }
}

/// Thread statuses during which more events may still arrive.
fn is_thread_active(status: &str) -> bool {
    matches!(status, "pending" | "running" | "interrupting")
}

fn accumulate_text(
    state: &mut EventChannelState,
    item_id: &str,
    turn_id: &str,
    kind: LiveItemKind,
    delta: &str,
) {
    state.last_turn_id = Some(turn_id.to_owned());
    let entry = state.live_items.entry(item_id.to_owned()).or_insert_with(|| {
        LiveItemAccumulation { kind, text: String::new(), patch_lines: Vec::new() }
    });
    if entry.text.len() < LIVE_TEXT_CAP_BYTES {
        entry.text.push_str(delta);
    }
}

/// Split a file-change delta into patch lines (the deltas carry full lines).
fn delta_to_lines(delta: &str) -> Vec<String> {
    delta.lines().filter(|line| !line.is_empty()).map(str::to_owned).collect()
}

impl EventChannel {
    fn new() -> Self {
        let (msg_sender, _) = broadcast::channel(CHANNEL_CAPACITY);
        Self { msg_sender, state: Arc::new(Mutex::new(EventChannelState::default())) }
    }

    fn subscribe_msgs_since(&self, since: Option<u64>) -> AgentEventMsgSubscription {
        // The replay filter and the live receiver registration share the state
        // lock with `send_msg`, so the boundary between "replayed" and "live"
        // is exact: every event with id > `since` arrives precisely once,
        // either in the filtered replay or on the receiver. `None` replays the
        // full history (ids start at 0, so no `u64` watermark expresses that).
        let state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let receiver = self.msg_sender.subscribe();
        let replay = match since {
            Some(since) => {
                state.msg_history.iter().filter(|envelope| envelope.id > since).cloned().collect()
            }
            None => state.msg_history.clone(),
        };
        AgentEventMsgSubscription { replay, receiver }
    }

    fn live_snapshot(&self) -> Option<ThreadLiveSnapshot> {
        let state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.live_items.is_empty() {
            return None;
        }
        Some(ThreadLiveSnapshot {
            last_event_id: state.next_id.saturating_sub(1),
            turn_id: state.last_turn_id.clone().unwrap_or_default(),
            items: state
                .live_items
                .iter()
                .map(|(item_id, entry)| ThreadLiveSnapshotItem {
                    item_id: item_id.clone(),
                    kind: entry.kind,
                    text: entry.text.clone(),
                    patch_lines: entry.patch_lines.clone(),
                })
                .collect(),
        })
    }

    fn send_msg(&self, msg: EventMsg) {
        let mut state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        accumulate_live(&mut state, &msg);
        let envelope = AgentEventMsgEnvelope { id: state.next_id, msg };
        state.next_id += 1;
        if state.msg_history.len() >= CHANNEL_CAPACITY {
            state.msg_history.remove(0);
        }
        state.msg_history.push(envelope.clone());
        let _ = self.msg_sender.send(envelope);
    }

    /// Whether the thread has been idle past [`IDLE_CHANNEL_GRACE`] and nobody
    /// is subscribed any more.
    fn is_reclaimable(&self) -> bool {
        let idle_since =
            self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).idle_since;
        self.msg_sender.receiver_count() == 0
            && idle_since.is_some_and(|since| since.elapsed() >= IDLE_CHANNEL_GRACE)
    }
}

impl AgentEventHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribe to the harness-protocol (`EventMsg`) stream for `thread_id`.
    ///
    /// Creates the channel on first call. The returned subscription includes
    /// recent events emitted before the subscription and all later live events.
    pub fn subscribe_event_msgs(&self, thread_id: &str) -> AgentEventMsgSubscription {
        self.subscribe(thread_id, None)
    }

    /// [`Self::subscribe_event_msgs`] with a watermark: only events with an
    /// envelope id STRICTLY greater than `since` are replayed (typically the
    /// `last_event_id` of a `ThreadLiveSnapshot` taken just before, so the
    /// snapshot + replay pair covers every event exactly once).
    pub fn subscribe_event_msgs_since(
        &self,
        thread_id: &str,
        since: u64,
    ) -> AgentEventMsgSubscription {
        self.subscribe(thread_id, Some(since))
    }

    /// Registers a receiver on the thread's channel and makes sure it is the
    /// channel events are still routed to: an idle channel may be reclaimed
    /// concurrently, in which case the subscription is taken out on its
    /// replacement instead.
    fn subscribe(&self, thread_id: &str, since: Option<u64>) -> AgentEventMsgSubscription {
        loop {
            let channel = self.channel(thread_id);
            let subscription = channel.subscribe_msgs_since(since);
            if self
                .channels
                .get(thread_id)
                .is_some_and(|current| Arc::ptr_eq(&current.state, &channel.state))
            {
                return subscription;
            }
        }
    }

    /// Live catch-up snapshot for a RUNNING thread: the accumulated output of
    /// every in-flight item, plus the envelope watermark it reflects. `None`
    /// when the thread has no open items (idle or terminal). The public
    /// surface is `HarnessService::live_state` (wire type + watermark).
    pub(crate) fn live_snapshot(&self, thread_id: &str) -> Option<ThreadLiveSnapshot> {
        // A thread that has no channel has nothing in flight; polling an idle
        // thread must not allocate one.
        self.channels.get(thread_id).and_then(|channel| channel.live_snapshot())
    }

    /// Send an approval decision for a pending tool call.
    ///
    /// Resolve the approval `thread_id` has pending for `call_id` — normally
    /// the model's tool-call id, the same id the item lifecycle events use.
    /// The entry lives under both, so a resolve only ever reaches the caller's
    /// own thread: one routed to another thread finds nothing and leaves the
    /// real entry pending for a correctly-routed retry.
    ///
    /// `scope` is the user's persistence choice (run-once / workspace / always
    /// / deny); it flows back to the exec-policy engine via the returned
    /// [`ApprovalDecision`].
    ///
    /// Returns `true` if the pending approval was found and the decision was
    /// delivered; `false` if this thread has no approval pending for the call.
    pub fn approve_call(
        &self,
        thread_id: &str,
        call_id: &str,
        approved: bool,
        scope: slab_exec_policy::ApprovalScope,
    ) -> bool {
        let Some((_, pending)) = self.approvals.remove(&approval_key(thread_id, call_id)) else {
            // Distinguishable from the dead-receiver case below: the pending
            // call was already resolved, timed out (auto-reject after
            // APPROVAL_TIMEOUT_SECS), or cleared by run teardown — the client
            // is clicking a stale banner.
            warn!(
                call_id,
                resolve_thread = %thread_id,
                "approval resolve found no pending entry (already resolved, timed out, or run ended)"
            );
            return false;
        };
        let decision =
            if approved { ApprovalDecision::Approved(scope) } else { ApprovalDecision::Rejected };
        match pending.tx.send(decision) {
            Ok(()) => true,
            Err(_) => {
                // Entry existed but its waiter was dropped — the turn cancelled
                // while awaiting the decision and the `request_approval` future
                // was abandoned mid-await.
                warn!(
                    call_id,
                    resolve_thread = %thread_id,
                    "approval resolve found a pending entry whose waiter is gone (turn cancelled?)"
                );
                false
            }
        }
    }

    /// Resolve every pending approval owned by `thread_id` as Rejected and
    /// drop the map entries. Called on interrupt/shutdown teardown: the
    /// waiting `request_approval` future is cancelled by the turn loop's
    /// cancellation, so its own cleanup (timeout/decision path) never runs —
    /// without this, the oneshot entries leak in the map forever.
    ///
    /// Removal alone resolves any still-listening receiver: dropping the
    /// oneshot sender surfaces as `RecvError` in `request_approval`, whose
    /// `Ok(Err(_))` arm rejects the call. Returns the number of entries
    /// cleared.
    pub fn clear_pending_approvals(&self, thread_id: &str) -> usize {
        let mut cleared = 0usize;
        self.approvals.retain(|_key, pending| {
            let keep = pending.thread_id != thread_id;
            if !keep {
                cleared += 1;
            }
            keep
        });
        // A request broadcast just before the turn was cancelled has no
        // registration to carry it away.
        self.requests.retain(|key, _| !key.starts_with(&approval_key(thread_id, "")));
        if cleared > 0 {
            debug!(
                thread_id,
                cleared,
                "cleared pending approvals on teardown (dropped senders reject their waiters)"
            );
        }
        cleared
    }

    /// The approval and questionnaire requests `thread_id` is still waiting
    /// for, approvals first and each group oldest first: the notifications as
    /// they were emitted, with the thread's real id. A connection resuming the
    /// thread sends the ones its replay does not carry (see
    /// [`Self::clear_pending_approvals`] for when entries leave).
    pub fn pending_requests(&self, thread_id: &str) -> Vec<EventMsg> {
        /// One map's requests for the thread, oldest registration first.
        fn waiting(
            entries: impl IntoIterator<Item = (String, u64, Option<EventMsg>)>,
            thread_id: &str,
        ) -> Vec<EventMsg> {
            let mut requests: Vec<(u64, EventMsg)> = entries
                .into_iter()
                .filter(|(owner, _, _)| owner == thread_id)
                .filter_map(|(_, registration, request)| {
                    request.map(|request| (registration, request))
                })
                .collect();
            requests.sort_by_key(|(registration, _)| *registration);
            requests.into_iter().map(|(_, request)| request).collect()
        }

        let approvals = self.approvals.iter().map(|entry| {
            let pending = entry.value();
            (pending.thread_id.clone(), pending.registration, pending.request.clone())
        });
        let questionnaires = self.questionnaires.iter().map(|entry| {
            let pending = entry.value();
            (pending.thread_id.clone(), pending.registration, pending.request.clone())
        });
        let mut requests = waiting(approvals, thread_id);
        requests.extend(waiting(questionnaires, thread_id));
        requests
    }

    /// Deliver the user's answers to the questionnaire `thread_id` has
    /// pending for `call_id` (the notification `item_id`). Mirrors
    /// [`Self::approve_call`]: the entry lives under the thread and the call,
    /// so a resolve routed to another thread finds nothing and leaves the real
    /// entry pending. Returns `true` when the answers were delivered.
    pub fn resolve_questionnaire(
        &self,
        thread_id: &str,
        call_id: &str,
        answers: &serde_json::Value,
    ) -> bool {
        let Some((_, pending)) = self.questionnaires.remove(&questionnaire_key(thread_id, call_id))
        else {
            warn!(
                call_id,
                resolve_thread = %thread_id,
                "questionnaire resolve found no pending entry (already resolved, timed out, or run ended)"
            );
            return false;
        };
        match pending.tx.send(answers.clone()) {
            Ok(()) => true,
            Err(_) => {
                warn!(
                    call_id,
                    resolve_thread = %thread_id,
                    "questionnaire resolve found a pending entry whose waiter is gone (turn cancelled?)"
                );
                false
            }
        }
    }

    /// Drop every pending questionnaire owned by `thread_id` (interrupt /
    /// shutdown teardown). The dropped oneshot senders surface as `RecvError`
    /// in `request_answers`, which answers with the timeout payload — though
    /// on teardown the turn's cancellation select! usually wins the race.
    /// Returns the number of entries cleared. Mirrors
    /// [`Self::clear_pending_approvals`].
    pub fn clear_pending_questionnaires(&self, thread_id: &str) -> usize {
        let mut cleared = 0usize;
        self.questionnaires.retain(|_key, pending| {
            let keep = pending.thread_id != thread_id;
            if !keep {
                cleared += 1;
            }
            keep
        });
        self.requests.retain(|key, _| !key.starts_with(&questionnaire_key(thread_id, "")));
        if cleared > 0 {
            debug!(
                thread_id,
                cleared,
                "cleared pending questionnaires on teardown (dropped senders answer timeout)"
            );
        }
        cleared
    }

    fn broadcast_msg(&self, thread_id: &str, msg: EventMsg) {
        self.channel(thread_id).send_msg(msg);
    }

    /// Broadcast an event to `thread_id`'s UI channel ONLY, bypassing the
    /// persistence routing [`AgentNotifyPort::on_event_msg`] performs. Used by
    /// the subagent bridge to re-publish RELAYED child events onto the parent
    /// channel: the child-side observer already persists them on the child's
    /// own channel, and a second copy would double-write the parent rollout.
    pub fn broadcast_event_msg(&self, thread_id: &str, msg: EventMsg) {
        self.broadcast_msg(thread_id, msg);
    }

    /// Route a persistence-grade event into the DEDICATED
    /// UNBOUNDED persistence channel. Called from `on_event_msg` IN ADDITION to
    /// the UI broadcast.
    ///
    /// Atomic w.r.t. `persistence_subscribe`: under the per-thread replay lock,
    /// if a sender is registered → `unbounded_send` (never blocks/Lags); else →
    /// buffer in the replay Vec (spawn-race window). `persistence_subscribe`
    /// drains the replay + registers the sender under the SAME lock, so no event
    /// can be lost (slip between drain + register) or duplicated (snapshot + mpsc).
    fn route_persistence(&self, thread_id: &str, msg: EventMsg) {
        let replay = self
            .persistence_replay
            .entry(thread_id.to_owned())
            .or_insert_with(|| Arc::new(Mutex::new(Vec::new())))
            .clone();
        // Hold the replay lock for the whole routing decision so this is atomic
        // w.r.t. `persistence_subscribe` (which drains + registers the sender
        // under the same lock). An event is therefore delivered EXACTLY once:
        // either buffered in the replay snapshot (pre-subscribe) or sent on the
        // mpsc (post-subscribe), never both, never neither. The unbounded send
        // never blocks, so holding the lock across it is cheap.
        let mut guard = replay.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(sender) = self.persistence_senders.get(thread_id) {
            let _ = sender.send(PersistenceMessage::Event(Box::new(msg)));
        } else {
            // Observer not yet subscribed — buffer for the spawn-race window.
            // This branch stops firing once `persistence_subscribe` registers a
            // sender, so the buffer does NOT grow unbounded for a live thread.
            guard.push(msg);
        }
    }

    /// Subscribe the rollout persistence observer to the
    /// DEDICATED UNBOUNDED persistence channel for `thread_id`.
    ///
    /// Returns (replay snapshot, mpsc receiver). The replay snapshot captures
    /// persistence-grade events emitted before this call (spawn-race window);
    /// the mpsc receiver delivers all subsequent [`PersistenceMessage`]s (events
    /// AND barrier sentinels) in FIFO order with NO `Lagged` branch possible.
    ///
    /// Atomic: the replay drain + sender registration happen under the SAME
    /// per-thread replay lock that `route_persistence` takes, so an event is
    /// delivered EXACTLY once — either in the snapshot (pre-subscribe) or on the
    /// mpsc (post-subscribe), never both, never neither.
    pub(crate) fn persistence_subscribe(
        &self,
        thread_id: &str,
    ) -> (Vec<EventMsg>, mpsc::UnboundedReceiver<PersistenceMessage>) {
        let (tx, rx) = mpsc::unbounded_channel::<PersistenceMessage>();
        let replay = self
            .persistence_replay
            .entry(thread_id.to_owned())
            .or_insert_with(|| Arc::new(Mutex::new(Vec::new())))
            .clone();
        // Hold the replay lock across drain + sender registration so routing
        // cannot slip an event between the snapshot and the sender going live.
        let snapshot = {
            let mut guard = replay.lock().unwrap_or_else(|p| p.into_inner());
            self.persistence_senders.insert(thread_id.to_owned(), tx);
            std::mem::take(&mut *guard)
        };
        (snapshot, rx)
    }

    /// The cross-turn barrier. Enqueue a FIFO sentinel AFTER
    /// every persistence event already emitted for `thread_id` and return a
    /// receiver that resolves once the observer has reached + flushed it — which
    /// (FIFO ordering of the unbounded mpsc) means EVERY prior event is durable.
    ///
    /// `fork` / `compact` / `rollback` / `restore` call this before re-reading
    /// the rollout. Deterministic (no timing/quiescence window) and zero-latency
    /// when the observer is caught up. Returns `None` if no observer is running
    /// for the thread (the on-disk rollout is authoritative; nothing to wait for).
    pub fn persistence_barrier(&self, thread_id: &str) -> Option<oneshot::Receiver<()>> {
        let (tx, rx) = oneshot::channel();
        let sender_ref = self.persistence_senders.get(thread_id)?;
        match sender_ref.send(PersistenceMessage::Barrier(tx)) {
            Ok(()) => Some(rx),
            Err(_) => {
                // Sender closed (observer task exited) — treat as no-op: the
                // rollout holds whatever the observer already flushed.
                drop(rx);
                None
            }
        }
    }

    fn channel(&self, thread_id: &str) -> EventChannel {
        let mut created = false;
        let channel = self
            .channels
            .entry(thread_id.to_owned())
            .or_insert_with(|| {
                created = true;
                EventChannel::new()
            })
            .clone();
        // Every thread that shows up is a chance to drop what finished ones
        // left behind: nothing else revisits a thread that is done.
        if created {
            self.reclaim_idle_channels();
        }
        channel
    }

    /// Removes the channels of threads that have been idle for longer than
    /// [`IDLE_CHANNEL_GRACE`] with no subscriber left, together with their
    /// replay history.
    fn reclaim_idle_channels(&self) {
        self.channels.retain(|_, channel| !channel.is_reclaimable());
    }
}

/// A pending request is keyed by thread and call id: the call id alone is
/// the model's and may be written again by another thread.
fn approval_key(thread_id: &str, call_id: &str) -> String {
    format!("approval:{thread_id}:{call_id}")
}

fn questionnaire_key(thread_id: &str, call_id: &str) -> String {
    format!("questionnaire:{thread_id}:{call_id}")
}

/// The pending-entry key a request notification is registered under, `None`
/// for every other event.
fn pending_request_key(msg: &EventMsg) -> Option<String> {
    match msg {
        EventMsg::CommandExecutionRequestApproval(params) => {
            Some(approval_key(&params.thread_id, &params.item_id))
        }
        EventMsg::FileChangeRequestApproval(params) => {
            Some(approval_key(&params.thread_id, &params.item_id))
        }
        EventMsg::QuestionnaireRequestAnswer(params) => {
            Some(questionnaire_key(&params.thread_id, &params.item_id))
        }
        _ => None,
    }
}

/// Monotonic registration token for the questionnaire map — same role as
/// [`NEXT_APPROVAL_REGISTRATION`] (a dropped `request_answers` future removes
/// exactly its own entry even when the same call id was re-registered).
static NEXT_QUESTIONNAIRE_REGISTRATION: AtomicU64 = AtomicU64::new(1);

/// A pending questionnaire answer: the waiting thread's id (teardown
/// clearing; the map key carries it too), the oneshot back to the turn loop
/// and the request as it was emitted, for a connection that resumes the
/// thread. `None` when no request was broadcast before the registration.
struct PendingQuestionnaire {
    thread_id: String,
    tx: oneshot::Sender<serde_json::Value>,
    /// Token minted by this registration; paired with the entry guard.
    registration: u64,
    request: Option<EventMsg>,
}

/// Removes the owning [`PendingQuestionnaire`] registration when the
/// `request_answers` future is dropped mid-await — the questionnaire mirror of
/// [`PendingEntryGuard`].
struct PendingQuestionnaireGuard {
    questionnaires: Arc<DashMap<String, PendingQuestionnaire>>,
    key: String,
    registration: u64,
}

impl Drop for PendingQuestionnaireGuard {
    fn drop(&mut self) {
        self.questionnaires
            .remove_if(&self.key, |_, pending| pending.registration == self.registration);
    }
}

/// Monotonic registration token so a dropped [`request_approval`] future can
/// remove exactly its own pending entry — a re-registration under the same
/// thread and call id may own the map slot by then.
static NEXT_APPROVAL_REGISTRATION: AtomicU64 = AtomicU64::new(1);

/// A pending approval decision: the waiting thread's id (for teardown
/// clearing; the map key carries it too), the oneshot back to the turn loop
/// and the request as it was emitted, for a connection that resumes the
/// thread. `None` when no request was broadcast before the registration.
struct PendingApproval {
    thread_id: String,
    tx: oneshot::Sender<ApprovalDecision>,
    /// Token minted by this registration; paired with the entry guard.
    registration: u64,
    request: Option<EventMsg>,
}

/// Removes the owning [`PendingApproval`] registration when the
/// `request_approval` future is dropped mid-await. The turn loop awaits
/// `request_approval` inside `tokio::select!` against its cancellation token,
/// so a cancelled turn abandons the future AT the await point — without this
/// guard the entry (holding a dead oneshot sender) leaks in the map until the
/// thread's teardown clears it, and every later `approval/resolve` for that
/// call finds a dead receiver instead of a clean miss.
struct PendingEntryGuard {
    approvals: Arc<DashMap<String, PendingApproval>>,
    key: String,
    registration: u64,
}

impl Drop for PendingEntryGuard {
    fn drop(&mut self) {
        // Only remove OUR registration: a newer `request_approval` under the
        // same call id may own the entry now.
        self.approvals.remove_if(&self.key, |_, pending| pending.registration == self.registration);
    }
}

#[async_trait]
impl AgentNotifyPort for AgentEventHub {
    async fn on_status_change(&self, thread_id: &str, status: ThreadStatus) {
        debug!(thread_id, ?status, "agent status change");
    }

    async fn on_event_msg(&self, thread_id: &str, msg: &EventMsg) {
        if let Some(key) = pending_request_key(msg) {
            self.requests.insert(key, msg.clone());
        }
        // Always broadcast to the UI (unchanged).
        self.broadcast_msg(thread_id, msg.clone());
        // Route EVERY event to the dedicated unbounded
        // persistence channel so the observer never Lag-drops conversation data.
        // The observer's `EventPersistenceMode::should_persist` fallback arm
        // decides which non-structural variants (Error/Warning under Limited,
        // deltas/approvals under Extended) become `RolloutItem::EventMsg` lines
        // — exactly the previous semantics (the old observer subscribed to the
        // full broadcast and filtered by should_persist). Routing only the
        // 9 structural `is_persistence_grade` variants would make that fallback
        // unreachable for Error/Warning, silently dropping them from the rollout
        // timeline under the default Limited mode. The mpsc is unbounded ⇒ the
        // UI-delta flood that motivated the dedicated channel still cannot Lag-drop the structural
        // conversation events (the no-Lag guarantee is pinned by Test C).
        self.route_persistence(thread_id, msg.clone());
    }
}

/// Notify port that fans out status changes and event messages to a list of
/// [`AgentNotifyPort`]s. Used to wire additional observers (e.g. the
/// response-persistence observer) alongside [`AgentEventHub`].
#[derive(Default)]
pub struct CompositeNotifyPort {
    inner: Vec<Arc<dyn AgentNotifyPort>>,
}

impl CompositeNotifyPort {
    pub fn new(inner: Vec<Arc<dyn AgentNotifyPort>>) -> Self {
        Self { inner }
    }
}

#[async_trait]
impl AgentNotifyPort for CompositeNotifyPort {
    async fn on_status_change(&self, thread_id: &str, status: ThreadStatus) {
        for port in &self.inner {
            port.on_status_change(thread_id, status).await;
        }
    }

    async fn on_event_msg(&self, thread_id: &str, msg: &EventMsg) {
        for port in &self.inner {
            port.on_event_msg(thread_id, msg).await;
        }
    }
}

#[async_trait]
impl ApprovalPort for AgentEventHub {
    async fn request_approval(
        &self,
        thread_id: &str,
        call_id: &str,
        _tool_name: &str,
        _descriptor: &slab_exec_policy::OperationDescriptor,
        _risk: Option<ToolRiskAssessment>,
    ) -> ApprovalDecision {
        let (tx, rx) = oneshot::channel();
        let key = approval_key(thread_id, call_id);
        let registration = NEXT_APPROVAL_REGISTRATION.fetch_add(1, Ordering::Relaxed);
        let request = self.requests.remove(&key).map(|(_, request)| request);
        self.approvals.insert(
            key.clone(),
            PendingApproval { thread_id: thread_id.to_owned(), tx, registration, request },
        );
        // Owns the entry's cleanup on EVERY exit path — decision delivered,
        // timeout, and drop-mid-await (turn cancelled at the select! boundary).
        let _guard = PendingEntryGuard { approvals: self.approvals.clone(), key, registration };

        // Wait for an operator decision, but auto-reject after the timeout so
        // the agent turn is never permanently blocked.
        let decision =
            tokio::time::timeout(std::time::Duration::from_secs(APPROVAL_TIMEOUT_SECS), rx).await;

        match decision {
            Ok(Ok(d)) => d,
            Ok(Err(_)) => {
                warn!(
                    call_id,
                    thread_id, "approval channel closed without a decision; auto-rejecting"
                );
                ApprovalDecision::Rejected
            }
            Err(_elapsed) => {
                warn!(
                    call_id,
                    thread_id,
                    "approval request timed out after {APPROVAL_TIMEOUT_SECS}s; auto-rejecting"
                );
                ApprovalDecision::Rejected
            }
        }
    }
}

#[async_trait]
impl QuestionnairePort for AgentEventHub {
    async fn request_answers(
        &self,
        thread_id: &str,
        call_id: &str,
        _snapshot: serde_json::Value,
    ) -> serde_json::Value {
        let (tx, rx) = oneshot::channel();
        let key = questionnaire_key(thread_id, call_id);
        let registration = NEXT_QUESTIONNAIRE_REGISTRATION.fetch_add(1, Ordering::Relaxed);
        let request = self.requests.remove(&key).map(|(_, request)| request);
        self.questionnaires.insert(
            key.clone(),
            PendingQuestionnaire { thread_id: thread_id.to_owned(), tx, registration, request },
        );
        // Owns the entry's cleanup on EVERY exit path — answers delivered,
        // timeout, and drop-mid-await (turn cancelled at the select! boundary).
        let _guard = PendingQuestionnaireGuard {
            questionnaires: self.questionnaires.clone(),
            key,
            registration,
        };

        // A timeout is NOT an error here (unlike approvals): the model reads
        // the payload's status/message and proceeds with its own judgment.
        match tokio::time::timeout(std::time::Duration::from_secs(QUESTIONNAIRE_TIMEOUT_SECS), rx)
            .await
        {
            Ok(Ok(answers)) => answers,
            Ok(Err(_)) => {
                warn!(
                    call_id,
                    thread_id,
                    "questionnaire channel closed without answers; returning timeout payload"
                );
                slab_agent::questionnaire_timeout_payload()
            }
            Err(_elapsed) => {
                warn!(
                    call_id,
                    thread_id,
                    "questionnaire request timed out after {QUESTIONNAIRE_TIMEOUT_SECS}s"
                );
                slab_agent::questionnaire_timeout_payload()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{AgentEventHub, is_persistence_grade};
    use slab_agent::protocol::{EventMsg, ItemCompletedParams, Turn, TurnStartedParams};
    use tokio::sync::{broadcast, oneshot};

    #[test]
    fn subscribe_event_msgs_replays_messages_emitted_before_subscription() {
        let adapter = AgentEventHub::new();
        adapter.broadcast_msg(
            "thread-1",
            EventMsg::AgentMessageDelta(slab_agent::protocol::AgentMessageDeltaParams {
                thread_id: "thread-1".to_owned(),
                turn_id: "0".to_owned(),
                item_id: "item-1".to_owned(),
                delta: "done".into(),
            }),
        );

        let subscription = adapter.subscribe_event_msgs("thread-1");

        assert_eq!(subscription.replay.len(), 1);
        assert!(matches!(
            &subscription.replay[0].msg,
            EventMsg::AgentMessageDelta(params) if params.delta == "done"
        ));
    }

    fn text_delta(thread: &str, turn: &str, item: &str, delta: &str) -> EventMsg {
        EventMsg::AgentMessageDelta(slab_agent::protocol::AgentMessageDeltaParams {
            thread_id: thread.to_owned(),
            turn_id: turn.to_owned(),
            item_id: item.to_owned(),
            delta: delta.to_owned(),
        })
    }

    // Live accumulation: deltas accumulate per item, ItemCompleted removes the
    // entry, turn-terminal events clear every in-flight item.
    #[test]
    fn live_snapshot_accumulates_and_clears_with_item_lifecycle() {
        let hub = AgentEventHub::new();
        hub.broadcast_msg("t-live", text_delta("t-live", "0", "a1", "Hello "));
        hub.broadcast_msg("t-live", text_delta("t-live", "0", "a1", "world"));
        hub.broadcast_msg(
            "t-live",
            EventMsg::ItemCompleted(ItemCompletedParams {
                item: slab_agent::protocol::TurnItem::AgentMessage {
                    id: "a1".to_owned(),
                    text: "Hello world".to_owned(),
                },
                thread_id: "t-live".to_owned(),
                turn_id: "0".to_owned(),
            }),
        );
        // Completed item gone; a still-open item survives.
        hub.broadcast_msg("t-live", text_delta("t-live", "0", "r1", "thinking"));

        let snapshot = hub.live_snapshot("t-live").expect("open item present");
        assert_eq!(snapshot.turn_id, "0");
        assert_eq!(snapshot.items.len(), 1);
        assert_eq!(snapshot.items[0].item_id, "r1");
        assert_eq!(snapshot.items[0].text, "thinking");
        assert!(matches!(snapshot.items[0].kind, super::LiveItemKind::AgentMessage));

        // Turn terminal clears everything → idle thread has no snapshot.
        hub.broadcast_msg(
            "t-live",
            EventMsg::TurnCompleted(slab_agent::protocol::TurnCompletedParams {
                thread_id: "t-live".to_owned(),
                turn: Turn::default(),
                usage: None,
                reason: None,
            }),
        );
        assert!(hub.live_snapshot("t-live").is_none());
    }

    // Watermark: `subscribe_event_msgs_since(last_event_id)` replays only the
    // events after the snapshot — the snapshot + replay pair covers every
    // event exactly once.
    #[test]
    fn subscribe_since_watermark_replays_only_post_snapshot_events() {
        let hub = AgentEventHub::new();
        hub.broadcast_msg("t-wm", text_delta("t-wm", "0", "a1", "one"));
        let snapshot = hub.live_snapshot("t-wm").expect("snapshot with watermark");

        // Events between snapshot and subscription land in the since-replay.
        hub.broadcast_msg("t-wm", text_delta("t-wm", "0", "a1", " two"));
        hub.broadcast_msg("t-wm", text_delta("t-wm", "0", "a1", " three"));
        let subscription = hub.subscribe_event_msgs_since("t-wm", snapshot.last_event_id);

        let replay_text: String = subscription
            .replay
            .iter()
            .filter_map(|envelope| match &envelope.msg {
                EventMsg::AgentMessageDelta(p) => Some(p.delta.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(replay_text, " two three");
    }

    // Atomicity: concurrent senders racing a snapshot + since-subscribe cannot
    // lose or duplicate an event — every delta is in the snapshot OR the
    // replay OR the live receiver, never zero or two of them.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn live_snapshot_and_since_subscribe_cover_exactly_once_under_racing_writers() {
        let hub = Arc::new(AgentEventHub::new());
        const WRITERS: usize = 4;
        const PER_WRITER: usize = 60;

        let writers = (0..WRITERS)
            .map(|w| {
                let hub = Arc::clone(&hub);
                tokio::spawn(async move {
                    for i in 0..PER_WRITER {
                        hub.broadcast_msg(
                            "t-race",
                            text_delta("t-race", "0", "a1", &format!("w{w}i{i};")),
                        );
                        if i % 50 == 0 {
                            tokio::task::yield_now().await;
                        }
                    }
                })
            })
            .collect::<Vec<_>>();
        // Interleave a snapshot + subscribe mid-stream (both take the channel
        // lock, so the boundary is exact). Poll until the writers have made
        // progress so the snapshot is guaranteed non-empty.
        let snapshot = loop {
            if let Some(snapshot) = hub.live_snapshot("t-race") {
                break snapshot;
            }
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        };
        let mut subscription = hub.subscribe_event_msgs_since("t-race", snapshot.last_event_id);
        let mut replay_text = String::new();
        for envelope in &subscription.replay {
            if let EventMsg::AgentMessageDelta(p) = &envelope.msg {
                replay_text.push_str(&p.delta);
            }
        }
        // Drain the live receiver CONCURRENTLY with the writers, as the real
        // fan-out does. WRITERS * PER_WRITER (240) deliberately stays below
        // the broadcast capacity (256) and the msg_history cap, so neither a
        // late-polled drainer nor a deschedule between snapshot and subscribe
        // can surface as Lagged or history eviction — the count assertion
        // below then fails only on a real atomicity bug.
        let (done_tx, mut done_rx) = oneshot::channel::<()>();
        let drainer = {
            let mut receiver =
                std::mem::replace(&mut subscription.receiver, broadcast::channel(1).1);
            tokio::spawn(async move {
                let mut received = String::new();
                loop {
                    tokio::select! {
                        done = &mut done_rx => {
                            let _ = done;
                            break;
                        }
                        event = receiver.recv() => match event {
                            Ok(envelope) => {
                                if let EventMsg::AgentMessageDelta(p) = &envelope.msg {
                                    received.push_str(&p.delta);
                                }
                            }
                            Err(broadcast::error::RecvError::Closed) => break,
                            Err(broadcast::error::RecvError::Lagged(skipped)) => panic!(
                                "live receiver lagged ({skipped} events): the drainer must keep up"
                            ),
                        }
                    }
                }
                // Drain events raced between the done signal and the break.
                while let Ok(envelope) = receiver.try_recv() {
                    if let EventMsg::AgentMessageDelta(p) = &envelope.msg {
                        received.push_str(&p.delta);
                    }
                }
                received
            })
        };
        for writer in writers {
            writer.await.expect("writer finished");
        }
        done_tx.send(()).expect("drainer still alive");
        let received_text = drainer.await.expect("drainer finished");

        // Count occurrences of every delta across snapshot + replay + receiver.
        let mut covered = String::new();
        covered.push_str(&snapshot.items[0].text);
        covered.push_str(&replay_text);
        covered.push_str(&received_text);

        for w in 0..WRITERS {
            for i in 0..PER_WRITER {
                let needle = format!("w{w}i{i};");
                let count = covered.matches(&needle).count();
                assert_eq!(count, 1, "delta {needle} covered {count} times (want exactly 1)");
            }
        }
    }

    // Test C (P4) — the no-Lag guarantee for the DEDICATED UNBOUNDED persistence
    // channel.
    //
    // Push 10 000 persistence-grade events WITHOUT draining the receiver (so they
    // all buffer), then drain and assert every one arrives. The unbounded mpsc
    // can never `Lagged`-drop, so this passes.
    //
    // Mutation that MUST fail: revert routing to the bounded UI broadcast
    // (`CHANNEL_CAPACITY = 256`). The first 10 000 events overflow the 256-slot
    // broadcast; `recv()` returns `Lagged(9744)` and only the last 256 envelopes
    // are recoverable → the count assertion fails (256, not 10 000). This is the
    // exact false-green hole the unbounded channel closes (a flood of items
    // between a `MessageAppended` and its `ItemCompleted` would silently drop
    // the user message under the old broadcast).
    #[tokio::test]
    async fn persistence_channel_delivers_all_events_under_flood_no_lag() {
        let hub = AgentEventHub::new();
        // Subscribe the observer FIRST so events route to the mpsc (not the
        // spawn-race replay buffer). The replay path is covered separately.
        let (_snapshot, mut rx) = hub.persistence_subscribe("t-flood");

        let make_event = |i: u32| {
            EventMsg::ItemCompleted(ItemCompletedParams {
                item: slab_agent::protocol::TurnItem::AgentMessage {
                    id: format!("m{i}"),
                    text: format!("t{i}"),
                },
                thread_id: "t-flood".to_owned(),
                turn_id: "0".to_owned(),
            })
        };
        // Sanity: the chosen event IS persistence-grade (else routing skips it
        // and the test would pass for the wrong reason — a true false-green).
        assert!(is_persistence_grade(&make_event(0)));

        const N: u32 = 10_000;
        for i in 0..N {
            // Route directly (synchronous; on_event_msg would also work but
            // route_persistence isolates the persistence path from the UI
            // broadcast for this test).
            hub.route_persistence("t-flood", make_event(i));
        }

        // Drain — every event must arrive (the unbounded mpsc never drops). The
        // hub holds its sender for life, so recv() would block forever after the
        // last event; break once we have them all instead of waiting for close.
        let mut received = 0u32;
        while received < N {
            let _msg = tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv())
                .await
                .expect("timed out waiting for a persistence event")
                .expect("persistence channel closed before all events arrived");
            // PersistenceMessage::Event (the only variant route_persistence sends).
            assert!(
                matches!(_msg, super::PersistenceMessage::Event(_)),
                "expected an Event on the persistence channel"
            );
            received += 1;
        }
        assert_eq!(received, N, "unbounded persistence channel must deliver all {N} events");
    }

    // Spawn-race replay: persistence-grade events emitted BEFORE the observer
    // subscribes must be delivered via the replay snapshot (not lost). This is
    // the second half of the no-loss guarantee — covers the window between
    // thread creation and `ensure_rollout_persistence`.
    #[tokio::test]
    async fn persistence_replay_captures_events_before_subscribe() {
        let hub = AgentEventHub::new();
        let make_event = |i: u32| {
            EventMsg::TurnStarted(TurnStartedParams {
                thread_id: "t-race".to_owned(),
                turn: Turn { id: i.to_string(), ..Default::default() },
            })
        };
        // Emit 3 events BEFORE subscribing (no sender registered → buffered).
        for i in 0..3 {
            hub.route_persistence("t-race", make_event(i));
        }
        // Subscribe — drains the replay snapshot.
        let (snapshot, mut rx) = hub.persistence_subscribe("t-race");
        assert_eq!(snapshot.len(), 3, "spawn-race replay captured all 3 pre-subscribe events");
        // Emit one more AFTER subscribe → arrives on the mpsc.
        hub.route_persistence("t-race", make_event(3));
        let live = rx.recv().await.expect("post-subscribe event on mpsc");
        let is_turn_3 = match live {
            super::PersistenceMessage::Event(boxed) => {
                matches!(&*boxed, EventMsg::TurnStarted(p) if p.turn.id == "3")
            }
            _ => false,
        };
        assert!(is_turn_3, "expected the live turn-3 event on the mpsc");
    }

    // ── pending-approval ownership + teardown clearing ──────────────────────

    use slab_agent::ApprovalPort as _;

    fn approval_descriptor() -> slab_exec_policy::OperationDescriptor {
        slab_exec_policy::OperationDescriptor::read_only("test_tool".to_owned())
    }

    #[tokio::test]
    async fn approve_call_refuses_cross_thread_delivery_and_keeps_entry() {
        let hub = AgentEventHub::new();
        let waiter = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-owner", "call-x", "test_tool", &descriptor, None).await
            })
        };
        // Let the waiter register its pending entry.
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        // Wrong thread → refused, and the entry survives for a correct retry.
        assert!(!hub.approve_call(
            "t-other",
            "call-x",
            true,
            slab_exec_policy::ApprovalScope::RunOnce
        ));
        assert!(hub.approve_call(
            "t-owner",
            "call-x",
            true,
            slab_exec_policy::ApprovalScope::RunOnce
        ));
        let decision = tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
            .await
            .expect("waiter resolved")
            .expect("waiter task ok");
        assert!(matches!(decision, slab_agent::port::ApprovalDecision::Approved(_)));
    }

    #[tokio::test]
    async fn clear_pending_approvals_scopes_by_thread_and_rejects_waiters() {
        let hub = AgentEventHub::new();
        let waiter_a = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-clear", "call-a", "test_tool", &descriptor, None).await
            })
        };
        let waiter_b = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-keep", "call-b", "test_tool", &descriptor, None).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        // Teardown clearing removes ONLY the thread's entries; the dropped
        // sender resolves the still-listening waiter as Rejected.
        assert_eq!(hub.clear_pending_approvals("t-clear"), 1);
        let decision_a = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_a)
            .await
            .expect("cleared waiter resolved promptly")
            .expect("waiter task ok");
        assert!(matches!(decision_a, slab_agent::port::ApprovalDecision::Rejected));

        // The other thread's approval is untouched and resolvable.
        assert!(hub.approve_call(
            "t-keep",
            "call-b",
            false,
            slab_exec_policy::ApprovalScope::RunOnce
        ));
        let decision_b = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_b)
            .await
            .expect("kept waiter resolved")
            .expect("waiter task ok");
        assert!(matches!(decision_b, slab_agent::port::ApprovalDecision::Rejected));
    }

    // A `request_approval` future dropped mid-await (the turn loop's select!
    // cancellation) must remove its own entry — otherwise the entry leaks with
    // a dead sender and every later resolve reports a dead receiver.
    #[tokio::test]
    async fn cancelled_request_approval_removes_its_pending_entry() {
        let hub = AgentEventHub::new();
        let waiter = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-drop", "call-drop", "test_tool", &descriptor, None).await
            })
        };
        // Let the waiter register its pending entry.
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert!(hub.approvals.contains_key("approval:t-drop:call-drop"));

        // Aborting the task drops the future at its await point — the same
        // shape as the turn loop abandoning the request on cancellation.
        waiter.abort();
        let _ = waiter.await;

        assert!(
            !hub.approvals.contains_key("approval:t-drop:call-drop"),
            "dropped request must remove its own pending entry"
        );
        // Resolving now reports the clean no-pending miss (not a dead receiver).
        assert!(!hub.approve_call(
            "t-drop",
            "call-drop",
            true,
            slab_exec_policy::ApprovalScope::RunOnce
        ));
    }

    // The drop-cleanup must be registration-scoped: abandoning an OLD
    // registration may not remove a NEWER entry registered under the same
    // call id (provider tool-call id reuse).
    #[tokio::test]
    async fn dropped_stale_registration_keeps_a_newer_entry_under_the_same_call() {
        let hub = AgentEventHub::new();
        let first = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-dup", "call-dup", "test_tool", &descriptor, None).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        let first_registration =
            hub.approvals.get("approval:t-dup:call-dup").expect("first entry present").registration;

        // A second registration under the same call id replaces the first.
        let second = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-dup", "call-dup", "test_tool", &descriptor, None).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert_ne!(
            hub.approvals
                .get("approval:t-dup:call-dup")
                .expect("second entry present")
                .registration,
            first_registration,
            "second registration must have replaced the first"
        );

        // Abandon the FIRST waiter — its guard must leave the second entry alone.
        first.abort();
        let _ = first.await;
        assert!(hub.approvals.contains_key("approval:t-dup:call-dup"));

        // The second waiter is still resolvable.
        assert!(hub.approve_call(
            "t-dup",
            "call-dup",
            true,
            slab_exec_policy::ApprovalScope::RunOnce
        ));
        let decision = tokio::time::timeout(std::time::Duration::from_secs(1), second)
            .await
            .expect("second waiter resolved")
            .expect("waiter task ok");
        assert!(matches!(decision, slab_agent::port::ApprovalDecision::Approved(_)));
    }

    // RUN-01: two threads that ask under the same call id (a model reusing its
    // ids) must each keep an approval of their own.
    #[tokio::test]
    async fn same_call_id_in_two_threads_keeps_both_approvals_pending() {
        let hub = AgentEventHub::new();
        let waiter_a = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-a", "call-1", "test_tool", &descriptor, None).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        let waiter_b = {
            let hub = hub.clone();
            let descriptor = approval_descriptor();
            tokio::spawn(async move {
                hub.request_approval("t-b", "call-1", "test_tool", &descriptor, None).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        assert!(hub.approve_call("t-b", "call-1", false, slab_exec_policy::ApprovalScope::RunOnce));
        let decision_b = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_b)
            .await
            .expect("B's waiter resolved")
            .expect("B's waiter task ok");
        assert!(matches!(decision_b, slab_agent::port::ApprovalDecision::Rejected));

        assert!(
            hub.approve_call("t-a", "call-1", true, slab_exec_policy::ApprovalScope::RunOnce),
            "A's approval is still pending"
        );
        let decision_a = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_a)
            .await
            .expect("A's waiter resolved")
            .expect("A's waiter task ok");
        assert!(matches!(decision_a, slab_agent::port::ApprovalDecision::Approved(_)));
    }

    fn request_notification(thread: &str, item: &str) -> EventMsg {
        use slab_agent::protocol::CommandExecutionRequestApprovalParams;
        EventMsg::CommandExecutionRequestApproval(CommandExecutionRequestApprovalParams {
            thread_id: thread.to_owned(),
            turn_id: "0".to_owned(),
            item_id: item.to_owned(),
            command: format!("sleep {item}"),
            cwd: String::new(),
            reason: None,
            category: None,
            allowed_scopes: Vec::new(),
            plan_snapshot: None,
        })
    }

    fn listed_item_ids(hub: &AgentEventHub, thread: &str) -> Vec<String> {
        hub.pending_requests(thread)
            .iter()
            .filter_map(super::pending_request_key)
            .map(|key| key.rsplit(':').next().unwrap_or_default().to_owned())
            .collect()
    }

    // MB-02: the hub keeps the request a thread is waiting for, so a resumed
    // connection can be told about it again.
    #[tokio::test]
    async fn pending_requests_lists_what_a_thread_is_still_waiting_for() {
        use slab_agent::port::AgentNotifyPort as _;

        let hub = AgentEventHub::new();
        assert!(hub.pending_requests("t-a").is_empty());

        let mut waiters = Vec::new();
        for (thread, item) in [("t-a", "call-1"), ("t-a", "call-2"), ("t-b", "call-1")] {
            hub.on_event_msg(thread, &request_notification(thread, item)).await;
            let waiter = {
                let hub = hub.clone();
                let thread = thread.to_owned();
                let item = item.to_owned();
                let descriptor = approval_descriptor();
                tokio::spawn(async move {
                    hub.request_approval(&thread, &item, "test_tool", &descriptor, None).await
                })
            };
            waiters.push((thread, item, waiter));
        }
        hub.on_event_msg(
            "t-a",
            &EventMsg::QuestionnaireRequestAnswer(
                slab_agent::protocol::QuestionnaireRequestAnswerParams {
                    thread_id: "t-a".to_owned(),
                    turn_id: "0".to_owned(),
                    item_id: "q-1".to_owned(),
                    question: "Which DB?".to_owned(),
                    choices: Vec::new(),
                    allow_multiple: false,
                    allow_custom_input: false,
                    required: false,
                },
            ),
        )
        .await;
        let questionnaire = {
            let hub = hub.clone();
            tokio::spawn(async move {
                hub.request_answers("t-a", "q-1", questionnaire_snapshot()).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        // The thread's own requests, oldest first; another thread's request
        // under the same call id stays out.
        assert_eq!(listed_item_ids(&hub, "t-a"), vec!["call-1", "call-2", "q-1"]);
        assert_eq!(listed_item_ids(&hub, "t-b"), vec!["call-1"]);
        assert!(hub.pending_requests("t-none").is_empty());
        let EventMsg::CommandExecutionRequestApproval(first) = &hub.pending_requests("t-a")[0]
        else {
            panic!("the request is listed as it was emitted");
        };
        assert_eq!(first.command, "sleep call-1");

        // Resolving, then clearing, takes the requests off the list.
        assert!(hub.approve_call("t-a", "call-1", false, slab_exec_policy::ApprovalScope::RunOnce));
        assert_eq!(listed_item_ids(&hub, "t-a"), vec!["call-2", "q-1"]);
        assert_eq!(hub.clear_pending_approvals("t-a"), 1);
        assert_eq!(hub.clear_pending_questionnaires("t-a"), 1);
        assert!(hub.pending_requests("t-a").is_empty());
        assert_eq!(listed_item_ids(&hub, "t-b"), vec!["call-1"]);
        assert!(hub.approve_call("t-b", "call-1", true, slab_exec_policy::ApprovalScope::RunOnce));

        for (_, _, waiter) in waiters.drain(..) {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
                .await
                .expect("waiter settled")
                .expect("waiter task ok");
        }
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), questionnaire)
            .await
            .expect("questionnaire waiter settled");
    }

    // A request broadcast without a following registration must not linger:
    // the thread's teardown drops it.
    #[tokio::test]
    async fn clearing_a_thread_drops_a_request_nobody_registered() {
        use slab_agent::port::AgentNotifyPort as _;

        let hub = AgentEventHub::new();
        hub.on_event_msg("t-a", &request_notification("t-a", "call-1")).await;
        assert!(hub.requests.contains_key("approval:t-a:call-1"));

        assert_eq!(hub.clear_pending_approvals("t-a"), 0);

        assert!(!hub.requests.contains_key("approval:t-a:call-1"));
    }

    // ── pending-questionnaire ownership + teardown clearing ────────────────

    use slab_agent::QuestionnairePort as _;

    fn questionnaire_snapshot() -> serde_json::Value {
        serde_json::json!({
            "question": "Which DB?",
            "choices": [{ "label": "SQLite", "value": "SQLite" }],
            "allow_multiple": false,
            "allow_custom_input": false,
            "required": false
        })
    }

    #[tokio::test]
    async fn resolve_questionnaire_delivers_answers_and_refuses_cross_thread() {
        let hub = AgentEventHub::new();
        let waiter = {
            let hub = hub.clone();
            let snapshot = questionnaire_snapshot();
            tokio::spawn(async move { hub.request_answers("t-owner", "q-1", snapshot).await })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        // Wrong thread → refused, entry survives for a correct retry.
        assert!(!hub.resolve_questionnaire(
            "t-other",
            "q-1",
            &serde_json::json!({"status": "answered", "selected": ["hax"]})
        ));
        let answers = serde_json::json!({
            "status": "answered",
            "selected": ["SQLite"],
            "custom": null,
        });
        assert!(hub.resolve_questionnaire("t-owner", "q-1", &answers));
        let received = tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
            .await
            .expect("waiter resolved")
            .expect("waiter task ok");
        assert_eq!(received["status"], "answered");
        assert_eq!(received["selected"][0], "SQLite");

        // A second resolve for the same call is a clean miss (already resolved).
        assert!(!hub.resolve_questionnaire("t-owner", "q-1", &answers));
    }

    #[tokio::test]
    async fn clear_pending_questionnaires_scopes_by_thread_and_answers_timeout() {
        let hub = AgentEventHub::new();
        let waiter_a = {
            let hub = hub.clone();
            let snapshot = questionnaire_snapshot();
            tokio::spawn(async move { hub.request_answers("t-clear", "q-a", snapshot).await })
        };
        let waiter_b = {
            let hub = hub.clone();
            let snapshot = questionnaire_snapshot();
            tokio::spawn(async move { hub.request_answers("t-keep", "q-b", snapshot).await })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        // Teardown clearing removes ONLY the thread's entry; the dropped sender
        // resolves the still-listening waiter with the timeout payload.
        assert_eq!(hub.clear_pending_questionnaires("t-clear"), 1);
        let answered_a = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_a)
            .await
            .expect("cleared waiter resolved promptly")
            .expect("waiter task ok");
        assert_eq!(answered_a["status"], "timeout");
        assert_eq!(
            answered_a["message"],
            "user did not answer within 300s; proceed with your best judgment"
        );

        // The other thread's questionnaire is untouched and resolvable.
        assert!(hub.resolve_questionnaire(
            "t-keep",
            "q-b",
            &serde_json::json!({"status": "answered", "selected": [], "custom": "postgres"}),
        ));
        let answered_b = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_b)
            .await
            .expect("kept waiter resolved")
            .expect("waiter task ok");
        assert_eq!(answered_b["status"], "answered");
        assert_eq!(answered_b["custom"], "postgres");
    }

    #[tokio::test]
    async fn same_call_id_in_two_threads_keeps_both_questionnaires_pending() {
        let hub = AgentEventHub::new();
        let waiter_a = {
            let hub = hub.clone();
            let snapshot = questionnaire_snapshot();
            tokio::spawn(async move { hub.request_answers("t-a", "q-1", snapshot).await })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        let waiter_b = {
            let hub = hub.clone();
            let snapshot = questionnaire_snapshot();
            tokio::spawn(async move { hub.request_answers("t-b", "q-1", snapshot).await })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        let for_b = serde_json::json!({ "status": "answered", "custom": "for b" });
        assert!(hub.resolve_questionnaire("t-b", "q-1", &for_b));
        let received_b = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_b)
            .await
            .expect("B's waiter answered")
            .expect("B's waiter task ok");
        assert_eq!(received_b["custom"], "for b");

        let for_a = serde_json::json!({ "status": "answered", "custom": "for a" });
        assert!(
            hub.resolve_questionnaire("t-a", "q-1", &for_a),
            "A's questionnaire is still pending"
        );
        let received_a = tokio::time::timeout(std::time::Duration::from_secs(1), waiter_a)
            .await
            .expect("A's waiter answered")
            .expect("A's waiter task ok");
        assert_eq!(received_a["custom"], "for a");
    }

    // A `request_answers` future dropped mid-await must remove its own entry —
    // the questionnaire mirror of the approval drop-guard contract.
    #[tokio::test]
    async fn cancelled_request_answers_removes_its_pending_entry() {
        let hub = AgentEventHub::new();
        let waiter = {
            let hub = hub.clone();
            let snapshot = questionnaire_snapshot();
            tokio::spawn(async move { hub.request_answers("t-drop", "q-drop", snapshot).await })
        };
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert!(hub.questionnaires.contains_key("questionnaire:t-drop:q-drop"));

        waiter.abort();
        let _ = waiter.await;

        assert!(
            !hub.questionnaires.contains_key("questionnaire:t-drop:q-drop"),
            "dropped request must remove its own pending entry"
        );
        assert!(!hub.resolve_questionnaire(
            "t-drop",
            "q-drop",
            &serde_json::json!({"status": "answered", "selected": []})
        ));
    }

    fn turn_ended(thread: &str) -> EventMsg {
        EventMsg::TurnCompleted(slab_agent::protocol::TurnCompletedParams {
            thread_id: thread.to_owned(),
            turn: Turn::default(),
            usage: None,
            reason: None,
        })
    }

    // A finished thread nobody listens to must not keep its replay history
    // forever: every subagent is a new thread, so a long session would grow
    // without bound.
    #[tokio::test(start_paused = true)]
    async fn idle_channels_without_listeners_are_reclaimed() {
        let hub = AgentEventHub::new();
        for index in 0..32 {
            let thread = format!("child-{index}");
            // A relay subscribes, the child runs and finishes, the relay goes away.
            let relay = hub.subscribe_event_msgs(&thread);
            hub.broadcast_msg(&thread, text_delta(&thread, "0", "a1", "output"));
            hub.broadcast_msg(&thread, turn_ended(&thread));
            drop(relay);
        }

        // A thread that only just finished may still be resumed.
        hub.broadcast_msg("child-late", turn_ended("child-late"));
        assert_eq!(hub.channels.len(), 33);

        tokio::time::advance(std::time::Duration::from_secs(600)).await;
        // The next thread that shows up sweeps the expired ones.
        hub.broadcast_msg("child-new", turn_ended("child-new"));

        assert_eq!(hub.channels.len(), 1, "only the thread that just arrived keeps a channel");

        // A reclaimed thread simply gets a new channel when it comes back.
        let mut revived = hub.subscribe_event_msgs("child-0");
        hub.broadcast_msg("child-0", text_delta("child-0", "1", "a1", "again"));
        let envelope = revived.receiver.recv().await.expect("the revived thread");
        assert!(
            matches!(envelope.msg, EventMsg::AgentMessageDelta(ref params) if params.delta == "again"),
            "events after the thread returns reach its new subscription"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_channel_with_a_live_listener_is_never_reclaimed() {
        let hub = AgentEventHub::new();
        let mut subscription = hub.subscribe_event_msgs("thread-1");
        hub.broadcast_msg("thread-1", turn_ended("thread-1"));

        tokio::time::advance(std::time::Duration::from_secs(600)).await;
        hub.broadcast_msg("thread-2", turn_ended("thread-2"));
        assert!(hub.channels.contains_key("thread-1"));

        // The listener stays attached to the channel later events are routed to.
        hub.broadcast_msg("thread-1", text_delta("thread-1", "1", "a2", "next turn"));
        // The subscription predates the `TurnCompleted`, which arrives first.
        let mut saw_next_turn = false;
        for _ in 0..4 {
            let envelope = subscription.receiver.recv().await.expect("still attached");
            if matches!(
                envelope.msg,
                EventMsg::AgentMessageDelta(ref params) if params.delta == "next turn"
            ) {
                saw_next_turn = true;
                break;
            }
        }
        assert!(saw_next_turn, "the event after the sweep must reach the listener");
    }

    #[tokio::test(start_paused = true)]
    async fn live_snapshot_of_an_unknown_thread_does_not_allocate_a_channel() {
        let hub = AgentEventHub::new();

        assert!(hub.live_snapshot("never-seen").is_none());
        assert!(hub.channels.is_empty());
    }
}
