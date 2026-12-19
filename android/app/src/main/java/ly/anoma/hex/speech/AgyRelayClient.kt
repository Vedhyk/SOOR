package ly.anoma.hex.speech

import org.json.JSONObject

/** Events received from the SOOR Cloudflare Worker AGY relay (`site/agy-relay-worker.ts`). */
internal sealed interface AgyRelayEvent {
    data class Status(val status: AgyRelayStatus) : AgyRelayEvent
    data class Live(val text: String) : AgyRelayEvent
    data class Final(val text: String) : AgyRelayEvent
    data class Error(val code: String, val message: String) : AgyRelayEvent
    data object Disconnected : AgyRelayEvent
}

/**
 * Minimal transport abstraction so Android stays dependency-free until a WebSocket
 * backend (e.g. RFC 6455 socket or companion service) is wired into the IME.
 */
internal interface AgyRelayTransport {
    fun connect(url: String, onEvent: (AgyRelayEvent) -> Unit)
    fun sendText(json: String)
    fun sendBinary(pcmS16Le: ByteArray)
    fun close()
}

/**
 * Wire-format helpers matching `site/src/agy-relay-protocol.ts` and
 * `ANTIGRAVITY_MIC` (16 kHz mono 16-bit signed little-endian PCM, 32 kB/s).
 */
internal object AgyRelayCodec {
    const val SAMPLE_RATE_HZ = 16_000
    const val MAX_AUDIO_FRAME_BYTES = 64 * 1024

    fun encodeStart(lang: String = "km", style: String? = null): String =
        JSONObject().apply {
            put("type", "start")
            put("lang", lang)
            if (style != null) put("style", style)
        }.toString()

    fun encodeStop(): String = """{"type":"stop"}"""

    fun encodeCancel(): String = """{"type":"cancel"}"""

    fun decodeEvent(raw: String): AgyRelayEvent? = runCatching {
        val obj = JSONObject(raw)
        when (obj.optString("type")) {
            "status" -> AgyRelayStatus.fromWire(obj.optString("status"))?.let { AgyRelayEvent.Status(it) }
            "live" -> obj.optString("text", "").takeIf { it.isNotEmpty() }?.let { AgyRelayEvent.Live(it) }
            "final" -> obj.optString("text", "").let { AgyRelayEvent.Final(it) }
            "error" -> AgyRelayEvent.Error(
                code = obj.optString("code", "relay_error"),
                message = obj.optString("message", "Relay error")
            )
            else -> null
        }
    }.getOrNull()

    /**
     * Converts Android `MicCapture` 16 kHz mono [ShortArray] samples into raw little-endian
     * PCM bytes expected by `ANTIGRAVITY_MIC` (capped to [MAX_AUDIO_FRAME_BYTES] per frame).
     */
    fun pcmToBytes(samples: ShortArray, count: Int): List<ByteArray> {
        val safeCount = count.coerceIn(0, samples.size)
        if (safeCount == 0) return emptyList()
        val maxSamplesPerFrame = MAX_AUDIO_FRAME_BYTES / 2
        val frames = mutableListOf<ByteArray>()
        var offset = 0
        while (offset < safeCount) {
            val len = minOf(maxSamplesPerFrame, safeCount - offset)
            val bytes = ByteArray(len * 2)
            for (i in 0 until len) {
                val sample = samples[offset + i].toInt()
                bytes[i * 2] = (sample and 0xFF).toByte()
                bytes[i * 2 + 1] = ((sample ushr 8) and 0xFF).toByte()
            }
            frames.add(bytes)
            offset += len
        }
        return frames
    }
}
