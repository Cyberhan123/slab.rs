import { afterEach, describe, expect, it, vi } from "vitest";

import {
  SLAB_WS_PROTOCOL,
  adminAuthHeaders,
  getLocalAdminToken,
  setLocalAdminToken,
  slabWebSocketProtocols,
} from "../admin-token";

// The shared clients bind the global `fetch` and `XMLHttpRequest` when the
// module loads, so the stand-ins have to be in place before the import below.
const { fetchMock, requests, uploadedHeaders } = vi.hoisted(() => {
  const sent: Request[] = [];
  const uploads: Array<Record<string, string>> = [];
  const stub = vi.fn<
    (input: RequestInfo | URL, init?: RequestInit) => Promise<Response>
  >(async (input: RequestInfo | URL, init?: RequestInit) => {
    sent.push(input instanceof Request ? input : new Request(input, init));
    return new Response(
      JSON.stringify({
        schema_version: 2,
        sections: [],
        settings_path: "settings.json",
        warnings: [],
      }),
      {
        headers: { "content-type": "application/json" },
        status: 200,
      },
    );
  });

  class FakeXMLHttpRequest extends EventTarget {
    upload = new EventTarget();
    status = 200;
    statusText = "OK";
    responseText = JSON.stringify({ id: "plugin-1" });
    private readonly headers: Record<string, string> = {};

    open() {}
    setRequestHeader(name: string, value: string) {
      this.headers[name] = value;
    }
    send() {
      uploads.push(this.headers);
      queueMicrotask(() => this.dispatchEvent(new Event("load")));
    }
    abort() {}
  }

  Object.assign(globalThis, { fetch: stub, XMLHttpRequest: FakeXMLHttpRequest });
  return { fetchMock: stub, requests: sent, uploadedHeaders: uploads };
});

import api, { apiClient, postFormData } from "../index";

const AUTHORIZATION = "authorization";

/** What `localStorage` does where storage is denied. */
function denied(): never {
  throw new DOMException("storage denied", "SecurityError");
}

describe("admin token storage", () => {
  afterEach(() => {
    localStorage.clear();
    setLocalAdminToken(null);
  });

  it("keeps the saved token trimmed and clears it with a blank value", () => {
    expect(getLocalAdminToken()).toBeNull();

    setLocalAdminToken("  secret-token  ");
    expect(getLocalAdminToken()).toBe("secret-token");

    setLocalAdminToken("   ");
    expect(getLocalAdminToken()).toBeNull();
  });

  it("keeps a session copy when storage is denied", () => {
    const getItem = vi.spyOn(Storage.prototype, "getItem").mockImplementation(denied);
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(denied);
    try {
      setLocalAdminToken("session-token");
      expect(getLocalAdminToken()).toBe("session-token");
    } finally {
      getItem.mockRestore();
      setItem.mockRestore();
    }
  });
});

describe("presenting the admin token", () => {
  it("sends it as a Bearer header where headers can be set", () => {
    expect(adminAuthHeaders("secret-token")).toEqual({ Authorization: "Bearer secret-token" });
    expect(adminAuthHeaders(null)).toEqual({});
  });

  it("offers it as a WebSocket subprotocol next to the slab protocol", () => {
    expect(slabWebSocketProtocols(null)).toEqual([SLAB_WS_PROTOCOL]);
    expect(slabWebSocketProtocols("secret-token")).toEqual([
      "slab",
      "slab.auth.c2VjcmV0LXRva2Vu",
    ]);
  });

  it("encodes any token as unpadded base64url the server can decode", () => {
    const [, offered] = slabWebSocketProtocols("令牌 +/=");

    expect(offered).toMatch(/^slab\.auth\.[A-Za-z0-9_-]+$/);
    expect(Buffer.from(offered.slice("slab.auth.".length), "base64url").toString("utf8")).toBe(
      "令牌 +/=",
    );
  });
});

describe("the shared API clients", () => {
  afterEach(() => {
    localStorage.clear();
    setLocalAdminToken(null);
    fetchMock.mockClear();
    requests.length = 0;
    uploadedHeaders.length = 0;
  });

  it("present the token saved on this client", async () => {
    setLocalAdminToken("saved-token");

    // The query hooks reach the server through the `queryFn` they build; the
    // context only has to carry the method and path it reads.
    const { queryFn } = api.queryOptions("get", "/v1/settings");
    await apiClient.GET("/v1/settings");
    await queryFn({
      queryKey: ["get", "/v1/settings"],
      signal: undefined,
    } as unknown as Parameters<typeof queryFn>[0]);

    expect(requests.map((request) => request.headers.get(AUTHORIZATION))).toEqual([
      "Bearer saved-token",
      "Bearer saved-token",
    ]);
  });

  it("send no Authorization header while no token is saved", async () => {
    await apiClient.GET("/v1/settings");

    expect(requests[0].headers.has(AUTHORIZATION)).toBe(false);
  });

  it("present it on multipart uploads, with and without progress", async () => {
    setLocalAdminToken("saved-token");

    await postFormData("/v1/plugins/import-pack", new File(["pack"], "p.plugin.slab"));
    await postFormData("/v1/plugins/import-pack", new File(["pack"], "p.plugin.slab"), {
      onUploadProgress: () => {},
    });

    expect(requests[0].headers.get(AUTHORIZATION)).toBe("Bearer saved-token");
    expect(uploadedHeaders).toEqual([{ Authorization: "Bearer saved-token" }]);
  });
});
