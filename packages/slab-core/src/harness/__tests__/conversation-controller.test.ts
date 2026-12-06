import { beforeEach, describe, expect, it, vi } from "vitest"

import { FakeWebSocket } from "../testing/fake-websocket"
import {
  ConversationController,
  MAX_RESTORE_ATTEMPTS,
  RESTORE_BACKOFF_MS,
} from "../conversation-controller"
import { HARNESS_NOTIFICATION, type Thread } from "@slab/api/harness"

/** Flush microtasks + the macrotask queue so the client's async open/await settle. */
function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0))
}

function rpcResponse(id: number | string, result: unknown): string {
  return JSON.stringify({ jsonrpc: "2.0", id, result })
}

function rpcError(id: number | string, message: string): string {
  return JSON.stringify({ jsonrpc: "2.0", id, error: { code: -32000, message } })
}

function notification(method: string, params: unknown): string {
  return JSON.stringify({ jsonrpc: "2.0", method, params })
}

const THREAD: Thread = {
  id: "hthread-1",
  preview: "",
  modelProvider: "",
  createdAt: 0,
  turns: [
    {
      id: "0",
      status: "completed",
      items: [
        { type: "userMessage", id: "u1", content: [{ type: "text", text: "hi" }] },
        { type: "agentMessage", id: "a1", text: "hello" },
      ],
    },
  ],
}

function makeController(sessionId?: string): ConversationController {
  return new ConversationController({
    sessionId,
    WebSocketCtor: FakeWebSocket as unknown as typeof WebSocket,
  })
}

/** Drive open + the mandatory initialize handshake on the latest fake socket. */
async function driveOpenAndInit(socket = FakeWebSocket.last!): Promise<void> {
  await flush()
  socket.simOpen()
  await flush()
  const init = JSON.parse(socket.sent[0])
  socket.simMessage(rpcResponse(init.id, { protocolVersion: "1.0" }))
  await flush()
}

/** Restore a bound thread and return the settled controller + socket. */
async function restoredController(): Promise<{
  controller: ConversationController
  socket: FakeWebSocket
}> {
  const controller = makeController("s1")
  controller.start()
  await driveOpenAndInit()
  const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
  FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
  await flush()
  await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
  return { controller, socket: FakeWebSocket.last! }
}

function findRequest(socket: FakeWebSocket, method: string): { id: number | string } {
  const req = socket.sent.map((raw) => JSON.parse(raw)).find((m) => m.method === method)
  if (!req) throw new Error(`no ${method} request was sent`)
  return req
}

/** Count outbound requests with the given method (e.g. resync `thread/resume`s). */
function countRequests(socket: FakeWebSocket, method: string): number {
  return socket.sent.filter((raw) => JSON.parse(raw).method === method).length
}

/** Answer the LATEST thread/resume with `thread`. */
async function answerLatestResume(socket: FakeWebSocket, thread: Thread): Promise<void> {
  const reqs = socket.sent
    .map((raw) => JSON.parse(raw))
    .filter((m: { method?: string }) => m.method === "thread/resume")
  const req = reqs.at(-1)!
  socket.simMessage(rpcResponse(req.id, { thread }))
  await flush()
}

