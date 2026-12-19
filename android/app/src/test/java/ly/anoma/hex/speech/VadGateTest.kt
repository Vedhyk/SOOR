package ly.anoma.hex.speech

import java.io.File
import kotlin.io.path.createTempDirectory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VadGateTest {
    private class FakeDetector(private val probs: ArrayDeque<Float?>) : SpeechDetector {
        var resets = 0
        var calls = 0
        var closed = false

        override fun reset() {
            resets++
        }

        override fun speechProbability(pcm: ShortArray, offset: Int, count: Int): Float? {
            calls++
            return if (probs.isEmpty()) null else probs.removeFirst()
        }

        override fun close() {
            closed = true
        }
    }

    private val block = ShortArray(640) { 2000 }

    @Test fun fallbackMatchesEnergyThreshold() {
        VadGate(detector = null).use { gate ->
            assertFalse(gate.usesNeuralVad)
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.011, peak = 2000))
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.020, peak = 900))
            assertTrue(gate.isVoiced(block, 0, block.size, rms = 0.013, peak = 1001))
        }
    }

    @Test fun neuralVadRejectsLoudNonZeroBackgroundNoise() {
        val fake = FakeDetector(ArrayDeque(listOf(0.05f, 0.12f, 0.49f)))
        VadGate(detector = fake, threshold = 0.5f, negThreshold = 0.35f).use { gate ->
            assertTrue(gate.usesNeuralVad)
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.05, peak = 5000))
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.04, peak = 4000))
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.03, peak = 3000))
            assertEquals(3, fake.calls)
        }
    }

    @Test fun neuralVadUsesHysteresisForSpeechAndTrailingSyllables() {
        val fake = FakeDetector(ArrayDeque(listOf(0.60f, 0.40f, 0.35f, 0.34f, 0.45f)))
        VadGate(detector = fake, threshold = 0.5f, negThreshold = 0.35f).use { gate ->
            assertTrue(gate.isVoiced(block, 0, block.size, rms = 0.04, peak = 4000))   // enter (>= 0.50)
            assertTrue(gate.isVoiced(block, 0, block.size, rms = 0.02, peak = 2000))   // stay (>= 0.35)
            assertTrue(gate.isVoiced(block, 0, block.size, rms = 0.01, peak = 900))    // stay at boundary
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.01, peak = 900))   // exit (< 0.35)
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.03, peak = 3000))  // stay out (< 0.50)
        }
    }

    @Test fun neuralVadSkipsPureSilenceBeforeEnteringSpeech() {
        val fake = FakeDetector(ArrayDeque(listOf(0.95f)))
        VadGate(detector = fake).use { gate ->
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.001, peak = 50))
            assertEquals(0, fake.calls)
        }
    }

    @Test fun incompleteFramePreservesState() {
        val fake = FakeDetector(ArrayDeque(listOf(null, 0.80f, null)))
        VadGate(detector = fake).use { gate ->
            assertFalse(gate.isVoiced(block, 0, block.size, rms = 0.008, peak = 500))  // energy false
            assertTrue(gate.isVoiced(block, 0, block.size, rms = 0.05, peak = 4000))   // enter speech
            assertTrue(gate.isVoiced(block, 0, block.size, rms = 0.008, peak = 500))   // keep speech on null frame
        }
    }

    @Test fun resetAndClosePropagateToDetector() {
        val fake = FakeDetector(ArrayDeque(listOf(0.85f)))
        val gate = VadGate(detector = fake)
        assertTrue(gate.isVoiced(block, 0, block.size, rms = 0.05, peak = 4000))
        gate.reset()
        assertEquals(1, fake.resets)
        gate.close()
        assertTrue(fake.closed)
    }

    @Test fun findModelFilePrefersSupportedNonEmptyWeights() {
        val dir = createTempDirectory("soor-vad-test").toFile()
        try {
            assertNull(SileroVad.findModelFile(dir))
            val empty = File(dir, SileroVad.MODEL_FILENAME).apply { writeBytes(ByteArray(0)) }
            assertNull(SileroVad.findModelFile(dir))
            val fallback = File(dir, "ggml-silero-v6.2.0.bin").apply { writeBytes(ByteArray(16)) }
            assertEquals(fallback, SileroVad.findModelFile(dir))
            empty.writeBytes(ByteArray(32))
            assertEquals(empty, SileroVad.findModelFile(dir))
        } finally {
            dir.deleteRecursively()
        }
    }
}
