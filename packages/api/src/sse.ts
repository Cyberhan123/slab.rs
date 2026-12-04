import { adminAuthHeaders } from "./admin-token";
import { ApiError } from "./errors";

/** One dispatched server-sent event: its name (empty without an `event:` line) and its data. */
export type ServerSentEvent = {
  event: string;
  data: string;
};

/**
 * Reads a server-sent-events stream, presenting the saved admin token — which
 * `EventSource` cannot, so streams behind the token are read by hand.
 *
 * Resolves once the server ends the stream. Rejects with an `ApiError` carrying
 * the HTTP status when the server refuses the request, or with the fetch
 * failure when the connection cannot be read or `signal` aborts it.
 */
export async function streamServerSentEvents(
  url: string,
  onEvent: (event: ServerSentEvent) => void,
  signal?: AbortSignal,
): Promise<void> {
  const response = await fetch(url, {
    headers: { ...adminAuthHeaders(), Accept: "text/event-stream" },
    signal,
  });

  if (!response.ok) {
    let errorData: unknown;
    try {
      errorData = await response.json();
    } catch {
      errorData = undefined;
    }
    throw ApiError.fromResponse(response, errorData);
  }
  if (!response.body) {
    throw new Error(`Request to ${url} returned no stream to read.`);
  }

  await readEventStream(response.body, onEvent);
}

async function readEventStream(
  body: ReadableStream<Uint8Array>,
  onEvent: (event: ServerSentEvent) => void,
): Promise<void> {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  // A line is held back until its end arrives, so a split chunk never splits a line.
  let pendingLine = "";
  let eventName = "";
  let dataLines: string[] = [];

  // A blank line dispatches the event; `id` and `retry` only matter to `EventSource`.
  const consumeLine = (line: string) => {
    if (line === "") {
      if (dataLines.length > 0) {
        onEvent({ event: eventName, data: dataLines.join("\n") });
      }
      eventName = "";
      dataLines = [];
      return;
    }
    if (line.startsWith(":")) {
      return;
    }
    const colon = line.indexOf(":");
    const field = colon === -1 ? line : line.slice(0, colon);
    let value = colon === -1 ? "" : line.slice(colon + 1);
    if (value.startsWith(" ")) {
      value = value.slice(1);
    }
    if (field === "event") {
      eventName = value;
    } else if (field === "data") {
      dataLines.push(value);
    }
  };

  for (;;) {
    // eslint-disable-next-line no-await-in-loop -- a stream is read in order
    const { done, value } = await reader.read();
    // `done` flushes the decoder.
    let text = pendingLine + (done ? decoder.decode() : decoder.decode(value, { stream: true }));
    pendingLine = "";
    // A `\r` ending a chunk may be half of a `\r\n`: it waits for the next one.
    if (!done && text.endsWith("\r")) {
      pendingLine = "\r";
      text = text.slice(0, -1);
    }
    text = text.replaceAll("\r\n", "\n").replaceAll("\r", "\n");

    const lines = text.split("\n");
    pendingLine = (lines.pop() ?? "") + pendingLine;
    for (const line of lines) {
      consumeLine(line);
    }
    if (done) {
      return;
    }
  }
}
