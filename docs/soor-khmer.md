# SOOR Khmer cleanup and benchmarking

In Settings → Labs → Output, enable **Clean up Khmer**. The CLI key is
`labs.khmer_cleanup`. It starts off on all platforms. Khmer dictation uses the
new local pass after any separately enabled Smart Cleanup provider. English
dictation bypasses it. Enabling this lab makes no network requests and does
not change the selected provider or model. For entirely local testing, use
local transcription with cloud features and Smart Cleanup disabled.

- The pass fixes punctuation spacing around Khmer and English, converts a
  final period after a Khmer letter to ។ and handles conversational pauses.
  General repetition, number values and currency formats are left alone.
- In Vocabulary, enter `ABA` with the spelling `អេប៊ីអេ`. With vocabulary boost
  enabled, the final pass also understands `អេ ប៊ី អេ` and zero-width breaks.
  It checks complete Khmer runs, up to six at a time, and never crosses lines.
  The longest spelling wins. Collisions and preferred spellings are protected
  in this pass. Earlier model biasing, transforms and AI edits still apply.
- Local debug timing records elapsed microseconds. The pass saves no audio,
  dictionary copies or transcripts. Existing History settings still apply.

## Conversational Khmer and switching languages

**Clean up Khmer** also enables these Phase 4E behaviors. The existing lab
remains off by default.

- Isolated អឺ, អ៊ឺ, អឺម and អ៊ឺម between words can be removed. Lowercase
  `um` and `uh` need an adjacent Khmer word. Leading responses, quoted
  examples and uninterrupted repetition are preserved. A pronoun restarted
  across a hesitation can collapse, as in `គាត់ អឺ គាត់ មកហើយ។` → `គាត់ មកហើយ។`
- Local bilingual Whisper dictation keeps checking every second on short
  clips. Longer clips skip intermediate language checks only between two
  very confident windows. An uncertain English aside between Khmer windows
  needs an independent check of its middle two seconds. The classifier
  chooses a decoder language, so English detection can still miss brief
  words or mistake another language for English.
- An English span can use up to 15 seconds per decode within the model's
  limit. Khmer keeps its existing seven-second window and short-sentence
  path. No second transcription model loads.

The [conversation fixtures](../tests/fixtures/soor-khmer-conversation.json)
cover constructed transcripts. See [audio evaluation](soor-validation.md)
for comparisons with and without personal vocabulary.

## Reproduce the comparison

From the repository root, run the synthetic text examples with the standard
test harness used by scripts/check when nextest is absent.

```sh
SOOR_KHMER_CORPUS="$PWD/tests/fixtures/soor-khmer.json" \
  scripts/check khmer_corpus_report --ignored --nocapture
```

With nextest, use `scripts/check khmer_corpus_report --run-ignored only --no-capture`
with the same environment variable. The ordinary `scripts/check khmer` run
asserts expected cleanup results without an audio device or model.

For recognition tests, keep consented WAV files and a UTF-8 JSON manifest
outside the repository. Set `SOOR_KHMER_CORPUS` to the manifest's absolute path
and `SOOR_BENCH_MODEL` to a local model path. Use clips up to 30 seconds and
short references up to 2,048 Unicode scalar values. Relative WAV paths resolve
beside the manifest. Give each row one source, either a WAV or a precomputed
hypothesis. Keep separate reports for audio and text runs.

```json
[
  {"category":"mixed","wav":"sample.wav","reference":"សូមបើក SOOR។"}
]
```

Categories are `khmer`, `mixed`, `names`, `numbers`, `business`, `noisy`,
`formal` and `informal`. Include varied accents and devices. Keep a held-out
set and record the build, model version and hardware alongside each report.
The runner reuses one local model and excludes personal vocabulary, screen
context and AI cleanup. No reference text is sent into decoding.

