package ly.anoma.hex.speech

import android.content.Context
import java.io.File

/** Streaming voice-activity detector interface abstracted for JVM unit tests. */
internal interface SpeechDetector : AutoCloseable {
    fun reset()

    /** Returns speech probability in `[0, 1]`, or `null` when no complete frame was scored yet. */
    fun speechProbability(pcm: ShortArray, offset: Int, count: Int): Float?

    override fun close()
}

private class NativeSileroDetector(private var handle: Long) : SpeechDetector {
    override fun reset() {
        if (handle != 0L) SileroVad.reset(handle)
    }

    override fun speechProbability(pcm: ShortArray, offset: Int, count: Int): Float? {
        if (handle == 0L) return null
        val prob = SileroVad.feed(handle, pcm, offset, count)
        return if (prob in 0f..1f) prob else null
    }

    override fun close() {
        val h = handle
        if (h != 0L) {
            handle = 0L
            SileroVad.close(h)
        }
    }
}

/** Voice-activity gate used beside `MicCapture`'s [SpeechEdges].
 *
 * When a [SpeechDetector] (Silero VAD v6.2) is attached, an RMS/peak pre-filter skips neural inference
 * on very quiet audio and hysteresis (`threshold` to enter speech, `negThreshold` to leave it) filters
 * quiet non-zero background noise that would otherwise trigger GGUF/whisper hallucinations.
 *
 * When no detector is available (for example, weights are not bundled or downloaded yet), it falls
 * back seamlessly to the existing `rms > .012 && peak > 1000` energy gate. */
internal class VadGate(
    private val detector: SpeechDetector? = null,
    private val threshold: Float = SileroVad.DEFAULT_THRESHOLD,
    private val negThreshold: Float = SileroVad.DEFAULT_NEG_THRESHOLD,
) : AutoCloseable {
    private var inSpeech = false

    val usesNeuralVad: Boolean get() = detector != null

    fun reset() {
        inSpeech = false
        detector?.reset()
    }

    fun isVoiced(pcm: ShortArray, offset: Int, count: Int, rms: Double, peak: Int): Boolean {
        val energyVoiced = rms > ENERGY_RMS_THRESHOLD && peak > ENERGY_PEAK_THRESHOLD
        val neural = detector ?: return energyVoiced

        // Skip neural inference on near-zero silence unless we are already inside speech and need
        // smooth trailing-edge tracking.
        val aboveFloor = rms > NEURAL_FLOOR_RMS && peak > NEURAL_FLOOR_PEAK
        if (!aboveFloor && !inSpeech) {
            return false
        }

        val prob = neural.speechProbability(pcm, offset, count)
            ?: return if (inSpeech) true else energyVoiced

        inSpeech = if (inSpeech) prob >= negThreshold else prob >= threshold
        return inSpeech
    }

    override fun close() {
        inSpeech = false
        detector?.close()
    }

    companion object {
        internal const val ENERGY_RMS_THRESHOLD = 0.012
        internal const val ENERGY_PEAK_THRESHOLD = 1000
        internal const val NEURAL_FLOOR_RMS = 0.004
        internal const val NEURAL_FLOOR_PEAK = 250

        /** Opens Silero VAD v6.2 if weights exist under `filesDir/models`; otherwise returns the RMS/peak fallback. */
        fun openOrFallback(context: Context): VadGate {
            val modelsDir = File(context.filesDir, "models")
            val modelFile = SileroVad.findModelFile(modelsDir) ?: return VadGate()
            val handle = SileroVad.tryOpen(modelFile, threads = 1)
            return if (handle != 0L) VadGate(NativeSileroDetector(handle)) else VadGate()
        }
    }
}
