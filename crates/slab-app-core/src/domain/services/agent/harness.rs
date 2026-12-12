//! Harness service — engine host for `/v1/agent/harness` (WS control plane).
//!
//! Drives the slab-agent turn loop and exposes thread lifecycle / control
//! operations. Holds a cheap clone of the shared `AgentCore`.

use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use slab_agent::CompactContext;
use slab_agent::CompactOutcome;
use slab_agent::config::AgentConfig;
use slab_agent::port::{
    ThreadListFilter, ThreadMessageRecord, ThreadSnapshot, TurnItemRecord, TurnStateRecord,
};
use slab_agent_rollout::{
    CompactedPayload, RolloutItem, RolloutLine, RolloutStore, read_rollout_lines,
};
use slab_types::ConversationMessage;
use slab_utils::session_snapshot::{
    build_migration_snapshot, project_id_from_root, write_session_snapshot_atomic,
};

use super::{AgentCore, RestoredAgentSession};
use crate::error::AppCoreError;
use crate::infra::agent::event_hub::AgentEventMsgSubscription;
use crate::infra::agent::rollout_store::build_session_meta;

/// Engine-side agent service: owns the turn-loop control surface consumed by
/// the harness WebSocket transport.
#[derive(Clone)]
pub struct HarnessService(AgentCore);

/// Outcome of a workspace migration preparation (B-8).
#[derive(Debug, Clone)]
pub struct WorkspaceMigrationOutcome {
    pub project_id: String,
    pub suspended_count: usize,
}

impl HarnessService {
    pub(crate) fn new(core: AgentCore) -> Self {
        Self(core)
    }

    // ----- shared-surface delegations (used by harness handlers) -------------

    /// Spawn a root agent thread. Returns the new thread ID.
    pub async fn spawn(
        &self,
        session_id: String,
        config: AgentConfig,
        messages: Vec<ConversationMessage>,
    ) -> Result<String, AppCoreError> {
        self.0.spawn(session_id, config, messages).await
    }

    /// Append user input to an existing agent thread and run the next turn.
    pub async fn send_input(&self, thread_id: &str, content: String) -> Result<(), AppCoreError> {
        self.0.send_input(thread_id, content).await
    }

    /// Append a structured user message (e.g. text + image parts for VLM turns)
    /// to an existing agent thread and run the next turn. Returns `true` when
    /// the thread was mid-run and the input was QUEUED for the next iteration
    /// boundary (steering) instead of starting a new run.
    pub async fn send_input_message(
        &self,
        thread_id: &str,
        message: ConversationMessage,
    ) -> Result<bool, AppCoreError> {
        self.0.send_input_message(thread_id, message).await
    }

    /// Subscribe to the harness-protocol (`EventMsg`) stream for a thread.
    ///
    /// Carries slab-agent's harness protocol surface (turn lifecycle / text /
    /// reasoning / tool items).
    pub fn subscribe_event_msgs(&self, thread_id: &str) -> AgentEventMsgSubscription {
        self.0.subscribe_event_msgs(thread_id)
    }

    /// [`Self::subscribe_event_msgs`] with an envelope watermark (replays only
    /// events AFTER `since`). Paired with [`Self::live_state`]: the snapshot's
    /// watermark feeds `since`, so snapshot + replay cover every event exactly
    /// once.
    pub fn subscribe_event_msgs_since(
        &self,
        thread_id: &str,
        since: u64,
    ) -> AgentEventMsgSubscription {
        self.0.subscribe_event_msgs_since(thread_id, since)
    }

    /// Resume-time live catch-up for a RUNNING thread: the wire snapshot plus
    /// the envelope watermark it reflects. The harness `thread/resume` handler
    /// returns the snapshot and starts its fan-out at the watermark.
    pub fn live_state(
        &self,
        thread_id: &str,
    ) -> Option<(slab_proto::harness::ThreadLiveState, u64)> {
        let snapshot = self.0.live_snapshot(thread_id)?;
        let watermark = snapshot.last_event_id;
        let items = snapshot
            .items
            .into_iter()
            .map(|item| slab_proto::harness::ThreadLiveItem {
                item_id: item.item_id,
                kind: match item.kind {
                    crate::infra::agent::event_hub::LiveItemKind::AgentMessage => {
                        slab_proto::harness::ThreadLiveItemKind::AgentMessage
                    }
                    crate::infra::agent::event_hub::LiveItemKind::Reasoning => {
                        slab_proto::harness::ThreadLiveItemKind::Reasoning
                    }
                    crate::infra::agent::event_hub::LiveItemKind::CommandOutput => {
                        slab_proto::harness::ThreadLiveItemKind::CommandOutput
                    }
                    crate::infra::agent::event_hub::LiveItemKind::FileChangePatch => {
                        slab_proto::harness::ThreadLiveItemKind::FileChangePatch
                    }
                },
                text: item.text,
                patch_lines: (!item.patch_lines.is_empty()).then_some(item.patch_lines),
            })
            .collect();
        Some((slab_proto::harness::ThreadLiveState { turn_id: snapshot.turn_id, items }, watermark))
    }

