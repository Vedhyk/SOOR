import { createRateLimiter, isAuthorizedInvite, MAX_BASE64_CHARS, parseTranscribeRequest } from "./src/agy-relay-transcribe";
import { transcribeSmart } from "./src/soor-smart-live";

interface Env {
  GEMINI_API_KEY?: string;
  TRANSCRIBE_INVITE_CODES?: string;
}
const allow = createRateLimiter({ maxRequests: 15 });
const reply = (data: unknown, status = 200) =>
  Response.json(data, { status, headers: { "Cache-Control": "no-store" } });

export default {
  async fetch(request: Request, env: Env) {
    const path = new URL(request.url).pathname;
    if (path === "/health") return reply({ service: "soor-smart" });
    if (path !== "/v1/transcribe") return reply({ error: "Not found" }, 404);
    if (request.method !== "POST") return reply({ error: "POST required" }, 405);
    if (!env.TRANSCRIBE_INVITE_CODES?.split(",").some(code => code.trim()) ||
        !isAuthorizedInvite(request, env.TRANSCRIBE_INVITE_CODES)) {
      return reply({ error: "SMART test code required" }, 401);
    }
    if (!allow(request.headers.get("CF-Connecting-IP") ?? "local")) {
      return reply({ error: "Try again later" }, 429);
    }
    if (Number(request.headers.get("content-length")) > MAX_BASE64_CHARS + 4096) {
      return reply({ error: "Recording too long" }, 413);
    }
    const parsed = parseTranscribeRequest(await request.text());
    if (!parsed.ok) return reply(parsed, parsed.status);
    const { provider, lang } = parsed.value;
    if (provider !== "gemini-smart") return reply({ error: "SMART only" }, 400);
    const result = await transcribeSmart(parsed.value, env.GEMINI_API_KEY?.trim() ?? "");
    return result.ok ? reply({ ...result, engine: provider, lang }) : reply(result, result.status);
  },
};