The JSON report compares raw output, existing spacing and the experimental
pass. Each category reports exact matches and edit distances divided by the
total reference length, after NFC normalization and trimming. Character error
rate includes punctuation and internal spaces. Whitespace tokens are useful
for mixed text but do not measure segmented Khmer words. Empty hypotheses
count as deletions. Cleanup p50 and p95 include initial rule setup. Decode p95
and real-time factor (decode time divided by audio duration) exclude model
loading and are null for text-only runs. Debug timings are diagnostic and
exclude capture, queuing and paste. Synthetic examples measure rule behavior
only. Review regressions separately for each category before enabling broadly.

## Phase 4B — Khmer speech formatting

Enable **Labs → Output → Khmer speech formatting** (`labs.khmer_formatting`).
It defaults off independently of **Clean up Khmer**. Enable both for the
full benchmarked text pipeline. Neither switch enables a cloud provider.
SOOR Signature, cloud transcription and Smart Cleanup have their own settings.

The local Khmer dictation path can append business and technical terms to
the decoder's existing prompt or vocabulary. Saved and screen terms take
priority. Supported whole-clip decoders include Whisper and Qwen3-ASR when
the language hint is `km`. Recognition hints are probabilistic. The final
offline pass can also map complete Khmer pronunciations to ABA, KHQR, QR,
API, PDF and Telegram. Preferred personal spellings win. Ambiguous words
like សួរ and បាគង are never automatically mapped to brands by this list.

| Spoken phrase | Formatted text |
| --- | --- |
| ប្រាំ ពាន់ រៀល | 5000 ៛ |
| ដប់ពីរដុល្លារហាសិបសេន | $12.50 |
| ដប់ប្រាំ ភាគរយ | 15% |
| ម៉ោង បី កន្លះ រសៀល | ម៉ោង 3:30 រសៀល |
| ថ្ងៃទី ដប់ប្រាំបី ខែ ធ្នូ ឆ្នាំ ពីរពាន់ម្ភៃប្រាំមួយ | ថ្ងៃទី 18 ខែធ្នូ ឆ្នាំ 2026 |

Use a space before a quantity or date marker. Number words may be joined or
split. Dollar cents require an explicit សេន suffix. Whole values are capped
at 999,999,999. The rules keep bare numbers, unsupported decimals and
ambiguous standalone hours in words. Times preserve the spoken part of day.
Calendar dates use the Gregorian calendar. Review amounts, dates and names
before using the result. No payment or message is sent.

## Personalized Khmer corrections

Add a preferred spelling in **Vocabulary**. A Khmer name can stand on its
own. For a Latin spelling, add a Khmer pronunciation under **Sounds like**.
With **Labs → Output → Clean up Khmer** and vocabulary boost enabled, Khmer
dictation prioritizes names with Khmer pronunciations, followed by Khmer
terms, when fitting the saved list into the recognition prompt. The prompt
uses the preferred forms. The controlled benchmark excludes personal terms.

### Learning on macOS

Leave **General → Learn from corrections** (also called **Learn from your
fixes**) on to learn from edits in a pasted field. This uses the existing
macOS Accessibility watch. It starts after a paste and stops after a focus
change, a subsequent paste, a cleared field or five minutes. Copy-only and
sent messages do not start this watch. No new microphone access is needed.

For example, save `Sokha` with the pronunciation `សុខា`. If SOOR pastes
`ជួប សុខី។`, edit it to `ជួប Sokha។` and leave the field. Repeat on another
paste in the same session. The second matching correction automatically
adds `សុខី` to the existing entry. A later `សុ ខី` can then resolve to
`Sokha` in Khmer cleanup. Only use this for spellings you want replaced
across contexts. Distinct people can have very similar names.

- One observation stays in memory, capped at 64 pending pairs. Restarting
  or turning off learning, Khmer cleanup or vocabulary boost clears them.
- Learning requires one isolated edit to a unique paste. A candidate must
  be 4–24 Khmer characters and one Unicode edit from a known spelling.
  Ambiguous targets, matching saved spellings, digits, recognized Khmer
  quantities and several common words are excluded. Rewrites and uncertain
  edits can be entered manually.
- The second edit saves an ordinary **Sounds like** spelling in local
  settings. The learner saves no field text or audio and makes no network
  request. Normal History, vocabulary export and provider settings still
  apply. Saved spellings can affect other vocabulary-enabled workflows.
