import Foundation

/// Standard Khmer NiDA layout rows and zero-space-aware predictor for SOOR Mobile (`km-KH`).
/// Inspired by ICU/silnrsi/khmerlbdict segmentation and Socret360/akara-android's
/// sequence -> word-break -> prefix/next-word pipeline, ready to swap to a compiled
/// `km.hextm` (`crates/hex-typing`) once a licensed Khmer n-gram corpus is bundled.
enum KhmerKeyboardLayout {
    static let languageCode = "km"
    static let inputModeLanguage = "km-KH"
    static let displayName = "ខ្មែរ"
    static let lettersKeyLabel = "កខគ"

    /// Primary unshifted rows matching Khmer NiDA mobile ergonomics.
    static let baseRows: [[String]] = [
        ["ឆ", "ឹ", "េ", "រ", "ត", "យ", "ុ", "ិ", "ោ", "ផ"],
        ["ា", "ស", "ដ", "ថ", "ង", "ហ", "្", "ក", "ល", "ើ"],
        ["ឋ", "ខ", "ច", "វ", "ប", "ន", "ម", "ំ", "។"],
    ]

    /// Shifted rows for aspirates, dependent vowels, and signs.
    static let shiftedRows: [[String]] = [
        ["ឈ", "ឺ", "ែ", "ឬ", "ទ", "ួ", "ូ", "ី", "ៅ", "ភ"],
        ["ាំ", "ៃ", "ឌ", "ធ", "អ", "ះ", "ញ", "គ", "ឡ", "ោះ"],
        ["ឍ", "ឃ", "ជ", "េះ", "ព", "ណ", "ំុ", "ុះ", "៖"],
    ]

    static let shiftedKeys = Dictionary(uniqueKeysWithValues: zip(baseRows.joined(), shiftedRows.joined()))

    /// Long-press alternates (independent vowels, Khmer digits, and punctuation).
    static let holds: [String: [String]] = [
        "អ": ["ឥ", "ឦ", "ឧ", "ឩ", "ឪ", "ឯ", "ឱ", "ឲ", "ឳ"],
        "រ": ["ឫ", "ឬ", "ឭ", "ឮ"],
        "ា": ["ាំ", "ាះ", "ៈ"],
        "ុ": ["ូ", "ួ", "ុំ", "ុះ"],
        "ិ": ["ី", "ឹ", "ឺ"],
        "េ": ["ែ", "ៃ", "េះ"],
        "ោ": ["ៅ", "ោះ"],
        "។": ["៕", "៖", "ៗ", "?", "!"],
    ]

    static let digits = ["១", "២", "៣", "៤", "៥", "៦", "៧", "៨", "៩", "០"]
}

struct KhmerTailContext: Equatable {
    let previousWord: String?
    let activePrefix: String
}

/// Zero-space Khmer prefix, tail-segmentation, and bigram next-word predictor.
@MainActor
final class KhmerPredictor {
    static let shared = KhmerPredictor()

    /// Weighted core Khmer & bilingual business vocabulary (higher = more frequent).
    private let baseWeights: [String: Int] = [
        "សួស្តី": 100, "អរគុណ": 98, "អរគុណច្រើន": 90, "បង": 97, "អូន": 96, "ខ្ញុំ": 95,
        "សូម": 94, "បាន": 93, "ហើយ": 92, "នៅ": 90, "កំពុង": 89, "ធ្វើ": 88, "ចង់": 87,
        "ជួយ": 86, "អត់": 85, "មិន": 84, "ទេ": 83, "យើង": 82, "គាត់": 80, "បាទ": 80,
        "ចាស": 79, "មើល": 78, "សាក": 76, "និយាយ": 75, "សរសេរ": 74, "បកប្រែ": 72, "ផ្ញើ": 73,
        "ទទួល": 71, "យល់": 70, "ដឹង": 70, "ស្គាល់": 68, "ល្អ": 78, "ល្អណាស់": 74, "លឿន": 72,
        "ច្បាស់": 70, "ត្រឹមត្រូវ": 69, "ងាយស្រួល": 67, "សំខាន់": 66, "ថ្មី": 65, "ចាស់": 60,
        "ថ្ងៃនេះ": 75, "ស្អែក": 70, "ម្សិលមិញ": 62, "ឥឡូវ": 72, "ពេលនេះ": 68, "ម៉ោង": 68,
        "ឆ្នាំ": 64, "ខែ": 64, "សប្តាហ៍": 60, "ការងារ": 74, "ប្រជុំ": 68, "គម្រោង": 66,
        "អតិថិជន": 62, "តម្លៃ": 65, "ដុល្លារ": 68, "រៀល": 66, "ទូរស័ព្ទ": 72, "កុំព្យូទ័រ": 70,
        "កម្មវិធី": 64, "ទិន្នន័យ": 62, "សុវត្ថិភាព": 60, "គណនី": 64, "ភ្ជាប់": 62,
        "ចូល": 64, "ចេញ": 62, "បើក": 66, "បិទ": 65, "កែ": 62, "បន្ថែម": 63, "លុប": 60,
        "រក្សាទុក": 60, "ទាំងអស់": 68, "ទាំងអស់គ្នា": 64, "សូមអរគុណ": 70, "សូមស្វាគមន៍": 62,
        "ជម្រាបសួរ": 78, "ជម្រាបលា": 58, "សុំទោស": 72, "មិនអីទេ": 66, "ចាំបន្តិច": 64,
        "រួចរាល់": 72, "ជោគជ័យ": 66, "ច្រើន": 72, "ណាស់": 70, "ពិនិត្យ": 62, "រៀបចំ": 62,
        "SOOR": 80, "ABA": 74, "KHQR": 72, "Telegram": 72, "API": 64, "PDF": 62,
    ]

