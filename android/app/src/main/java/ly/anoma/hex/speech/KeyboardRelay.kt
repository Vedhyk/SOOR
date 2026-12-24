package ly.anoma.hex.speech

import android.content.Context
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit

/** One connection per accepted dictation. The existing transcription executor
 * keeps final text ordered and applies the same field checks as local results. */
internal fun keyboardRelay(context: Context, pcm: ShortArray, language: String, cancelled: () -> Boolean): String? {
    val settings = AgyRelaySettings(context)
    if (!settings.isPaired() || cancelled()) return null

    val events = ArrayBlockingQueue<String>(4)
    val relay = AgyRelaySession(settings,
        onStatus = { when (it) {
            AgyRelayStatus.Ready -> events.offer("ready")
            AgyRelayStatus.DesktopOffline, AgyRelayStatus.SignInRequired -> events.offer("offline")
            else -> Unit
        } },
        onFinalText = { events.offer("final:" + it) },
        onError = { _, _ -> events.offer("offline") })
    fun awaitEvent(final: Boolean): String? {
        repeat(if (final) 200 else 35) {
            if (cancelled()) return null
            val value = events.poll(100, TimeUnit.MILLISECONDS) ?: return@repeat
            if (value == "offline") return null
            if (final && value.startsWith("final:")) return value.removePrefix("final:")
            if (!final && value == "ready") return value
        }
        return null
    }
    val relayed = try {
        relay.connect()
        awaitEvent(false) ?: return null
        if (cancelled()) return null
        relay.startDictation(language)
        val chunkSamples = AgyRelayCodec.MAX_AUDIO_FRAME_BYTES / 2
        for (offset in pcm.indices step chunkSamples) {
            if (cancelled()) return null
            val chunk = pcm.copyOfRange(offset, minOf(offset + chunkSamples, pcm.size))
            relay.sendPcmSamples(chunk, chunk.size)
        }
        relay.stopDictation()
        awaitEvent(true)
    } finally {
        if (cancelled()) relay.cancelDictation()
        relay.disconnect()
    }
    return relayed
}