    /// The approval and questionnaire requests `thread_id` is still waiting
    /// for, as they were emitted. A connection resuming the thread sends the
    /// ones its event replay does not reach.
    pub fn pending_requests(&self, thread_id: &str) -> Vec<slab_agent::protocol::EventMsg> {
        self.0.events().pending_requests(thread_id)
    }

    /// `#[doc(hidden)]` test hook — the hub a running turn emits to, so tests
    /// outside this crate can stage a thread's events and pending requests the
    /// way a turn does.
    #[doc(hidden)]
    pub fn event_hub(&self) -> &Arc<crate::infra::agent::event_hub::AgentEventHub> {
        self.0.events()
    }

    /// The rollout file store (true source). Read-side access for the debug
    /// viewer endpoints: raw line inspection, session metas, file resolution.
    pub fn rollout_store(&self) -> &Arc<slab_agent_rollout::RolloutFileStore> {
        self.0.rollout()
    }

    /// Open the thread's trace bundle READ-ONLY via the rollout
    /// `SessionMeta.trace_path` link. `Ok(None)` when the thread has no
    /// rollout meta or no trace link (agent debug was off); `Err` when the
    /// linked bundle directory is missing or its manifest is unparseable.
    pub async fn trace_bundle_for(
        &self,
        thread_id: &str,
    ) -> Result<Option<slab_agent_tracing::bundle::TraceBundle>, AppCoreError> {
        let Some(meta) = self.0.rollout().read_session_meta(thread_id).await else {
            return Ok(None);
        };
        let Some(trace_path) = meta.trace_path else {
            return Ok(None);
        };
        slab_agent_tracing::bundle::TraceBundle::open_existing(&trace_path)
            .map(Some)
            .map_err(|error| AppCoreError::Internal(error.to_string()))
    }

    /// Shared compaction policy (the same `Arc` wired into the agent turn loop),
    /// exposed so the HTTP chat/responses paths can reuse it for auto-compaction.
    pub(crate) fn compact_port(&self) -> Arc<dyn slab_agent::CompactPort> {
        Arc::clone(self.0.compact())
    }

    /// Restore the latest root thread for a chat session and its persisted messages.
    pub async fn restore_session(
        &self,
        session_id: &str,
    ) -> Result<RestoredAgentSession, AppCoreError> {
        self.0.restore_session(session_id).await
    }

    /// List persisted messages for a thread in replay order.
    pub async fn list_thread_messages(
        &self,
        thread_id: &str,
    ) -> Result<Vec<ThreadMessageRecord>, AppCoreError> {
        self.0.list_thread_messages(thread_id).await
    }

    // ----- harness-specific control surface ---------------------------------

    /// Gracefully shut down a running agent thread.
    ///
    /// Pending approvals are resolved as Rejected BEFORE the control call: the
    /// cancellation drops the waiting `request_approval` futures, whose own
    /// cleanup (timeout/decision path) then never runs — without the explicit
    /// clear the oneshot entries leak in the hub's map forever.
    pub async fn shutdown(&self, thread_id: &str) -> Result<(), AppCoreError> {
        self.0.events().clear_pending_approvals(thread_id);
        self.0.events().clear_pending_questionnaires(thread_id);
        // Cascade: background subagent delegations owned by this thread die
        // with it (their kill closures only spawn the child interrupt — no
        // blocking here). Background SHELL tasks survive by design.
        let stopped = self.0.stop_subagent_tasks_for(thread_id);
        if !stopped.is_empty() {
            tracing::debug!(thread_id, count = stopped.len(), "cascade-stopped subagent tasks");
        }
        self.0.runtime().shutdown(thread_id).await.map_err(AppCoreError::from)
    }