    /// Base next-word transitions keyed by the previous committed word.
    private let bigrams: [String: [String]] = [
        "សួស្តី": ["បង", "អូន", "ទាំងអស់គ្នា"],
        "ជម្រាបសួរ": ["បង", "អូន", "ខ្ញុំ"],
        "អរគុណ": ["ច្រើន", "បង", "ណាស់"],
        "សូម": ["ជួយ", "ផ្ញើ", "បើក", "អរគុណ"],
        "បង": ["ចង់", "សុំទោស", "ជួយ", "អរគុណ"],
        "អូន": ["ជួយ", "កំពុង", "បាន", "អរគុណ"],
        "ខ្ញុំ": ["ចង់", "កំពុង", "បាន", "សូម"],
        "យើង": ["អាច", "ត្រូវ", "កំពុង", "ធ្វើ"],
        "កំពុង": ["ធ្វើ", "សាក", "ពិនិត្យ", "រៀបចំ"],
        "រួចរាល់": ["ហើយ", "ទាំងអស់", "បង"],
        "មិន": ["អីទេ", "បាន", "ទេ", "ទាន់"],
    ]

    private var corpusWeights: [String: Int] = [:]
    private var learnedWords: [String: Int] = [:]
    private var learnedBigrams: [String: [String: Int]] = [:]
    private var vocabCache: Set<String> = []
    /// Sorted by UTF-8 bytes (which equals Unicode scalar order for valid UTF-8),
    /// enabling O(log N) prefix range lookups without building a pointer-heavy trie.
    private var sortedVocab: [(word: String, utf8: [UInt8])] = []
    private var indexDirty = true
    private let defaults: UserDefaults
    private let learnedWordsKey = "soor.khmer.learnedWords.v1"
    private let learnedBigramsKey = "soor.khmer.learnedBigrams.v1"

    init(defaults: UserDefaults = UserDefaults(suiteName: "group.anomaly.hex.mobile") ?? .standard) {
        self.defaults = defaults
        loadPersistedLearning()
    }

    private func loadPersistedLearning() {
        if let words = defaults.dictionary(forKey: learnedWordsKey) as? [String: Int] {
            learnedWords = words
        }
        if let raw = defaults.dictionary(forKey: learnedBigramsKey) as? [String: [String: Int]] {
            learnedBigrams = raw
        }
        indexDirty = true
    }

    private func savePersistedLearning() {
        defaults.set(learnedWords, forKey: learnedWordsKey)
        defaults.set(learnedBigrams, forKey: learnedBigramsKey)
    }

    /// Loads real corpus frequencies (`word\tcount` TSV, e.g. MIT-licensed `km.freq.tsv`
    /// from `silnrsi/khmerlbdict/src/seafreq.txt`, 17,911 words). Keeps `baseWeights`
    /// only as a tiny fallback for brand/tech tokens (`SOOR`, `ABA`, `KHQR`) or empty bundles.
    @discardableResult
    func loadFromTsv(_ content: String) -> Int {
        var loaded: [String: Int] = [:]
        loaded.reserveCapacity(18_000)
        for line in content.split(whereSeparator: \.isNewline) {
            let cols = line.split(separator: "\t", maxSplits: 1)
            guard cols.count == 2, let count = Int(cols[1].trimmingCharacters(in: .whitespaces)), count > 0 else {
                continue
            }
            let word = String(cols[0]).replacingOccurrences(of: "\u{200B}", with: "").trimmingCharacters(in: .whitespaces)
            guard !word.isEmpty else { continue }
            // Keep log-scaled integer weight so real corpus frequencies dominate cleanly.
            let scaled = max(1, Int((log10(Double(count) + 1.0) * 100.0).rounded()))
            loaded[word] = max(loaded[word] ?? 0, scaled)
        }
        corpusWeights = loaded
        indexDirty = true
        rebuildIndexIfNeeded()
        return loaded.count
    }

