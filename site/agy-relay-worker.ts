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
  REQUIRE_AUTH_FOR_TRANSCRIBE?: string;
}

export const SOOR_CONTRACT_VERSION = "1";

const PAIR_HEADERS: Record<string, string> = {
  "Cache-Control": "no-store",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "no-referrer",
  "X-SOOR-Contract": SOOR_CONTRACT_VERSION,
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type, Authorization, X-Invite-Code, X-SOOR-Account, X-SOOR-Contract",
  "Access-Control-Expose-Headers": "X-SOOR-Contract, Retry-After",
};

interface PreflightCheck {
  name: string;
  status: "ok" | "warn" | "error";
  message: string;
}

function isAuthRequiredForTranscribe(env: Env): boolean {
  const raw = env.REQUIRE_AUTH_FOR_TRANSCRIBE?.trim().toLowerCase();
  return raw === "1" || raw === "true" || raw === "yes";
}

function buildPreflightChecks(env: Env): { ok: boolean; checks: PreflightCheck[] } {
  const hasGemini = Boolean(env.GEMINI_API_KEY && env.GEMINI_API_KEY.trim().length > 0);
  const hasWorkersAI = Boolean(env.AI);
  const allowedClients = parseAllowedClientIds(env.GOOGLE_CLIENT_IDS);
  const authRequired = isAuthRequiredForTranscribe(env);
  const hasRelaySecret = Boolean(env.AGY_RELAY_SECRET && env.AGY_RELAY_SECRET.length >= 16);
  const hasInviteCodes = Boolean(env.TRANSCRIBE_INVITE_CODES && env.TRANSCRIBE_INVITE_CODES.trim().length > 0);
  const rateMax = env.TRANSCRIBE_RATE_MAX ? Number(env.TRANSCRIBE_RATE_MAX) : DEFAULT_TRANSCRIBE_RATE_MAX;

  const checks: PreflightCheck[] = [
    {
      name: "transcription_gemini",
      status: hasGemini ? "ok" : hasWorkersAI ? "warn" : "error",
      message: hasGemini
        ? `configured (${env.GEMINI_MODEL || DEFAULT_GEMINI_MODEL})`
        : "GEMINI_API_KEY not configured",
    },
    {
      name: "transcription_workers_ai",
      status: hasWorkersAI ? "ok" : "warn",
      message: hasWorkersAI ? "binding available (English fallback)" : "Workers AI binding not attached",
    },
    {
      name: "google_auth",
      status: allowedClients.length > 0 ? "ok" : "warn",
      message: allowedClients.length > 0 ? `${allowedClients.length} client ID(s) configured` : "not configured",
    },
    {
      name: "relay_secret",
      status: hasRelaySecret ? "ok" : "warn",
      message: hasRelaySecret ? "configured" : "missing or shorter than 16 chars",
    },
    {
      name: "transcribe_access_policy",
      status: authRequired || hasInviteCodes ? "ok" : "warn",
      message: authRequired
        ? "auth_required (Bearer room token or invite code)"
        : hasInviteCodes
          ? "invite_code_required"
          : "open_ip_rate_limited",
    },
    {
      name: "rate_limit_per_min",
      status: Number.isFinite(rateMax) && rateMax > 0 ? "ok" : "warn",
      message: `${Number.isFinite(rateMax) && rateMax > 0 ? rateMax : DEFAULT_TRANSCRIBE_RATE_MAX} req/min`,
    },
  ];
  return {
    ok: checks.every((check) => check.status !== "error"),
    checks,
  };
}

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
      return Response.json(
        { ok: true, service: "soor-agy-relay", contractVersion: Number(SOOR_CONTRACT_VERSION) },
        { headers: { "X-SOOR-Contract": SOOR_CONTRACT_VERSION } },
      );
    }

    if (url.pathname === "/v1/preflight") {
      if (request.method === "OPTIONS") {
        return new Response(null, { status: 204, headers: PAIR_HEADERS });
      }
      const preflight = buildPreflightChecks(env);
      return pairJson(
        {
          ok: preflight.ok,
          service: "soor-agy-relay",
          contractVersion: Number(SOOR_CONTRACT_VERSION),
          checks: preflight.checks,
        },
        preflight.ok ? 200 : 503,
      );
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
      const hasInviteHeader = Boolean(request.headers.get("X-Invite-Code")?.trim());
      const hasInviteConfig = Boolean(env.TRANSCRIBE_INVITE_CODES && env.TRANSCRIBE_INVITE_CODES.trim().length > 0);
      const inviteValid = hasInviteConfig && isAuthorizedInvite(request, env.TRANSCRIBE_INVITE_CODES);

      const accountHeader = request.headers.get("X-SOOR-Account")?.trim() || null;
      const bearerToken = readToken(request, url);
      const tokenValid =
        Boolean(accountHeader && bearerToken && isValidAccountId(accountHeader) && env.AGY_RELAY_SECRET) &&
        (await verifyRoomToken(accountHeader, bearerToken, env.AGY_RELAY_SECRET));

      const authRequired = isAuthRequiredForTranscribe(env);
      if (authRequired && !tokenValid && !inviteValid) {
        return pairJson(
          { ok: false, error: "Sign in required for cloud transcription" },
          401,
        );
      }
      if (!tokenValid && hasInviteConfig && !inviteValid) {
        return pairJson(
          { ok: false, error: "Invalid or missing invite code" },
          401,
        );
      }

      const authMode = tokenValid ? "account_token" : inviteValid ? "invite_code" : hasInviteHeader ? "invite_unconfigured" : "open_ip";
      const ip = request.headers.get("CF-Connecting-IP") ?? "local";
      const rateKey = tokenValid && accountHeader ? `acct:${accountHeader}` : `ip:${ip}`;
      const customMax = env.TRANSCRIBE_RATE_MAX ? Number(env.TRANSCRIBE_RATE_MAX) : undefined;
      if (!allowTranscribeRequest(rateKey, Date.now(), customMax)) {
        return pairJson(
          { ok: false, error: "Too many transcription requests" },
          429,
          { "Retry-After": "60" },
        );
      }
      const startedAt = Date.now();
      const parsed = parseTranscribeRequest(await request.text());
      if (!parsed.ok) {
        return pairJson({ ok: false, error: parsed.error }, parsed.status);
      }
      const approxAudioBytes = Math.floor((parsed.value.audioBase64.length * 3) / 4);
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
        console.log(
          JSON.stringify({
            event: "transcribe",
            ok: false,
            engine,
            lang: parsed.value.lang,
            status,
            durationMs: Date.now() - startedAt,
            approxAudioBytes,
            authMode,
          }),
        );
        return pairJson(
          { ok: false, error: result?.error ?? "Transcription unavailable" },
          status,
          status === 429 ? { "Retry-After": "60" } : undefined,
        );
      }
      console.log(
        JSON.stringify({
          event: "transcribe",
          ok: true,
          engine,
          model: result.model,
          lang: parsed.value.lang,
          status: 200,
          durationMs: Date.now() - startedAt,
          approxAudioBytes,
          authMode,
        }),
      );
      return pairJson({
        ok: true,
        text: result.text,
        engine,
        model: result.model,
        lang: parsed.value.lang,
        accountBound: tokenValid,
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
