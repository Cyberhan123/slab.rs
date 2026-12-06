import { afterAll, beforeAll, describe, expect, it } from "vitest";

import {
  startSlabServerHarness,
  type SlabServerTestHarness
} from "../../support/slab-server";
import {
  createSmokeSession,
  externalBaseUrl,
  expectJson,
  sendRaw,
  slabWebSocketProtocols,
  type Schema
} from "./shared";

const ADMIN_TOKEN = "vitest-admin-token";

export function registerAdminAuthSmoke(): void {
  describe("slab-server admin authentication smoke", () => {
    let server: SlabServerTestHarness | undefined;
    let harness: string;

    beforeAll(async () => {
      if (externalBaseUrl) {
        return;
      }

      server = await startSlabServerHarness({
        adminToken: ADMIN_TOKEN
      });

      // The harness socket refuses a session that does not exist, so the
      // handshakes below name a real one.
      const sessionId = await createSmokeSession(server, {
        headers: { Authorization: `Bearer ${ADMIN_TOKEN}` }
      });
      harness = `/v1/agents/harness?session=${sessionId}`;
    });

    afterAll(async () => {
      await server?.stop();
    });

    it.skipIf(Boolean(externalBaseUrl))("requires bearer auth for management routes", async () => {
      const settings = await server!.request("/v1/settings");
      expect(settings.status).toBe(401);

      const backends = await server!.request("/v1/backends");
      expect(backends.status).toBe(401);

      const authorized = await expectJson<Schema["SettingsDocumentView"]>(server!, "/v1/settings", {
        headers: {
          Authorization: `Bearer ${ADMIN_TOKEN}`
        }
      });
      expect(authorized.response.ok).toBe(true);
      expect(Array.isArray(authorized.body.sections)).toBe(true);
    });

    it.skipIf(Boolean(externalBaseUrl))("gates the routes that used to be open, setup status and health excepted", async () => {
      // Model deletion, plugin install, session history and inference used to
      // answer anyone while a token was configured.
      const refused = await Promise.all(
        ["/v1/models", "/v1/plugins", "/v1/sessions", "/v1/chat/completions"].map((path) =>
          server!.request(path)
        )
      );
      expect(refused.map((response) => response.status)).toEqual([401, 401, 401, 401]);

      const models = await expectJson<unknown[]>(server!, "/v1/models", {
        headers: { Authorization: `Bearer ${ADMIN_TOKEN}` }
      });
      expect(models.response.status).toBe(200);

      // The two routes a client needs before it holds the token.
      const [setupStatus, health] = await Promise.all([
        server!.request("/v1/setup/status"),
        server!.request("/health")
      ]);
      expect([setupStatus.status, health.status]).toEqual([200, 200]);
    });

    it.skipIf(Boolean(externalBaseUrl))("accepts the admin token as a WebSocket subprotocol", async () => {
      // Browsers cannot put a header on a WebSocket handshake: this is how the
      // desktop, web and mobile apps present the token.
      const accepted = await sendRaw(
        server!.baseUrl,
        harness,
        { "Sec-WebSocket-Protocol": slabWebSocketProtocols(ADMIN_TOKEN) },
        true
      );
      expect(accepted.status).toBe(101);
      expect(accepted.protocol).toBe("slab");

      const refused = [
        await sendRaw(server!.baseUrl, harness, { "Sec-WebSocket-Protocol": "slab" }, true),
        await sendRaw(
          server!.baseUrl,
          harness,
          { "Sec-WebSocket-Protocol": slabWebSocketProtocols("wrong-token") },
          true
        )
      ];
      expect(refused.map((handshake) => handshake.status)).toEqual([401, 401]);
    });

    it.skipIf(Boolean(externalBaseUrl))("accepts the admin token as a Bearer header on a WebSocket", async () => {
      // Clients that can set headers — the desktop host, curl — need no subprotocol.
      const accepted = await sendRaw(
        server!.baseUrl,
        harness,
        { Authorization: `Bearer ${ADMIN_TOKEN}` },
        true
      );
      expect(accepted.status).toBe(101);
    });
  });
}
