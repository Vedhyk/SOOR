package ly.anoma.hex.speech

import java.io.File

/** Pure-ggml Silero VAD v6.2 (MIT weights, 512-sample / 32 ms frames at 16 kHz) hosted inside `libhexenglish.so`.
 *
 * The native library is loaded lazily only when a verified local weight file actually exists, so builds without
 * VAD weights incur zero startup, memory, or native-load cost and fall back to the RMS/peak gate in [VadGate]. */
internal object SileroVad {
    const val MODEL_FILENAME = "silero-vad-v6.2-F32.gguf"
    const val DEFAULT_THRESHOLD = 0.5f
    const val DEFAULT_NEG_THRESHOLD = 0.35f

    /** Filenames accepted by transcribe.cpp's `transcribe_model_load_file` for Silero VAD. */
    val SUPPORTED_FILENAMES = listOf(
        MODEL_FILENAME,
        "ggml-silero-v6.2.0.bin",
        "ggml-silero-v5.1.2.bin",
    )

    @Volatile private var loadAttempted = false
    @Volatile private var loaded = false

    internal fun findModelFile(modelsDir: File): File? =
        SUPPORTED_FILENAMES
            .asSequence()
            .map { File(modelsDir, it) }
            .firstOrNull { it.isFile && it.canRead() && it.length() > 0L }

    internal fun tryOpen(file: File, threads: Int = 1): Long {
        if (!file.isFile || !file.canRead() || file.length() <= 0L) return 0L
        if (!ensureLoaded()) return 0L
        return runCatching { open(file.absolutePath, threads.coerceIn(1, 2)) }.getOrDefault(0L)
    }

    private fun ensureLoaded(): Boolean {
        if (loadAttempted) return loaded
        synchronized(this) {
            if (!loadAttempted) {
                loaded = runCatching {
                    System.loadLibrary("hexenglish")
                    true
                }.getOrDefault(false)
                loadAttempted = true
            }
            return loaded
        }
    }

    /** Returns an opaque native handle, or 0 if loading or session init failed. */
    external fun open(file: String, threads: Int): Long

    /** Releases the native session and model associated with [handle]. */
    external fun close(handle: Long)

    /** Resets streaming recurrent state and buffered partial samples. */
    external fun reset(handle: Long)

    /** Feeds `pcm[offset until offset + count]` (16 kHz mono PCM-16) into the streaming VAD.
     * Returns the max speech probability in `[0, 1]` across completed 512-sample frames,
     * or `-1f` if no frame completed yet or an error occurred. */
    external fun feed(handle: Long, pcm: ShortArray, offset: Int, count: Int): Float

    /** Offline whole-clip speech span `[firstStart, lastEnd]`.
     * Returns an empty array when no speech was detected, or `null` on error. */
    external fun speechSpan(
        handle: Long,
        pcm: ShortArray,
        count: Int,
        threshold: Double = DEFAULT_THRESHOLD.toDouble(),
        minSpeechMs: Int = 250,
        minSilenceMs: Int = 100,
        speechPadMs: Int = 30,
    ): IntArray?
}
