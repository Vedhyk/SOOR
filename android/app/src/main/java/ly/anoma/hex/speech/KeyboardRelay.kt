package ly.anoma.hex.speech

import android.content.Context
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit

/** One connection per accepted dictation. The existing transcription executor
 * keeps final text ordered and applies the same field checks as local results. */
internal fun keyboardRelay(context: Context, pcm: ShortArray, language: String, cancelled: () -> Boolean): String? {
    val settings = AgyRelaySettings(context)
    if (settings.selectedEngine != DictationEngine.AgyCli) return null

    fun cloudFallback(): String? {
        if (cancelled()) return null
        val baseHttps = settings.relayBaseWssUrl
            .takeIf { it.startsWith("wss://", ignoreCase = true) }
            ?.replaceFirst(Regex("^wss://", RegexOption.IGNORE_CASE), "https://")
            ?: AgyRelaySettings.DEFAULT_RELAY_HTTPS_URL
        val lang = when (language.lowercase().substringBefore('-').substringBefore('_')) {
            "km" -> "km-en"
            "en" -> "en"
            else -> "auto"
        }
        return when (val outcome = AgyTranscribeClient.transcribePcm(pcm, lang = lang, baseHttpsUrl = baseHttps)) {
            is AgyTranscribeOutcome.Success -> outcome.result.text.takeIf { !cancelled() }
            AgyTranscribeOutcome.RateLimited, is AgyTranscribeOutcome.Failure -> null
        }
    }

    if (!settings.isPaired()) return cloudFallback()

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
        awaitEvent(false) ?: return cloudFallback()
        if (cancelled()) return null
        relay.startDictation(language)
        for (offset in pcm.indices step 1600) {
            if (cancelled()) return null
            val chunk = pcm.copyOfRange(offset, minOf(offset + 1600, pcm.size))
            relay.sendPcmSamples(chunk, chunk.size)
            Thread.sleep(chunk.size / 16L)
        }
        relay.stopDictation()
        awaitEvent(true)
    } finally {
        if (cancelled()) relay.cancelDictation()
        relay.disconnect()
    }
    return relayed ?: cloudFallback()
}
