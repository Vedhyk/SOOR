# SOOR Khmer evaluation — Phase 4C

Keep SOOR Khmer as the local default. The tested Whisper Large V3 Turbo
Q8_0 checkpoint produced too many unusable decodes in the current pipeline
to recommend as a replacement. This comparison covers the exact local files
and build below. It cannot establish how other conversions or engines perform.

## Read speech

The [validation protocol](soor-validation.md) selected 100 recordings from
Google FLEURS Khmer development data, with 80 distinct reference texts,
1,386.54 seconds of audio and 12,732 normalized reference characters.
Both models ran sequentially on macOS with Metal in a debug test build.
Extra business hints and voice enhancement were off for this comparison.
The timing is for decoding a complete clip. It does not measure time from
hotkey release to paste. No model training or checkpoint changes were made.

| Metric | SOOR Khmer | Whisper Large V3 Turbo Q8_0 |
| --- | ---: | ---: |
| Normalized character error rate | 33.05% | 101.72% |
| Character edits | 4,208 | 12,951 |
| Failed or oversized decodes | 0 / 100 | 71 / 100 |
| Median decode time | 3.71 s | 8.68 s |
| p95 decode time | 7.53 s | 17.10 s |
| Decode time / audio duration | 0.270 | 0.664 |
| Model load time | 208 ms | 387 ms |
| Peak process RSS | 335.6 MiB | 324.5 MiB |

CER can exceed 100% because the metric includes insertions. The runner
scored failed decodes as empty strings. Neither checkpoint produced an
exact match on a complete original clip. Peak RSS excludes some Metal memory
and should not be used as an estimate of total model memory.

The additional ten noisy copies yielded 47.85% CER for SOOR Khmer and
96.59% for Turbo. Five noisy Turbo clips failed. These are a subset of
the read recordings with simulated noise. They do not identify regional
accent effects or performance in real offices. FLEURS development data
may overlap training data. Reserve new speakers for holdout evaluation.

### Checkpoint SHA-256

- SOOR Khmer — `fe3f73dbda309e3d65d70942a4f50fbe607e2c6efce2e11493bb92022b0443d1`
- Whisper Large V3 Turbo Q8_0 — `d5e65f2b0828802ae2c231673d31982cebe3a778c95d9494a9f3efee6bd17448`

## Matched noise and recovery checks

The main comparison above predates the recovery change. For a smaller
comparison, the first ten originals and their noisy copies each provided
146.16 seconds and 1,233 reference characters. Hints stayed off. Each cell
shows normalized CER and the number of failed decodes out of ten.

| SOOR Khmer configuration | Original | Simulated noise at 15 dB |
| --- | ---: | ---: |
| Control replay | 31.22%, 0 | 53.28%, 1 |
| Voice enhancement only | 37.55%, 1 | 48.66%, 0 |
| Retry only, final build | 32.20%, 0 | 47.20%, 0 |

Results varied between runs. The same noisy control scored 47.85% during
the main comparison and an earlier retry experiment scored 42.34%.
These small differences cannot establish a reliable accuracy gain.
The benchmark control disables enhancement independently of the app setting.

On the first five original clips, Turbo returned incomplete Unicode in four
cases. With split recovery enabled, three failed. CER went from 100% to
96.66% and median decoding time rose from 12.45 to 17.40 seconds.
Recovery stays opt-in through Clean up Khmer. Repeat the comparison on
speaker-separated conversational recordings before changing defaults.
