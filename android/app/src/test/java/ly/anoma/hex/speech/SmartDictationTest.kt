package ly.anoma.hex.speech

import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Test

class SmartDictationTest {
    private val pcm = shortArrayOf(1000, -1000, 20)
    private val smart = AgyTranscribeResult("បាទ GitHub", "gemini-smart", "gemini-transcribe-live-1", "km-en")

    @Test fun silenceAndDisabledNeverUpload() {
        assertTrue(smartDictation(pcm, null) { error("upload") } is AgyTranscribeOutcome.Failure)
        val silence = smartDictation(ShortArray(32000), "fixture") { error("upload") }
        assertEquals("", (silence as AgyTranscribeOutcome.Success).result.text)
    }

    @Test fun onlySmartIsAccepted() {
        val ok = smartDictation(pcm, "fixture") { AgyTranscribeOutcome.Success(smart) }
        assertEquals("បាទ GitHub", (ok as AgyTranscribeOutcome.Success).result.text)
        for (other in listOf(smart.copy(engine = "gemini-flash"), smart.copy(model = "whisper"))) {
            assertTrue(smartDictation(pcm, "fixture") { AgyTranscribeOutcome.Success(other) } is AgyTranscribeOutcome.Failure)
        }
        assertEquals(AgyTranscribeOutcome.RateLimited, smartDictation(pcm, "fixture") { AgyTranscribeOutcome.RateLimited })
    }

    @Test fun rejectsWrongHostAndApiKey() {
        assertFalse(ly.anoma.hex.validSmartInvite("AIza-not-an-invite"))
        assertFalse(ly.anoma.hex.validSmartInvite("bad\ncode"))
        assertFalse(ly.anoma.hex.validSmartInvite("test-only"))
        assertTrue(ly.anoma.hex.validSmartInvite("0123456789abcdef"))
        val result = AgyTranscribeClient.transcribePcm(pcm, smart = true,
            baseHttpsUrl = "https://example.invalid", inviteCode = "fixture")
        assertEquals("Invalid SMART host", (result as AgyTranscribeOutcome.Failure).message)
    }

    @Test fun wavIsMonoPcm16At16kHz() {
        val wav = ByteBuffer.wrap(AgyTranscribeClient.pcmToWav(pcm)).order(ByteOrder.LITTLE_ENDIAN)
        assertEquals(1, wav.getShort(20).toInt())
        assertEquals(1, wav.getShort(22).toInt())
        assertEquals(16000, wav.getInt(24))
        assertEquals(16, wav.getShort(34).toInt())
        assertEquals(6, wav.getInt(40))
        assertEquals(-1000, wav.getShort(46).toInt())
    }
}
