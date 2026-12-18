# SOOR conversational Khmer evaluation — Phase 4E

**Keep Clean up Khmer opt-in.** This run shows a tradeoff between latency
and accuracy. It does not establish a general accuracy improvement.

## Text behavior

On the [14 constructed examples](../tests/fixtures/soor-khmer-conversation.json),
spacing alone matched 8 references. Cleanup matched 14, including all eight
unchanged cases. Enabling formatting also matched 14. These are regression
examples with known expectations, independent of speech recognition.

## Matched audio

The [Phase 4C SOOR Khmer checkpoint](soor-validation-results.md) ran on the
same 10 FLEURS development recordings and 10 simulated 15 dB noise copies
in the same order, locally on macOS with Metal. Each condition contains
146.16 seconds and 1,233 normalized reference characters. The control ran
before the change. The final build used `--conversation`. Both kept retry,
enhancement, extra business hints and personal vocabulary off. Use
[the validation runner](soor-validation.md) with `noise-check.json` to repeat.

| Condition | Raw CER | Final CER | Median decode | p95 decode | Decode failures |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original, control | 30.90% | — | 2.717 s | 7.145 s | 0/10 |
| Original, conversation | 31.87% | 31.95% | 2.137 s | 6.422 s | 0/10 |
| Noise, control | 48.09% | — | 2.550 s | 6.857 s | 0/10 |
| Noise, conversation | 43.23% | 43.31% | 2.056 s | 7.425 s | 0/10 |

The control measures raw recognition only. Local text cleanup added one
normalized character error in each condition. The p95 is the maximum in
a group of ten. Times measure whole-clip decoding in a debug test build.
Repeated decodes vary. These are paired read-speech samples, with unknown
regional accents. They cannot measure spontaneous dialogue, regional
accuracy or hotkey-to-paste delay.

## Personal vocabulary check

Three of the original clips contained both Khmer and Latin letters. They
total 57.48 seconds and 385 reference characters. Their raw CER was 35.06%
without personal terms. A separate test supplied two example terms, Sokha
and SOOR, to check CSV handling. These were chosen independently of the
references. One incomplete Unicode result counted as deletions, producing
49.87% CER with retry off.

With the same CSV and `--retry`, all three clips decoded and raw CER was
32.99%. The report counts failures, so it cannot tell whether a retry was
needed on this run. Three clips cannot establish a personalization benefit.
Use consented conversational recordings from independent speakers with
their own reviewed terms before changing any default.
