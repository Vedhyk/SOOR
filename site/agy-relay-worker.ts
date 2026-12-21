import { AgyRelayRoom } from "./agy-relay-room";
import {
  deriveGoogleAccountId,
  parseAllowedClientIds,
  verifyGoogleIdToken,
} from "./src/agy-relay-google-auth";
import {
  buildPairingDeepLink,
  createPairingCredentials,
  isValidAccountId,
  parsePairingRequest,
  parseRelayRole,
  verifyRoomToken,
} from "./src/agy-relay-protocol";
import {
  createRateLimiter,
  DEFAULT_GEMINI_MODEL,
  DEFAULT_TRANSCRIBE_RATE_MAX,
  isAuthorizedInvite,
  parseTranscribeRequest,
  transcribeWithGemini,
  transcribeWithWorkersAI,
  WORKERS_AI_WHISPER_MODEL,
  type WorkersAIBinding,
} from "./src/agy-relay-transcribe";

export { AgyRelayRoom };

interface Env {
  AGY_RELAY: DurableObjectNamespace;
  AI?: WorkersAIBinding;
  AGY_RELAY_SECRET?: string;
  GOOGLE_CLIENT_IDS?: string;
  GOOGLE_IOS_CLIENT_ID?: string;
  GEMINI_API_KEY?: string;
  GEMINI_MODEL?: string;
  TRANSCRIBE_INVITE_CODES?: string;
  TRANSCRIBE_RATE_MAX?: string;
}

const PAIR_HEADERS: Record<string, string> = {
  "Cache-Control": "no-store",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "no-referrer",
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type, Authorization, X-Invite-Code",
};

function pairJson(body: unknown, status = 200, extraHeaders?: Record<string, string>): Response {
  return Response.json(body, {
    status,
    headers: extraHeaders ? { ...PAIR_HEADERS, ...extraHeaders } : PAIR_HEADERS,
  });
}

function buildRelayUrl(url: URL, account: string, role: "desktop" | "mobile", token: string): string {
  const protocol = url.protocol === "https:" ? "wss:" : "ws:";
  const relayUrl = new URL(`${protocol}//${url.host}/v1/relay`);
  relayUrl.searchParams.set("account", account);
  relayUrl.searchParams.set("role", role);
  relayUrl.searchParams.set("token", token);
  return relayUrl.toString();
}

function readToken(request: Request, url: URL): string | null {
  const auth = request.headers.get("Authorization");
  if (auth?.startsWith("Bearer ")) {
    const bearer = auth.slice(7).trim();
    if (bearer.length > 0) return bearer;
  }
  const param = url.searchParams.get("token");
  return param && param.length > 0 ? param : null;
}

const PAIR_RATE_WINDOW_MS = 60_000;
const PAIR_RATE_MAX = 20;
const pairHits = new Map<string, number[]>();

function allowPairRequest(request: Request): boolean {
  const ip = request.headers.get("CF-Connecting-IP") ?? "local";
  const now = Date.now();
  const cutoff = now - PAIR_RATE_WINDOW_MS;
  const recent = (pairHits.get(ip) ?? []).filter((t) => t > cutoff);
  if (recent.length >= PAIR_RATE_MAX) {
    pairHits.set(ip, recent);
    return false;
  }
  recent.push(now);
  pairHits.set(ip, recent);
  if (pairHits.size > 4096) {
    for (const [k, times] of pairHits) {
      if (times.every((t) => t <= cutoff)) pairHits.delete(k);
    }
  }
  return true;
}

