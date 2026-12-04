import { afterEach, describe, expect, it, vi } from "vitest";

import { setLocalAdminToken } from "../admin-token";
import { streamServerSentEvents, type ServerSentEvent } from "../sse";

type MockFetch = (input: RequestInfo | URL, init?: RequestInit) => Promise<Response>;

const STREAM_URL = "http://127.0.0.1:3000/v1/workspace/watch";

function responseOf(chunks: string[]): Response {
  const encoder = new TextEncoder();
  let next = 0;
  const body = new ReadableStream<Uint8Array>({
    pull(controller) {
      if (next === chunks.length) {
        controller.close();
        return;
      }
      controller.enqueue(encoder.encode(chunks[next++]));
    },
  });
  return new Response(body, { headers: { "content-type": "text/event-stream" } });
}

function split(text: string, size: number): string[] {
  return text.match(new RegExp(`.{1,${size}}`, "gs")) ?? [];
}

/** Read `url` to its end through `fetchMock`, returning the events it delivered. */
async function read(
  fetchMock: ReturnType<typeof vi.fn<MockFetch>>,
  url = STREAM_URL,
  onEvent: (event: ServerSentEvent) => void = () => {},
): Promise<ServerSentEvent[]> {
  vi.stubGlobal("fetch", fetchMock);
  const events: ServerSentEvent[] = [];
  await streamServerSentEvents(url, (event) => {
    events.push(event);
    onEvent(event);
  });
  return events;
}

// One keep-alive comment and three events, with `\r\n`, multi-line data, an
// `id` line, and a message that names no event.
const WIRE = [
  ": workspace-watch",
  "",
  "event: workspace.watch",
  'data: {"type":"created","relativePath":"src/a.ts"}',
  "",
  "id: 7",
  "event: other",
  "data: line one",
  "data: line two",
  "",
  "data: no event name",
  "",
].join("\r\n") + "\r\n";

const EXPECTED: ServerSentEvent[] = [
  { event: "workspace.watch", data: '{"type":"created","relativePath":"src/a.ts"}' },
  { event: "other", data: "line one\nline two" },
  { event: "", data: "no event name" },
];

describe("streamServerSentEvents", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
    setLocalAdminToken(null);
  });

  it("parses the events however the chunks split the stream", async () => {
    const fetchMock = vi.fn<MockFetch>(async (input) =>
      responseOf(split(WIRE, Number(new URL(String(input)).searchParams.get("size")))),
    );

    // Chunk sizes 1 and 2 split the `\r\n` line ends and every field name.
    const readings = await Promise.all(
      [1, 2, 3, 7, 1000].map((size) => read(fetchMock, `${STREAM_URL}?size=${size}`)),
    );

    expect(readings).toEqual([EXPECTED, EXPECTED, EXPECTED, EXPECTED, EXPECTED]);
  });

  it("presents the saved admin token, which an EventSource cannot", async () => {
    setLocalAdminToken("saved-token");
    const fetchMock = vi.fn<MockFetch>(async () => responseOf([]));

    await read(fetchMock);

    const request = new Request(fetchMock.mock.calls[0][0], fetchMock.mock.calls[0][1]);
    expect(request.headers.get("authorization")).toBe("Bearer saved-token");
    expect(request.headers.get("accept")).toBe("text/event-stream");
  });

  it("rejects with the HTTP status when the server refuses the stream", async () => {
    const fetchMock = vi.fn<MockFetch>(
      async () =>
        new Response(JSON.stringify({ code: 4010, data: null, message: "unauthorized" }), {
          headers: { "content-type": "application/json" },
          status: 401,
        }),
    );

    await expect(read(fetchMock)).rejects.toMatchObject({ status: 401 });
  });

  it("stops reading when the signal aborts", async () => {
    const encoder = new TextEncoder();
    const abort = new AbortController();
    const frame = encoder.encode("data: tick\n\n");
    const body = new ReadableStream<Uint8Array>({
      start(controller) {
        // As under a real fetch, the body fails once its signal fires.
        abort.signal.addEventListener("abort", () => controller.error(abort.signal.reason));
        controller.enqueue(frame);
      },
      pull(controller) {
        controller.enqueue(frame);
      },
    });
    const fetchMock = vi.fn<MockFetch>(async () => new Response(body));

    const reading = read(fetchMock, STREAM_URL, () => abort.abort());

    await expect(reading).rejects.toMatchObject({ name: "AbortError" });
  });
});