- Turn off **Learn from corrections** to stop further learning. Remove a
  saved spelling in Vocabulary to undo it. If you want individual approval
  before any addition, keep automatic learning off and use manual review.

### Personal vocabulary review

Prepare a private JSON list of short corrections, outside the repository.
Each row represents one correction unless an explicit count is supplied.

```json
[
  {"term":"ABA","misheard":"អេ ប៊ី អេ"},
  {"term":"ABA","misheard":"អេប៊ីអេ"}
]
```

Run `python3 scripts/khmer_vocabulary.py corrections.json review.csv`.
The tool groups split Khmer spellings, requires two observations, omits
conflicting names, and writes a new CSV with private permissions on Unix.
It accepts Khmer, Latin or mixed names up to three words and Khmer aliases.
A preferred Khmer spelling in the input cannot become another term’s alias.
Review and delete unwanted rows before importing through Vocabulary →
Import (enable the Vocabulary files lab if needed). No background monitoring,
History access or settings changes are involved. Keep the CSV private.

### Named voice formats

On macOS with trial or Pro voice access, import and pin a skill such as
[meeting notes](khmer-skills/meeting-notes.md) or
[payment reminder](khmer-skills/payment-reminder.md). Configure a local
Quick Actions endpoint. Select text, arm the selection pill's voice action
and say **ប្រើទម្រង់ កំណត់ហេតុប្រជុំ** or **ប្រើទម្រង់ រំលឹកការទូទាត់**.
The command requires a unique pinned name. Customize the imported skill's
name and instructions to use another format. Only an armed voice action
uses this command. Named formats reject cloud Quick Actions endpoints.
The selected text is input for a draft, which you can review before use.

### Compare actual recognition and formatting

Run the earlier corpus command with `tests/fixtures/soor-khmer-formatting.json`
to check text formatting. For real audio, use a separate manifest of
consented WAV files with human references. Additional categories are
`currency`, `date`, `time` and `technical`. Do not mix WAV and text rows.

Each WAV runs twice on the same loaded model, alternating which pass goes
first. The control uses the ordinary Khmer prompt without the new terms.
The other pass adds Phase 4B hints. Compare `raw` to
`recognition.with_hints` for the decoder and `formatted` to
`recognition.with_hints_and_formatting` for final output. Check
`exact_gained` and `exact_lost` for shifts in exact matches. The report
also shows both decode p95 values. Cleanup timing measures the full local
text pass with both labs enabled. Text-only reports leave `recognition`
null. Use separate spoken and desired written reference manifests when
scoring spoken words and formatted amounts differently.

For a first evaluation, collect 100–300 consented short clips across speakers,
accents, noise conditions and devices. Split by speaker before tuning.
Include names absent from the hints, ordinary Khmer words that sound like
brands, and similar amounts with different units. Keep a fixed held-out set.
Compare per-category losses as well as gains on the same hardware.

## Recovering incomplete Khmer characters

With **Clean up Khmer** enabled in Labs, bilingual Whisper dictation can
retry one window per clip if decoding yields an incomplete character.
SOOR splits near a quiet point and requires usable text from both halves.
Short windows without enough audio on each side cannot be retried.
This can increase latency. See the [Phase 4C measurements](soor-validation-results.md),
[Phase 4F accuracy results](soor-model-accuracy-results.md),
and [local comparison instructions](soor-validation.md).

## Cambodian businesses and locations

When **Khmer speech formatting** is enabled, built-in hints include common
Cambodian businesses (`ABA`, `KHQR`, `ACLEDA`, `Cellcard`, `Metfone`,
`PassApp`, `Wing`, `Smart`, `Grab`) and major locations (`ភ្នំពេញ`, `សៀមរាប`,
`បាត់ដំបង`, `ព្រះសីហនុ`, `កំពត`, `បឹងកេងកង`, `ទួលគោក`, `សែនសុខ`).
Hint-only entries guide decoder prompting without substituting ordinary Khmer
words, and personal Vocabulary entries always take precedence.
