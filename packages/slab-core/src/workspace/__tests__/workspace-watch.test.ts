import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

import { ApiError } from "@slab/api"
import { SERVER_BASE_URL } from "@slab/api/config"
import type { ServerSentEvent } from "@slab/api/sse"

type Deliver = (event: ServerSentEvent) => void
type StreamMock = (url: string, onEvent: Deliver, signal?: AbortSignal) => Promise<void>

const streamMock = vi.hoisted(() => vi.fn<StreamMock>())

// Only the stream reader is replaced; the rest of `@slab/api` stays real.
vi.mock("@slab/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@slab/api")>()),
  streamServerSentEvents: streamMock,
}))

import { workspaceWatch } from "../bridge"

/** The re-dial delay of a lost stream; kept in step with the implementation. */
const WATCH_RETRY_MS = 3000

const CREATED = JSON.stringify({ sequence: 1, type: "created", relativePath: "src/a.ts" })

/** A dial that stays open until it is aborted, as a healthy stream would. */
const openStream: StreamMock = (_url, _onEvent, signal) =>
  new Promise<void>((resolve) => signal?.addEventListener("abort", () => resolve()))

describe("workspaceWatch", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    streamMock.mockReset()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it("delivers workspace.watch events from the server base URL", async () => {
    const onEvent = vi.fn<(event: unknown) => void>()
    const watch = workspaceWatch({ onEvent })
    await vi.advanceTimersByTimeAsync(0)

    const [url, deliver] = streamMock.mock.calls[0]
    expect(url).toBe(`${SERVER_BASE_URL}/v1/workspace/watch`)
    deliver({ event: "workspace.watch", data: CREATED })
    deliver({ event: "workspace.watch", data: "not json" })
    deliver({ event: "other", data: CREATED })

    expect(onEvent).toHaveBeenCalledExactlyOnceWith(JSON.parse(CREATED))
    watch.dispose()
  })

  it("re-dials after the stream ends or the connection fails", async () => {
    const onEvent = vi.fn<(event: unknown) => void>()
    const onError = vi.fn<(error: Event) => void>()
    let failSecondDial!: (error: Error) => void
    streamMock.mockImplementation(openStream)
    streamMock.mockResolvedValueOnce(undefined)
    streamMock.mockImplementationOnce(
      (_url, _onEvent, signal) =>
        new Promise<void>((resolve, reject) => {
          failSecondDial = reject
          signal?.addEventListener("abort", () => resolve())
        }),
    )

    const watch = workspaceWatch({ onEvent, onError })
    await vi.advanceTimersByTimeAsync(0)
    expect(onError).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(WATCH_RETRY_MS - 1)
    expect(streamMock).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(1)
    expect(streamMock).toHaveBeenCalledTimes(2)
    expect(onError).toHaveBeenCalledTimes(1)

    // The second dial fails to connect: that is reported and re-dialed too.
    failSecondDial(new TypeError("fetch failed"))
    await vi.advanceTimersByTimeAsync(0)
    expect(onError).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(WATCH_RETRY_MS)
    expect(streamMock).toHaveBeenCalledTimes(3)

    watch.dispose()
    await vi.advanceTimersByTimeAsync(WATCH_RETRY_MS * 3)

    expect(onError).toHaveBeenCalledTimes(2)
    expect(streamMock).toHaveBeenCalledTimes(3)
    expect(onEvent).not.toHaveBeenCalled()
  })

  it("stops without re-dialing when the server refuses the stream", async () => {
    const onError = vi.fn<(error: Event) => void>()
    streamMock.mockRejectedValue(new ApiError(4010, "unauthorized", null, 401))

    const watch = workspaceWatch({ onEvent: vi.fn<(event: unknown) => void>(), onError })
    await vi.advanceTimersByTimeAsync(0)
    await vi.advanceTimersByTimeAsync(WATCH_RETRY_MS * 5)

    expect(onError).toHaveBeenCalledTimes(1)
    expect(streamMock).toHaveBeenCalledTimes(1)
    watch.dispose()
  })
})
