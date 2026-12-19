package ly.anoma.hex.typing

/**
 * Standard Khmer NiDA layout rows and zero-space-aware predictor mirroring
 * `ios/HEXShared/FullKeyboard/KhmerKeyboard.swift`.
 * Ready to upgrade to a compiled `km.hextm` (`crates/hex-typing`) once a licensed
 * Khmer n-gram corpus (e.g. khmerlbdict / Khmerlang) is bundled.
 */
internal object KhmerKeyboardLayout {
    const val LANGUAGE_CODE = "km"
    const val INPUT_MODE_LANGUAGE = "km-KH"
    const val DISPLAY_NAME = "ខ្មែរ"
    const val LETTERS_KEY_LABEL = "កខគ"

    val baseRows: List<List<String>> = listOf(
        listOf("ឆ", "ឹ", "េ", "រ", "ត", "យ", "ុ", "ិ", "ោ", "ផ"),
        listOf("ា", "ស", "ដ", "ថ", "ង", "ហ", "្", "ក", "ល", "ើ"),
        listOf("ឋ", "ខ", "ច", "វ", "ប", "ន", "ម", "ំ", "។")
    )

    val shiftedRows: List<List<String>> = listOf(
        listOf("ឈ", "ឺ", "ែ", "ឬ", "ទ", "ួ", "ូ", "ី", "ៅ", "ភ"),
        listOf("ាំ", "ៃ", "ឌ", "ធ", "អ", "ះ", "ញ", "គ", "ឡ", "ោះ"),
        listOf("ឍ", "ឃ", "ជ", "េះ", "ព", "ណ", "ំុ", "ុះ", "៖")
    )

    val holds: Map<String, List<String>> = mapOf(
        "អ" to listOf("ឥ", "ឦ", "ឧ", "ឩ", "ឪ", "ឯ", "ឱ", "ឲ", "ឳ"),
        "រ" to listOf("ឫ", "ឬ", "ឭ", "ឮ"),
        "ា" to listOf("ាំ", "ាះ", "ៈ"),
        "ុ" to listOf("ូ", "ួ", "ុំ", "ុះ"),
        "ិ" to listOf("ី", "ឹ", "ឺ"),
        "េ" to listOf("ែ", "ៃ", "េះ"),
        "ោ" to listOf("ៅ", "ោះ"),
        "។" to listOf("៕", "៖", "ៗ", "?", "!")
    )

    val digits: List<String> = listOf("១", "២", "៣", "៤", "៥", "៦", "៧", "៨", "៩", "០")
}

internal data class KhmerTailContext(val previousWord: String?, val activePrefix: String)

/** Injectable persistence hook for learned Khmer words and bigrams (e.g. SharedPreferences on Android). */
internal interface KhmerLearningStore {
    fun loadWords(): Map<String, Int>
    fun loadBigrams(): Map<String, Map<String, Int>>
    fun save(words: Map<String, Int>, bigrams: Map<String, Map<String, Int>>)
}