const allowTranscribeRequest = createRateLimiter({
  maxRequests: DEFAULT_TRANSCRIBE_RATE_MAX,
});

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (url.pathname === "/health") {
      return Response.json({ ok: true, service: "soor-agy-relay" });
    }

    if (url.pathname === "/v1/auth/config") {
      if (request.method === "OPTIONS") {
        return new Response(null, { status: 204, headers: PAIR_HEADERS });
      }
      const allowed = parseAllowedClientIds(env.GOOGLE_CLIENT_IDS);
      const iosClientId = env.GOOGLE_IOS_CLIENT_ID?.trim() || null;
      return pairJson({
        ok: true,
        googleEnabled: allowed.length > 0,
        googleIosClientId: iosClientId,
        relayWssUrl: `${url.protocol === "https:" ? "wss:" : "ws:"}//${url.host}`,
      });
    }

    if (url.pathname === "/v1/auth/google") {
      if (request.method === "OPTIONS") {
        return new Response(null, { status: 204, headers: PAIR_HEADERS });
      }
      if (request.method !== "POST") {
        return pairJson(
          { ok: false, error: "Method not allowed" },
          405,
          { Allow: "POST, OPTIONS" },
        );
      }
      if (!allowPairRequest(request)) {
        return pairJson(
          { ok: false, error: "Too many sign-in attempts" },
          429,
          { "Retry-After": "60" },
        );
      }
      if (!env.AGY_RELAY_SECRET || env.AGY_RELAY_SECRET.length < 16) {
        return pairJson(
          { ok: false, error: "Relay secret is not configured" },
          503,
        );
      }
      const allowedClientIds = parseAllowedClientIds(env.GOOGLE_CLIENT_IDS);
      if (allowedClientIds.length === 0) {
        return pairJson(
          { ok: false, error: "Google sign-in is not configured on this relay yet" },
          503,
        );
      }
      let idToken = "";
      try {
        const body = (await request.json()) as { idToken?: unknown };
        if (typeof body?.idToken === "string") {
          idToken = body.idToken.trim();
        }
      } catch {
        return pairJson({ ok: false, error: "Invalid JSON body" }, 400);
      }
      const identity = await verifyGoogleIdToken(idToken, { allowedClientIds });
      if (!identity) {
        return pairJson({ ok: false, error: "Invalid Google ID token" }, 401);
      }
      const account = await deriveGoogleAccountId(identity.sub);
      const credentials = await createPairingCredentials(account, env.AGY_RELAY_SECRET);
      if (!credentials) {
        return pairJson({ ok: false, error: "Unable to create session credentials" }, 500);
      }
      const relayBaseWss = `${url.protocol === "https:" ? "wss:" : "ws:"}//${url.host}`;
      return pairJson({
        ok: true,
        account: credentials.account,
        token: credentials.token,
        email: identity.email,
        name: identity.name ?? null,
        picture: identity.picture ?? null,
        pairLink: buildPairingDeepLink(relayBaseWss, credentials.account, credentials.token),
        desktopUrl: buildRelayUrl(url, credentials.account, "desktop", credentials.token),
        mobileUrl: buildRelayUrl(url, credentials.account, "mobile", credentials.token),
      });
    }

    if (url.pathname === "/v1/transcribe") {
      if (request.method === "OPTIONS") {
        return new Response(null, { status: 204, headers: PAIR_HEADERS });
      }
      if (request.method !== "POST") {
        return pairJson(
          { ok: false, error: "Method not allowed" },
          405,
          { Allow: "POST, OPTIONS" },
        );
      }
      const hasGemini = Boolean(env.GEMINI_API_KEY && env.GEMINI_API_KEY.trim().length > 0);
      const hasWorkersAI = Boolean(env.AI);
      if (!hasGemini && !hasWorkersAI) {
        return pairJson(
          { ok: false, error: "Transcription is not configured" },
          503,
        );
      }
      if (!isAuthorizedInvite(request, env.TRANSCRIBE_INVITE_CODES)) {
        return pairJson(
          { ok: false, error: "Invalid or missing invite code" },
          401,
        );
      }
      const ip = request.headers.get("CF-Connecting-IP") ?? "local";
      const customMax = env.TRANSCRIBE_RATE_MAX ? Number(env.TRANSCRIBE_RATE_MAX) : undefined;
      if (!allowTranscribeRequest(ip, Date.now(), customMax)) {
        return pairJson(
          { ok: false, error: "Too many transcription requests" },
          429,
          { "Retry-After": "60" },
        );
      }
      const parsed = parseTranscribeRequest(await request.text());
      if (!parsed.ok) {
        return pairJson({ ok: false, error: parsed.error }, parsed.status);
      }
      const requestedProvider =
        url.searchParams.get("provider")?.toLowerCase() || parsed.value.provider || "auto";

      const runWorkersAI = async () =>
        env.AI ? transcribeWithWorkersAI(parsed.value, env.AI, WORKERS_AI_WHISPER_MODEL) : null;
      const runGemini = async () =>
        hasGemini
          ? transcribeWithGemini(
              parsed.value,
              env.GEMINI_API_KEY!.trim(),
              env.GEMINI_MODEL || DEFAULT_GEMINI_MODEL,
            )
          : null;

      let result = null;
      let engine = "gemini-flash";

      if (requestedProvider === "workers-ai" || requestedProvider === "whisper") {
        engine = "workers-ai-whisper";
        result = await runWorkersAI();
        if (!result) {
          return pairJson({ ok: false, error: "Workers AI binding is not configured" }, 503);
        }
      } else if (requestedProvider === "gemini") {
        engine = "gemini-flash";
        result = await runGemini();
        if (!result) {
          return pairJson({ ok: false, error: "GEMINI_API_KEY is not configured" }, 503);
        }
      } else {
        // Default cascade: Gemini Flash-Lite -> Gemini 3.8 Flash (best Khmer+EN accuracy).
        // Workers AI whisper-large-v3-turbo produced garbled Khmer in real benchmark, so only fall back on English.
        if (hasGemini) {
          result = await runGemini();
          engine = "gemini-flash";
        }
        if ((!result || !result.ok) && hasWorkersAI && parsed.value.lang === "en") {
          const fallback = await runWorkersAI();
          if (fallback && fallback.ok) {
            result = fallback;
            engine = "workers-ai-whisper";
          } else if (!result) {
            result = fallback;
            engine = "workers-ai-whisper";
          }
        }
      }

      if (!result || !result.ok) {
        const status = result?.status ?? 503;
        return pairJson(
          { ok: false, error: result?.error ?? "Transcription unavailable" },
          status,
          status === 429 ? { "Retry-After": "60" } : undefined,
        );
      }
      return pairJson({
        ok: true,
        text: result.text,
        engine,
        model: result.model,
        lang: parsed.value.lang,
      });
    }

    if (url.pathname === "/v1/pair") {
      if (request.method === "OPTIONS") {
        return new Response(null, { status: 204, headers: PAIR_HEADERS });
      }
      if (request.method !== "POST") {
        return pairJson(
          { ok: false, error: "Method not allowed" },
          405,
          { Allow: "POST, OPTIONS" },
        );
      }
      if (!allowPairRequest(request)) {
        return pairJson(
          { ok: false, error: "Too many pairing requests" },
          429,
          { "Retry-After": "60" },
        );
      }

      if (!env.AGY_RELAY_SECRET || env.AGY_RELAY_SECRET.length < 16) {
        return pairJson(
          { ok: false, error: "Relay secret is not configured" },
          503,
        );
      }

      const rawBody = await request.text();
      const parsed = parsePairingRequest(rawBody);
      if (!parsed) {
        return pairJson(
          { ok: false, error: "Invalid pairing request" },
          400,
        );
      }

      const credentials = await createPairingCredentials(parsed.account, env.AGY_RELAY_SECRET);
      if (!credentials) {
        return pairJson(
          { ok: false, error: "Unable to create pairing credentials" },
          400,
        );
      }

      const relayBaseWss = `${url.protocol === "https:" ? "wss:" : "ws:"}//${url.host}`;
      return pairJson({
        ok: true,
        account: credentials.account,
        token: credentials.token,
        pairLink: buildPairingDeepLink(relayBaseWss, credentials.account, credentials.token),
        desktopUrl: buildRelayUrl(url, credentials.account, "desktop", credentials.token),
        mobileUrl: buildRelayUrl(url, credentials.account, "mobile", credentials.token),
      });
    }

    if (url.pathname !== "/v1/relay") {
      return new Response("Not found", { status: 404 });
    }

    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("Expected Upgrade: websocket", { status: 426 });
    }

    const account = url.searchParams.get("account");
    const role = parseRelayRole(url.searchParams.get("role"));
    if (!isValidAccountId(account) || !role) {
      return new Response("Invalid account or role", { status: 400 });
    }

    const token = readToken(request, url);
    const valid = await verifyRoomToken(account, token, env.AGY_RELAY_SECRET);
    if (!valid) {
      return new Response("Unauthorized", { status: 401 });
    }

    const id = env.AGY_RELAY.idFromName(account);
    const stub = env.AGY_RELAY.get(id);
    return stub.fetch(request);
  },
};
