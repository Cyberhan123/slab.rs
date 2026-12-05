import { describe, expect, it, vi } from "vitest"
import type { UIMessage, UIMessageChunk } from "ai"

import { HarnessChatTransport } from "../harness-transport"
import { HarnessRequestTimeoutError, type HarnessClient } from "../harness-client"
import type { JsonRpcNotification, ThreadStartResult, TurnStartParams, TurnStartResult } from "@slab/api/harness"

interface FakeClientOptions {
  /** When set, `threadStart` resolves with this thread id (else `null` = fresh). */
  currentThreadId?: string | null
}

/** A minimal HarnessClient stand-in that synchronously replays a text turn. */
function makeFakeClient(options: FakeClientOptions = {}) {
  let handler: ((notification: JsonRpcNotification) => void) | null = null
  const emit = (method: string, p: unknown) =>
    handler?.({ jsonrpc: "2.0", method, params: p } as JsonRpcNotification)
  return {
    currentThreadId: options.currentThreadId ?? null,
    lastTurnIndex: -1,
    liveResume: null as
      | { turnId: string; items: Array<Record<string, unknown>> }
      | null,
    open: vi.fn<() => unknown>(async () => {}),
    threadStart: vi.fn<() => Promise<ThreadStartResult>>(async () => ({
      thread: { id: "hthread-1", preview: "", modelProvider: "", createdAt: 0, turns: [] },
      model: "slab-llama",
      modelProvider: "",
      cwd: "",
      approvalPolicy: "on-request",
      sandbox: { type: "workspaceWrite" },
    })),
    turnStart: vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(async (params) => {
      emit("turn/started", { threadId: params.threadId, turn: { id: "0", items: [], status: "inProgress" } })
      emit("item/started", { item: { type: "agentMessage", id: "i1", text: "" }, threadId: params.threadId, turnId: "0" })
      emit("item/agentMessage/delta", { threadId: params.threadId, turnId: "0", itemId: "i1", delta: "hel" })
      emit("item/agentMessage/delta", { threadId: params.threadId, turnId: "0", itemId: "i1", delta: "lo" })
      emit("item/completed", { item: { type: "agentMessage", id: "i1", text: "hello" }, threadId: params.threadId, turnId: "0" })
      emit("turn/completed", { threadId: params.threadId, turn: { id: "0", items: [], status: "completed" } })
      return { turn: { id: "0", items: [], status: "inProgress" } }
    }),
    turnInterrupt: vi.fn<() => unknown>(async () => ({ status: "interrupting" })),
    /** Emit a notification to the currently-registered handler (test seam). */
    emitNotification: emit,
    onNotification(h: (n: JsonRpcNotification) => void) {
      handler = h
      return () => {
        handler = null
      }
    },
  }
}

function userMessage(text: string): UIMessage {
  return { id: "u1", role: "user", parts: [{ type: "text", text }] }
}

function userMessageWithImage(text: string, url: string): UIMessage {
  return {
    id: "u1",
    role: "user",
    parts: [
      { type: "text", text },
      { type: "file", mediaType: "image/png", url },
    ],
  }
}

async function collect(stream: ReadableStream<UIMessageChunk>): Promise<UIMessageChunk[]> {
  const reader = stream.getReader()
  const chunks: UIMessageChunk[] = []
  // eslint-disable-next-line no-constant-condition
  while (true) {
    // eslint-disable-next-line no-await-in-loop -- stream reads are inherently sequential
    const { value, done } = await reader.read()
    if (done) break
    if (value) chunks.push(value)
  }
  return chunks
}

