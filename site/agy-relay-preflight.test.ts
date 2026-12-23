import { describe, expect, mock, test } from "bun:test";

// `agy-relay-room.ts` imports DurableObject from workerd's virtual module.
mock.module("cloudflare:workers", () => ({
  DurableObject: class {},
}));

const { default: worker, SOOR_CONTRACT_VERSION } = await import("./agy-relay-worker");
import { createPairingCredentials } from "./src/agy-relay-protocol";

const SECRET = "test-relay-secret-at-least-16-chars";

function makeEnv(overrides: Record<string, unknown> = {}) {
  return {
    AGY_RELAY: {} as DurableObjectNamespace,
    AGY_RELAY_SECRET: SECRET,
    GEMINI_API_KEY: "test-gemini-key",
    GOOGLE_CLIENT_IDS: "client-1.apps.googleusercontent.com",
    ...overrides,
  };
}

describe("soor relay contract and preflight", () => {
  test("health returns contract version header and payload", async () => {
    const res = await worker.fetch(new Request("https://example.com/health"), makeEnv());
    expect(res.status).toBe(200);
    expect(res.headers.get("X-SOOR-Contract")).toBe(SOOR_CONTRACT_VERSION);
    const body = (await res.json()) as { ok: boolean; contractVersion: number };
    expect(body.ok).toBe(true);
    expect(body.contractVersion).toBe(1);
  });

  test("preflight reports ok when transcription is configured and never leaks secrets", async () => {
    const res = await worker.fetch(new Request("https://example.com/v1/preflight"), makeEnv());
    expect(res.status).toBe(200);
    expect(res.headers.get("X-SOOR-Contract")).toBe("1");
    const raw = await res.text();
    expect(raw).not.toContain("test-gemini-key");
    expect(raw).not.toContain(SECRET);
    const body = JSON.parse(raw) as {
      ok: boolean;
      checks: Array<{ name: string; status: string }>;
    };
    expect(body.ok).toBe(true);
    expect(body.checks.some((c) => c.name === "transcription_gemini" && c.status === "ok")).toBe(true);
    expect(body.checks.some((c) => c.name === "transcribe_access_policy")).toBe(true);
  });

  test("preflight returns 503 when no transcription backend is configured", async () => {
    const res = await worker.fetch(
      new Request("https://example.com/v1/preflight"),
      makeEnv({ GEMINI_API_KEY: undefined, AI: undefined }),
    );
    expect(res.status).toBe(503);
    const body = (await res.json()) as { ok: boolean };
    expect(body.ok).toBe(false);
  });

  test("REQUIRE_AUTH_FOR_TRANSCRIBE rejects unauthenticated requests with 401", async () => {
    const res = await worker.fetch(
      new Request("https://example.com/v1/transcribe", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ audioBase64: "AAAA", lang: "km-en" }),
      }),
      makeEnv({ REQUIRE_AUTH_FOR_TRANSCRIBE: "true" }),
    );
    expect(res.status).toBe(401);
    expect(res.headers.get("X-SOOR-Contract")).toBe("1");
  });

  test("REQUIRE_AUTH_FOR_TRANSCRIBE accepts valid account room token", async () => {
    const creds = await createPairingCredentials("acct_1234567890abcdef", SECRET);
    expect(creds).not.toBeNull();
    const res = await worker.fetch(
      new Request("https://example.com/v1/transcribe", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${creds!.token}`,
          "X-SOOR-Account": creds!.account,
        },
        // Intentionally invalid JSON to verify auth passed before payload parsing (returns 400, not 401)
        body: JSON.stringify({}),
      }),
      makeEnv({ REQUIRE_AUTH_FOR_TRANSCRIBE: "true" }),
    );
    expect(res.status).toBe(400);
  });
});