    /// Interrupt the currently running turn while keeping the thread resumable.
    ///
    /// Pending approvals are resolved as Rejected before the cancel for the
    /// same leak reason as [`Self::shutdown`]. Background subagent
    /// delegations owned by the thread are cascade-stopped as well.
    pub async fn interrupt(&self, thread_id: &str) -> Result<(), AppCoreError> {
        self.0.events().clear_pending_approvals(thread_id);
        self.0.events().clear_pending_questionnaires(thread_id);
        let stopped = self.0.stop_subagent_tasks_for(thread_id);
        if !stopped.is_empty() {
            tracing::debug!(thread_id, count = stopped.len(), "cascade-stopped subagent tasks");
        }
        self.0.runtime().interrupt(thread_id).await.map_err(AppCoreError::from)
    }

    /// Set the per-session permission mode for a thread (flows from the harness
    /// `thread/start` / `turn/start` `permission_mode` param).
    pub async fn set_thread_mode(&self, thread_id: &str, mode: slab_exec_policy::PermissionMode) {
        self.0.runtime().control().set_thread_mode(thread_id, mode).await;
    }

    /// Configure (or clear, `model == None`) the per-thread "approve for me"
    /// reviewer model + custom policy prompt (flows from the harness
    /// `turn/start` `approval_model` / `approval_prompt` params). Re-applied
    /// every turn like the permission mode; the reviewer itself gates on the
    /// thread mode, so the config is inert outside `approve_for_me`.
    pub async fn set_thread_approval_review(
        &self,
        thread_id: &str,
        model: Option<&str>,
        prompt: Option<&str>,
    ) {
        self.0.runtime().control().set_thread_approval_review(thread_id, model, prompt).await;
    }

    /// Resolve a built-in agent definition by type (flows from the harness
    /// `turn/start` `agent_type` param). Returns `None` for an empty/unknown
    /// type, in which case the caller runs the default agent.
    pub fn resolve_agent_definition(
        &self,
        agent_type: Option<&str>,
    ) -> Option<slab_agent::AgentDefinition> {
        let agent_type = agent_type?.trim();
        if agent_type.is_empty() {
            return None;
        }
        self.0.runtime().control().agent_registry().get(agent_type)
    }

    /// Apply (or clear) a built-in agent override for the next turn on a thread
    /// (flows from the harness `turn/start` `agent_type` param). Re-applied every
    /// turn so the thread does not stick as a non-default agent after approval.
    pub async fn apply_agent_override(
        &self,
        thread_id: &str,
        def: Option<&slab_agent::AgentDefinition>,
    ) -> Result<(), AppCoreError> {
        self.0
            .runtime()
            .control()
            .apply_agent_override(thread_id, def)
            .await
            .map_err(AppCoreError::from)
    }

    /// Apply (or clear) the reasoning-effort override for the next turn on a
    /// thread (flows from the harness `turn/start` `effort` param). Re-applied
    /// every turn; `None` clears a previous override.
    pub async fn set_thread_reasoning_effort(
        &self,
        thread_id: &str,
        effort: Option<slab_types::chat::ChatReasoningEffort>,
    ) -> Result<(), AppCoreError> {
        self.0
            .runtime()
            .control()
            .set_thread_reasoning_effort(thread_id, effort)
            .await
            .map_err(AppCoreError::from)
    }

    /// Overwrite the run-iteration budget for the next turn on a thread (flows
    /// from the `agent.runtime.limits.max_turns` setting). Re-applied every
    /// turn so legacy threads carrying the old default in their persisted
    /// config are upgraded on their next user message.
    pub async fn set_thread_max_turns(
        &self,
        thread_id: &str,
        max_turns: u32,
    ) -> Result<(), AppCoreError> {
        self.0
            .runtime()
            .control()
            .set_thread_max_turns(thread_id, max_turns)
            .await
            .map_err(AppCoreError::from)
    }

    /// Apply (or clear) the per-thread workspace root for the next run on a
    /// thread (flows from the harness `turn/start` global-session fallback:
    /// the session's artifacts dir recorded in `chat_sessions.state_path`).
    /// Re-applied every turn like the other config overrides so resumes carry
    /// it and legacy threads self-heal on their next user message.
    pub async fn set_thread_workspace_root(
        &self,
        thread_id: &str,
        workspace_root: Option<std::path::PathBuf>,
    ) -> Result<(), AppCoreError> {
        self.0
            .runtime()
            .control()
            .set_thread_workspace_root(thread_id, workspace_root)
            .await
            .map_err(AppCoreError::from)
    }

