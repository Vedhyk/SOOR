package ly.anoma.hex.speech

/** MicCapture has already applied VadGate and stationary-input rejection to this mono 16 kHz clip. */
internal fun smartDictation(
    pcm: ShortArray,
    inviteCode: String?,
    send: (ShortArray) -> AgyTranscribeOutcome = {
        AgyTranscribeClient.transcribePcm(
            it,
            lang = "km-en",
            baseHttpsUrl = AgyTranscribeClient.SMART_BASE_URL,
            inviteCode = inviteCode,
            smart = true
        )
    }
): AgyTranscribeOutcome {
    if (inviteCode.isNullOrBlank()) return AgyTranscribeOutcome.Failure(0, "SMART disabled")
    if (pcm.none { it.toInt() != 0 }) {
        return AgyTranscribeOutcome.Success(AgyTranscribeResult("", "local-silence", "", "km-en"))
    }
    val outcome = send(pcm)
    if (outcome is AgyTranscribeOutcome.Success &&
        (outcome.result.engine != AgyTranscribeClient.SMART_PROVIDER ||
            outcome.result.model != AgyTranscribeClient.SMART_MODEL)) {
        return AgyTranscribeOutcome.Failure(502, "Unexpected SMART provider")
    }
    return outcome
}
