package ly.anoma.hex.speech

import org.junit.Assert.*
import org.junit.Test
import kotlin.math.sin

class StationaryInputTest {
    @Test fun constantToneIsNotSpeech() {
        fun tone(vary: Boolean) = ShortArray(16000) { i ->
            ((if (vary) 1000 + i % 4000 else 5000) * sin(i * Math.PI * 440 / 8000)).toInt().toShort()
        }
        assertTrue(stationaryInput(tone(false), 16000, 16000))
        assertFalse(stationaryInput(tone(true), 16000, 16000))
    }
}
