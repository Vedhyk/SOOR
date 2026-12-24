export const DEFAULT_GEMINI_MODEL = "gemini-3.5-flash-lite";
export const FALLBACK_GEMINI_MODELS = ["gemini-3.8-flash"];
export const WORKERS_AI_WHISPER_MODEL = "@cf/openai/whisper-large-v3-turbo";

export type TranscribeProvider = "auto" | "gemini" | "gemini-smart" | "workers-ai";

export interface WorkersAIBinding {
  run(model: string, input: Record<string, unknown>): Promise<{ text?: unknown }>;
}
export const MAX_AUDIO_BYTES = 4 * 1024 * 1024; // 4 MiB cap
export const MAX_BASE64_CHARS = Math.ceil((MAX_AUDIO_BYTES * 4) / 3) + 64;
export const DEFAULT_TRANSCRIBE_RATE_WINDOW_MS = 60_000;
export const DEFAULT_TRANSCRIBE_RATE_MAX = 30;

export const ALLOWED_AUDIO_MIME_TYPES = new Set([
  "audio/wav",
  "audio/x-wav",
  "audio/mp4",
  "audio/m4a",
  "audio/aac",
  "audio/ogg",
  "audio/webm",
  "audio/mpeg",
  "audio/flac",
  "audio/pcm",
]);

export type TranscribeLang = "km" | "en" | "km-en" | "auto";

export const MAX_CUSTOM_VOCABULARY = 100;

export interface TranscribeRequest {
  audioBase64: string;
  mimeType: string;
  lang: TranscribeLang;
  provider?: TranscribeProvider;
  customVocabulary?: string[];
}

export type ParseTranscribeResult =
  | { ok: true; value: TranscribeRequest }
  | { ok: false; status: number; error: string };

const BASE64_RE = /^[A-Za-z0-9+/]+={0,2}$/;

function normalizeMimeType(raw: unknown): string | null {
  if (raw === undefined || raw === null || raw === "") return "audio/wav";
  if (typeof raw !== "string") return null;
  const base = raw.split(";")[0]?.trim().toLowerCase() ?? "";
  return ALLOWED_AUDIO_MIME_TYPES.has(base) ? base : null;
}

function normalizeLang(raw: unknown): TranscribeLang {
  if (typeof raw !== "string") return "km";
  const cleaned = raw.trim().toLowerCase();
  if (cleaned === "en" || cleaned.startsWith("en-")) return "en";
  if (cleaned === "km-en" || cleaned === "mixed") return "km-en";
  if (cleaned === "auto") return "auto";
  return "km";
}

function normalizeProvider(raw: unknown): TranscribeProvider {
  if (typeof raw !== "string") return "auto";
  const cleaned = raw.trim().toLowerCase();
  if (cleaned === "gemini-smart") return "gemini-smart";
  if (cleaned === "gemini") return "gemini";
  if (cleaned === "workers-ai" || cleaned === "whisper") return "workers-ai";
  return "auto";
}

function normalizeCustomVocabulary(raw: unknown): string[] | undefined {
  if (!Array.isArray(raw)) return undefined;
  const seen = new Set<string>();
  const terms: string[] = [];
  for (const item of raw) {
    if (typeof item !== "string") continue;
    const cleaned = item.trim().slice(0, 64);
    if (!cleaned || seen.has(cleaned.toLowerCase())) continue;
    seen.add(cleaned.toLowerCase());
    terms.push(cleaned);
    if (terms.length >= MAX_CUSTOM_VOCABULARY) break;
  }
  return terms.length > 0 ? terms : undefined;
}

export function parseTranscribeRequest(rawBody: string): ParseTranscribeResult {
  if (!rawBody || rawBody.trim().length === 0) {
    return { ok: false, status: 400, error: "Empty request body" };
  }
  if (rawBody.length > MAX_BASE64_CHARS + 4096) {
    return { ok: false, status: 413, error: "Audio payload exceeds 4 MiB limit" };
  }

  let parsed: Record<string, unknown>;
  try {
    const json: unknown = JSON.parse(rawBody);
    if (!json || typeof json !== "object" || Array.isArray(json)) {
      return { ok: false, status: 400, error: "Request body must be a JSON object" };
    }
    parsed = json as Record<string, unknown>;
  } catch {
    return { ok: false, status: 400, error: "Invalid JSON body" };
  }

  const rawAudio = parsed.audioBase64;
  if (typeof rawAudio !== "string") {
    return { ok: false, status: 400, error: "Missing audioBase64 string" };
  }
  const compact = rawAudio.replace(/\s+/g, "");
  if (compact.length === 0) {
    return { ok: false, status: 400, error: "audioBase64 is empty" };
  }
  if (compact.length > MAX_BASE64_CHARS) {
    return { ok: false, status: 413, error: "Audio payload exceeds 4 MiB limit" };
  }
  if (!BASE64_RE.test(compact)) {
    return { ok: false, status: 400, error: "audioBase64 is not valid base64" };
  }

  const mimeType = normalizeMimeType(parsed.mimeType);
  if (!mimeType) {
    return { ok: false, status: 400, error: "Unsupported audio mimeType" };
  }

  return {
    ok: true,
    value: {
      audioBase64: compact,
      mimeType,
      lang: normalizeLang(parsed.lang),
      provider: normalizeProvider(parsed.provider),
      customVocabulary: normalizeCustomVocabulary(parsed.customVocabulary),
    },
  };
}