describe("HarnessChatTransport", () => {
  it("starts a thread on a fresh session and streams a text turn", async () => {
    const fake = makeFakeClient({ currentThreadId: null })
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      model: "slab-llama",
    })

    const stream = await transport.sendMessages({ messages: [userMessage("hi")] })
    const chunks = await collect(stream)

    expect(fake.threadStart).toHaveBeenCalledOnce()
    expect(fake.turnStart).toHaveBeenCalledOnce()
    // The transport bound the thread id returned by threadStart.
    expect(fake.currentThreadId).toBe("hthread-1")
    expect(chunks.map((c) => c.type)).toEqual([
      "text-start",
      "text-delta",
      "text-delta",
      "text-end",
      "finish-step",
      "finish",
    ])
  })

  it("reuses the bound thread on subsequent turns", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-9" })
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      model: "slab-llama",
    })

    await collect(await transport.sendMessages({ messages: [userMessage("again")] }))

    expect(fake.threadStart).not.toHaveBeenCalled()
    expect(fake.turnStart).toHaveBeenCalledWith(
      expect.objectContaining({ threadId: "hthread-9" }),
    )
  })

  it("maps an image file part to a harness image input (data-URL web form)", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-9" })
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      model: "slab-llama",
    })

    await collect(
      await transport.sendMessages({
        messages: [userMessageWithImage("describe this", "data:image/png;base64,iVBOR=")],
      }),
    )

    expect(fake.turnStart).toHaveBeenCalledWith(
      expect.objectContaining({
        input: expect.arrayContaining([
          expect.objectContaining({ type: "text", text: "describe this" }),
          expect.objectContaining({ type: "image", imageUrl: "data:image/png;base64,iVBOR=" }),
        ]),
      }),
    )
  })

  it("returns null from reconnectToStream (no resumable stream)", async () => {
    const transport = new HarnessChatTransport({
      client: makeFakeClient() as unknown as HarnessClient,
    })
    await expect(transport.reconnectToStream()).resolves.toBeNull()
  })

  it("reconnectToStream seeds the live snapshot then streams live deltas to the terminal", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    fake.lastTurnIndex = 0
    fake.liveResume = {
      turnId: "1",
      items: [
        { itemId: "r1", kind: "reasoning", text: "thinking " },
        { itemId: "a1", kind: "agentMessage", text: "partial " },
        // Patch items render from the controller's mirrors, not the stream.
        { itemId: "f1", kind: "fileChangePatch", text: "", patchLines: ["+x"] },
      ],
    }
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
    })

    const stream = await transport.reconnectToStream()
    expect(stream).not.toBeNull()
    // The snapshot is consumed exactly once: a second call reconnects nothing.
    await expect(transport.reconnectToStream()).resolves.toBeNull()

    const collected = collect(stream!)
    // Let the stream's execute register its notification subscription before
    // the post-snapshot live events arrive.
    await new Promise((resolve) => setTimeout(resolve, 0))
    fake.emitNotification("item/agentMessage/delta", {
      threadId: "hthread-1",
      turnId: "1",
      itemId: "a1",
      delta: "tail",
    })
    fake.emitNotification("turn/completed", {
      threadId: "hthread-1",
      turn: { id: "1", items: [], status: "completed" },
    })
    const chunks = await collected

    expect(chunks.map((chunk) => chunk.type)).toEqual([
      "reasoning-start",
      "reasoning-delta",
      "text-start",
      "text-delta",
      "text-delta",
      // The terminal finish closes the still-open seeded reasoning part.
      "reasoning-end",
      "text-end",
      "finish-step",
      "finish",
    ])
    expect(chunks[1]).toMatchObject({ type: "reasoning-delta", delta: "thinking " })
    expect(chunks[3]).toMatchObject({ type: "text-delta", delta: "partial " })
    expect(chunks[4]).toMatchObject({ type: "text-delta", delta: "tail" })
  })

  // ── open retry + local-stream lifecycle callbacks ─────────────────────────

  it("retries client.open with backoff before failing the stream", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    let failures = 0
    fake.open = vi.fn<() => unknown>(async () => {
      failures += 1
      if (failures <= 2) throw new Error("socket not ready")
    })
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
    })

    const stream = await transport.sendMessages({ messages: [userMessage("hi")] })
    await collect(stream)

    expect(fake.open).toHaveBeenCalledTimes(3)
    expect(fake.turnStart).toHaveBeenCalledOnce()
  })

  it("fires onLocalStreamBegin / onLocalTurnStarted / onLocalStreamEnd in order", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    const calls: string[] = []
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalStreamBegin: () => calls.push("begin"),
      onLocalTurnStarted: (threadId) => calls.push(`started:${threadId}`),
      onLocalStreamEnd: () => calls.push("end"),
    })

    const stream = await transport.sendMessages({ messages: [userMessage("hi")] })
    // Begin fires before the stream body runs (the first chunk may already
    // be readable before the turn completes).
    expect(calls[0]).toBe("begin")
    await collect(stream)

    expect(calls).toEqual(["begin", "started:hthread-1", "end"])
  })

  // The turn/start result's `realThreadId` is the ONLY real-id signal a
  // fresh session's first turn produces (a normal local turn never
  // re-resumes) — the transport must forward it to the ack callback so the
  // rollout/trace view binds live instead of staying empty until a reload.
  it("forwards the turn start result's realThreadId to onLocalTurnStarted", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    // Wrap (do NOT replace) the original so the notification chain that
    // drives the stream still fires.
    const originalTurnStart = fake.turnStart
    fake.turnStart = vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(
      async (params) => {
        const result = await originalTurnStart(params)
        return { ...result, realThreadId: "real-thread-7" }
      },
    )
    const started: Array<{ threadId?: string; realThreadId?: string }> = []
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalTurnStarted: (threadId, realThreadId) => started.push({ threadId, realThreadId }),
      onLocalStreamEnd: () => {},
    })

    const stream = await transport.sendMessages({ messages: [userMessage("hi")] })
    await collect(stream)

    expect(started).toEqual([{ threadId: "hthread-1", realThreadId: "real-thread-7" }])
  })

  // Servers predating the turn_start realThreadId field omit it — the
  // callback must still fire (with undefined), not throw.
  it("acks onLocalTurnStarted without realThreadId on older servers", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    const started: Array<{ threadId?: string; realThreadId?: string }> = []
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalTurnStarted: (threadId, realThreadId) => started.push({ threadId, realThreadId }),
      onLocalStreamEnd: () => {},
    })

    const stream = await transport.sendMessages({ messages: [userMessage("hi")] })
    await collect(stream)

    expect(started).toEqual([{ threadId: "hthread-1", realThreadId: undefined }])
  })

  it("no turn-started ack when turn/start rejects", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    fake.turnStart = vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(
      async () => {
        throw new Error("model not found")
      },
    )
    const started = vi.fn<() => unknown>()
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalTurnStarted: started,
      onLocalStreamEnd: () => {},
    })

    const stream = await transport.sendMessages({ messages: [userMessage("hi")] })
    const chunks = await collect(stream)

    expect(started).not.toHaveBeenCalled()
    expect(chunks.some((chunk) => chunk.type === "error")).toBe(true)
  })

  // FE-01: the server answers a turn whose model still has to be loaded
  // right away with a bare queue, prepares the model, and starts the turn
  // only then. The turn counts as accepted only once the model is ready — a
  // failed load has to read as a turn that never started, so the pane can put
  // the draft back.
  it("acks a turn queued behind its model only once the model is ready", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    const order: string[] = []
    fake.turnStart = vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(
      async (params) => {
        // The model is prepared after the reply (two microtasks in, so the
        // reply's own handler has run).
        queueMicrotask(() =>
          queueMicrotask(() => {
            fake.emitNotification("model/load/delta", {
              threadId: params.threadId,
              modelId: "slab-llama",
              phase: "loading",
            })
            order.push("ready")
            fake.emitNotification("model/load/completed", {
              threadId: params.threadId,
              modelId: "slab-llama",
              status: "ready",
            })
            fake.emitNotification("turn/completed", {
              threadId: params.threadId,
              turn: { id: "0", items: [], status: "completed" },
            })
          }),
        )
        return { turn: { id: "0", items: [], status: "queued" } }
      },
    )
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalTurnStarted: () => order.push("ack"),
      onLocalStreamEnd: () => {},
    })

    const chunks = await collect(await transport.sendMessages({ messages: [userMessage("hi")] }))

    expect(order).toEqual(["ready", "ack"])
    expect(chunks.at(-1)).toMatchObject({ finishReason: "stop", type: "finish" })
  })

  it("ends the send with an error and no ack when the queued turn's model fails to load", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    fake.turnStart = vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(
      async (params) => {
        queueMicrotask(() =>
          queueMicrotask(() =>
            fake.emitNotification("model/load/completed", {
              threadId: params.threadId,
              modelId: "slab-llama",
              status: "error",
              error: { code: "load_failed", message: "model file is corrupt" },
            }),
          ),
        )
        return { turn: { id: "0", items: [], status: "queued" } }
      },
    )
    const started = vi.fn<() => unknown>()
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalTurnStarted: started,
      onLocalStreamEnd: () => {},
    })

    const chunks = await collect(await transport.sendMessages({ messages: [userMessage("hi")] }))

    expect(started).not.toHaveBeenCalled()
    expect(chunks).toContainEqual({ errorText: "model file is corrupt", type: "error" })
    expect(chunks.at(-1)).toMatchObject({ finishReason: "error", type: "finish" })
  })

  // FE-01: with no answer at all the server may still be preparing the model
  // for a turn it would start later — ask it not to.
  it("sends turn/interrupt when turn/start times out", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    fake.turnStart = vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(
      async () => {
        throw new HarnessRequestTimeoutError("turn/start")
      },
    )
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalStreamEnd: () => {},
    })

    await collect(await transport.sendMessages({ messages: [userMessage("hi")] }))

    expect(fake.turnInterrupt).toHaveBeenCalledOnce()
    expect(fake.turnInterrupt).toHaveBeenCalledWith({ threadId: "hthread-1", turnId: "0" })
  })

  it("does not send turn/interrupt when turn/start is rejected", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    fake.turnStart = vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(
      async () => {
        throw new Error("model not found")
      },
    )
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
      onLocalStreamEnd: () => {},
    })

    await collect(await transport.sendMessages({ messages: [userMessage("hi")] }))

    expect(fake.turnInterrupt).not.toHaveBeenCalled()
  })

  it("replayed completed items mid-stream do not duplicate text parts", async () => {
    // A reconnect under a live transport subscription re-delivers completed
    // items (the server's replay buffer); per-item open/close bookkeeping in
    // stream.ts must absorb them (exactly one text-start/text-end pair).
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    fake.lastTurnIndex = 0
    fake.turnStart = vi.fn<(params: TurnStartParams) => Promise<TurnStartResult>>(async (params) => {
      fake.emitNotification("item/started", {
        item: { type: "agentMessage", id: "i1", text: "" },
        threadId: params.threadId,
        turnId: "5",
      })
      fake.emitNotification("item/completed", {
        item: { type: "agentMessage", id: "i1", text: "hello" },
        threadId: params.threadId,
        turnId: "5",
      })
      // The replayed duplicate: same item id, turnId above the threshold.
      fake.emitNotification("item/completed", {
        item: { type: "agentMessage", id: "i1", text: "hello" },
        threadId: params.threadId,
        turnId: "5",
      })
      fake.emitNotification("turn/completed", {
        threadId: params.threadId,
        turn: { id: "5", items: [], status: "completed" },
      })
      return { turn: { id: "5", items: [], status: "inProgress" } }
    })
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
    })

    const chunks = await collect(await transport.sendMessages({ messages: [userMessage("hi")] }))
    expect(chunks.filter((chunk) => chunk.type === "text-start")).toHaveLength(1)
    expect(chunks.filter((chunk) => chunk.type === "text-end")).toHaveLength(1)
  })

  // ── "approve for me" reviewer delegation params ────────────────────────────

  it("forwards the approval reviewer model and prompt from the send metadata", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
    })

    await collect(
      await transport.sendMessages({
        messages: [userMessage("run the tests")],
        metadata: {
          permissionMode: "approve_for_me",
          approvalModel: "glm-4-flash",
          approvalPrompt: "deny git push; tests may run",
        },
      }),
    )

    expect(fake.turnStart).toHaveBeenCalledWith(
      expect.objectContaining({
        permissionMode: "approve_for_me",
        approvalModel: "glm-4-flash",
        approvalPrompt: "deny git push; tests may run",
      }),
    )
  })

  it("omits approval review params when no reviewer model is configured", async () => {
    const fake = makeFakeClient({ currentThreadId: "hthread-1" })
    const transport = new HarnessChatTransport({
      client: fake as unknown as HarnessClient,
    })

    await collect(
      await transport.sendMessages({
        messages: [userMessage("run the tests")],
        // approvalPrompt WITHOUT a model must not ride along either.
        metadata: { permissionMode: "approve_for_me", approvalPrompt: "deny git push" },
      }),
    )

    const params = fake.turnStart.mock.calls[0]?.[0] as TurnStartParams
    expect(params.approvalModel).toBeUndefined()
    expect(params.approvalPrompt).toBeUndefined()
  })
})
