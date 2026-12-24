import { describe, expect, test } from "bun:test";
import {
  buildTranscribePrompt,
  createRateLimiter,
  isAuthorizedInvite,
  MAX_BASE64_CHARS,
  parseTranscribeRequest,
  transcribeWithGemini,
  transcribeWithWorkersAI,
  WORKERS_AI_WHISPER_MODEL,
} from "./src/agy-relay-transcribe";

describe("soor /v1/transcribe helper", () => {
  test("parses valid audio request and defaults mimeType/lang", () => {
    const parsed = parseTranscribeRequest(
      JSON.stringify({ audioBase64: "AAAA", lang: "km-en" }),
    );
    expect(parsed).toEqual({
      ok: true,
      value: {
        audioBase64: "AAAA",
        mimeType: "audio/wav",
        lang: "km-en",
        provider: "auto",
      },
    });
  });

  test("rejects invalid JSON, empty audio, bad base64, and unsupported mimeType", () => {
    expect(parseTranscribeRequest("").ok).toBe(false);
    expect(parseTranscribeRequest("not-json").ok).toBe(false);
    expect(parseTranscribeRequest(JSON.stringify({ audioBase64: "" })).ok).toBe(false);
    expect(parseTranscribeRequest(JSON.stringify({ audioBase64: "bad!@#" })).ok).toBe(false);
    expect(
      parseTranscribeRequest(JSON.stringify({ audioBase64: "AAAA", mimeType: "text/plain" })).ok,
    ).toBe(false);
  });

  test("rejects oversized audio payload with 413", () => {
    const huge = "A".repeat(MAX_BASE64_CHARS + 16);
    const parsed = parseTranscribeRequest(JSON.stringify({ audioBase64: huge }));
    expect(parsed).toEqual({
      ok: false,
      status: 413,
      error: "Audio payload exceeds 4 MiB limit",
    });
  });

  test("enforces sliding-window rate limit per IP", () => {
    const allow = createRateLimiter({ windowMs: 60_000, maxRequests: 2 });
    expect(allow("1.2.3.4", 1_000)).toBe(true);
    expect(allow("1.2.3.4", 2_000)).toBe(true);
    expect(allow("1.2.3.4", 3_000)).toBe(false);
    expect(allow("9.9.9.9", 3_000)).toBe(true);
    expect(allow("1.2.3.4", 62_000)).toBe(true);
  });

  test("respects custom limitOverride across calls", () => {
    const allow = createRateLimiter({ windowMs: 60_000, maxRequests: 30 });
    expect(allow("5.5.5.5", 1_000, 1)).toBe(true);
    expect(allow("5.5.5.5", 2_000, 1)).toBe(false);
  });

  test("checks optional invite codes", () => {
    const reqNoHeader = new Request("https://example.com/v1/transcribe", { method: "POST" });
    const reqValid = new Request("https://example.com/v1/transcribe", {
      method: "POST",
      headers: { "X-Invite-Code": "BETA-01" },
    });
    expect(isAuthorizedInvite(reqNoHeader, undefined)).toBe(true);
    expect(isAuthorizedInvite(reqNoHeader, "BETA-01, BETA-02")).toBe(false);
    expect(isAuthorizedInvite(reqValid, "BETA-01, BETA-02")).toBe(true);
  });

  test("builds Khmer/English prompt and parses Gemini API response", async () => {
    expect(buildTranscribePrompt("km")).toContain("Khmer");
    const vocabPrompt = buildTranscribePrompt("km-en", ["SOOR", "ANTIGRAVITY_MIC", "root cause"]);
    expect(vocabPrompt).toContain("SOOR, ANTIGRAVITY_MIC, root cause");
    const parsedVocab = parseTranscribeRequest(
      JSON.stringify({
        audioBase64: "AAAA",
        lang: "km-en",
        customVocabulary: [" SOOR ", "soor", "", "ANTIGRAVITY_MIC", ...Array(120).fill("term")],
      }),
    );
    expect(parsedVocab.ok).toBe(true);
    if (parsedVocab.ok) {
      expect(parsedVocab.value.customVocabulary).toEqual(["SOOR", "ANTIGRAVITY_MIC", "term"]);
    }
    let capturedUrl = "";
    let capturedKey = "";
    const fakeFetch: typeof fetch = async (input, init) => {
      capturedUrl = String(input);
      const headers = new Headers(init?.headers);
      capturedKey = headers.get("x-goog-api-key") ?? "";
      return Response.json({
        candidates: [{ content: { parts: [{ text: "  សួស្តី SOOR!  " }] } }],
      });
    };

    const result = await transcribeWithGemini(
      { audioBase64: "AAAA", mimeType: "audio/m4a", lang: "km" },
      "test-api-key",
      "gemini-3.5-flash-lite",
      fakeFetch,
    );
    expect(capturedUrl).toContain("models/gemini-3.5-flash-lite:generateContent");
    expect(capturedKey).toBe("test-api-key");
    expect(result).toEqual({ ok: true, text: "សួស្តី SOOR!", model: "gemini-3.5-flash-lite" });
  });

  test("falls back to secondary model on 503", async () => {
    const calls: string[] = [];
    const fakeFetch: typeof fetch = async (input) => {
      const url = String(input);
      calls.push(url);
      if (url.includes("gemini-3.5-flash-lite")) {
        return new Response("busy", { status: 503 });
      }
      return Response.json({
        candidates: [{ content: { parts: [{ text: "fallback ok" }] } }],
      });
    };
    const result = await transcribeWithGemini(
      { audioBase64: "AAAA", mimeType: "audio/wav", lang: "en" },
      "test-api-key",
      "gemini-3.5-flash-lite",
      fakeFetch,
      ["gemini-3.8-flash"],
    );
    expect(calls.length).toBe(2);
    expect(result).toEqual({ ok: true, text: "fallback ok", model: "gemini-3.8-flash" });
  });

  test("maps Gemini 429 cleanly without leaking key", async () => {
    const fakeFetch: typeof fetch = async () => new Response("quota", { status: 429 });
    const result = await transcribeWithGemini(
      { audioBase64: "AAAA", mimeType: "audio/wav", lang: "km" },
      "super-secret-key",
      "gemini-3.5-flash-lite",
      fakeFetch,
      [],
    );
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.status).toBe(429);
      expect(result.error).not.toContain("super-secret-key");
    }
  });

  test("transcribes via Workers AI whisper-large-v3-turbo with Khmer language hint", async () => {
    let seenModel = "";
    let seenInput: Record<string, unknown> = {};
    const fakeAI = {
      async run(model: string, input: Record<string, unknown>) {
        seenModel = model;
        seenInput = input;
        return { text: "  សួស្តី Cloudflare AI!  " };
      },
    };
    const result = await transcribeWithWorkersAI(
      { audioBase64: "AAAA", mimeType: "audio/wav", lang: "km" },
      fakeAI,
    );
    expect(seenModel).toBe(WORKERS_AI_WHISPER_MODEL);
    expect(seenInput).toEqual({ audio: "AAAA", task: "transcribe", language: "km" });
    expect(result).toEqual({
      ok: true,
      text: "សួស្តី Cloudflare AI!",
      model: WORKERS_AI_WHISPER_MODEL,
    });
  });

  test("handles Workers AI AiError 3030 cleanly", async () => {
    const fakeAI = {
      async run() {
        throw new Error("AiError: Failed to decode audio file (3030)");
      },
    };
    const result = await transcribeWithWorkersAI(
      { audioBase64: "AAAA", mimeType: "audio/wav", lang: "auto" },
      fakeAI,
    );
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.status).toBe(502);
      expect(result.error).toContain("3030");
    }
  });
});
