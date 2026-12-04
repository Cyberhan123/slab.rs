/**
 * The admin token this client presents to slab-server.
 *
 * `server.admin.token` on the server decides who may call the gateway. A
 * client keeps its copy here — in the browser's own storage, never in a URL —
 * and attaches it to every request: an `Authorization: Bearer` header where
 * headers can be set, and a WebSocket subprotocol where they cannot.
 */

/** The subprotocol every Slab WebSocket negotiates; the server selects it. */
export const SLAB_WS_PROTOCOL = "slab";
/** Prefix of the subprotocol entry that carries the token as unpadded base64url. */
const WS_TOKEN_PROTOCOL_PREFIX = "slab.auth.";
const STORAGE_KEY = "slab.adminToken";

/** Session copy for clients whose storage is unavailable or full. */
let sessionToken: string | null = null;

function storage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    // Reading `localStorage` itself throws when storage is denied.
    return null;
  }
}

function normalize(token: string | null | undefined): string | null {
  const trimmed = token?.trim();
  return trimmed ? trimmed : null;
}

/** The admin token saved on this client, or `null` when none is. */
export function getLocalAdminToken(): string | null {
  let stored: string | null = null;
  try {
    stored = storage()?.getItem(STORAGE_KEY) ?? null;
  } catch {
    stored = null;
  }
  return normalize(stored) ?? sessionToken;
}

/** Save the token this client presents, or clear it with `null` or a blank string. */
export function setLocalAdminToken(token: string | null): void {
  const normalized = normalize(token);
  sessionToken = normalized;
  const store = storage();
  if (!store) {
    return;
  }
  try {
    if (normalized) {
      store.setItem(STORAGE_KEY, normalized);
    } else {
      store.removeItem(STORAGE_KEY);
    }
  } catch {
    // Quota exceeded or privacy mode: the token lasts for this session only.
  }
}

/** Headers that present the saved token, for requests made outside `apiClient`. */
export function adminAuthHeaders(
  token: string | null = getLocalAdminToken(),
): Record<string, string> {
  return token ? { Authorization: `Bearer ${token}` } : {};
}

/**
 * The subprotocols to offer a Slab WebSocket. A browser cannot set headers on
 * a WebSocket handshake, so the token rides in the protocol list instead; the
 * server answers with `slab` whether or not a token was offered.
 */
export function slabWebSocketProtocols(
  token: string | null = getLocalAdminToken(),
): string[] {
  const protocols = [SLAB_WS_PROTOCOL];
  if (token) {
    protocols.push(`${WS_TOKEN_PROTOCOL_PREFIX}${base64Url(token)}`);
  }
  return protocols;
}

/** A WebSocket to the Slab server that presents the saved token. */
export function openSlabWebSocket(url: string): WebSocket {
  return new WebSocket(url, slabWebSocketProtocols());
}

function base64Url(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}