    /// Send an approval decision for a pending tool-call.
    ///
    /// Both `thread_id` (from the URL path) and `call_id` must match so that
    /// approvals cannot be delivered to a different thread's pending call.
    ///
    /// Returns `true` if a pending approval with the given key was found and
    /// the decision was delivered.
    pub fn approve_call(
        &self,
        thread_id: &str,
        call_id: &str,
        approved: bool,
        scope: slab_exec_policy::ApprovalScope,
    ) -> bool {
        self.0.events().approve_call(thread_id, call_id, approved, scope)
    }

    /// Deliver the user's answers to a pending `questionnaire` call (the
    /// `questionnaire/resolve` harness request). Same ownership rules as
    /// [`Self::approve_call`]: `thread_id` and the item id must both match.
    /// Returns `true` if a pending questionnaire was found and the answers
    /// were delivered.
    pub fn resolve_questionnaire(
        &self,
        thread_id: &str,
        item_id: &str,
        answers: &serde_json::Value,
    ) -> bool {
        self.0.events().resolve_questionnaire(thread_id, item_id, answers)
    }

    /// Fork a thread: clone its persisted history (messages + turn states) into
    /// a new child thread at `depth + 1`, without running a turn. An optional
    /// `model_override` replaces the parent's model on the cloned config.
    /// Returns the forked child snapshot.
    ///
    /// `control.fork_thread` clones the parent history per-row through the store
    /// adapter (all messages, then all turn states, then all turn items). That
    /// batched order places every `TurnContext` line before every `TurnItem`
    /// line in the child rollout file, which breaks `read_turn_items`'s
    /// running-turn attribution heuristic (turn N's items inherit the highest
    /// turn seen so far). It also only enqueues `AddItems` into the child
    /// recorder — the child `SessionMeta` header is NOT durable until a flush.
    ///
    /// So after `control.fork_thread` we rebuild the child rollout file
    /// **unconditionally and wholesale** in the correct interleaved order, with
    /// the child `SessionMeta` (carrying `parent_id` provenance) reconstructed
    /// from the child thread snapshot (H1: never depend on the not-yet-durable
    /// child rollout file). The wholesale rewrite then flushes + atomically
    /// replaces the child file, so the child replays attribution-correct
    /// history and starts with a proper header (H2).
    pub async fn fork_thread(
        &self,
        parent_thread_id: &str,
        model_override: Option<String>,
    ) -> Result<ThreadSnapshot, AppCoreError> {
        let control = self.0.runtime().control();
        let child_id = control
            .fork_thread(parent_thread_id, model_override)
            .await
            .map_err(AppCoreError::from)?;

        let rollout = self.0.rollout();
        // Cross-turn durability barrier on the PARENT before the
        // wholesale read — the parent's observer may still be draining
        // persistence-grade events (fork does NOT refuse a running parent, so
        // this await is mandatory, not defensive). Ensures every emitted
        // MessageAppended / TurnStateChanged / ItemCompleted has landed in the
        // parent rollout before we snapshot it into the child.
        // MUTATION: barrier removed (should call self.0.await_durable).
        self.0.await_durable(parent_thread_id).await;
        // Flush the child so the recorder-seeded SessionMeta (and any batched
        // adapter writes) is durable before we atomically replace the child file.
        let _ = rollout.flush(&child_id).await;

        // H1: build the child SessionMeta from the child snapshot (control
        // already upserted it), mirroring upsert_thread. The child recorder has
        // only buffered AddItems — its file may be absent or header-less — so
        // reading the child file for its header (the pre-fix path) lost the
        // header on EVERY fork.
        let child_snapshot =
            control.thread_snapshot(&child_id).await.map_err(AppCoreError::from)?.ok_or_else(
                || AppCoreError::Internal(format!("forked thread missing: {child_id}")),
            )?;
        let child_meta_line = RolloutLine::now(RolloutItem::SessionMeta(build_session_meta(
            &child_snapshot,
            self.0.trace_dir(),
        )));

        // H2: the wholesale rewrite reuses the parent's exact on-disk
        // interleaved order (the production write order read_turn_items /
        // read_messages already attribute correctly), swapping the parent
        // SessionMeta for the child's. The legacy branch was dropped: a
        // parent with no rollout data (no non-SessionMeta lines) yields a child
        // that carries only the child SessionMeta header — the correct empty
        // child (there is no legacy SQL to rebuild from anymore).
        let parent_lines = read_rollout_lines(&rollout.resolve_path(parent_thread_id));
        let mut rebuilt: Vec<RolloutLine> = Vec::with_capacity(parent_lines.len() + 1);
        rebuilt.push(child_meta_line);
        rebuilt.extend(
            parent_lines.into_iter().filter(|l| !matches!(l.item, RolloutItem::SessionMeta(_))),
        );
        rollout
            .rewrite_session(&child_id, rebuilt)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))?;

        Ok(child_snapshot)
    }

    /// Soft-archive a thread by stamping `archived_at`. Archived threads are
    /// excluded from `thread/list` unless the caller opts in via `include_archived`.
    pub async fn archive_thread(&self, thread_id: &str) -> Result<ThreadSnapshot, AppCoreError> {
        let now = Utc::now().to_rfc3339();
        self.0
            .store()
            .archive_thread(thread_id, Some(&now))
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))?;
        self.0.get_thread_snapshot(thread_id).await
    }

    /// Rollback a thread to the state *through* `to_turn_index` (inclusive):
    /// drops every rollout line belonging to a turn `> to_turn_index`.
    ///
    /// The old three-way `store.delete_*_from` (which each
    /// routed to a separate `truncate_from_turn`) is collapsed into a single atomic rollout
    /// truncation. `keep_line` preserves the `SessionMeta` header unconditionally
    /// and gates every other line by its turn affiliation, so one call drops the
    /// messages, turn states, and turn items of the rolled-back turns together.
    /// Refuses while the thread is running — interrupt it first.
    pub async fn rollback_thread(
        &self,
        thread_id: &str,
        to_turn_index: u32,
    ) -> Result<ThreadSnapshot, AppCoreError> {
        let active = self.0.runtime().control().active_thread_ids().await;
        if active.iter().any(|id| id == thread_id) {
            return Err(AppCoreError::Internal(
                "thread is running; interrupt it before rolling back".to_owned(),
            ));
        }
        // H4: rollback writes the rollout file directly, but reads flow through
        // the rollout-only adapter. A missing rollout file means there is no
        // persisted history to roll back — truncate would be a SILENT no-op on
        // a missing file yet report success. The only reachable case now
        // is a brand-new thread before its first append materializes the rollout
        // file (the legacy backfill is gone, so there is no migration to
        // wait for); refuse cleanly instead of silently succeeding.
        if !self.0.rollout().file_exists(thread_id).await {
            return Err(AppCoreError::Internal(format!(
                "thread {thread_id} has no rollout file yet (brand-new thread before first \
                 append); cannot roll back an empty thread"
            )));
        }
        let from = to_turn_index
            .checked_add(1)
            .ok_or_else(|| AppCoreError::Internal("turn index overflow".to_owned()))?;
        // Cross-turn barrier before truncating — a just-finished
        // thread's observer may still be draining the final turn boundary. Wait
        // for quiescence so the truncation acts on the complete file (rollback
        // refuses running threads, so this is defensive).
        self.0.await_durable(thread_id).await;
        self.0
            .rollout()
            .truncate_from_turn(thread_id, from)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))?;
        self.0.get_thread_snapshot(thread_id).await
    }

    /// Compact a thread's persisted history via the shared compaction policy.
    ///
    /// Summarizes older turns into a single recap (falling back to a
    /// trailing-window trim if the summarization LLM call fails) and keeps the
    /// leading system prompt + a recent window verbatim. Persists the result as a
    /// single atomic full-rewrite (H3) so the rollout file goes straight from
    /// its prior contents to exactly `[SessionMeta, Compacted]` — there is NO
    /// intermediate truncated state on disk. The `Compacted` line (carrying the
    /// compacted set, `status = "manual"`, `turn_index = 0`) becomes the new
    /// `read_messages` baseline — the replay rules clear the prior `TurnContext`
    /// and adopt `compacted_messages` when the status is not `"skipped"`. The
    /// compacted messages are NOT re-inserted as separate `MessageAppend` lines
    /// (the `Compacted` line carries them; re-inserting would duplicate them on
    /// the next read). Refuses while the thread is running (interrupt it first)
    /// and refuses a thread with no rollout file (H4 — the rollout file is the
    /// only place the compact is visible to the rollout-only reads; a missing
    /// file means there is no history to compact).
    ///
    /// Returns the refreshed snapshot, the number of removed messages, and the
    /// estimated token count of the compacted set.
    pub async fn compact_thread(
        &self,
        thread_id: &str,
        model_override: Option<String>,
    ) -> Result<(ThreadSnapshot, u32, u32), AppCoreError> {
        let active = self.0.runtime().control().active_thread_ids().await;
        if active.iter().any(|id| id == thread_id) {
            return Err(AppCoreError::Internal(
                "thread is running; interrupt it before compacting".to_owned(),
            ));
        }
        // H4: compact writes the rollout file directly, but reads flow through
        // the rollout-only adapter. With no rollout file there is no persisted
        // history to compact — the compact would be a no-op yet report success.
        // The only reachable case now is a brand-new thread before its
        // first append materializes the rollout file (the legacy backfill is
        // gone); refuse cleanly instead.
        if !self.0.rollout().file_exists(thread_id).await {
            return Err(AppCoreError::Internal(format!(
                "thread {thread_id} has no rollout file yet (brand-new thread before first \
                 append); cannot compact an empty thread"
            )));
        }

        let snapshot = self.0.get_thread_snapshot(thread_id).await?;
        let config: AgentConfig = serde_json::from_str(&snapshot.config_json).map_err(|e| {
            AppCoreError::Internal(format!("failed to deserialize agent config: {e}"))
        })?;
        let model_id = model_override.unwrap_or_else(|| config.model.clone());

        // Cross-turn durability barrier BEFORE the conversation
        // read. compact refuses a RUNNING thread, but a thread that JUST finished
        // leaves the active set immediately while its observer may still be
        // draining the final turn's MessageAppended / TurnStateChanged. Reading
        // the rollout before the observer lands those lines would summarize a
        // STALE message vec and the wholesale rewrite (below) would permanently
        // drop the unfinished turn from the conversation. The barrier fences
        // exactly the events already emitted (FIFO sentinel), so the read below
        // reflects the complete history. This is the same protection fork /
        // rollback / restore apply before their re-reads.
        self.0.await_durable(thread_id).await;

        let mut records = self.0.list_thread_messages(thread_id).await?;
        records.sort_by(|left, right| {
            left.turn_index
                .cmp(&right.turn_index)
                .then_with(|| left.created_at.cmp(&right.created_at))
        });
        let messages: Vec<ConversationMessage> =
            records.iter().map(|record| record.message.clone()).collect();

        let ctx = CompactContext {
            model_id: &model_id,
            summary_instructions: None,
            force: true,
            progress: None,
            memory_pressure_hint: None,
        };
        let outcome =
            self.0.compact().compact(&messages, &ctx).await.map_err(AppCoreError::from)?;
        let CompactOutcome::Replaced {
            messages: compacted,
            output_tokens,
            replaced_messages,
            stubbed_messages,
        } = outcome
        else {
            // Skipped: history was already minimal — nothing to persist.
            return Ok((snapshot, 0, 0));
        };

        // H3: persist the compaction as a SINGLE atomic full-rewrite so there is
        // no window where the file holds only [SessionMeta] (truncated, no
        // Compacted baseline). The pre-fix `truncate_from_turn(0)` (durable)
        // then `append(Compacted)` (only enqueued — NOT durable until a later
        // flush) meant a hard crash between compact_thread returning and the next
        // read dropped the ENTIRE conversation. rewrite_session flushes pending
        // writes, drops the writer handle, and atomically replaces the file with
        // exactly [SessionMeta, Compacted] — durable at return time.
        let rollout = self.0.rollout();
        let compacted_line = RolloutLine::now(RolloutItem::Compacted(CompactedPayload {
            thread_id: thread_id.to_owned(),
            compacted_messages: compacted.clone(),
            removed_messages: replaced_messages as u32,
            stubbed_messages: stubbed_messages as u32,
            output_tokens: output_tokens as u32,
            status: "manual".to_owned(),
            turn_index: 0,
        }));
        // Flush first so the existing SessionMeta header (and any pending writes)
        // is durable, then recover the header line (preserving its timestamp).
        // H4 guaranteed the file exists, so a header is present; the snapshot
        // fallback guards the impossible-but-defensive empty case. The cross-turn
        // barrier already ran above (before the message read); the recorder is
        // durable, so this SessionMeta read sees the post-barrier file.
        let session_meta_line = read_rollout_lines(&rollout.resolve_path(thread_id))
            .into_iter()
            .find(|l| matches!(l.item, RolloutItem::SessionMeta(_)))
            .unwrap_or_else(|| {
                RolloutLine::now(RolloutItem::SessionMeta(build_session_meta(
                    &snapshot,
                    self.0.trace_dir(),
                )))
            });
        rollout
            .rewrite_session(thread_id, vec![session_meta_line, compacted_line])
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))?;

        let snapshot = self.0.get_thread_snapshot(thread_id).await?;
        Ok((snapshot, replaced_messages as u32, output_tokens as u32))
    }

    /// Return a persisted thread snapshot by id (used by `thread/resume`).
    pub async fn thread_snapshot(
        &self,
        thread_id: &str,
    ) -> Result<Option<ThreadSnapshot>, AppCoreError> {
        self.0.runtime().control().thread_snapshot(thread_id).await.map_err(AppCoreError::from)
    }

    /// List root agent threads with limit/cursor pagination (harness
    /// `thread/list`).
    pub async fn list_session_threads_filtered(
        &self,
        session_id: &str,
        filter: &ThreadListFilter,
    ) -> Result<Vec<ThreadSnapshot>, AppCoreError> {
        self.0
            .store()
            .list_session_threads_filtered(session_id, filter)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))
    }

    /// List persisted turn-state records for a thread ordered by `turn_index`.
    pub async fn list_turn_states(
        &self,
        thread_id: &str,
    ) -> Result<Vec<TurnStateRecord>, AppCoreError> {
        self.0
            .reader()
            .list_turn_states(thread_id)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))
    }

    /// List persisted full-fidelity `TurnItem` snapshots for a thread, ordered
    /// by `(turn_index, seq)` for deterministic replay. Used by `thread/resume`.
    pub async fn list_turn_items(
        &self,
        thread_id: &str,
    ) -> Result<Vec<TurnItemRecord>, AppCoreError> {
        if self
            .0
            .store()
            .get_thread(thread_id)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))?
            .is_none()
        {
            return Err(AppCoreError::NotFound(format!("agent thread not found: {thread_id}")));
        }
        self.0
            .reader()
            .list_turn_items(thread_id)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))
    }

    /// List the persisted interleaved `TurnItem` + `MessageAppend` timeline for
    /// a thread in rollout write order (the `thread/resume` history source).
    pub async fn list_turn_timeline(
        &self,
        thread_id: &str,
    ) -> Result<Vec<slab_agent_rollout::TurnTimelineEntry>, AppCoreError> {
        if self
            .0
            .store()
            .get_thread(thread_id)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))?
            .is_none()
        {
            return Err(AppCoreError::NotFound(format!("agent thread not found: {thread_id}")));
        }
        self.0
            .reader()
            .list_turn_timeline(thread_id)
            .await
            .map_err(|e| AppCoreError::Internal(e.to_string()))
    }

    /// Return the number of currently active threads.
    #[allow(dead_code)]
    pub async fn active_thread_count(&self) -> usize {
        self.0.runtime().active_thread_count().await
    }

    /// Prepare a workspace switch (B-8 / INFRA-01): interrupt every active agent
    /// thread, then write a project-scoped atomic snapshot of the interrupted
    /// threads so a future restore only resumes threads that belong to the
    /// originating workspace. Returns the project id + the number of threads that
    /// were suspended. Any failure aborts the migration (the caller must not
    /// proceed to switch workspaces on error).
    pub async fn prepare_workspace_migration(
        &self,
        workspace_root: &Path,
        snapshot_dir: &Path,
    ) -> Result<WorkspaceMigrationOutcome, AppCoreError> {
        let suspended = self.0.runtime().interrupt_all().await;
        let project_id = project_id_from_root(workspace_root);
        let snapshot = build_migration_snapshot(&project_id, &suspended);
        write_session_snapshot_atomic(snapshot_dir, &snapshot).map_err(AppCoreError::Internal)?;
        Ok(WorkspaceMigrationOutcome { project_id, suspended_count: suspended.len() })
    }
}

// ── fork/compact helpers ───────────────────────────────────────────────────
