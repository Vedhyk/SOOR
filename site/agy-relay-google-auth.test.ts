import { describe, expect, test } from "bun:test";
import {
  deriveGoogleAccountId,
  parseAllowedClientIds,
  verifyGoogleIdToken,
  type GoogleJwk,
} from "./src/agy-relay-google-auth";

function bytesToBase64Url(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

function jsonToBase64Url(value: unknown): string {
  return bytesToBase64Url(new TextEncoder().encode(JSON.stringify(value)));
}

async function createTestSigner() {
  const pair = await crypto.subtle.generateKey(
    {
      name: "RSASSA-PKCS1-v1_5",
      modulusLength: 2048,
      publicExponent: new Uint8Array([1, 0, 1]),
      hash: "SHA-256",
    },
    true,
    ["sign", "verify"],
  );
  const publicJwk = (await crypto.subtle.exportKey("jwk", pair.publicKey)) as GoogleJwk;
  publicJwk.kid = "test-key-1";
  publicJwk.alg = "RS256";
  publicJwk.use = "sig";

  async function sign(payload: Record<string, unknown>, kid = "test-key-1"): Promise<string> {
    const headerSeg = jsonToBase64Url({ alg: "RS256", typ: "JWT", kid });
    const payloadSeg = jsonToBase64Url(payload);
    const data = new TextEncoder().encode(`${headerSeg}.${payloadSeg}`);
    const sig = await crypto.subtle.sign("RSASSA-PKCS1-v1_5", pair.privateKey, data);
    return `${headerSeg}.${payloadSeg}.${bytesToBase64Url(new Uint8Array(sig))}`;
  }

  return { publicJwk, sign };
}

describe("Google ID token verification", () => {
  test("parses comma-separated allowed client IDs", () => {
    expect(parseAllowedClientIds(" a.apps.googleusercontent.com , b.apps.googleusercontent.com , "))
      .toEqual(["a.apps.googleusercontent.com", "b.apps.googleusercontent.com"]);
    expect(parseAllowedClientIds(undefined)).toEqual([]);
  });

  test("derives deterministic privacy-preserving room IDs", async () => {
    const a = await deriveGoogleAccountId("108123456789");
    const b = await deriveGoogleAccountId("108123456789");
    const c = await deriveGoogleAccountId("999123456789");
    expect(a).toBe(b);
    expect(a).not.toBe(c);
    expect(a.startsWith("acct_")).toBe(true);
    expect(a.length).toBe(29);
  });

  test("verifies a valid RS256 Google ID token", async () => {
    const { publicJwk, sign } = await createTestSigner();
    const now = Math.floor(Date.now() / 1000);
    const token = await sign({
      iss: "https://accounts.google.com",
      aud: "soor-ios.apps.googleusercontent.com",
      sub: "108999111222",
      email: "User@Example.com",
      email_verified: true,
      name: "SOOR Tester",
      picture: "https://lh3.googleusercontent.com/avatar.png",
      exp: now + 3600,
    });

    const identity = await verifyGoogleIdToken(token, {
      allowedClientIds: ["soor-ios.apps.googleusercontent.com"],
      nowSeconds: now,
      fetchJwks: async () => ({ keys: [publicJwk] }),
    });

    expect(identity).toEqual({
      sub: "108999111222",
      email: "user@example.com",
      emailVerified: true,
      name: "SOOR Tester",
      picture: "https://lh3.googleusercontent.com/avatar.png",
    });
  });

  test("rejects wrong audience, expired token, and unverified email", async () => {
    const { publicJwk, sign } = await createTestSigner();
    const now = Math.floor(Date.now() / 1000);
    const opts = {
      allowedClientIds: ["soor-ios.apps.googleusercontent.com"],
      nowSeconds: now,
      fetchJwks: async () => ({ keys: [publicJwk] }),
    };

    const wrongAud = await sign({
      iss: "https://accounts.google.com",
      aud: "other-app.apps.googleusercontent.com",
      sub: "1",
      email: "a@example.com",
      email_verified: true,
      exp: now + 3600,
    });
    expect(await verifyGoogleIdToken(wrongAud, opts)).toBeNull();

    const expired = await sign({
      iss: "https://accounts.google.com",
      aud: "soor-ios.apps.googleusercontent.com",
      sub: "1",
      email: "a@example.com",
      email_verified: true,
      exp: now - 300,
    });
    expect(await verifyGoogleIdToken(expired, opts)).toBeNull();

    const unverified = await sign({
      iss: "https://accounts.google.com",
      aud: "soor-ios.apps.googleusercontent.com",
      sub: "1",
      email: "a@example.com",
      email_verified: false,
      exp: now + 3600,
    });
    expect(await verifyGoogleIdToken(unverified, opts)).toBeNull();
  });
});