    @discardableResult
    func loadBundled(from bundle: Bundle = .main) -> Int {
        guard let url = bundle.url(forResource: "km.freq", withExtension: "tsv"),
              let text = try? String(contentsOf: url, encoding: .utf8) else {
            return 0
        }
        return loadFromTsv(text)
    }

    var vocabularyCount: Int {
        allKnownWords().count
    }

    /// Strips zero-width spaces (`\u{200B}`) and splits the trailing Khmer run around the cursor
    /// into `(previousWord, activePrefix)` even when the user typed no spaces.
    func segmentTail(beforeCursor: String) -> KhmerTailContext {
        let cleaned = beforeCursor.replacingOccurrences(of: "\u{200B}", with: "")
        // Take the final whitespace-delimited token (or trailing text after punctuation).
        let delimiters = CharacterSet.whitespacesAndNewlines.union(CharacterSet(charactersIn: "។៕៖,.;:!?()[]\"'"))
        if let last = cleaned.unicodeScalars.last, delimiters.contains(last) {
            let trimmed = cleaned.trimmingCharacters(in: delimiters)
            let prev = longestKnownSuffix(in: trimmed)
            return KhmerTailContext(previousWord: prev, activePrefix: "")
        }

        let parts = cleaned.components(separatedBy: delimiters).filter { !$0.isEmpty }
        guard let run = parts.last else {
            return KhmerTailContext(previousWord: nil, activePrefix: "")
        }

        // Known word boundary inside a spaceless Khmer run: e.g. "ខ្ញុំកំពុងធ" -> prev="កំពុង", prefix="ធ".
        let vocab = allKnownWords()
        if let match = findSpacelessSplit(in: run, vocab: vocab) {
            return match
        }
        return KhmerTailContext(previousWord: parts.count >= 2 ? parts[parts.count - 2] : nil, activePrefix: run)
    }

