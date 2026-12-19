import { sha256Hex } from "./agy-relay-protocol";

const GOOGLE_JWKS_URL = "https://www.googleapis.com/oauth2/v3/certs";
const GOOGLE_ISSUERS = new Set(["https://accounts.google.com", "accounts.google.com"]);
const CLOCK_SKEW_SECONDS = 60;
const JWKS_CACHE_TTL_MS = 60 * 60 * 1000;

export interface GoogleJwk extends JsonWebKey {
  kid?: string;
  alg?: string;
  use?: string;
}

export interface GoogleJwks {
  keys: GoogleJwk[];
}

export interface VerifiedGoogleIdentity {
  sub: string;
  email: string;
  emailVerified: boolean;
  name?: string;
  picture?: string;
}

export interface GoogleVerifyOptions {
  allowedClientIds: string[];
  nowSeconds?: number;
  fetchJwks?: () => Promise<GoogleJwks>;
}

let cachedJwks: { expiresAt: number; keys: GoogleJwk[] } | null = null;

function base64UrlToBytes(input: string): Uint8Array {
  const padded = input.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(input.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function decodeJwtSegment<T>(segment: string): T | null {
  try {
    const bytes = base64UrlToBytes(segment);
    const json = new TextDecoder().decode(bytes);
    const parsed: unknown = JSON.parse(json);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? (parsed as T) : null;
  } catch {
    return null;
  }
}

export function parseAllowedClientIds(raw: string | undefined): string[] {
  if (!raw) return [];
  return raw
    .split(",")
    .map((id) => id.trim())
    .filter((id) => id.length > 0);
}

/**
 * Derives a deterministic, privacy-preserving relay room ID from a Google `sub`.
 * Both desktop and mobile signing in with the same Google account land in the same room.
 */
export async function deriveGoogleAccountId(sub: string): Promise<string> {
  const hash = await sha256Hex(`soor-google-account:v1:${sub}`);
  return `acct_${hash.slice(0, 24)}`;
}

async function fetchGoogleJwksDefault(): Promise<GoogleJwks> {
  const now = Date.now();
  if (cachedJwks && cachedJwks.expiresAt > now) {
    return { keys: cachedJwks.keys };
  }
  const res = await fetch(GOOGLE_JWKS_URL, {
    headers: { Accept: "application/json" },
  });
  if (!res.ok) {
    throw new Error(`Failed to fetch Google JWKS (${res.status})`);
  }
  const data = (await res.json()) as GoogleJwks;
  if (!data || !Array.isArray(data.keys)) {
    throw new Error("Invalid Google JWKS payload");
  }
  cachedJwks = { expiresAt: now + JWKS_CACHE_TTL_MS, keys: data.keys };
  return data;
}

function audienceMatches(aud: unknown, allowed: string[]): boolean {
  if (allowed.length === 0) return false;
  if (typeof aud === "string") {
    return allowed.includes(aud);
  }
  if (Array.isArray(aud)) {
    return aud.some((item) => typeof item === "string" && allowed.includes(item));
  }
  return false;
}

/**
 * Verifies a Google OAuth 2.0 / OIDC ID token (RS256) using Google's public JWKS
 * and the standard Web Crypto API (zero external dependencies).
 */
export async function verifyGoogleIdToken(
  idToken: string,
  options: GoogleVerifyOptions,
): Promise<VerifiedGoogleIdentity | null> {
  if (typeof idToken !== "string" || idToken.length < 32 || idToken.length > 8192) {
    return null;
  }
  const parts = idToken.split(".");
  if (parts.length !== 3) return null;
  const [headerSeg, payloadSeg, sigSeg] = parts;

  const header = decodeJwtSegment<{ alg?: string; kid?: string }>(headerSeg);
  if (!header || header.alg !== "RS256" || typeof header.kid !== "string" || header.kid.length === 0) {
    return null;
  }

  const payload = decodeJwtSegment<Record<string, unknown>>(payloadSeg);
  if (!payload) return null;

  const now = options.nowSeconds ?? Math.floor(Date.now() / 1000);
  const iss = typeof payload.iss === "string" ? payload.iss : "";
  const exp = typeof payload.exp === "number" ? payload.exp : 0;
  const nbf = typeof payload.nbf === "number" ? payload.nbf : 0;
  const sub = typeof payload.sub === "string" ? payload.sub.trim() : "";
  const email = typeof payload.email === "string" ? payload.email.trim().toLowerCase() : "";
  const emailVerified = payload.email_verified === true;

  if (!GOOGLE_ISSUERS.has(iss)) return null;
  if (!audienceMatches(payload.aud, options.allowedClientIds)) return null;
  if (exp <= now - CLOCK_SKEW_SECONDS) return null;
  if (nbf > 0 && nbf > now + CLOCK_SKEW_SECONDS) return null;
  if (!sub || !email || !emailVerified) return null;

  const jwks = await (options.fetchJwks ?? fetchGoogleJwksDefault)();
  const jwk = jwks.keys.find((key) => key.kid === header.kid && key.kty === "RSA");
  if (!jwk) return null;

  const cryptoKey = await crypto.subtle.importKey(
    "jwk",
    jwk,
    { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" },
    false,
    ["verify"],
  );

  const signedBytes = new TextEncoder().encode(`${headerSeg}.${payloadSeg}`);
  const signatureBytes = base64UrlToBytes(sigSeg);
  const ok = await crypto.subtle.verify(
    "RSASSA-PKCS1-v1_5",
    cryptoKey,
    signatureBytes,
    signedBytes,
  );
  if (!ok) return null;

  const name = typeof payload.name === "string" ? payload.name.trim().slice(0, 120) : undefined;
  const picture = typeof payload.picture === "string" && payload.picture.startsWith("https://")
    ? payload.picture.slice(0, 512)
    : undefined;

  return { sub, email, emailVerified, name, picture };
}
