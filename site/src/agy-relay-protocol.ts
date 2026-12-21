export type RelayRole = "desktop" | "mobile";

export type RelayStatus =
  | "ready"
  | "desktop_offline"
  | "signin_required"
  | "recording"
  | "finishing";

export type RelayControlMessage =
  | { type: "start"; lang: "km" | "en" | "auto"; style?: string }
  | { type: "stop" }
  | { type: "cancel" }
  | { type: "ping" }
  | { type: "pong" }
  | { type: "status"; status: RelayStatus; engine?: string }
  | { type: "live"; text: string }
  | { type: "final"; text: string; engine?: string }
  | { type: "error"; code: string; message: string };

const MAX_CONTROL_BYTES = 16 * 1024;
const MAX_AUDIO_FRAME_BYTES = 64 * 1024;
const ACCOUNT_ID_RE = /^[a-zA-Z0-9_-]{8,64}$/;

export function isValidAccountId(value: string | null): value is string {
  return typeof value === "string" && ACCOUNT_ID_RE.test(value);
}

export function parseRelayRole(value: string | null): RelayRole | null {
  if (value === "desktop" || value === "mobile") return value;
  return null;
}

export function isValidAudioFrame(data: ArrayBuffer | ArrayBufferView): boolean {
  const bytes = data instanceof ArrayBuffer ? data.byteLength : data.byteLength;
  return bytes > 0 && bytes <= MAX_AUDIO_FRAME_BYTES;
}

export function parseControlMessage(raw: string): RelayControlMessage | null {
  if (raw.length === 0 || raw.length > MAX_CONTROL_BYTES) return null;
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    return null;
  }
  const msg = parsed as Record<string, unknown>;
  switch (msg.type) {
    case "start": {
      const lang = msg.lang === "km" || msg.lang === "en" || msg.lang === "auto" ? msg.lang : "km";
      const style = typeof msg.style === "string" ? msg.style.slice(0, 32) : undefined;
      return style ? { type: "start", lang, style } : { type: "start", lang };
    }
    case "stop":
    case "cancel":
    case "ping":
    case "pong":
      return { type: msg.type };
    case "status": {
      const allowed: RelayStatus[] = [
        "ready",
        "desktop_offline",
        "signin_required",
        "recording",
        "finishing",
      ];
      if (typeof msg.status !== "string" || !allowed.includes(msg.status as RelayStatus)) {
        return null;
      }
      const engine = typeof msg.engine === "string" ? msg.engine.slice(0, 32) : undefined;
      return engine
        ? { type: "status", status: msg.status as RelayStatus, engine }
        : { type: "status", status: msg.status as RelayStatus };
    }
    case "live":
      return typeof msg.text === "string" ? { type: "live", text: msg.text.slice(0, 8000) } : null;
    case "final": {
      if (typeof msg.text !== "string") return null;
      const engine = typeof msg.engine === "string" ? msg.engine.slice(0, 32) : undefined;
      return engine
        ? { type: "final", text: msg.text.slice(0, 8000), engine }
        : { type: "final", text: msg.text.slice(0, 8000) };
    }
    case "error": {
      if (typeof msg.code !== "string" || typeof msg.message !== "string") return null;
      return {
        type: "error",
        code: msg.code.slice(0, 48),
        message: msg.message.slice(0, 240),
      };
    }
    default:
      return null;
  }
}

export async function sha256Hex(input: string): Promise<string> {
  const bytes = new TextEncoder().encode(input);
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

export function constantTimeEqual(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i += 1) {
    diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  }
  return diff === 0;
}

export async function deriveRoomToken(accountId: string, secret: string): Promise<string> {
  return sha256Hex(`soor-agy-relay:v1:${accountId}:${secret}`);
}

export async function verifyRoomToken(
  accountId: string,
  presented: string | null,
  secret: string | undefined,
): Promise<boolean> {
  if (!presented || !secret || secret.length < 16) return false;
  const expected = await deriveRoomToken(accountId, secret);
  return constantTimeEqual(presented, expected);
}

export interface PairingRequest {
  account?: string;
}

export interface PairingCredentials {
  account: string;
  token: string;
}

const MIN_SECRET_LENGTH = 16;

export function generateAccountId(byteLength = 12): string {
  const safeBytes = Math.min(Math.max(Math.floor(byteLength), 4), 24);
  const random = new Uint8Array(safeBytes);
  crypto.getRandomValues(random);
  const hex = [...random].map((b) => b.toString(16).padStart(2, "0")).join("");
  return `acct_${hex}`;
}

export function parsePairingRequest(raw: string): PairingRequest | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return {};
  if (trimmed.length > MAX_CONTROL_BYTES) return null;

  let parsed: unknown;
  try {
    parsed = JSON.parse(trimmed);
  } catch {
    return null;
  }

  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    return null;
  }

  const body = parsed as Record<string, unknown>;
  if (body.account === undefined || body.account === null) {
    return {};
  }

  if (typeof body.account !== "string" || !isValidAccountId(body.account)) {
    return null;
  }

  return { account: body.account };
}

export async function createPairingCredentials(
  accountOrUndefined: string | undefined,
  secret: string | undefined,
): Promise<PairingCredentials | null> {
  if (!secret || secret.length < MIN_SECRET_LENGTH) return null;
  const account = accountOrUndefined ?? generateAccountId();
  if (!isValidAccountId(account)) return null;
  const token = await deriveRoomToken(account, secret);
  return { account, token };
}

/**
 * Builds the canonical `soor://pair` deep link accepted by the iOS app's
 * `AgyRelayPairingLink.parse` (QR scan, paste, or direct open).
 */
export function buildPairingDeepLink(
  baseWssUrl: string,
  account: string,
  token: string,
): string | null {
  if (!isValidAccountId(account) || token.length < MIN_SECRET_LENGTH) return null;
  let parsed: URL;
  try {
    parsed = new URL(baseWssUrl);
  } catch {
    return null;
  }
  if (parsed.protocol !== "wss:") return null;
  const server = `${parsed.protocol}//${parsed.host}`;
  const link = new URL("soor://pair");
  link.searchParams.set("server", server);
  link.searchParams.set("account", account);
  link.searchParams.set("token", token);
  return link.toString();
}