    /// Records a committed word and optional preceding word for personalized ranking.
    func learn(_ word: String, previousWord: String? = nil) {
        let w = word.replacingOccurrences(of: "\u{200B}", with: "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !w.isEmpty, w.count <= 48 else { return }
        learnedWords[w, default: 0] += 1
        indexDirty = true
        if let p = previousWord?.replacingOccurrences(of: "\u{200B}", with: "").trimmingCharacters(in: .whitespacesAndNewlines),
           !p.isEmpty, p != w {
            learnedBigrams[p, default: [:]][w, default: 0] += 1
        }
        savePersistedLearning()
    }

    /// One-call suggestion API for the keyboard strip given text before the cursor.
    func suggestForContext(beforeCursor: String, limit: Int = 3) -> [String] {
        let ctx = segmentTail(beforeCursor: beforeCursor)
        return suggest(prefix: ctx.activePrefix, previousWord: ctx.previousWord, limit: limit)
    }

    /// Returns up to `limit` prefix completions or next-word suggestions when `prefix` is empty.
    func suggest(prefix: String, previousWord: String? = nil, limit: Int = 3) -> [String] {
        guard limit > 0 else { return [] }
        let query = prefix.replacingOccurrences(of: "\u{200B}", with: "").trimmingCharacters(in: .whitespacesAndNewlines)
        let prev = previousWord?.replacingOccurrences(of: "\u{200B}", with: "").trimmingCharacters(in: .whitespacesAndNewlines)

        if query.isEmpty {
            var ranked: [(String, Int)] = []
            if let prev {
                for (word, count) in learnedBigrams[prev] ?? [:] {
                    ranked.append((word, count * 100 + (baseWeights[word] ?? 0)))
                }
                for (idx, word) in (bigrams[prev] ?? []).enumerated() {
                    if !ranked.contains(where: { $0.0 == word }) {
                        ranked.append((word, 80 - idx * 5))
                    }
                }
            }
            if ranked.isEmpty {
                return Array(["សួស្តី", "អរគុណ", "បង"].prefix(limit))
            }
            return ranked.sorted { $0.1 > $1.1 }.prefix(limit).map(\.0)
        }

        let prevMap = prev.flatMap { learnedBigrams[$0] } ?? [:]
        let baseNext = Set(prev.flatMap { bigrams[$0] } ?? [])

        return prefixMatches(for: query)
            .sorted { a, b in
                score(a, prevMap: prevMap, baseNext: baseNext) > score(b, prevMap: prevMap, baseNext: baseNext)
            }
            .prefix(limit)
            .map { $0 }
    }

    private func utf8Less(_ a: [UInt8], _ b: [UInt8]) -> Bool {
        let count = min(a.count, b.count)
        for i in 0..<count {
            if a[i] != b[i] { return a[i] < b[i] }
        }
        return a.count < b.count
    }

    private func score(_ word: String, prevMap: [String: Int], baseNext: Set<String>) -> Int {
        let bigramBoost = (prevMap[word] ?? 0) * 1_000 + (baseNext.contains(word) ? 200 : 0)
        let learnedBoost = (learnedWords[word] ?? 0) * 120
        let base = corpusWeights[word] ?? baseWeights[word] ?? 10
        return bigramBoost + learnedBoost + base - word.count
    }

    private func rebuildIndexIfNeeded() {
        guard indexDirty else { return }
        var set = Set(baseWeights.keys)
        if !corpusWeights.isEmpty { set.formUnion(corpusWeights.keys) }
        if !learnedWords.isEmpty { set.formUnion(learnedWords.keys) }
        vocabCache = set
        sortedVocab = set
            .map { (word: $0, utf8: Array($0.utf8)) }
            .sorted { utf8Less($0.utf8, $1.utf8) }
        indexDirty = false
    }

    private func allKnownWords() -> Set<String> {
        rebuildIndexIfNeeded()
        return vocabCache
    }

    private func lowerBound(_ target: [UInt8]) -> Int {
        var lo = 0
        var hi = sortedVocab.count
        while lo < hi {
            let mid = lo + (hi - lo) / 2
            if utf8Less(sortedVocab[mid].utf8, target) {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        return lo
    }

    /// O(log N + K) prefix lookup using UTF-8 byte order (identical to Unicode scalar order).
    private func prefixMatches(for prefix: String) -> [String] {
        rebuildIndexIfNeeded()
        let key = Array(prefix.utf8)
        guard !key.isEmpty else { return [] }
        var idx = lowerBound(key)
        var results: [String] = []
        while idx < sortedVocab.count {
            let entry = sortedVocab[idx]
            if entry.utf8.starts(with: key) {
                if entry.utf8.count != key.count {
                    results.append(entry.word)
                }
                idx += 1
            } else {
                break
            }
        }
        return results
    }

    private func longestKnownSuffix(in text: String) -> String? {
        guard !text.isEmpty else { return nil }
        let vocab = allKnownWords()
        let scalars = Array(text.unicodeScalars)
        let maxLen = min(scalars.count, 32)
        for len in stride(from: maxLen, through: 1, by: -1) {
            let candidate = String(String.UnicodeScalarView(scalars[(scalars.count - len)..<scalars.count]))
            if vocab.contains(candidate) {
                return candidate
            }
        }
        return nil
    }

    private func isKhmerContinuation(_ scalar: UnicodeScalar) -> Bool {
        // Coeng (U+17D2), dependent vowels (U+17B6..U+17C5), and signs (U+17C6..U+17D1, U+17D3).
        let v = scalar.value
        return v >= 0x17B6 && v <= 0x17D3
    }

    private func isValidKhmerBoundary(in scalars: [UnicodeScalar], at index: Int) -> Bool {
        guard index > 0 && index < scalars.count else { return true }
        // Never split immediately after coeng (U+17D2, attaching the trailing consonant)
        // or right before a KCC continuation scalar.
        if scalars[index - 1].value == 0x17D2 { return false }
        if isKhmerContinuation(scalars[index]) { return false }
        return true
    }

    private func findSpacelessSplit(in run: String, vocab: Set<String>) -> KhmerTailContext? {
        // If the full run is already a known word, keep it intact as activePrefix.
        if vocab.contains(run) { return nil }

        // Greedy forward longest-match segmentation (classic Khmer word-break pattern):
        // consumes complete known words from the left while leaving the active prefix at the tail.
        let scalars = Array(run.unicodeScalars)
        guard scalars.count >= 2 else { return nil }
        var i = 0
        var lastWord: String?
        while i < scalars.count {
            let remaining = scalars.count - i
            let maxLen = min(remaining - 1, 24) // always leave >= 1 scalar for active prefix
            var matched: Int?
            if maxLen >= 1 {
                for len in stride(from: maxLen, through: 1, by: -1) {
                    guard isValidKhmerBoundary(in: scalars, at: i + len) else { continue }
                    let word = String(String.UnicodeScalarView(scalars[i..<(i + len)]))
                    if vocab.contains(word) {
                        matched = len
                        lastWord = word
                        break
                    }
                }
            }
            guard let step = matched else { break }
            i += step
        }
        guard let prev = lastWord, i < scalars.count else { return nil }
        let prefix = String(String.UnicodeScalarView(scalars[i..<scalars.count]))
        return KhmerTailContext(previousWord: prev, activePrefix: prefix)
    }
}

@MainActor
enum KhmerCompletions {
    static let predictor: KhmerPredictor = {
        let predictor = KhmerPredictor.shared
        predictor.loadBundled()
        return predictor
    }()
}
