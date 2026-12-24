package ly.anoma.hex.speech

import android.util.Base64
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Result returned by `POST /v1/transcribe` on the SOOR Cloudflare Worker. */
internal data class AgyTranscribeResult(
    val text: String,
    val engine: String,
    val model: String,
    val lang: String
)

internal sealed interface AgyTranscribeOutcome {
    data class Success(val result: AgyTranscribeResult) : AgyTranscribeOutcome
    data object RateLimited : AgyTranscribeOutcome
    data class Failure(val statusCode: Int, val message: String) : AgyTranscribeOutcome
}

/**
 * Zero-dependency client for SOOR's PC-free cloud transcription endpoint
 * (`POST https://soor-agy-relay.soor-kh.workers.dev/v1/transcribe`).
 */
internal object AgyTranscribeClient {
    const val SMART_PROVIDER = "gemini-smart"
    const val SMART_MODEL = "gemini-transcribe-live-1"
    const val SMART_BASE_URL = "https://smart-test-soor-agy-relay.soor-kh.workers.dev"
    const val DEFAULT_SAMPLE_RATE_HZ = 16_000
    private const val CONNECT_TIMEOUT_MS = 10_000
    private const val READ_TIMEOUT_MS = 30_000

    /** Wraps 16 kHz mono [ShortArray] PCM samples into a minimal valid WAV container. */
    fun pcmToWav(
        samples: ShortArray,
        count: Int = samples.size,
        sampleRateHz: Int = DEFAULT_SAMPLE_RATE_HZ
    ): ByteArray {
        val safeCount = count.coerceIn(0, samples.size)
        val dataSize = safeCount * 2
        val byteRate = sampleRateHz * 2
        val wav = ByteArray(44 + dataSize)
        val buf = ByteBuffer.wrap(wav).order(ByteOrder.LITTLE_ENDIAN)

        buf.put('R'.code.toByte()).put('I'.code.toByte()).put('F'.code.toByte()).put('F'.code.toByte())
        buf.putInt(36 + dataSize)
        buf.put('W'.code.toByte()).put('A'.code.toByte()).put('V'.code.toByte()).put('E'.code.toByte())
        buf.put('f'.code.toByte()).put('m'.code.toByte()).put('t'.code.toByte()).put(' '.code.toByte())
        buf.putInt(16)
        buf.putShort(1) // PCM
        buf.putShort(1) // mono
        buf.putInt(sampleRateHz)
        buf.putInt(byteRate)
        buf.putShort(2) // block align
        buf.putShort(16) // bits per sample
        buf.put('d'.code.toByte()).put('a'.code.toByte()).put('t'.code.toByte()).put('a'.code.toByte())
        buf.putInt(dataSize)
        for (i in 0 until safeCount) {
            buf.putShort(samples[i])
        }
        return wav
    }

    fun transcribePcm(
        samples: ShortArray,
        count: Int = samples.size,
        sampleRateHz: Int = DEFAULT_SAMPLE_RATE_HZ,
        lang: String = "km-en",
        baseHttpsUrl: String = AgyRelaySettings.DEFAULT_RELAY_HTTPS_URL,
        inviteCode: String? = null,
        smart: Boolean = false
    ): AgyTranscribeOutcome {
        if (count <= 0 || samples.isEmpty()) {
            return AgyTranscribeOutcome.Failure(400, "No audio recorded")
        }
        val wav = pcmToWav(samples, count, sampleRateHz)
        return transcribeAudio(
            audioBytes = wav,
            mimeType = "audio/wav",
            lang = lang,
            baseHttpsUrl = baseHttpsUrl,
            inviteCode = inviteCode,
            smart = smart
        )
    }

    fun transcribeAudio(
        audioBytes: ByteArray,
        mimeType: String = "audio/wav",
        lang: String = "km-en",
        baseHttpsUrl: String = AgyRelaySettings.DEFAULT_RELAY_HTTPS_URL,
        inviteCode: String? = null,
        smart: Boolean = false
    ): AgyTranscribeOutcome {
        if (smart && baseHttpsUrl != SMART_BASE_URL) {
            return AgyTranscribeOutcome.Failure(0, "Invalid SMART host")
        }
        if (audioBytes.isEmpty()) {
            return AgyTranscribeOutcome.Failure(400, "No audio recorded")
        }
        val endpoint = "${baseHttpsUrl.trim().trimEnd('/')}/v1/transcribe"
        val conn = runCatching {
            (URL(endpoint).openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                connectTimeout = CONNECT_TIMEOUT_MS
                readTimeout = if (smart) 90_000 else READ_TIMEOUT_MS
                if (smart) instanceFollowRedirects = false
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
                setRequestProperty("X-SOOR-Contract", "1")
                val cleanCode = inviteCode?.trim().orEmpty()
                if (cleanCode.isNotEmpty()) {
                    setRequestProperty("X-Invite-Code", cleanCode)
                }
            }
        }.getOrElse {
            return AgyTranscribeOutcome.Failure(0, it.message ?: "Invalid endpoint URL")
        }

        return try {
            val prefix = "{\"audioBase64\":\"".toByteArray(Charsets.UTF_8)
            val b64 = Base64.encode(audioBytes, Base64.NO_WRAP)
            val meta = JSONObject().apply {
                put("mimeType", mimeType)
                put("lang", lang)
                if (smart) put("provider", SMART_PROVIDER)
            }.toString()
            val suffix = "\",".toByteArray(Charsets.UTF_8) + meta.substring(1).toByteArray(Charsets.UTF_8)
            conn.setFixedLengthStreamingMode(prefix.size + b64.size + suffix.size)
            conn.outputStream.use { out ->
                out.write(prefix)
                out.write(b64)
                out.write(suffix)
            }

            val status = conn.responseCode
            val stream = if (status in 200..299) conn.inputStream else conn.errorStream
            val raw = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
            if (status == 429) {
                return AgyTranscribeOutcome.RateLimited
            }
            val json = runCatching { JSONObject(raw) }.getOrNull()
            if (status == 200 && json?.optBoolean("ok", false) == true) {
                AgyTranscribeOutcome.Success(
                    AgyTranscribeResult(
                        text = json.optString("text", ""),
                        engine = json.optString("engine", "gemini-flash"),
                        model = json.optString("model", ""),
                        lang = json.optString("lang", lang)
                    )
                )
            } else {
                val message = json?.optString("error", "HTTP $status").orEmpty().ifBlank { "HTTP $status" }
                AgyTranscribeOutcome.Failure(status, message)
            }
        } catch (err: Exception) {
            AgyTranscribeOutcome.Failure(0, err.message ?: "Network error")
        } finally {
            conn.disconnect()
        }
    }
}
