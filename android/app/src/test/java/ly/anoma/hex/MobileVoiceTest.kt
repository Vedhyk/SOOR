package ly.anoma.hex

import org.junit.Assert.assertEquals
import org.junit.Test

class MobileVoiceTest {
    @Test fun punctuationPreservesMixedLanguagesAndLines() {
        val input = "សួស្តី SOOR ខ្មែរ ។\nថ្ងៃ នេះ  ៗ\nEnglish ."
        val expected = "សួស្តី SOOR ខ្មែរ។\nថ្ងៃ នេះៗ\nEnglish ."
        assertEquals(expected, mobilePunctuation(input))
        assertEquals(expected, mobilePunctuation(expected))
    }
}
