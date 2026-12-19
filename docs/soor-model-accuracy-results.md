# SOOR Khmer model accuracy evaluation — Phase 4F

**Balanced quiet-cut Khmer windowing improved accuracy and tail latency across
every tested read-speech condition.** It stays behind **Labs → Output → Clean
up Khmer** until verified on independent native-speaker conversational audio.

## Long-utterance A/B (14 FLEURS clips, 12–23 s)

Both runs used the same [Phase 4C SOOR Khmer checkpoint](soor-validation-results.md)
on macOS with Metal, `--conversation --retry`, and no extra vocabulary hints.
The baseline used the previous short-window planner; the balanced run split
long Khmer spans at quiet points into evenly sized segments up to 12 seconds.
The set totals 225.30 seconds and 2,100 normalized reference characters
(including 5 mixed Khmer-Latin clips totaling 81.18 seconds and 757 characters).

| Condition | Baseline CER | Balanced CER | Baseline p50 / p95 | Balanced p50 / p95 | RTF | Failures |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Long original (14 clips) | 42.05% | **23.05%** | 3.301 s / 6.795 s | **2.850 s / 4.432 s** | 0.246 → **0.177** | 0/14 |
| Long mixed-script (5 clips) | 54.56% | **33.69%** | 3.490 s / 6.241 s | **2.434 s / 3.441 s** | 0.263 → **0.161** | 0/5 |

## Matched clean and noisy audio (20 FLEURS clips)

The same checkpoint ran on `noise-check.json` (10 original clips and 10
simulated 15 dB white-noise copies, 146.16 seconds and 1,233 normalized
reference characters per condition) with `--conversation --retry`.

| Condition | Phase 4E control | Phase 4E conversation | Phase 4F balanced | Phase 4F p50 / p95 | Failures |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original (10 clips) | 30.90% | 31.87% | **20.76%** | 2.464 s / 5.194 s | 0/10 |
| Original mixed (3 clips) | 35.06% | — | **19.22%** | 3.788 s / 4.346 s | 0/3 |
| Noise 15 dB (10 clips) | 48.09% | 43.23% | **39.25%** | 2.209 s / 4.154 s | 0/10 |

## Scope and remaining validation

- All audio numbers above come from public FLEURS read speech on a single
  macOS Metal machine in a debug test build. They do not measure spontaneous
  conversation, regional accents, or live microphone acoustics.
- No fine-tuned Khmer checkpoint was trained or available locally during Phase
  4F. Use `scripts/khmer_validation.py --native` with consented, independently
  reviewed speaker recordings to compare future fine-tuned checkpoints against
  the current `soor-khmer.gguf` baseline on the same `holdout` split.