describe("ConversationController", () => {
  beforeEach(() => {
    FakeWebSocket.reset("manual")
  })

  // ── store mechanics ──────────────────────────────────────────────────────

  it("starts with a pristine snapshot and a reference-stable getState", () => {
    const controller = makeController("s1")
    const state = controller.getState()
    expect(state.restoredMessages).toEqual([])
    expect(state.restoredThreadId).toBeNull()
    expect(state.activeConversation).toBeUndefined()
    expect(state.restoreVersion).toBe(0)
    expect(state.isHistoryLoading).toBe(false)
    expect(state.error).toBeNull()
    expect(state.actionError).toBeNull()
    expect(state.approvals).toEqual([])
    expect(state.approvalStatusByItemId.size).toBe(0)
    expect(state.liveOutputByItemId.size).toBe(0)
    expect(state.livePatchByItemId.size).toBe(0)
    expect(state.modelLoad).toBeNull()
    expect(state.turnUsage).toBeNull()
    expect(state.historyCreatedAt).toBeNull()
    expect(state.commands).toEqual([])
    expect(state.compactionMarkers).toEqual([])
    expect(state.settingsMarkers).toEqual([])
    expect(state.isCompacting).toBe(false)
    expect(state.isForking).toBe(false)
    expect(state.isRollingBack).toBe(false)
    expect(state.userMessageTurnIndex.size).toBe(0)
    expect(state.planMode).toBe(false)
    // No change between calls → the same snapshot reference.
    expect(controller.getState()).toBe(state)
  })

  it("notifies subscribers on changes and stops after unsubscribe", () => {
    const controller = makeController()
    const events: number[] = []
    const unsubscribe = controller.subscribe(() => events.push(events.length))

    controller.setPlanMode(true)
    expect(controller.getState().planMode).toBe(true)
    expect(events).toHaveLength(1)

    unsubscribe()
    controller.setPlanMode(false)
    expect(controller.getState().planMode).toBe(false)
    expect(events).toHaveLength(1)
  })

  // A dispose while the restore machine is mid-flight invalidates the run
  // (its finally only clears the loading flag for the current generation).
  // The final snapshot must not strand isHistoryLoading: true — every
  // busy-gate derived from it (submit, model switch, session selection)
  // would stay locked forever.
  it("dispose during an in-flight restore clears isHistoryLoading", async () => {
    const controller = makeController("s1")
    controller.start()
    // reconnect() sets the flag synchronously before its first await.
    expect(controller.getState().isHistoryLoading).toBe(true)

    controller.dispose()
    expect(controller.getState().isHistoryLoading).toBe(false)

    await flush()
    expect(controller.getState().isHistoryLoading).toBe(false)
  })

  // ── restore machine (ported 1:1 from the former hook tests) ──────────────

  it("restores a resumed thread into messages and binds the thread id", async () => {
    const controller = makeController("s1")
    controller.start()

    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()

    await vi.waitFor(() => {
      expect(controller.getState().isHistoryLoading).toBe(false)
    })
    expect(controller.getState().restoredThreadId).toBe("hthread-1")
    expect(controller.getState().activeConversation).toBe("s1")
    expect(controller.getState().restoredMessages).toHaveLength(2)
    expect(controller.getState().error).toBeNull()
  })

  // The rollout/trace HTTP endpoints key on the REAL slab thread id, not the
  // connection-scoped harness id — the resume result's `realThreadId` is what
  // the rollout viewer binds to. A server without the field leaves it null.
  it("surfaces the resume result's real thread id", async () => {
    const controller = makeController("s1")
    controller.start()

    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(
      rpcResponse(req.id, { thread: THREAD, realThreadId: "real-thread-1" }),
    )
    await flush()

    await vi.waitFor(() => {
      expect(controller.getState().isHistoryLoading).toBe(false)
    })
    expect(controller.getState().restoredThreadId).toBe("hthread-1")
    expect(controller.getState().restoredRealThreadId).toBe("real-thread-1")
  })

  it("leaves the real thread id null when the server omits it", async () => {
    const controller = makeController("s1")
    controller.start()

    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()

    await vi.waitFor(() => {
      expect(controller.getState().isHistoryLoading).toBe(false)
    })
    expect(controller.getState().restoredRealThreadId).toBeNull()
  })

  // A normal local turn never re-resumes (the terminal handler resyncs only
  // for queued steering / pane detach), so without the turn/start field a
  // fresh session's rollout view (keyed on the REAL id) stayed empty until a
  // reload re-resumed. The turn/start result's `realThreadId` must surface
  // into the snapshot the moment the first turn starts.
  it("surfaces the turn start result's real thread id on a fresh session", async () => {
    const controller = makeController("s-fresh")
    controller.start()

    await driveOpenAndInit()
    const resumeReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(
      rpcError(resumeReq.id, "no thread to resume for session"),
    )
    await flush()
    await vi.waitFor(() => expect(controller.getState().isHistoryLoading).toBe(false))
    expect(controller.getState().restoredRealThreadId).toBeNull()

    const socket = FakeWebSocket.last!
    const sendPromise = controller.send({
      id: "m1",
      role: "user",
      parts: [{ type: "text", text: "hello" }],
    })
    await flush()
    // Fresh session: send binds via thread/start first, then turn/start.
    const startReq = findRequest(socket, "thread/start")
    socket.simMessage(rpcResponse(startReq.id, { thread: { ...THREAD, id: "hthread-9" } }))
    await flush()
    const turnReq = findRequest(socket, "turn/start")
    socket.simMessage(
      rpcResponse(turnReq.id, {
        turn: { id: "0", status: "in_progress" },
        realThreadId: "real-thread-9",
      }),
    )
    const result = await sendPromise
    expect(result.realThreadId).toBe("real-thread-9")
    expect(controller.getState().restoredRealThreadId).toBe(
      "real-thread-9",
      "rollout view binds live, without waiting for a resume",
    )
    controller.dispose()
  })

  it("treats a 'no thread to resume' rejection as a fresh session", async () => {
    const controller = makeController("s2")
    controller.start()

    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcError(req.id, "no thread to resume for session"))
    await flush()

    await vi.waitFor(() => {
      expect(controller.getState().isHistoryLoading).toBe(false)
    })
    expect(controller.getState().restoredThreadId).toBeNull()
    expect(controller.getState().restoredMessages).toHaveLength(0)
    expect(controller.getState().error).toBeNull()
  })

  it("surfaces an unexpected resume error", async () => {
    const controller = makeController("s3")
    controller.start()

    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcError(req.id, "internal boom"))
    await flush()

    await vi.waitFor(() => {
      expect(controller.getState().error).toContain("internal boom")
    })
    expect(controller.getState().isHistoryLoading).toBe(false)
  })

  it("tracks a command-execution approval request and ignores other threads", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    // Approval for the bound thread → tracked.
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/requestApproval", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        command: "echo hi",
        cwd: "/tmp",
        reason: "shell",
        category: "shell",
        allowedScopes: ["run_once", "always_in_workspace"],
      }),
    )
    await flush()
    await vi.waitFor(() => expect(controller.getState().approvals).toHaveLength(1))
    expect(controller.getState().approvals[0]).toMatchObject({
      itemId: "call-1",
      command: "echo hi",
      status: "pending",
    })
    expect(controller.getState().approvalStatusByItemId.get("call-1")).toBe("pending")

    // Approval for a different thread → ignored.
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/requestApproval", {
        threadId: "other-thread",
        turnId: "1",
        itemId: "call-2",
        command: "rm -rf /",
        cwd: "/",
      }),
    )
    await flush()
    expect(controller.getState().approvals).toHaveLength(1)
  })

  it("resolves an approval optimistically and keeps it approved when delivered", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/requestApproval", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        command: "echo hi",
        cwd: "/tmp",
      }),
    )
    await flush()
    await vi.waitFor(() => expect(controller.getState().approvals).toHaveLength(1))

    const p = controller.resolveApproval("call-1", true, "run_once")
    await flush()
    const resolveReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(resolveReq.method).toBe("approval/resolve")
    FakeWebSocket.last!.simMessage(
      rpcResponse(resolveReq.id, { delivered: true, status: "approved" }),
    )
    await flush()
    await expect(p).resolves.toBeUndefined()
    // Approved ⇒ no longer in the pending list, but status map records it.
    await vi.waitFor(() => expect(controller.getState().approvals).toHaveLength(0))
    expect(controller.getState().approvalStatusByItemId.get("call-1")).toBe("approved")
  })

  it("marks the approval denied (never rejects) when delivery failed (delivered=false)", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/requestApproval", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        command: "echo hi",
        cwd: "/tmp",
      }),
    )
    await flush()
    await vi.waitFor(() => expect(controller.getState().approvals).toHaveLength(1))

    const p = controller.resolveApproval("call-1", true, "run_once")
    await flush()
    const resolveReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(resolveReq.id, { delivered: false }))
    await flush()
    // No pending entry exists server-side, so retrying can never succeed:
    // resolveApproval resolves (no unhandled rejection) and the approval
    // lands in the terminal denied state — the banner clears (only pending
    // entries render) and the tool row shows the Denied symbol.
    await expect(p).resolves.toBeUndefined()
    expect(controller.getState().approvalStatusByItemId.get("call-1")).toBe("denied")
    expect(controller.getState().approvals).toHaveLength(0)
  })

  it("reverts to pending (never rejects) when the resolve RPC fails", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/requestApproval", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        command: "echo hi",
        cwd: "/tmp",
      }),
    )
    await flush()
    await vi.waitFor(() => expect(controller.getState().approvals).toHaveLength(1))

    // A transport/RPC failure leaves the decision undelivered — the banner
    // comes back for a genuine retry and the promise resolves (no unhandled
    // rejection).
    const p = controller.resolveApproval("call-1", true, "run_once")
    await flush()
    const resolveReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcError(resolveReq.id, "socket died mid-flight"))
    await flush()
    await expect(p).resolves.toBeUndefined()
    expect(controller.getState().approvalStatusByItemId.get("call-1")).toBe("pending")
    expect(controller.getState().approvals).toHaveLength(1)
  })

  // Regression: a Stop during a pending approval used to leave the banner card
  // stuck — the server resolves pending approvals as Rejected on interrupt but
  // never pushes that, so the card stayed "pending" and every click failed
  // delivery forever.
  it("denies still-pending approvals when the thread reaches a terminal status", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/requestApproval", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        command: "echo hi",
        cwd: "/tmp",
      }),
    )
    await flush()
    await vi.waitFor(() => expect(controller.getState().approvals).toHaveLength(1))

    FakeWebSocket.last!.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "interrupted",
      }),
    )
    await flush()
    // The banner only renders pending entries → the card is gone; the status
    // map records the truthful denied outcome for the in-stream tool row.
    expect(controller.getState().approvals).toHaveLength(0)
    expect(controller.getState().approvalStatusByItemId.get("call-1")).toBe("denied")
  })

  it("clears plan mode when a plan approval is approved", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
    controller.setPlanMode(true)
    expect(controller.getState().planMode).toBe(true)
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/requestApproval", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "plan-1",
        command: "present_plan",
        cwd: "/tmp",
        planSnapshot: {
          plan_id: "p1",
          summary: "s",
          items: [],
          counts: { pending: 0, in_progress: 0, completed: 0, blocked: 0 },
        },
      }),
    )
    await flush()
    await vi.waitFor(() => expect(controller.getState().approvals[0]?.kind).toBe("plan"))

    const p = controller.resolveApproval("plan-1", true, "run_once")
    await flush()
    const resolveReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(resolveReq.id, { delivered: true }))
    await p
    expect(controller.getState().planMode).toBe(false)
  })

  it("accumulates live command output under the 256 KiB per-item cap", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/outputDelta", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        delta: "part-1\n",
      }),
    )
    await flush()
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/outputDelta", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        delta: "part-2\n",
      }),
    )
    await flush()
    await vi.waitFor(() =>
      expect(controller.getState().liveOutputByItemId.get("call-1")).toBe("part-1\npart-2\n"),
    )

    // A delta that would exceed the 256 KiB cap is dropped (existing output kept).
    const over = "x".repeat(256 * 1024 + 8)
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/outputDelta", {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "call-1",
        delta: over,
      }),
    )
    await flush()
    expect(controller.getState().liveOutputByItemId.get("call-1")).toBe("part-1\npart-2\n")

    // Output for a different thread is ignored.
    FakeWebSocket.last!.simMessage(
      notification("item/commandExecution/outputDelta", {
        threadId: "other",
        turnId: "1",
        itemId: "call-1",
        delta: "ignored",
      }),
    )
    await flush()
    expect(controller.getState().liveOutputByItemId.get("call-1")).toBe("part-1\npart-2\n")
  })

  it("forks the current thread and rebinds the socket to the child", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    const CHILD: Thread = { ...THREAD, id: "hthread-child", createdAt: 123 }

    const p = controller.forkThread()
    await flush()
    // thread/fork → returns the child thread (the controller only consumes child.id).
    const forkReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(forkReq.method).toBe("thread/fork")
    FakeWebSocket.last!.simMessage(rpcResponse(forkReq.id, { thread: CHILD }))
    await flush()
    // thread/resume of the child → returns the child's copied history.
    const resumeReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(resumeReq.method).toBe("thread/resume")
    expect(resumeReq.params).toMatchObject({ threadId: "hthread-child" })
    FakeWebSocket.last!.simMessage(rpcResponse(resumeReq.id, { thread: CHILD }))
    await flush()
    await p

    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-child"))
    expect(controller.getState().isForking).toBe(false)
    expect(controller.getState().error).toBeNull()
    expect(controller.getState().restoredMessages).toHaveLength(2)
  })

  it("fetches the command registry on restore and exposes it as commands", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()

    // Complete thread/resume so the restore path settles.
    const resumeReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(resumeReq.method).toBe("thread/resume")
    FakeWebSocket.last!.simMessage(rpcResponse(resumeReq.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    // The restore path also fires command/list (fire-and-forget); respond with
    // a snapshot and assert it lands in `commands`.
    const commandReq = FakeWebSocket.last!.sent
      .map((raw) => JSON.parse(raw))
      .find((m) => m.method === "command/list")!
    expect(commandReq).toBeDefined()
    FakeWebSocket.last!.simMessage(
      rpcResponse(commandReq.id, {
        data: [
          {
            name: "compact",
            aliases: [],
            description: "Summarize history.",
            kind: "control",
            source: "builtin",
            controlAction: "compact",
          },
        ],
      }),
    )
    await flush()

    await vi.waitFor(() => expect(controller.getState().commands).toHaveLength(1))
    expect(controller.getState().commands[0]).toMatchObject({ name: "compact", kind: "control" })
  })

  it("maps user messages to their turn index after restore", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
    // THREAD's single user message (u1) lives in turn 0.
    expect(controller.getState().userMessageTurnIndex.get("u1")).toBe(0)
  })

  // ── authoritative thread status + steering (S7) ───────────────────────────

  it("tracks the authoritative thread status and ignores other threads", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()
    expect(controller.getState().threadStatus).toBe("running")

    // Another thread's status must not leak into this conversation.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-other",
        status: "interrupted",
      }),
    )
    await flush()
    expect(controller.getState().threadStatus).toBe("running")

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "interrupted",
      }),
    )
    await flush()
    expect(controller.getState().threadStatus).toBe("interrupted")
    controller.dispose()
  })

  it("sendSteering queues on a running turn and the terminal event clears it", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()

    const sendPromise = controller.sendSteering({
      id: "steer-1",
      role: "user",
      parts: [{ type: "text", text: "also check the tests" }],
    })
    await flush()
    const turnReq = findRequest(socket, "turn/start")
    socket.simMessage(
      rpcResponse(turnReq.id, { turn: { id: "0", status: "queued" }, queued: true }),
    )
    const result = await sendPromise
    expect(result.queued).toBe(true)
    expect(controller.getState().queuedCount).toBe(1)
    expect(controller.getState().queuedTexts).toEqual(["also check the tests"])

    // The run's terminal event carries the abort reason and clears the queue…
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.TURN_COMPLETED, {
        threadId: "hthread-1",
        turn: { id: "1", status: "interrupted" },
        reason: "max_turns_reached",
      }),
    )
    await flush()
    expect(controller.getState().abortReason).toBe("max_turns_reached")
    expect(controller.getState().queuedCount).toBe(0)
    // …and, because something WAS queued, refreshes the history so the drained
    // input materializes as a real row (the live stream never replays it).
    await vi.waitFor(() => expect(countRequests(socket, "thread/resume")).toBe(2))
    const resyncReq = socket.sent
      .map((raw) => JSON.parse(raw))
      .findLast((m) => m.method === "thread/resume")
    socket.simMessage(rpcResponse(resyncReq.id, { thread: THREAD }))
    await vi.waitFor(() => expect(controller.getState().isHistoryLoading).toBe(false))

    // A clean completion clears the abort reason again.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.TURN_COMPLETED, {
        threadId: "hthread-1",
        turn: { id: "2", status: "completed" },
        reason: "completed",
      }),
    )
    await flush()
    expect(controller.getState().abortReason).toBeNull()
    controller.dispose()
  })

  it("a lost steering race defers the history refresh to the run's terminal event", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()

    // The server reports the input STARTED a new run (not queued): no local
    // stream is subscribed to it, so the refresh must wait for its end.
    const sendPromise = controller.sendSteering({
      id: "steer-race",
      role: "user",
      parts: [{ type: "text", text: "orphaned run" }],
    })
    await flush()
    const turnReq = findRequest(socket, "turn/start")
    socket.simMessage(rpcResponse(turnReq.id, { turn: { id: "0", status: "in_progress" } }))
    await sendPromise
    await flush()
    expect(countRequests(socket, "thread/resume")).toBe(1)

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "completed",
      }),
    )
    await vi.waitFor(() => expect(countRequests(socket, "thread/resume")).toBe(2))
    controller.dispose()
  })

  it("setModel steers with the current model instead of the constructor default", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()

    // The React hook syncs the selected model via setModel; without it the
    // steering send would carry the fabricated "slab-llama" default, which the
    // real-model server rejects ("model … not found"), silently losing the
    // input.
    controller.setModel("Qwen3.5-9B")
    const sendPromise = controller.sendSteering({
      id: "steer-model",
      role: "user",
      parts: [{ type: "text", text: "steer with the real model" }],
    })
    await flush()
    const turnReq = socket.sent
      .map((raw) => JSON.parse(raw))
      .find((m) => m.method === "turn/start")
    expect(turnReq?.params?.model).toBe("Qwen3.5-9B")
    socket.simMessage(
      rpcResponse(turnReq.id, { turn: { id: "0", status: "queued" }, queued: true }),
    )
    await sendPromise
    controller.dispose()
  })

  it("send/sendSteering/interrupt stay callable through destructured references", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()

    // The React hook destructures these as bare references; calling them
    // detached must not lose `this` (a prototype method would throw
    // "Cannot read properties of undefined (reading 'send')" here).
    const { sendSteering, interrupt } = controller
    const sendPromise = sendSteering({
      id: "steer-detached",
      role: "user",
      parts: [{ type: "text", text: "detached steering" }],
    })
    await flush()
    const turnReq = findRequest(socket, "turn/start")
    socket.simMessage(
      rpcResponse(turnReq.id, { turn: { id: "0", status: "queued" }, queued: true }),
    )
    await expect(sendPromise).resolves.toMatchObject({ queued: true })
    expect(controller.getState().queuedTexts).toEqual(["detached steering"])

    const stopPromise = interrupt()
    await flush()
    const interruptReq = socket.sent
      .map((raw) => JSON.parse(raw))
      .findLast((m) => m.method === "turn/interrupt")
    expect(interruptReq.params).toMatchObject({ threadId: "hthread-1", turnId: "0" })
    socket.simMessage(rpcResponse(interruptReq.id, {}))
    await expect(stopPromise).resolves.toBeUndefined()
    controller.dispose()
  })

  it("interrupt tolerates a thread that already vanished server-side", async () => {
    const { controller, socket } = await restoredController()
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})

    const stopPromise = controller.interrupt()
    await flush()
    const firstReq = socket.sent
      .map((raw) => JSON.parse(raw))
      .findLast((m) => m.method === "turn/interrupt")!
    socket.simMessage(rpcError(firstReq.id, "thread not found: hthread-1"))
    await expect(stopPromise).resolves.toBeUndefined()
    expect(warn).not.toHaveBeenCalled()

    // A different failure stays observable instead of being swallowed.
    const second = controller.interrupt()
    await flush()
    const secondReq = socket.sent
      .map((raw) => JSON.parse(raw))
      .findLast((m) => m.method === "turn/interrupt")!
    socket.simMessage(rpcError(secondReq.id, "internal boom"))
    await expect(second).resolves.toBeUndefined()
    expect(warn).toHaveBeenCalledTimes(1)
    warn.mockRestore()
    controller.dispose()
  })

  it("item/completed drops the per-item live accumulations", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification("item/commandExecution/outputDelta", {
        threadId: "hthread-1",
        itemId: "cmd-1",
        delta: "partial output",
      }),
    )
    await flush()
    expect(controller.getState().liveOutputByItemId.get("cmd-1")).toBe("partial output")

    socket.simMessage(
      notification("item/completed", {
        threadId: "hthread-1",
        turnId: "0",
        item: { type: "commandExecution", id: "cmd-1", status: "completed" },
      }),
    )
    await flush()
    // Finalized items must not keep their streamed copies (unbounded growth).
    expect(controller.getState().liveOutputByItemId.has("cmd-1")).toBe(false)
    controller.dispose()
  })

  it("tracks background task lifecycle notifications", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification("backgroundTask/updated", {
        threadId: "hthread-1",
        taskId: "bg-1",
        status: "running",
        pid: 4242,
        command: "npm run dev",
      }),
    )
    await flush()
    expect(controller.getState().backgroundTasks).toEqual([
      { taskId: "bg-1", status: "running", exitCode: null, pid: 4242, command: "npm run dev" },
    ])

    // Update replaces in place (no duplicate rows).
    socket.simMessage(
      notification("backgroundTask/updated", {
        threadId: "hthread-1",
        taskId: "bg-1",
        status: "exited",
        exitCode: 0,
      }),
    )
    await flush()
    expect(controller.getState().backgroundTasks).toHaveLength(1)
    expect(controller.getState().backgroundTasks[0]).toMatchObject({ status: "exited", exitCode: 0 })

    // Other threads' tasks are ignored.
    socket.simMessage(
      notification("backgroundTask/updated", {
        threadId: "other-thread",
        taskId: "bg-9",
        status: "running",
      }),
    )
    await flush()
    expect(controller.getState().backgroundTasks).toHaveLength(1)
    controller.dispose()
  })

  it("routes subagent task notifications to the dedicated state and resyncs on terminal", async () => {
    const { controller, socket } = await restoredController()

    // Subagent-kind events must NOT pollute the shell background-task list.
    socket.simMessage(
      notification("backgroundTask/updated", {
        threadId: "hthread-1",
        taskId: "bg-sub-1",
        status: "running",
        kind: "subagent",
        command: "summarize the repo",
      }),
    )
    await flush()
    expect(controller.getState().backgroundTasks).toEqual([])
    expect(controller.getState().subagentTasksByTaskId.get("bg-sub-1")).toMatchObject({
      taskId: "bg-sub-1",
      status: "running",
      command: "summarize the repo",
    })

    const reconnectSpy = vi.spyOn(controller, "reconnect").mockResolvedValue()

    // A terminal transition stores the result summary and flags a history
    // resync (the parent's follow-up output is not on the local stream).
    socket.simMessage(
      notification("backgroundTask/updated", {
        threadId: "hthread-1",
        taskId: "bg-sub-1",
        status: "completed",
        kind: "subagent",
        resultSummary: "child result",
      }),
    )
    await flush()
    expect(controller.getState().subagentTasksByTaskId.get("bg-sub-1")).toMatchObject({
      status: "completed",
      resultSummary: "child result",
    })
    // The resync waits for the triggered run to settle — nothing yet.
    expect(reconnectSpy).not.toHaveBeenCalled()

    // The terminal thread status (the server-side auto-resumed parent
    // finishing) consumes the flag and reconnects.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "completed",
      }),
    )
    await flush()
    expect(reconnectSpy).toHaveBeenCalledTimes(1)

    reconnectSpy.mockRestore()
    controller.dispose()
  })

  it("resync resumes the SAME thread and keeps the subagent map", async () => {
    const { controller, socket } = await restoredController()

    // A running then terminal subagent transition stores the task and flags
    // the resync (consumed by the terminal thread status below).
    socket.simMessage(
      notification("backgroundTask/updated", {
        threadId: "hthread-1",
        taskId: "bg-sub-9",
        status: "running",
        kind: "subagent",
      }),
    )
    socket.simMessage(
      notification("backgroundTask/updated", {
        threadId: "hthread-1",
        taskId: "bg-sub-9",
        status: "completed",
        kind: "subagent",
      }),
    )
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "completed",
      }),
    )
    await flush()

    // The real reconnect fires: its thread/resume request MUST carry the
    // bound thread id — an id-less resume makes the server mint a fresh
    // harness id, which reads as a thread switch (wiping the subagent map)
    // and diverges from the live fan-out's rewrite id.
    const resumeReq = await vi.waitFor(() => {
      const request = FakeWebSocket.last!.sent
        .map((frame) => JSON.parse(frame))
        .findLast(
          (frame) => frame.method === "thread/resume" && frame.id !== undefined,
        )
      expect(request).toBeDefined()
      return request as { id: number; params?: { threadId?: string } }
    })
    expect(resumeReq.params?.threadId).toBe("hthread-1")

    FakeWebSocket.last!.simMessage(rpcResponse(resumeReq.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() =>
      expect(controller.getState().subagentTasksByTaskId.get("bg-sub-9")).toMatchObject({
        status: "completed",
      }),
    )
    controller.dispose()
  })

  it("accumulates relayed subagent child events per child without resync", async () => {
    const { controller, socket } = await restoredController()
    const reconnectSpy = vi.spyOn(controller, "reconnect").mockResolvedValue()

    socket.simMessage(
      notification("subagent/childEvent", {
        threadId: "hthread-1",
        childThreadId: "child-a",
        phase: "started",
        turnId: "tu-1",
        item: { id: "item-1", type: "commandExecution", command: "rg needle" },
      }),
    )
    await flush()
    expect(controller.getState().subagentChildItemsByChildId.get("child-a")).toEqual([
      { id: "item-1", phase: "started", label: "command: rg needle" },
    ])

    // The completed phase upserts by item id — no duplicate row.
    socket.simMessage(
      notification("subagent/childEvent", {
        threadId: "hthread-1",
        childThreadId: "child-a",
        phase: "completed",
        turnId: "tu-1",
        item: { id: "item-1", type: "commandExecution", command: "rg needle" },
      }),
    )
    // A second item appends; other children accumulate separately.
    socket.simMessage(
      notification("subagent/childEvent", {
        threadId: "hthread-1",
        childThreadId: "child-a",
        phase: "started",
        turnId: "tu-1",
        item: { id: "item-2", type: "toolCall", tool: "read_file" },
      }),
    )
    await flush()
    expect(controller.getState().subagentChildItemsByChildId.get("child-a")).toEqual([
      { id: "item-1", phase: "completed", label: "command: rg needle" },
      { id: "item-2", phase: "started", label: "tool: read_file" },
    ])

    // Other threads' children are ignored entirely.
    socket.simMessage(
      notification("subagent/childEvent", {
        threadId: "other-thread",
        childThreadId: "child-b",
        phase: "started",
        turnId: "tu-9",
        item: { id: "item-9", type: "agentMessage" },
      }),
    )
    await flush()
    expect(controller.getState().subagentChildItemsByChildId.has("child-b")).toBe(false)

    // Child activity is routing-only state — it NEVER flags a resync: a
    // terminal thread status with no pending resync flag does not reconnect.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "completed",
      }),
    )
    await flush()
    expect(reconnectSpy).not.toHaveBeenCalled()
    expect(controller.getState().backgroundTasks).toEqual([])
    expect(controller.getState().subagentTasksByTaskId.size).toBe(0)

    reconnectSpy.mockRestore()
    controller.dispose()
  })

  it("keeps per-item map identities stable across unrelated commits", async () => {
    const { controller, socket } = await restoredController()
    const before = controller.getState()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()
    const after = controller.getState()

    // The snapshot itself changed…
    expect(after).not.toBe(before)
    expect(after.liveOutputByItemId).toBe(before.liveOutputByItemId)
    expect(after.livePatchByItemId).toBe(before.livePatchByItemId)
    expect(after.userMessageTurnIndex).toBe(before.userMessageTurnIndex)
    expect(after.approvalStatusByItemId).toBe(before.approvalStatusByItemId)
    controller.dispose()
  })

  it("an identical history re-read keeps the messages and the remount version", async () => {
    const { controller, socket } = await restoredController()
    const before = controller.getState()
    const version = before.restoreVersion
    const messages = before.restoredMessages

    // A resync whose rollout re-read matches (same thread, same message ids):
    // no remount bump and the prior message objects are kept so memoized
    // rows skip re-rendering.
    void controller.reconnect()
    await flush()
    const resumeReq = socket.sent
      .map((raw) => JSON.parse(raw))
      .findLast((m) => m.method === "thread/resume")!
    socket.simMessage(rpcResponse(resumeReq.id, { thread: THREAD }))
    await vi.waitFor(() => expect(controller.getState().isHistoryLoading).toBe(false))

    const after = controller.getState()
    // Identical re-read: no remount bump, prior message objects kept.
    expect(after.restoreVersion).toBe(version)
    expect(after.restoredMessages).toBe(messages)
    controller.dispose()
  })

  it("an interrupt with queued input resyncs on the terminal status event", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()

    const sendPromise = controller.sendSteering({
      id: "steer-3",
      role: "user",
      parts: [{ type: "text", text: "stop early" }],
    })
    await flush()
    const turnReq = findRequest(socket, "turn/start")
    socket.simMessage(rpcResponse(turnReq.id, { turn: { id: "0", status: "queued" }, queued: true }))
    await sendPromise
    expect(controller.getState().queuedCount).toBe(1)

    const interrupting = controller.interrupt()
    await flush()
    const interruptReq = findRequest(socket, "turn/interrupt")
    socket.simMessage(rpcResponse(interruptReq.id, {}))
    await interrupting
    expect(controller.getState().queuedCount).toBe(0)
    // Teardown persisted the undelivered input; the terminal event materializes it.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "interrupted",
      }),
    )
    await vi.waitFor(() => expect(countRequests(socket, "thread/resume")).toBe(2))
    controller.dispose()
  })

  it("interrupt clears the queued-steering display", async () => {
    const { controller, socket } = await restoredController()

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "running",
      }),
    )
    await flush()

    const sendPromise = controller.sendSteering({
      id: "steer-2",
      role: "user",
      parts: [{ type: "text", text: "stop early" }],
    })
    await flush()
    const turnReq = findRequest(socket, "turn/start")
    socket.simMessage(
      rpcResponse(turnReq.id, { turn: { id: "0", status: "queued" }, queued: true }),
    )
    await sendPromise
    expect(controller.getState().queuedCount).toBe(1)

    const interrupting = controller.interrupt()
    await flush()
    const interruptReq = findRequest(socket, "turn/interrupt")
    socket.simMessage(rpcResponse(interruptReq.id, {}))
    await interrupting
    expect(controller.getState().queuedCount).toBe(0)
    controller.dispose()
  })

  it("retracts a turn via thread/rollback and re-resumes the thread", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    const emptied: Thread = { ...THREAD, turns: [] }
    const p = controller.rollbackFromTurn(2)
    await flush()
    // thread/rollback keeps turns 0..turnIndex-1 (toTurnId = "1").
    const rbReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(rbReq.method).toBe("thread/rollback")
    expect(rbReq.params).toMatchObject({ threadId: "hthread-1", toTurnId: "1" })
    FakeWebSocket.last!.simMessage(rpcResponse(rbReq.id, { thread: emptied }))
    await flush()
    // then a re-resume refreshes the message list.
    const resumeReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(resumeReq.method).toBe("thread/resume")
    FakeWebSocket.last!.simMessage(rpcResponse(resumeReq.id, { thread: emptied }))
    await flush()
    await p

    await vi.waitFor(() => expect(controller.getState().isRollingBack).toBe(false))
    expect(controller.getState().error).toBeNull()
    expect(controller.getState().restoredMessages).toHaveLength(0)
  })

  it("treats rollback for turn 0 as a no-op (nothing before it to keep)", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    const sentBefore = FakeWebSocket.last!.sent.length
    await controller.rollbackFromTurn(0)
    expect(FakeWebSocket.last!.sent.length).toBe(sentBefore)
  })

  it("retries the transport open when the first dial fails, then restores", async () => {
    const controller = makeController("s1")
    controller.start()
    await flush()
    // First dial fails transiently (e.g. slab-server not yet ready).
    FakeWebSocket.last!.simError()
    await flush()
    // The controller backs off, then redials on a fresh socket.
    await new Promise((resolve) => setTimeout(resolve, RESTORE_BACKOFF_MS + 120))
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()

    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))
    expect(controller.getState().error).toBeNull()
  })

  it("surfaces a restore error only after exhausting the open retries", async () => {
    const controller = makeController("s1")
    controller.start()
    // Attempts 1..MAX-1 fail and back off (linear) before redialing. The
    // steps are strictly ordered — each await depends on the previous one's
    // timing, so parallelizing would break the retry sequence.
    /* oxlint-disable eslint/no-await-in-loop -- ordered retry attempts */
    for (let attempt = 1; attempt < MAX_RESTORE_ATTEMPTS; attempt += 1) {
      await flush() // let the next dial create its socket
      FakeWebSocket.last!.simError()
      await flush() // let the rejection propagate
      await new Promise((resolve) => setTimeout(resolve, RESTORE_BACKOFF_MS * attempt + 120))
    }
    /* oxlint-enable eslint/no-await-in-loop */
    // Still mid-retry, before the final attempt: no error surfaced yet.
    expect(controller.getState().error).toBeNull()

    // Final attempt fails → the error is now surfaced.
    await flush()
    FakeWebSocket.last!.simError()
    await flush()
    await vi.waitFor(() => expect(controller.getState().error).toBeTruthy())
    expect(controller.getState().isHistoryLoading).toBe(false)
  })

  it("compacts the current thread and refreshes the compacted history", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    const compacted: Thread = {
      ...THREAD,
      turns: [{ ...THREAD.turns[0], items: [THREAD.turns[0].items[0]] }],
    }
    const p = controller.compactThread()
    await flush()
    const startReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(startReq.method).toBe("thread/compact/start")
    FakeWebSocket.last!.simMessage(rpcResponse(startReq.id, {}))
    await flush()
    const resumeReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(resumeReq.method).toBe("thread/resume")
    FakeWebSocket.last!.simMessage(rpcResponse(resumeReq.id, { thread: compacted }))
    await flush()
    await p

    await vi.waitFor(() => expect(controller.getState().isCompacting).toBe(false))
    expect(controller.getState().actionError).toBeNull()
    expect(controller.getState().error).toBeNull()
    expect(controller.getState().restoredMessages).toHaveLength(1)
    expect(
      controller.getState().compactionMarkers.some(
        (m) => m.mode === "manual" && m.phase === "compacted",
      ),
    ).toBe(true)
  })

  it("surfaces a compact rejection as an action error (separate from restore errors)", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    const p = controller.compactThread()
    await flush()
    const startReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(startReq.method).toBe("thread/compact/start")
    FakeWebSocket.last!.simMessage(
      rpcError(startReq.id, "thread is running; interrupt it before compacting"),
    )
    await flush()
    await p

    await vi.waitFor(() => expect(controller.getState().actionError?.kind).toBe("compact"))
    expect(controller.getState().actionError?.message).toContain("thread is running")
    expect(
      controller.getState().compactionMarkers.some((m) => m.mode === "manual"),
    ).toBe(false)
    expect(controller.getState().isCompacting).toBe(false)
    // Restore error stays clear — action errors are surfaced separately.
    expect(controller.getState().error).toBeNull()
  })

  it("surfaces a compact with no bound thread as an action error without an RPC", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    // Fresh session → no thread bound (currentThreadId stays null).
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcError(req.id, "no thread to resume for session"))
    await flush()
    await vi.waitFor(() => expect(controller.getState().isHistoryLoading).toBe(false))
    expect(controller.getState().restoredThreadId).toBeNull()

    const sentBefore = FakeWebSocket.last!.sent.length
    await controller.compactThread()
    expect(controller.getState().actionError?.kind).toBe("compact")
    expect(FakeWebSocket.last!.sent.length).toBe(sentBefore)
  })

  // FE-01: `thread/compact/start` answers once the LLM has summarized the
  // thread. When the client's ten minutes run out first the compaction is
  // still running server-side: the marker stays so the thread does not look
  // idle, and it goes with the next successful resume of the thread.
  it("keeps the compacting marker when thread/compact/start times out, until the thread resumes", async () => {
    const { controller, socket } = await restoredController()

    vi.useFakeTimers()
    let compacting: Promise<void>
    try {
      compacting = controller.compactThread()
      await vi.advanceTimersByTimeAsync(0)
      expect(() => findRequest(socket, "thread/compact/start")).not.toThrow()
      await vi.advanceTimersByTimeAsync(10 * 60_000)
    } finally {
      vi.useRealTimers()
    }
    await compacting

    const markers = controller.getState().compactionMarkers
    expect(markers).toHaveLength(1)
    expect(markers[0]).toMatchObject({ mode: "manual", phase: "compacting", awaitingResume: true })
    expect(controller.getState().actionError?.kind).toBe("compact")
    expect(controller.getState().actionError?.message).toContain("still running")
    expect(controller.getState().isCompacting).toBe(false)

    // The next resume of the same thread succeeds: the history is current.
    void controller.reconnect()
    await flush()
    await answerLatestResume(socket, THREAD)
    await flush()

    expect(controller.getState().compactionMarkers).toEqual([])
  })

  // ── settings-change markers ──────────────────────────────────────────────

  it("records a model switch as a settings marker and notifies subscribers", () => {
    const controller = makeController("s1")
    const events: number[] = []
    controller.subscribe(() => events.push(events.length))

    controller.noteModelSwitch({ from: "Model A", to: "Model B" })

    const markers = controller.getState().settingsMarkers
    expect(markers).toHaveLength(1)
    expect(markers[0]).toMatchObject({
      kind: "modelSwitch",
      fromModel: "Model A",
      toModel: "Model B",
    })
    expect(markers[0].id).toMatch(/^modelSwitch:/)
    expect(events).toHaveLength(1)
  })

  it("no-ops a model switch marker when the labels match", () => {
    const controller = makeController("s1")
    controller.noteModelSwitch({ from: "Model A", to: "Model A" })
    expect(controller.getState().settingsMarkers).toEqual([])
  })

  it("records a permission-mode change only for a real change", () => {
    const controller = makeController("s1")

    controller.notePermissionModeChange({ from: "approve_for_me", to: "approve_for_me" })
    expect(controller.getState().settingsMarkers).toEqual([])

    controller.notePermissionModeChange({ from: "approve_for_me", to: "request_approval" })
    expect(controller.getState().settingsMarkers).toEqual([
      {
        id: expect.any(String),
        kind: "permissionMode",
        fromMode: "approve_for_me",
        toMode: "request_approval",
        afterMessageId: null,
      },
    ])
  })

  it("stamps the timeline anchor when recording settings markers", () => {
    const controller = makeController("s1")

    controller.notePermissionModeChange(
      { from: "request_approval", to: "full_control" },
      "msg-7",
    )
    controller.noteModelSwitch({ from: "Model A", to: "Model B" }, "msg-8")

    const markers = controller.getState().settingsMarkers
    expect(markers).toHaveLength(2)
    expect(markers[0]).toMatchObject({ kind: "permissionMode", afterMessageId: "msg-7" })
    expect(markers[1]).toMatchObject({ kind: "modelSwitch", afterMessageId: "msg-8" })
  })

  it("records approval-review changes and no-ops unchanged saves", () => {
    const controller = makeController("s1")

    controller.noteApprovalReviewChange({
      fromModel: null,
      toModel: null,
      promptChanged: false,
    })
    expect(controller.getState().settingsMarkers).toEqual([])

    controller.noteApprovalReviewChange({
      fromModel: null,
      toModel: "Fast Model",
      promptChanged: false,
    })
    controller.noteApprovalReviewChange({
      fromModel: "Fast Model",
      toModel: "Fast Model",
      promptChanged: true,
    })

    const markers = controller.getState().settingsMarkers
    expect(markers.map((m) => m.kind)).toEqual(["approvalReview", "approvalReview"])
    expect(markers[0]).toMatchObject({
      fromModel: null,
      toModel: "Fast Model",
      promptChanged: false,
    })
    expect(markers[1]).toMatchObject({
      fromModel: "Fast Model",
      toModel: "Fast Model",
      promptChanged: true,
    })
    // Distinct stable ids keep virtualizer keys unique across rapid changes.
    expect(markers[0].id).not.toBe(markers[1].id)
  })

  // ── new API surface ──────────────────────────────────────────────────────

  it("send() opens, lazily binds a thread, and starts the turn with the shared input mapping", async () => {
    const controller = new ConversationController({
      sessionId: "s1",
      model: "m1",
      WebSocketCtor: FakeWebSocket as unknown as typeof WebSocket,
    })

    const p = controller.send({
      id: "m-1",
      role: "user",
      parts: [{ type: "text", text: "hello" }],
    })
    await driveOpenAndInit()

    // No thread bound → thread/start fires first.
    const startReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(startReq.method).toBe("thread/start")
    FakeWebSocket.last!.simMessage(
      rpcResponse(startReq.id, { thread: { id: "hthread-new", preview: "", modelProvider: "", createdAt: 0, turns: [] } }),
    )
    await flush()

    const turnReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(turnReq.method).toBe("turn/start")
    expect(turnReq.params).toMatchObject({
      threadId: "hthread-new",
      model: "m1",
      input: [{ type: "text", text: "hello", textElements: [] }],
    })
    FakeWebSocket.last!.simMessage(rpcResponse(turnReq.id, { turn: { id: "1" } }))
    await expect(p).resolves.toMatchObject({ turn: { id: "1" } })
    expect(controller.client.currentThreadId).toBe("hthread-new")
  })

  it("interrupt() sends turn/interrupt for the bound thread and no-ops without one", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    const p = controller.interrupt()
    await flush()
    const interruptReq = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    expect(interruptReq.method).toBe("turn/interrupt")
    expect(interruptReq.params).toMatchObject({ threadId: "hthread-1", turnId: "0" })
    FakeWebSocket.last!.simMessage(rpcResponse(interruptReq.id, {}))
    await expect(p).resolves.toBeUndefined()

    // Unbound controller → no RPC at all.
    const bare = makeController()
    const sentBefore = FakeWebSocket.last!.sent.length
    await bare.interrupt()
    expect(FakeWebSocket.last!.sent.length).toBe(sentBefore)
  })

  it("reconnect() re-runs the restore machine on demand", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcResponse(req.id, { thread: THREAD }))
    await flush()
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-1"))

    // A manual reconnect re-issues thread/resume and refreshes the projection.
    const refreshed: Thread = { ...THREAD, turns: [] }
    const reconnected = controller.reconnect()
    await flush()
    const resumeReq = FakeWebSocket.last!.sent
      .map((raw) => JSON.parse(raw))
      .findLast((m) => m.method === "thread/resume")!
    FakeWebSocket.last!.simMessage(rpcResponse(resumeReq.id, { thread: refreshed }))
    await reconnected
    await vi.waitFor(() => expect(controller.getState().restoredMessages).toHaveLength(0))
    expect(controller.getState().restoredThreadId).toBe("hthread-1")
  })

  it("dispose() closes the client and stops in-flight restore work from landing", async () => {
    const controller = makeController("s1")
    controller.start()
    await driveOpenAndInit()
    // thread/resume is in flight — dispose before answering it.
    expect(FakeWebSocket.last!.sent.some((raw) => raw.includes("thread/resume"))).toBe(true)
    const resumeReq = FakeWebSocket.last!.sent
      .map((raw) => JSON.parse(raw))
      .find((m) => m.method === "thread/resume")!

    controller.dispose()
    expect(controller.client.getStatus()).toBe("closed")

    // The late resume response must not land (stale generation).
    FakeWebSocket.last!.simMessage(rpcResponse(resumeReq.id, { thread: THREAD }))
    await flush()
    expect(controller.getState().restoredThreadId).toBeNull()

    // Idempotent.
    controller.dispose()
  })

  it("treats an undefined session as a fresh projection with a version bump", async () => {
    const controller = makeController(undefined)
    controller.start()
    await flush()
    expect(controller.getState().restoreVersion).toBe(1)
    expect(controller.getState().restoredThreadId).toBeNull()
    expect(controller.getState().activeConversation).toBeUndefined()
    expect(controller.client.currentThreadId).toBeNull()
    expect(controller.client.lastTurnIndex).toBe(-1)
    // No socket is ever dialed for a session-less controller.
    expect(FakeWebSocket.last).toBeUndefined()
  })
})

