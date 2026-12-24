import { correctSmartKhmer, hasSmartSpeech, parseSmartWav } from "./soor-smart-audio";
import type { GeminiTranscribeError, GeminiTranscribeResult, TranscribeRequest } from "./agy-relay-transcribe";

const model = "gemini-transcribe-live-1";
const endpoint = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
const decoder = new TextDecoder();
const AUDIO_CHUNK_BYTES = 3200;

function decodeBase64(b64: string): Uint8Array {
  const binary = atob(b64);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i);
  return out;
}

function encodeBase64Chunk(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
  return btoa(binary);
}

type Result = GeminiTranscribeResult | GeminiTranscribeError;
type Socket = WebSocket;
function failure(status: number, error: string): GeminiTranscribeError {
  return { ok: false, status, error };
}

async function connect(key: string): Promise<Socket> {
  const ws = new WebSocket(endpoint + "?key=" + encodeURIComponent(key));
  return new Promise<Socket>((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new Error("Timeout"));
      try { ws.close(); } catch { /* no handshake */ }
    }, 7000);
    ws.addEventListener("open", () => {
      clearTimeout(timer);
      resolve(ws);
    }, { once: true });
    const fail = () => {
      clearTimeout(timer);
      reject(new Error("Connection failed"));
    };
    ws.addEventListener("error", fail, { once: true });
    ws.addEventListener("close", fail, { once: true });
  });
}

// Both mobile clients send a finished utterance. Preserve the beginning and
// send the whole clip as one manually delimited turn, never a chat prompt.
export async function transcribeSmart(
  request: TranscribeRequest, key: string, open = connect,
): Promise<Result> {
  let pcm: Uint8Array | null;
  try {
    pcm = parseSmartWav(decodeBase64(request.audioBase64));
  } catch {
    pcm = null;
  }
  if (!pcm) return failure(400, "Expected 16 kHz mono PCM16 WAV");
  if (!hasSmartSpeech(pcm)) return { ok: true, text: "", model };
  if (!key) return failure(503, "SMART is unavailable");
  let ws: Socket;
  try {
    ws = await open(key);
  } catch {
    return failure(503, "SMART connection failed");
  }
  const audio = pcm;
  return new Promise<Result>((resolve) => {
    let started = false;
    let done = false;
    let final = "";
    const timer = setTimeout(() => finish(failure(504, "SMART timed out")), 16000);
    function finish(result: Result) {
      if (done) return;
      done = true;
      clearTimeout(timer);
      resolve(result);
      try { ws.close(1000, "done"); } catch { /* peer already closed */ }
    }
    const send = (message: unknown) => ws.send(JSON.stringify(message));
    const fail = () => finish(failure(503, "SMART session interrupted"));
    try {
      ws.binaryType = "arraybuffer";
      ws.addEventListener("error", fail);
      ws.addEventListener("close", fail);
      ws.addEventListener("message", ({ data }) => {
        if (done) return;
        try {
          const msg = JSON.parse(typeof data === "string" ? data : decoder.decode(data));
          if (msg.error) return fail();
          if (msg.setupComplete && !started) {
            started = true;
            send({ realtimeInput: { activityStart: {} } });
            for (let offset = 0; offset < audio.length; offset += AUDIO_CHUNK_BYTES) {
              const bytes = audio.subarray(offset, offset + AUDIO_CHUNK_BYTES);
              send({ realtimeInput: { audio: {
                data: encodeBase64Chunk(bytes), mimeType: "audio/pcm;rate=16000",
              } } });
            }
            send({ realtimeInput: { activityEnd: {} } });
          }
          const content = msg.serverContent;
          if (!started || !content) return;
          // SMART emits a cumulative revision. Interim hypotheses must never be inserted.
          const text = content.inputTranscription?.text;
          if (typeof text === "string") final = text.trim();
          if (content.generationComplete || content.turnComplete) {
            finish({ ok: true, model, text: correctSmartKhmer(final) });
          }
        } catch { fail(); }
      });

      const inputAudioTranscription: Record<string, unknown> = {
        languageCodes: ["km-KH", "en-US"],
        mode: "SMART",
      };
      if (request.customVocabulary && request.customVocabulary.length > 0) {
        inputAudioTranscription.customVocabulary = request.customVocabulary.slice(0, 100);
      }
      send({ setup: {
        model: "models/" + model,
        generationConfig: { responseModalities: ["TEXT"] },
        realtimeInputConfig: { automaticActivityDetection: { disabled: true } },
        inputAudioTranscription,
      } });
    } catch { fail(); }
  });
}
