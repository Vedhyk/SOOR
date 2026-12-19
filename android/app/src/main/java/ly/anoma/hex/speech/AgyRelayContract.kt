package ly.anoma.hex.speech

/**
 * Selectable voice dictation engines for SOOR Mobile.
 * [AgyCli] is the default engine, routed through the user's paired desktop SOOR bridge
 * via the Cloudflare Worker + Durable Object WebSocket relay (`site/agy-relay-worker.ts`).
 * Downloadable local models stay available as selectable options and offline fallbacks.
 */
internal enum class DictationEngine(val id: String, val label: String) {
    AgyCli("agy-cli", "SOOR Signature (AGY CLI)"),
    LocalKhmerOnnx("local-khmer-onnx", "Khmer Offline (Sota-ASR 26M)"),
    LocalWhisper("local-whisper", "Whisper Multilingual"),
    LocalParakeet("local-parakeet", "Parakeet Fast English"),
    CloudflareWhisper("cf-whisper", "SOOR Cloud Whisper");

    companion object {
        val DEFAULT = AgyCli
        fun fromId(id: String?): DictationEngine = entries.firstOrNull { it.id == id } ?: DEFAULT
    }
}

/** Connection state reported by the Cloudflare Worker AGY relay (`site/src/agy-relay-protocol.ts`). */
internal enum class AgyRelayStatus(val wire: String) {
    Ready("ready"),
    DesktopOffline("desktop_offline"),
    SignInRequired("signin_required"),
    Recording("recording"),
    Finishing("finishing");

    companion object {
        fun fromWire(value: String?): AgyRelayStatus? = entries.firstOrNull { it.wire == value }
    }
}

/**
 * Picks the effective engine for a dictation attempt without blocking the user.
 * When [selected] is [DictationEngine.AgyCli] and the desktop host is not ready,
 * falls back to [downloadedFallback] (if present) or stays null so the UI can prompt.
 */
internal fun resolveEffectiveEngine(
    selected: DictationEngine,
    relayStatus: AgyRelayStatus,
    downloadedFallback: DictationEngine?
): DictationEngine? {
    if (selected != DictationEngine.AgyCli) return selected
    if (relayStatus == AgyRelayStatus.Ready || relayStatus == AgyRelayStatus.Recording) {
        return DictationEngine.AgyCli
    }
    return downloadedFallback
}

/** Builds the relay WebSocket URL for a paired mobile client (no Tailscale required). */
internal fun buildAgyRelayUrl(
    baseWssUrl: String,
    accountId: String,
    token: String
): String {
    val trimmed = baseWssUrl.trimEnd('/')
    return "$trimmed/v1/relay?role=mobile&account=$accountId&token=$token"
}
