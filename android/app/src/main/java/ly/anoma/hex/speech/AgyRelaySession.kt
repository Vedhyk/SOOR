package ly.anoma.hex.speech

/**
 * Android IME orchestrator tying together [AgyRelaySettings], [AgyRelaySocketTransport],
 * [AgyRelayCodec], and [resolveEffectiveEngine].
 * Uses AGY CLI by default when paired and online; reports fallback cleanly when offline.
 */
internal class AgyRelaySession(
    private val settings: AgyRelaySettings,
    private val transport: AgyRelayTransport = AgyRelaySocketTransport(),
    private val onStatus: (AgyRelayStatus) -> Unit = {},
    private val onLiveText: (String) -> Unit = {},
    private val onFinalText: (String) -> Unit = {},
    private val onError: (String, String) -> Unit = { _, _ -> }
) {
    @Volatile var status: AgyRelayStatus = AgyRelayStatus.DesktopOffline
        private set

    fun shouldUseRelay(): Boolean =
        settings.selectedEngine == DictationEngine.AgyCli && settings.isPaired()

    fun effectiveEngine(downloadedFallback: DictationEngine?): DictationEngine? =
        resolveEffectiveEngine(settings.selectedEngine, status, downloadedFallback)

    fun connect() {
        val url = settings.relayUrl() ?: return
        transport.connect(url) { event ->
            when (event) {
                is AgyRelayEvent.Status -> {
                    status = event.status
                    onStatus(event.status)
                }
                is AgyRelayEvent.Live -> onLiveText(event.text)
                is AgyRelayEvent.Final -> onFinalText(event.text)
                is AgyRelayEvent.Error -> onError(event.code, event.message)
                AgyRelayEvent.Disconnected -> {
                    status = AgyRelayStatus.DesktopOffline
                    onStatus(status)
                }
            }
        }
    }

    fun startDictation(lang: String = "km", style: String? = null) {
        transport.sendText(AgyRelayCodec.encodeStart(lang = lang, style = style))
    }

    fun sendPcmSamples(samples: ShortArray, count: Int) {
        for (frame in AgyRelayCodec.pcmToBytes(samples, count)) {
            transport.sendBinary(frame)
        }
    }

    fun stopDictation() {
        transport.sendText(AgyRelayCodec.encodeStop())
    }

    fun cancelDictation() {
        transport.sendText(AgyRelayCodec.encodeCancel())
    }

    fun disconnect() {
        transport.close()
        status = AgyRelayStatus.DesktopOffline
    }
}
