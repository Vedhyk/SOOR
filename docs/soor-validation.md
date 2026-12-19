# Khmer model validation

The runner reads local files, never opens a microphone and loads one checkpoint
per process. Run it from the repository root on macOS with Metal, Python 3.11+
and a working SOOR development build. The runner uses `scripts/check`.
Use the same build, hardware, power mode, sample order and options for all
models. Close other GPU-heavy jobs before collecting performance results.

## Public read speech

The development data comes from [Google FLEURS](https://huggingface.co/datasets/google/fleurs/tree/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data/km_kh)
by Conneau et al., [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
Download the pinned [dev.tsv](https://huggingface.co/datasets/google/fleurs/resolve/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data/km_kh/dev.tsv)
and [dev.tar.gz](https://huggingface.co/datasets/google/fleurs/resolve/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data/km_kh/audio/dev.tar.gz)
into a fresh `target/phase4c` directory. The preparer verifies both SHA-256
digests. It sorts recordings up to 30 seconds by the SHA-256 of each filename
and selects the first 100, preserving the raw transcription field. The
paired manifest also includes ten repeats with simulated white noise at
15 dB relative to whole-clip RMS. No audio or reference text is committed.

```sh
python3 scripts/khmer_fleurs.py target/phase4c
python3 scripts/khmer_validation.py target/phase4c/paired.json \
  target/khmer/soor-khmer.gguf "$SECOND_MODEL" --output target/phase4c/comparison.json
```

Use `smoke.json` for a two-clip check and `noise-check.json` for matched originals and noisy copies. Use `original.json` for unmodified audio.
Use `--hints` for Phase 4B terms, `--enhance` for voice enhancement and
`--retry` for recovery of incomplete Khmer characters. These independent
options are off in the benchmark control. Each run
requires a new output path. The runner does not change app settings.
The standard mixed-language example remains enabled for Whisper.

Normalized character error rate (CER) is total Unicode scalar edits divided
by total reference scalars. Both sides use NFC, lowercase, letters, numbers,
Khmer marks and ៗ. Spaces and most punctuation are excluded. Decode errors
count as deletions. Check failure counts before interpreting a result.
Compare punctuation and formatting separately using [the text fixtures](soor-khmer.md).
The p50 and p95 measure elapsed milliseconds from preprocessing through
recognition. RTF divides that total by audio duration. Load time and disk I/O
are excluded. Peak RSS is a process high-water mark, including the test
harness, and does not measure all GPU memory. Accent code zero means unknown.
Do not add the accent subtotals to the condition totals.

## Conversation and personal vocabulary

Run the same manifest and checkpoint with no flags for the control, then
with `--conversation`. Use a third run to test a reviewed vocabulary CSV.
Choose the terms before inspecting holdout transcripts. The test process
ignores the live vocabulary and screen context. Only the explicit CSV goes
into the test prompt and spelling corrections. Keep it outside the checkout.

```sh
python3 scripts/khmer_validation.py "$PRIVATE_MANIFEST" "$MODEL" --split dev --output "$REPORTS/control.json"
python3 scripts/khmer_validation.py "$PRIVATE_MANIFEST" "$MODEL" --split dev --conversation --output "$REPORTS/conversation.json"
python3 scripts/khmer_validation.py "$PRIVATE_MANIFEST" "$MODEL" --split dev --conversation --vocabulary "$REVIEW_CSV" --output "$REPORTS/personal.json"
```

The conversation option activates adaptive language checks and English
window sizing, with additional scores after local Khmer cleanup. Recovery
requires `--retry` separately so its cost can be isolated. For the complete
Clean up Khmer path pass both flags. Formatting and cloud cleanup stay off.

Compare `original` with `original_cleaned` and the corresponding noise groups.
Groups ending in `_mixed` select references containing Khmer and ASCII
letters. These can include abbreviations or proper names. Measure their
whole-clip CER separately from a human review of language-switch boundaries.
Accent and mixed groups overlap the totals. Compare identical groups across
runs. Never infer regional performance from unknown accent code zero.
The JSON records the number of test terms and aggregate scores only.
A small group may still reveal information about a participant.

## Native-speaker review and fine-tuning comparison

For native-speaker corpora and candidate fine-tuned checkpoints, pass
`--native` alongside `--split dev` or `--split holdout`. Each consented row
must declare `"native_khmer": true`, `"reviewed": true`, an independent
`"reviewer"` code distinct from `"speaker"`, an exact `"review_reference"`
agreement, a `"domain"` (`conversation`, `mixed`, `name`, `address`,
`business`, or `number`), and a `"focus"` target phrase for `name`, `address`,
`business`, and `number` clips.

Audio deduplication hashes decoded 16 kHz mono 16-bit PCM frames rather than
container metadata, preventing retagged recordings from crossing splits. Check
a manifest before loading any model with `--audit`:

```sh
python3 scripts/khmer_validation.py "$PRIVATE_MANIFEST" --split dev --native --audit
python3 scripts/khmer_validation.py "$PRIVATE_MANIFEST" target/khmer/soor-khmer.gguf \
  "$FINETUNED_MODEL" --split holdout --native --conversation --retry \
  --output "$REPORTS/finetune-comparison.json"
```

Native reports compute `speaker_mean_cer` (equal weight per participant),
`target_hits` / `targets` for focus phrases, and per-domain groups, while
suppressing any subgroup with fewer than three speakers. Pass
`--short-windows` with `--conversation` to A/B-test the previous window
planner against the balanced 12-second quiet-cut planner.

## Controlled beta protocol

Recruit willing adult speakers for private testing. Before collecting clips,
explain the intended local model comparison, who will review recordings,
the retention period, how to withdraw and how to report an error. Obtain
specific permission before recording or sharing anything. Keep consent
records separate from audio. Use fictional names and amounts. Do not record
bystanders, customer conversations, credentials or payment details.

Aim for 100–300 clips from multiple speakers. Balance conversational Khmer,
English switches, dates, currency, names, quiet rooms and normal background
noise. Ask speakers to choose an optional regional group. Never infer a
speaker's region from the recording. Keep the group key private. Have a
second fluent reviewer verify references. Assign each speaker to development
or holdout before tuning, and keep each recording in one split.

Store participant data in a private directory outside the checkout. Use
anonymous codes and relative paths, with a manifest such as

```json
[
  {"wav":"clip01.wav","reference":"សូមផ្ញើ invoice","speaker":"s01","accent":1,"consent":true,"split":"dev"},
  {"wav":"clip02.wav","reference":"សួស្តី","speaker":"s02","accent":0,"consent":true,"split":"holdout"}
]
```

```sh
python3 scripts/khmer_validation.py "$PRIVATE_MANIFEST" "$MODEL" --split dev --output "$PRIVATE_REPORT"
```

Only explicitly consented rows are included. Use `--split holdout` for the
final comparison. The script strips speaker identifiers before inference.
Never publish small subgroup results that could identify participants.
Log corrections per dictation, finalization delay, device class and crashes
with permission. Keep text out of issue reports. On withdrawal, remove the
participant from subsequent runs and follow the agreed deletion process.
Review regressions in numbers and names before changing a shipping default.
