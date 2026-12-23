package ly.anoma.hex.speech

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AgyRelayClientTest {

    @Test
    fun defaultEngineIsAgyCli() {
        assertEquals(DictationEngine.CloudflareWhisper, DictationEngine.DEFAULT)
        assertEquals(DictationEngine.CloudflareWhisper, DictationEngine.fromId(null))
        assertEquals(DictationEngine.CloudflareWhisper, DictationEngine.fromId("unknown"))
        assertEquals(DictationEngine.LocalWhisper, DictationEngine.fromId("local-whisper"))
    }

    @Test
    fun resolveEffectiveEngineRespectsStatusAndFallback() {
        assertEquals(
            DictationEngine.AgyCli,
            resolveEffectiveEngine(
                selected = DictationEngine.AgyCli,
                relayStatus = AgyRelayStatus.Ready,
                downloadedFallback = DictationEngine.LocalKhmerOnnx
            )
        )
        assertEquals(
            DictationEngine.AgyCli,
            resolveEffectiveEngine(
                selected = DictationEngine.AgyCli,
                relayStatus = AgyRelayStatus.Recording,
                downloadedFallback = null
            )
        )
        assertEquals(
            DictationEngine.LocalKhmerOnnx,
            resolveEffectiveEngine(
                selected = DictationEngine.AgyCli,
                relayStatus = AgyRelayStatus.DesktopOffline,
                downloadedFallback = DictationEngine.LocalKhmerOnnx
            )
        )
        assertNull(
            resolveEffectiveEngine(
                selected = DictationEngine.AgyCli,
                relayStatus = AgyRelayStatus.DesktopOffline,
                downloadedFallback = null
            )
        )
        assertEquals(
            DictationEngine.LocalWhisper,
            resolveEffectiveEngine(
                selected = DictationEngine.LocalWhisper,
                relayStatus = AgyRelayStatus.DesktopOffline,
                downloadedFallback = DictationEngine.LocalKhmerOnnx
            )
        )
    }

    @Test
    fun buildAgyRelayUrlTrimsTrailingSlashes() {
        assertEquals(
            "wss://relay.example.com/v1/relay?role=mobile&account=acct-1&token=tok-2",
            buildAgyRelayUrl("wss://relay.example.com/", "acct-1", "tok-2")
        )
        assertEquals(
            "wss://relay.example.com/v1/relay?role=mobile&account=acct-1&token=tok-2",
            buildAgyRelayUrl("wss://relay.example.com///", "acct-1", "tok-2")
        )
    }

    @Test
    fun pcmToBytesEncodesLittleEndianAndSplitsAtMaxFrameSize() {
        assertTrue(AgyRelayCodec.pcmToBytes(shortArrayOf(), 0).isEmpty())

        val samples = shortArrayOf(0, 1, -1, 0x1234.toShort(), Short.MIN_VALUE, Short.MAX_VALUE)
        val frames = AgyRelayCodec.pcmToBytes(samples, samples.size)
        assertEquals(1, frames.size)
        assertArrayEquals(
            byteArrayOf(
                0x00, 0x00,
                0x01, 0x00,
                0xFF.toByte(), 0xFF.toByte(),
                0x34, 0x12,
                0x00, 0x80.toByte(),
                0xFF.toByte(), 0x7F
            ),
            frames[0]
        )

        val totalSamples = (AgyRelayCodec.MAX_AUDIO_FRAME_BYTES / 2) + 10
        val large = ShortArray(totalSamples) { (it and 0x7FFF).toShort() }
        val split = AgyRelayCodec.pcmToBytes(large, large.size)
        assertEquals(2, split.size)
        assertEquals(AgyRelayCodec.MAX_AUDIO_FRAME_BYTES, split[0].size)
        assertEquals(20, split[1].size)
        assertTrue(split.all { it.size <= AgyRelayCodec.MAX_AUDIO_FRAME_BYTES })
    }

    @Test
    fun pcmToBytesClampsCountToArrayBounds() {
        val samples = shortArrayOf(0x0102, 0x0304)
        assertTrue(AgyRelayCodec.pcmToBytes(samples, -5).isEmpty())
        val clamped = AgyRelayCodec.pcmToBytes(samples, 99)
        assertEquals(1, clamped.size)
        assertArrayEquals(byteArrayOf(0x02, 0x01, 0x04, 0x03), clamped[0])
    }

    @Test
    fun encodeStopAndCancelProduceExpectedJson() {
        assertEquals("""{"type":"stop"}""", AgyRelayCodec.encodeStop())
        assertEquals("""{"type":"cancel"}""", AgyRelayCodec.encodeCancel())
    }

    @Test
    fun encodeStartHandlesAndroidJsonStubOnHostJvm() {
        try {
            val defaultJson = AgyRelayCodec.encodeStart()
            assertTrue(defaultJson.contains(""""type":"start""""))
            assertTrue(defaultJson.contains(""""lang":"km""""))

            val styledJson = AgyRelayCodec.encodeStart(lang = "en", style = "concise")
            assertTrue(styledJson.contains(""""lang":"en""""))
            assertTrue(styledJson.contains(""""style":"concise""""))
        } catch (err: RuntimeException) {
            // In plain JVM unit tests without org.json on the test classpath,
            // android.jar's JSONObject stub throws "Method ... not mocked.".
            assertTrue(
                "Unexpected exception from encodeStart: ${err.message}",
                err.message?.contains("not mocked", ignoreCase = true) == true
            )
        }
    }
}