// ── remount suppression + orphan recovery + live-text mirror ────────────────

describe("ConversationController remount/orphan/live-text", () => {
  beforeEach(() => {
    FakeWebSocket.reset("manual")
  })

  it("a first thread bind with an unchanged message sequence does not bump the remount version", async () => {
    const controller = makeController("s1")
    controller.start()
    // Fresh session: the initial resume answers "no thread to resume".
    await driveOpenAndInit()
    const req = JSON.parse(FakeWebSocket.last!.sent.at(-1)!)
    FakeWebSocket.last!.simMessage(rpcError(req.id, "no thread to resume for session"))
    await flush()
    await vi.waitFor(() => expect(controller.getState().isHistoryLoading).toBe(false))
    expect(controller.getState().restoreVersion).toBe(0)

    // The transport binds the thread via turn/start; a LATER resume succeeds
    // with an empty-turn thread (nothing persisted yet) — a null→id bind with
    // an unchanged ([]) message sequence. Not structural: no remount.
    controller.client.currentThreadId = "hthread-9"
    void controller.reconnect()
    await flush()
    await answerLatestResume(FakeWebSocket.last!, {
      ...THREAD,
      id: "hthread-9",
      turns: [{ id: "0", status: "running", items: [] }],
    })
    await vi.waitFor(() => expect(controller.getState().restoredThreadId).toBe("hthread-9"))
    expect(controller.getState().restoreVersion).toBe(0)
  })

  it("a reconnect landing mid-local-stream defers the bump to the terminal event", async () => {
    const { controller, socket } = await restoredController()
    controller.markLocalStreamBegin()
    const versionBefore = controller.getState().restoreVersion

    // A mid-run resume sees a NEW persisted user message (the turn started):
    // structural, but the pane-attached stream must not be remounted.
    void controller.reconnect()
    await flush()
    await answerLatestResume(socket, {
      ...THREAD,
      turns: [
        {
          id: "1",
          status: "running",
          items: [{ type: "userMessage", id: "u2", content: [{ type: "text", text: "go" }] }],
        },
        ...THREAD.turns,
      ],
    })
    await vi.waitFor(() => expect(controller.getState().restoredMessages.length).toBe(3))
    expect(controller.getState().restoreVersion).toBe(versionBefore)

    // Terminal: the flag clears BEFORE the resync runs, so the deferred bump
    // materializes — the pane remounts WITH the completed rollout.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "completed",
      }),
    )
    await flush()
    await answerLatestResume(socket, {
      ...THREAD,
      turns: [
        {
          id: "1",
          status: "completed",
          items: [
            { type: "userMessage", id: "u2", content: [{ type: "text", text: "go" }] },
            { type: "agentMessage", id: "a2", text: "the reply" },
          ],
        },
        ...THREAD.turns,
      ],
    })
    await vi.waitFor(() => expect(controller.getState().restoreVersion).toBe(versionBefore + 1))
    const text = controller
      .getState()
      .restoredMessages.map((m) => m.parts.map((p) => ("text" in p ? p.text : "")).join(""))
      .join(" ")
    expect(text).toContain("the reply")
  })

  it("notifyPaneDetachedMidRun materializes the orphaned reply at terminal", async () => {
    const { controller, socket } = await restoredController()
    controller.markLocalStreamBegin()
    controller.notifyPaneDetachedMidRun()
    const versionBefore = controller.getState().restoreVersion

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "completed",
      }),
    )
    await flush()
    await answerLatestResume(socket, {
      ...THREAD,
      turns: [
        { id: "1", status: "completed", items: [{ type: "agentMessage", id: "a2", text: "orphaned reply" }] },
        ...THREAD.turns,
      ],
    })
    await vi.waitFor(() => expect(controller.getState().restoreVersion).toBe(versionBefore + 1))
    expect(controller.getState().restoredMessages.length).toBe(3)
  })

  it("notifyPaneDetachedMidRun after a terminal status is a no-op (loop guard)", async () => {
    const { controller, socket } = await restoredController()
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.THREAD_STATUS_CHANGED, {
        threadId: "hthread-1",
        status: "completed",
      }),
    )
    await flush()
    const resumesBefore = countRequests(socket, "thread/resume")

    controller.notifyPaneDetachedMidRun()

    // A second terminal event must NOT trigger another resync (no loop).
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.TURN_COMPLETED, {
        threadId: "hthread-1",
        turnId: "1",
      }),
    )
    await flush()
    expect(countRequests(socket, "thread/resume")).toBe(resumesBefore)
  })

  it("markLocalTurnStarted advances turnStartSeq (observable via state)", async () => {
    const { controller } = await restoredController()
    expect(controller.getState().turnStartSeq).toBe(0)
    controller.markLocalTurnStarted()
    expect(controller.getState().turnStartSeq).toBe(1)
    controller.markLocalTurnStarted()
    expect(controller.getState().turnStartSeq).toBe(2)
  })

  it("an error notification ends the local stream and triggers the resync", async () => {
    const { controller, socket } = await restoredController()
    controller.markLocalStreamBegin()
    const versionBefore = controller.getState().restoreVersion

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ERROR, {
        threadId: "hthread-1",
        turnId: "1",
        code: "turn_failed",
        message: "model exploded",
      }),
    )
    await flush()

    // The error consumed the run: a structural resync now bumps immediately
    // (the flag is cleared by the error arm).
    void controller.reconnect()
    await flush()
    await answerLatestResume(socket, {
      ...THREAD,
      turns: [
        { id: "1", status: "errored", items: [{ type: "agentMessage", id: "a2", text: "partial" }] },
        ...THREAD.turns,
      ],
    })
    await vi.waitFor(() => expect(controller.getState().restoreVersion).toBe(versionBefore + 1))
  })

  it("agent-message and reasoning deltas accumulate into the live-text mirror, coalesced", async () => {
    const { controller, socket } = await restoredController()
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_AGENT_MESSAGE_DELTA, {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "a9",
        delta: "hel",
      }),
    )
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_AGENT_MESSAGE_DELTA, {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "a9",
        delta: "lo",
      }),
    )
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_REASONING_TEXT_DELTA, {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "r1",
        contentIndex: 0,
        delta: "thinking",
      }),
    )
    // Not yet flushed — the 16 ms coalescer is still pending.
    expect(controller.getState().liveTextByItemId.size).toBe(0)
    await new Promise((resolve) => setTimeout(resolve, 30))
    const mirror = controller.getState().liveTextByItemId
    expect(mirror.get("a9")).toEqual({ itemId: "a9", kind: "message", text: "hello" })
    expect(mirror.get("r1")).toEqual({ itemId: "r1", kind: "reasoning", text: "thinking" })

    // item/completed removes the item's mirror entry.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_COMPLETED, {
        threadId: "hthread-1",
        turnId: "1",
        item: { type: "agentMessage", id: "a9", text: "hello" },
      }),
    )
    expect(controller.getState().liveTextByItemId.has("a9")).toBe(false)
    expect(controller.getState().liveTextByItemId.has("r1")).toBe(true)
  })

  it("live text for items already restored is dropped", async () => {
    const { controller, socket } = await restoredController()
    // a1 is part of the restored THREAD history.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_AGENT_MESSAGE_DELTA, {
        threadId: "hthread-1",
        turnId: "0",
        itemId: "a1",
        delta: "replayed",
      }),
    )
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(controller.getState().liveTextByItemId.size).toBe(0)

    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_AGENT_MESSAGE_DELTA, {
        threadId: "hthread-1",
        turnId: "1",
        itemId: "b1",
        delta: "fresh",
      }),
    )
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(controller.getState().liveTextByItemId.get("b1")?.text).toBe("fresh")
  })

  it("turn/started clears the live-text mirror (tool-round text has no item/completed)", async () => {
    const { controller, socket } = await restoredController()
    // A tool-round iteration's agent-message text never receives an
    // item/completed (only the FINAL answer emits one) — without a
    // turn-boundary clear its mirror entry survives the whole run and, once
    // the pane's own stream finishes, renders as a DUPLICATE tail bubble.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_AGENT_MESSAGE_DELTA, {
        threadId: "hthread-1",
        turnId: "2",
        itemId: "assistant-2",
        delta: "hard denied",
      }),
    )
    // Clear BEFORE the 16 ms coalescer flushes: the staged buffer must go
    // with the committed mirror, and the pending flush timer must not
    // resurrect the entry afterwards.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.TURN_STARTED, {
        threadId: "hthread-1",
        turnId: "3",
        turn: { id: "3", status: "inProgress", items: [] },
      }),
    )
    await new Promise((resolve) => setTimeout(resolve, 30))
    expect(controller.getState().liveTextByItemId.size).toBe(0)

    // The clear is not sticky: the NEXT iteration's text mirrors normally.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.ITEM_AGENT_MESSAGE_DELTA, {
        threadId: "hthread-1",
        turnId: "3",
        itemId: "assistant-3",
        delta: "final",
      }),
    )
    await new Promise((resolve) => setTimeout(resolve, 30))
    expect(controller.getState().liveTextByItemId.get("assistant-3")?.text).toBe("final")

    // A turn/started for ANOTHER thread on the shared socket clears nothing.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.TURN_STARTED, {
        threadId: "hthread-2",
        turnId: "0",
        turn: { id: "0", status: "inProgress", items: [] },
      }),
    )
    expect(controller.getState().liveTextByItemId.get("assistant-3")?.text).toBe("final")

    // The already-flushed case: a turn boundary landing after the coalescer.
    socket.simMessage(
      notification(HARNESS_NOTIFICATION.TURN_STARTED, {
        threadId: "hthread-1",
        turnId: "4",
        turn: { id: "4", status: "inProgress", items: [] },
      }),
    )
    expect(controller.getState().liveTextByItemId.size).toBe(0)
  })

  it("an unexpected socket close schedules a recovery reconnect", async () => {
    const { controller, socket } = await restoredController()
    const socketBefore = socket
    const resumesBefore = countRequests(socket, "thread/resume")

    socket.simClose()
    // Recovery re-dials after the backoff; the resume only goes out once the
    // NEW socket's initialize handshake resolves — answer it, then wait. The
    // resume count is per-socket (the old socket carried the original one).
    await vi.waitFor(() => expect(FakeWebSocket.last).not.toBe(socketBefore))
    await driveOpenAndInit(FakeWebSocket.last!)
    await vi.waitFor(() => {
      expect(countRequests(FakeWebSocket.last!, "thread/resume")).toBeGreaterThan(0)
    })
    expect(resumesBefore).toBeGreaterThan(0)
    await vi.waitFor(() => expect(controller.client.getStatus()).toBe("ready"))

    controller.dispose()
    const after = countRequests(FakeWebSocket.last!, "thread/resume")
    FakeWebSocket.last!.simClose()
    await new Promise((resolve) => setTimeout(resolve, RESTORE_BACKOFF_MS + 50))
    // No recovery after dispose (the disposed gate).
    expect(countRequests(FakeWebSocket.last!, "thread/resume")).toBe(after)
  })
})
