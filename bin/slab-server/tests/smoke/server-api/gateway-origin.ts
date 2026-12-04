import { request as httpRequest } from "node:http";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import {
  startSlabServerHarness,
  type SlabServerTestHarness
} from "../../support/slab-server";
import { externalBaseUrl } from "./shared";

type Handshake = { status: number; protocol: string | undefined };

/**
 * Sends one HTTP request with arbitrary headers — the browser-facing `fetch`
 * and `WebSocket` types refuse `Host` and `Origin` — and reports the status the
 * server answered with. A WebSocket handshake that the server accepts comes
 * back as 101 with the subprotocol it selected.
 */
function send(
  baseUrl: string,
  path: string,
  headers: Record<string, string>,
  upgrade = false
): Promise<Handshake> {
  const url = new URL(path, baseUrl);
  return new Promise((resolve, reject) => {
    const request = httpRequest(
      url,
      {
        method: "GET",
        headers: upgrade
          ? {
              Connection: "Upgrade",
              Upgrade: "websocket",
              "Sec-WebSocket-Version": "13",
              "Sec-WebSocket-Key": "dGhlIHNhbXBsZSBub25jZQ==",
              ...headers
            }
          : headers
      },
      (response) => {
        response.resume();
        resolve({ status: response.statusCode ?? 0, protocol: undefined });
      }
    );
    request.on("upgrade", (response, socket) => {
      socket.destroy();
      const protocol = response.headers["sec-websocket-protocol"];
      resolve({
        status: 101,
        protocol: Array.isArray(protocol) ? protocol.join(",") : protocol
      });
    });
    request.on("error", reject);
    request.setTimeout(10_000, () => {
      request.destroy(new Error(`request to ${path} timed out`));
    });
    request.end();
  });
}

const WEB_SOCKET_ENTRIES = [
  "/v1/agents/harness?session=smoke",
  "/v1/agents/responses",
  "/v1/workspace/terminal",
  "/v1/plugins/rpc",
  "/v1/plugins/events",
  "/v1/workspace/lsp/typescript"
];

export function registerGatewayOriginSmoke(): void {
  describe("slab-server gateway origin and host checks smoke", () => {
    let server: SlabServerTestHarness | undefined;

    beforeAll(async () => {
      if (externalBaseUrl) {
        return;
      }

      server = await startSlabServerHarness({});
    });

    afterAll(async () => {
      await server?.stop();
    });

    it.skipIf(Boolean(externalBaseUrl))(
      "refuses every WebSocket entry to a page that is not a Slab app",
      async () => {
        const handshakes = await Promise.all(
          WEB_SOCKET_ENTRIES.map(async (path) => [
            path,
            (await send(server!.baseUrl, path, { Origin: "https://evil.example" }, true)).status
          ] as const)
        );

        // One assertion over the whole map, so a failure names the entry that let the page in.
        expect(Object.fromEntries(handshakes)).toEqual(
          Object.fromEntries(WEB_SOCKET_ENTRIES.map((path) => [path, 403]))
        );
      }
    );

    it.skipIf(Boolean(externalBaseUrl))(
      "refuses an HTTP request that names a foreign Origin",
      async () => {
        const refused = await send(server!.baseUrl, "/v1/models", { Origin: "https://evil.example" });
        expect(refused.status).toBe(403);

        const desktop = await send(server!.baseUrl, "/v1/models", { Origin: "http://localhost:1420" });
        expect(desktop.status).toBe(200);

        const web = await send(server!.baseUrl, "/v1/models", { Origin: "http://localhost:1430" });
        expect(web.status).toBe(200);
      }
    );

    it.skipIf(Boolean(externalBaseUrl))(
      "refuses a request that addresses the server by DNS name",
      async () => {
        const { port } = new URL(server!.baseUrl);

        const rebinding = await send(server!.baseUrl, "/health", { Host: `127.0.0.1.nip.io:${port}` });
        expect(rebinding.status).toBe(403);

        const byAddress = await send(server!.baseUrl, "/health", { Host: `127.0.0.1:${port}` });
        expect(byAddress.status).toBe(200);
      }
    );

    it.skipIf(Boolean(externalBaseUrl))(
      "accepts a WebSocket handshake from the app shells and from clients without an Origin",
      async () => {
        const harness = (session: string) => `/v1/agents/harness?session=${session}`;
        const handshakes = await Promise.all([
          send(server!.baseUrl, harness("smoke-no-origin"), {}, true),
          send(server!.baseUrl, harness("smoke-desktop"), { Origin: "http://localhost:1420" }, true),
          send(server!.baseUrl, harness("smoke-web"), { Origin: "http://localhost:1430" }, true)
        ]);

        expect(handshakes.map((handshake) => handshake.status)).toEqual([101, 101, 101]);
      }
    );
  });
}
