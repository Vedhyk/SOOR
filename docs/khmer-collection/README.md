# SOOR Native-Speaker Khmer Collection Kit

This kit helps you collect **100–300 consented, independently reviewed Khmer
recordings** locally outside the git repository, then audit and evaluate them
with `scripts/khmer_validation.py --native`.

## Privacy & Consent Rules

- Store all recordings and `manifest.json` in a private folder **outside** this
  repository (default: `~/soor-native-corpus`, `0700` permissions).
- Never commit participant audio, speaker names, or private manifests to git.
- Use anonymous speaker codes (`s01`, `s02`, ...) and reviewer codes (`r01`,
  `r02`, ...) with `reviewer != speaker`.
- Assign at least **3 speakers** per evaluated split (`dev` or `holdout`), and
  keep every speaker in one split only.
- Use fictional names and amounts (all 120 prompts in `prompts.json` are
  fictional and cover all 6 validation domains: `conversation`, `mixed`,
  `name`, `address`, `business`, `number`).

## Quick Start (macOS)

### 1. Register a consented speaker

```sh
python3 scripts/khmer_collect.py consent \
  --corpus ~/soor-native-corpus \
  --speaker s01 \
  --split dev \
  --accent 1
```

### 2. Record prompts from the microphone (16 kHz mono 16-bit PCM WAV)

```sh
python3 scripts/khmer_collect.py record \
  --corpus ~/soor-native-corpus \
  --speaker s01 \
  --limit 40
```

Or import volunteer voice notes (`.m4a`, `.mp3`, `.wav`) and convert them to
16 kHz mono 16-bit PCM WAV:

```sh
python3 scripts/khmer_collect.py import \
  --corpus ~/soor-native-corpus \
  --speaker s02 \
  --prompt-id conv-01 \
  --audio /path/to/voice-note.m4a
```

### 3. Independent native-speaker review (`reviewer != speaker`)

Have a second fluent Khmer speaker listen to each clip and confirm or edit the
reference text:

```sh
python3 scripts/khmer_collect.py review \
  --corpus ~/soor-native-corpus \
  --reviewer r01
```

### 4. Audit the manifest (no model loaded)

```sh
python3 scripts/khmer_validation.py ~/soor-native-corpus/manifest.json \
  --split dev --native --audit
```

### 5. Evaluate SOOR Khmer (and compare candidate checkpoints)

```sh
python3 scripts/khmer_validation.py ~/soor-native-corpus/manifest.json \
  target/khmer/soor-khmer.gguf \
  --split dev --native --conversation --retry \
  --output ~/soor-native-corpus/report-dev.json
```