/** Zero-space Khmer prefix, tail-segmentation, and bigram next-word predictor for Android IME. */
internal class KhmerPredictor(
    private val learningStore: KhmerLearningStore? = null
) {
    private class VocabEntry(val word: String, val utf8: ByteArray)

    private val baseWeights = mapOf(
        "សួស្តី" to 100, "អរគុណ" to 98, "អរគុណច្រើន" to 90, "បង" to 97, "អូន" to 96, "ខ្ញុំ" to 95,
        "សូម" to 94, "បាន" to 93, "ហើយ" to 92, "នៅ" to 90, "កំពុង" to 89, "ធ្វើ" to 88, "ចង់" to 87,
        "ជួយ" to 86, "អត់" to 85, "មិន" to 84, "ទេ" to 83, "យើង" to 82, "គាត់" to 80, "បាទ" to 80,
        "ចាស" to 79, "មើល" to 78, "សាក" to 76, "និយាយ" to 75, "សរសេរ" to 74, "បកប្រែ" to 72, "ផ្ញើ" to 73,
        "ទទួល" to 71, "យល់" to 70, "ដឹង" to 70, "ស្គាល់" to 68, "ល្អ" to 78, "ល្អណាស់" to 74, "លឿន" to 72,
        "ច្បាស់" to 70, "ត្រឹមត្រូវ" to 69, "ងាយស្រួល" to 67, "សំខាន់" to 66, "ថ្មី" to 65, "ចាស់" to 60,
        "ថ្ងៃនេះ" to 75, "ស្អែក" to 70, "ម្សិលមិញ" to 62, "ឥឡូវ" to 72, "ពេលនេះ" to 68, "ម៉ោង" to 68,
        "ឆ្នាំ" to 64, "ខែ" to 64, "សប្តាហ៍" to 60, "ការងារ" to 74, "ប្រជុំ" to 68, "គម្រោង" to 66,
        "អតិថិជន" to 62, "តម្លៃ" to 65, "ដុល្លារ" to 68, "រៀល" to 66, "ទូរស័ព្ទ" to 72, "កុំព្យូទ័រ" to 70,
        "កម្មវិធី" to 64, "ទិន្នន័យ" to 62, "សុវត្ថិភាព" to 60, "គណនី" to 64, "ភ្ជាប់" to 62,
        "ចូល" to 64, "ចេញ" to 62, "បើក" to 66, "បិទ" to 65, "កែ" to 62, "បន្ថែម" to 63, "លុប" to 60,
        "រក្សាទុក" to 60, "ទាំងអស់" to 68, "ទាំងអស់គ្នា" to 64, "សូមអរគុណ" to 70, "សូមស្វាគមន៍" to 62,
        "ជម្រាបសួរ" to 78, "ជម្រាបលា" to 58, "សុំទោស" to 72, "មិនអីទេ" to 66, "ចាំបន្តិច" to 64,
        "រួចរាល់" to 72, "ជោគជ័យ" to 66, "ច្រើន" to 72, "ណាស់" to 70, "ពិនិត្យ" to 62, "រៀបចំ" to 62,
        "SOOR" to 80, "ABA" to 74, "KHQR" to 72, "Telegram" to 72, "API" to 64, "PDF" to 62
    )

    private val bigrams = mapOf(
        "សួស្តី" to listOf("បង", "អូន", "ទាំងអស់គ្នា"),
        "ជម្រាបសួរ" to listOf("បង", "អូន", "ខ្ញុំ"),
        "អរគុណ" to listOf("ច្រើន", "បង", "ណាស់"),
        "សូម" to listOf("ជួយ", "ផ្ញើ", "បើក", "អរគុណ"),
        "បង" to listOf("ចង់", "សុំទោស", "ជួយ", "អរគុណ"),
        "អូន" to listOf("ជួយ", "កំពុង", "បាន", "អរគុណ"),
        "ខ្ញុំ" to listOf("ចង់", "កំពុង", "បាន", "សូម"),
        "យើង" to listOf("អាច", "ត្រូវ", "កំពុង", "ធ្វើ"),
        "កំពុង" to listOf("ធ្វើ", "សាក", "ពិនិត្យ", "រៀបចំ"),
        "រួចរាល់" to listOf("ហើយ", "ទាំងអស់", "បង"),
        "មិន" to listOf("អីទេ", "បាន", "ទេ", "ទាន់")
    )

    private val corpusWeights = mutableMapOf<String, Int>()
    private val learnedWords = mutableMapOf<String, Int>()
    private val learnedBigrams = mutableMapOf<String, MutableMap<String, Int>>()
    private var vocabCache: Set<String> = emptySet()
    /**
     * Sorted by unsigned UTF-8 byte order (identical to Unicode scalar order for valid UTF-8),
     * enabling O(log N + K) prefix range lookups without building a pointer-heavy trie.
     */
    private var sortedVocab: List<VocabEntry> = emptyList()
    private var indexDirty = true
    private val delimiterChars = setOf(' ', '\t', '\n', '\r', '។', '៕', '៖', ',', '.', ';', ':', '!', '?', '(', ')', '[', ']', '"', '\'')

    init {
        loadPersisted()
    }

    /** Loads persisted learned words and bigrams from [learningStore], if provided. */
    fun loadPersisted() {
        val store = learningStore ?: return
        learnedWords.clear()
        learnedWords.putAll(store.loadWords())
        learnedBigrams.clear()
        for ((prev, nexts) in store.loadBigrams()) {
            learnedBigrams[prev] = nexts.toMutableMap()
        }
        indexDirty = true
    }

    /** Persists learned words and bigrams to [learningStore], if provided. */
    fun savePersisted() {
        val store = learningStore ?: return
        store.save(
            words = learnedWords.toMap(),
            bigrams = learnedBigrams.mapValues { it.value.toMap() }
        )
    }

    /** Loads real corpus frequencies (`word\tcount` TSV, e.g. MIT-licensed `assets/typing/km.freq.tsv`). */
    fun loadFromTsv(content: String): Int {
        corpusWeights.clear()
        for (rawLine in content.lineSequence()) {
            val tab = rawLine.indexOf('\t')
            if (tab <= 0) continue
            val word = rawLine.substring(0, tab).replace("\u200B", "").trim()
            val count = rawLine.substring(tab + 1).trim().toIntOrNull() ?: continue
            if (word.isEmpty() || count <= 0) continue
            val scaled = maxOf(1, kotlin.math.round(kotlin.math.log10(count + 1.0) * 100.0).toInt())
            val prev = corpusWeights[word] ?: 0
            if (scaled > prev) corpusWeights[word] = scaled
        }
        indexDirty = true
        rebuildIndexIfNeeded()
        return corpusWeights.size
    }

    val vocabularyCount: Int get() = allKnownWords().size

    fun segmentTail(beforeCursor: String): KhmerTailContext {
        val cleaned = beforeCursor.replace("\u200B", "")
        if (cleaned.isEmpty()) return KhmerTailContext(null, "")
        if (cleaned.last() in delimiterChars) {
            val trimmed = cleaned.trim { it in delimiterChars }
            return KhmerTailContext(longestKnownSuffix(trimmed), "")
        }
        val parts = cleaned.split(*delimiterChars.toCharArray()).filter { it.isNotEmpty() }
        val run = parts.lastOrNull() ?: return KhmerTailContext(null, "")
        val vocab = allKnownWords()
        findSpacelessSplit(run, vocab)?.let { return it }
        return KhmerTailContext(parts.getOrNull(parts.size - 2), run)
    }

    fun learn(word: String, previousWord: String? = null) {
        val w = word.replace("\u200B", "").trim()
        if (w.isEmpty() || w.length > 48) return
        learnedWords[w] = (learnedWords[w] ?: 0) + 1
        indexDirty = true
        val p = previousWord?.replace("\u200B", "")?.trim()
        if (!p.isNullOrEmpty() && p != w) {
            val map = learnedBigrams.getOrPut(p) { mutableMapOf() }
            map[w] = (map[w] ?: 0) + 1
        }
        savePersisted()
    }

    fun suggestForContext(beforeCursor: String, limit: Int = 3): List<String> {
        val ctx = segmentTail(beforeCursor)
        return suggest(ctx.activePrefix, ctx.previousWord, limit)
    }

    fun suggest(prefix: String, previousWord: String? = null, limit: Int = 3): List<String> {
        if (limit <= 0) return emptyList()
        val query = prefix.replace("\u200B", "").trim()
        val prev = previousWord?.replace("\u200B", "")?.trim()

        if (query.isEmpty()) {
            val ranked = mutableListOf<Pair<String, Int>>()
            if (!prev.isNullOrEmpty()) {
                learnedBigrams[prev]?.forEach { (w, count) ->
                    ranked.add(w to (count * 100 + (baseWeights[w] ?: 0)))
                }
                bigrams[prev]?.forEachIndexed { idx, w ->
                    if (ranked.none { it.first == w }) {
                        ranked.add(w to (80 - idx * 5))
                    }
                }
            }
            if (ranked.isEmpty()) return listOf("សួស្តី", "អរគុណ", "បង").take(limit)
            return ranked.sortedByDescending { it.second }.take(limit).map { it.first }
        }

        val prevMap = if (!prev.isNullOrEmpty()) learnedBigrams[prev].orEmpty() else emptyMap()
        val baseNext = if (!prev.isNullOrEmpty()) bigrams[prev].orEmpty().toSet() else emptySet()

        return prefixMatches(query)
            .sortedByDescending { score(it, prevMap, baseNext) }
            .take(limit)
    }

    private fun score(word: String, prevMap: Map<String, Int>, baseNext: Set<String>): Int {
        val bigramBoost = (prevMap[word] ?: 0) * 1_000 + if (word in baseNext) 200 else 0
        val learnedBoost = (learnedWords[word] ?: 0) * 120
        val base = corpusWeights[word] ?: baseWeights[word] ?: 10
        return bigramBoost + learnedBoost + base - word.length
    }

    private fun compareUtf8(a: ByteArray, b: ByteArray): Int {
        val count = minOf(a.size, b.size)
        for (i in 0 until count) {
            val ba = a[i].toInt() and 0xFF
            val bb = b[i].toInt() and 0xFF
            if (ba != bb) return ba - bb
        }
        return a.size - b.size
    }

    private fun startsWithUtf8(haystack: ByteArray, prefix: ByteArray): Boolean {
        if (haystack.size < prefix.size) return false
        for (i in prefix.indices) {
            if (haystack[i] != prefix[i]) return false
        }
        return true
    }

    private fun rebuildIndexIfNeeded() {
        if (!indexDirty) return
        val set = HashSet<String>(baseWeights.size + corpusWeights.size + learnedWords.size)
        set.addAll(baseWeights.keys)
        if (corpusWeights.isNotEmpty()) set.addAll(corpusWeights.keys)
        if (learnedWords.isNotEmpty()) set.addAll(learnedWords.keys)
        vocabCache = set
        sortedVocab = set
            .map { VocabEntry(it, it.toByteArray(Charsets.UTF_8)) }
            .sortedWith { a, b -> compareUtf8(a.utf8, b.utf8) }
        indexDirty = false
    }

    private fun allKnownWords(): Set<String> {
        rebuildIndexIfNeeded()
        return vocabCache
    }

    private fun lowerBound(target: ByteArray): Int {
        var lo = 0
        var hi = sortedVocab.size
        while (lo < hi) {
            val mid = lo + (hi - lo) / 2
            if (compareUtf8(sortedVocab[mid].utf8, target) < 0) {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        return lo
    }

    /** O(log N + K) prefix lookup using unsigned UTF-8 byte order (identical to Unicode scalar order). */
    private fun prefixMatches(prefix: String): List<String> {
        rebuildIndexIfNeeded()
        val key = prefix.toByteArray(Charsets.UTF_8)
        if (key.isEmpty()) return emptyList()
        var idx = lowerBound(key)
        val results = mutableListOf<String>()
        while (idx < sortedVocab.size) {
            val entry = sortedVocab[idx]
            if (startsWithUtf8(entry.utf8, key)) {
                if (entry.utf8.size != key.size) {
                    results.add(entry.word)
                }
                idx++
            } else {
                break
            }
        }
        return results
    }

    private fun longestKnownSuffix(text: String): String? {
        if (text.isEmpty()) return null
        val vocab = allKnownWords()
        val scalars = text.codePoints().toArray()
        val maxLen = minOf(scalars.size, 32)
        for (len in maxLen downTo 1) {
            val candidate = String(scalars, scalars.size - len, len)
            if (candidate in vocab) return candidate
        }
        return null
    }

    private fun isKhmerClusterBoundary(scalars: IntArray, index: Int): Boolean {
        if (index <= 0 || index >= scalars.size) return true
        val prev = scalars[index - 1]
        val curr = scalars[index]
        if (prev == 0x17D2) return false
        if (curr == 0x17D2 || curr in 0x17B6..0x17D3) return false
        return true
    }

    private fun findSpacelessSplit(run: String, vocab: Set<String>): KhmerTailContext? {
        // If the entire run is already a known word, do not split it into a broken tail.
        if (run in vocab) return null
        // Greedy forward longest-match segmentation (classic Khmer word-break pattern):
        // consumes complete known words from the left while leaving the active prefix at the tail.
        val scalars = run.codePoints().toArray()
        if (scalars.size < 2) return null
        var i = 0
        var lastWord: String? = null
        while (i < scalars.size) {
            val remaining = scalars.size - i
            val maxLen = minOf(remaining - 1, 24) // always leave >= 1 scalar for active prefix
            var matched: Int? = null
            if (maxLen >= 1) {
                for (len in maxLen downTo 1) {
                    val end = i + len
                    if (!isKhmerClusterBoundary(scalars, end)) continue
                    val word = String(scalars, i, len)
                    if (word in vocab) {
                        matched = len
                        lastWord = word
                        break
                    }
                }
            }
            val step = matched ?: break
            i += step
        }
        val prev = lastWord ?: return null
        if (i >= scalars.size) return null
        val prefix = String(scalars, i, scalars.size - i)
        return KhmerTailContext(prev, prefix)
    }
}
