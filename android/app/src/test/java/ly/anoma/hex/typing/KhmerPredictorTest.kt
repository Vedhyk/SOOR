package ly.anoma.hex.typing

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class KhmerPredictorTest {
    private class InMemoryLearningStore : KhmerLearningStore {
        var words: Map<String, Int> = emptyMap()
        var bigrams: Map<String, Map<String, Int>> = emptyMap()
        var saveCount: Int = 0

        override fun loadWords(): Map<String, Int> = words

        override fun loadBigrams(): Map<String, Map<String, Int>> = bigrams

        override fun save(words: Map<String, Int>, bigrams: Map<String, Map<String, Int>>) {
            this.words = words.toMap()
            this.bigrams = bigrams.mapValues { it.value.toMap() }
            saveCount++
        }
    }

    @Test
    fun loadFromTsvPopulatesCorpusAndIgnoresInvalidRows() {
        val predictor = KhmerPredictor()
        val before = predictor.vocabularyCount
        val tsv = listOf(
            "ប្រទេស\t1200",
            "កម្ពុជា\t5000",
            "សៀវភៅ\t800",
            "កម្ពុជា\t9000",
            "invalid-line-without-tab",
            "សូន្យ\t0",
            "\t100",
            "អវិជ្ជមាន\t-5"
        ).joinToString("\n")

        val loaded = predictor.loadFromTsv(tsv)

        assertEquals(3, loaded)
        assertEquals(before + 3, predictor.vocabularyCount)
        assertTrue(predictor.suggest("កម្ព").contains("កម្ពុជា"))
    }

    @Test
    fun greedyForwardSpacelessSplitMatchesExpectedCompletions() {
        val predictor = KhmerPredictor()
        predictor.loadFromTsv(
            """
            ប្រទេស	1200
            កម្ពុជា	5000
            """.trimIndent()
        )

        val ctx1 = predictor.segmentTail("ខ្ញុំកំពុងធ")
        assertEquals(KhmerTailContext(previousWord = "កំពុង", activePrefix = "ធ"), ctx1)
        assertEquals("ធ្វើ", predictor.suggestForContext("ខ្ញុំកំពុងធ").firstOrNull())

        val ctx2 = predictor.segmentTail("ប្រទេសកម")
        assertEquals(KhmerTailContext(previousWord = "ប្រទេស", activePrefix = "កម"), ctx2)
        assertEquals("កម្ពុជា", predictor.suggestForContext("ប្រទេសកម").firstOrNull())
    }

    @Test
    fun stripsZeroWidthSpaceWhenSegmentingAndSuggesting() {
        val predictor = KhmerPredictor()
        val ctx = predictor.segmentTail("សួស្តី\u200Bប")

        assertEquals(KhmerTailContext(previousWord = "សួស្តី", activePrefix = "ប"), ctx)
        assertEquals("បង", predictor.suggestForContext("សួស្តី\u200Bប").firstOrNull())
    }

    @Test
    fun learnedBigramBoostAndPersistenceRoundTrip() {
        val store = InMemoryLearningStore()
        val writer = KhmerPredictor(learningStore = store)

        // Learn an uncommon bigram repeatedly so it outranks default candidates.
        repeat(3) {
            writer.learn("រៀបចំ", previousWord = "ខ្ញុំ")
        }
        assertTrue(store.saveCount >= 3)
        assertEquals(3, store.words["រៀបចំ"])
        assertEquals(3, store.bigrams["ខ្ញុំ"]?.get("រៀបចំ"))

        val reader = KhmerPredictor(learningStore = store)
        assertEquals("រៀបចំ", reader.suggest(prefix = "", previousWord = "ខ្ញុំ").firstOrNull())
        assertEquals("រៀបចំ", reader.suggest(prefix = "រៀ", previousWord = "ខ្ញុំ").firstOrNull())
    }

    @Test
    fun doesNotSplitKnownWordsOrBreakKhmerClusters() {
        val predictor = KhmerPredictor()
        predictor.loadFromTsv(
            """
            កម្ពុជា	5000
            """.trimIndent()
        )

        // Known whole words must not be split into a broken tail.
        assertEquals(KhmerTailContext(previousWord = null, activePrefix = "សួស្តី"), predictor.segmentTail("សួស្តី"))
        assertEquals(KhmerTailContext(previousWord = null, activePrefix = "កម្ពុជា"), predictor.segmentTail("កម្ពុជា"))

        // Must not split right before a dependent vowel or coeng sign.
        assertEquals(KhmerTailContext(previousWord = null, activePrefix = "បងា"), predictor.segmentTail("បងា"))
        assertEquals(KhmerTailContext(previousWord = null, activePrefix = "បង្ក"), predictor.segmentTail("បង្ក"))

        // Valid cluster boundary split still works ("ខ្ញុំស្រ" -> "ខ្ញុំ" + "ស្រ").
        assertEquals(KhmerTailContext(previousWord = "ខ្ញុំ", activePrefix = "ស្រ"), predictor.segmentTail("ខ្ញុំស្រ"))
    }
}
