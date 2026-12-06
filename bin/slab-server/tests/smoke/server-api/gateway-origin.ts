import { afterAll, beforeAll, describe, expect, it } from "vitest";

import {
  startSlabServerHarness,
  type SlabServerTestHarness
} from "../../support/slab-server";
import { createSmokeSession, externalBaseUrl, sendRaw } from "./shared";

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
    let harnessSessionId: string;

    beforeAll(async () => {
      if (externalBaseUrl) {
        return;
      }

      server = await startSlabServerHarness({});

      // The harness socket refuses a session that does not exist, so an
      // accepted handshake has to name a real one.
      harnessSessionId = await createSmokeSession(server);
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
            (await sendRaw(server!.baseUrl, path, { Origin: "https://evil.example" }, true)).status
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
        const refused = await sendRaw(server!.baseUrl, "/v1/models", { Origin: "https://evil.example" });
        expect(refused.status).toBe(403);

        const desktop = await sendRaw(server!.baseUrl, "/v1/models", { Origin: "http://localhost:1420" });
        expect(desktop.status).toBe(200);

        const web = await sendRaw(server!.baseUrl, "/v1/models", { Origin: "http://localhost:1430" });
        expect(web.status).toBe(200);
      }
    );

    it.skipIf(Boolean(externalBaseUrl))(
      "refuses a request that addresses the server by DNS name",
      async () => {
        const { port } = new URL(server!.baseUrl);

        const rebinding = await sendRaw(server!.baseUrl, "/health", { Host: `127.0.0.1.nip.io:${port}` });
        expect(rebinding.status).toBe(403);

        const byAddress = await sendRaw(server!.baseUrl, "/health", { Host: `127.0.0.1:${port}` });
        expect(byAddress.status).toBe(200);
      }
    );

    it.skipIf(Boolean(externalBaseUrl))(
      "accepts a WebSocket handshake from the app shells and from clients without an Origin",
      async () => {
        const harness = `/v1/agents/harness?session=${harnessSessionId}`;
        const handshakes = await Promise.all([
          sendRaw(server!.baseUrl, harness, {}, true),
          sendRaw(server!.baseUrl, harness, { Origin: "http://localhost:1420" }, true),
          sendRaw(server!.baseUrl, harness, { Origin: "http://localhost:1430" }, true)
        ]);

        expect(handshakes.map((handshake) => handshake.status)).toEqual([101, 101, 101]);
      }
    );
  });
}