export function buildTranscribePrompt(
  lang: TranscribeLang,
  customVocabulary?: string[],
): string {
  const languageHint =
    lang === "en"
      ? "The speaker is speaking English."
      : lang === "km-en"
        ? "The speaker mixes Khmer and English. Preserve English words in Latin script and Khmer words in Khmer script."
        : lang === "auto"
          ? "Detect the spoken language automatically (Khmer and/or English)."
          : "The speaker is speaking Khmer (may include occasional English terms).";

  const parts = [
    "Transcribe the spoken audio accurately into clean, natural text.",
    languageHint,
    "Add appropriate punctuation and spacing, fix obvious speech disfluencies (um, uh), and return ONLY the final transcript text with no quotes, markdown, or explanations.",
    "If the audio contains no clear speech, return an empty string.",
  ];
  if (customVocabulary && customVocabulary.length > 0) {
    const terms = customVocabulary.slice(0, MAX_CUSTOM_VOCABULARY).join(", ");
    parts.push(
      `Domain vocabulary / exact spellings to prefer when phonetically matched: ${terms}.`,
    );
  }
  return parts.join(" ");
}

export function parseInviteCodes(raw: string | undefined): Set<string> {
  const set = new Set<string>();
  if (!raw) return set;
  for (const part of raw.split(",")) {
    const trimmed = part.trim();
    if (trimmed.length > 0) set.add(trimmed);
  }
  return set;
}

export function isAuthorizedInvite(
  request: Request,
  rawInviteCodes: string | undefined,
): boolean {
  const allowed = parseInviteCodes(rawInviteCodes);
  if (allowed.size === 0) return true;
  const provided = request.headers.get("X-Invite-Code")?.trim() ?? "";
  return provided.length > 0 && allowed.has(provided);
}

export function createRateLimiter({
  windowMs = DEFAULT_TRANSCRIBE_RATE_WINDOW_MS,
  maxRequests = DEFAULT_TRANSCRIBE_RATE_MAX,
  maxKeys = 4096,
} = {}) {
  const hits = new Map<string, number[]>();

  return function allow(key: string, now = Date.now(), limitOverride?: number): boolean {
    const limit =
      typeof limitOverride === "number" && Number.isFinite(limitOverride) && limitOverride > 0
        ? Math.floor(limitOverride)
        : maxRequests;
    const cutoff = now - windowMs;
    const recent = (hits.get(key) ?? []).filter((t) => t > cutoff);
    if (recent.length >= limit) {
      hits.set(key, recent);
      return false;
    }
    recent.push(now);
    hits.set(key, recent);
    if (hits.size > maxKeys) {
      for (const [k, times] of hits) {
        if (times.every((t) => t <= cutoff)) hits.delete(k);
      }
    }
    return true;
  };
}

export interface GeminiTranscribeResult {
  ok: true;
  text: string;
  model: string;
}

export interface GeminiTranscribeError {
  ok: false;
  status: number;
  error: string;
}

export async function transcribeWithWorkersAI(
  req: TranscribeRequest,
  ai: WorkersAIBinding,
  model = WORKERS_AI_WHISPER_MODEL,
): Promise<GeminiTranscribeResult | GeminiTranscribeError> {
  const input: Record<string, unknown> = {
    audio: req.audioBase64,
    task: "transcribe",
  };
  if (req.lang === "km" || req.lang === "km-en") {
    input.language = "km";
  } else if (req.lang === "en") {
    input.language = "en";
  }
  try {
    const res = await ai.run(model, input);
    const text = typeof res?.text === "string" ? res.text.trim() : "";
    return { ok: true, text, model };
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    return { ok: false, status: 502, error: `Workers AI transcription failed: ${message}` };
  }
}

export async function transcribeWithGemini(
  req: TranscribeRequest,
  apiKey: string,
  model = DEFAULT_GEMINI_MODEL,
  fetchImpl: typeof fetch = fetch,
  fallbackModels: string[] = FALLBACK_GEMINI_MODELS,
): Promise<GeminiTranscribeResult | GeminiTranscribeError> {
  const primary = model.trim() || DEFAULT_GEMINI_MODEL;
  const candidates = [primary, ...fallbackModels.filter((m) => m && m !== primary)];
  const bodyJson = JSON.stringify({
    contents: [
      {
        role: "user",
        parts: [
          { text: buildTranscribePrompt(req.lang, req.customVocabulary) },
          {
            inline_data: {
              mime_type: req.mimeType,
              data: req.audioBase64,
            },
          },
        ],
      },
    ],
    generationConfig: {
      temperature: 0,
    },
  });

  let lastStatus = 502;
  let lastError = "Gemini transcription failed";

  for (let i = 0; i < candidates.length; i += 1) {
    const safeModel = candidates[i]!;
    const endpoint = `https://generativelanguage.googleapis.com/v1beta/models/${encodeURIComponent(safeModel)}:generateContent`;

    const response = await fetchImpl(endpoint, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "x-goog-api-key": apiKey,
      },
      body: bodyJson,
    });

    if (!response.ok) {
      lastStatus = response.status === 429 ? 429 : 502;
      lastError =
        response.status === 429
          ? "Gemini API quota exceeded; please retry or use local model"
          : `Gemini transcription failed (HTTP ${response.status})`;
      const retryable = response.status === 404 || response.status === 503 || response.status === 429;
      if (retryable && i + 1 < candidates.length) {
        continue;
      }
      return { ok: false, status: lastStatus, error: lastError };
    }

    let data: {
      candidates?: Array<{
        content?: {
          parts?: Array<{ text?: unknown }>;
        };
      }>;
    };
    try {
      data = (await response.json()) as typeof data;
    } catch {
      return { ok: false, status: 502, error: "Invalid response from Gemini API" };
    }

    const parts = data.candidates?.[0]?.content?.parts ?? [];
    const text = parts
      .map((p) => (typeof p?.text === "string" ? p.text : ""))
      .join("")
      .trim();

    return { ok: true, text, model: safeModel };
  }

  return { ok: false, status: lastStatus, error: lastError };
}
