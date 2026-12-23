# Gemini dictation on SOOR mobile

## Decision

The deployed SOOR transcription endpoint returned useful Khmer and mixed-language text without a desktop CLI. It used gemini-3.5-flash-lite. This is evidence for the backend only. No physical phone, Gemini app draft extraction or personal account quota was tested. The separate Live experiment below used a supplied API key.

[Gemini Android help](https://support.google.com/gemini/answer/14554984?hl=en-se) describes stopping the microphone separately from sending a prompt. It does not establish that audio stays on the phone or grant a keyboard access to the unsent draft.

## Live smoke test, 2026-12-21

The source checkout was 6e92b7e. The deployed revision was not independently identified. Only synthetic speech and digital silence were sent. No microphone, production account credentials or user dictation were used. Timings are whole HTTP requests after capture, measured with curl, excluding synthesis. All eight responses were HTTP 200 and identified gemini-3.5-flash-lite.

| Input | Language hint | Provider requested | Seconds | Observation |
| --- | --- | --- | ---: | --- |
| English | en | gemini | 2.255 | Nine became 9:00 |
| Khmer | km | gemini | 2.110 | Correct city and time, numeral normalized |
| Mixed | km-en | gemini | 2.454 | Both clauses preserved |
| Mixed | km | gemini | 2.577 | Both clauses preserved, less punctuation |
| Mixed | km-en | omitted like mobile | 2.121 | Both clauses preserved |
| Silence | km | gemini | 2.508 | បាន |
| Same silence | km | gemini | 1.868 | បាទ |
| Same silence | km | gemini | 1.213 | មិន បាច់ |

The English control was “The meeting starts at nine tomorrow morning.” The Khmer clip was synthesized from “សួស្តីបង ថ្ងៃស្អែកយើងជួបគ្នានៅភ្នំពេញ ម៉ោងប្រាំបួនព្រឹក។” and lasted 5.496 seconds. The mixed clip appended a separate English voice saying “Please check the GitHub project before the meeting.” It lasted 8.176 seconds. This is a language transition between synthetic speakers. It does not establish accuracy for spontaneous switching within a sentence.

Mobile-shaped response

> សួស្តីបង ថ្ងៃស្អែក យើងជួបគ្នា នៅភ្នំពេញ ម៉ោង ៩ ព្រឹក។ Please check the GitHub project before the meeting.

## Reproduction and safeguards

Encode each fixture as 16 kHz mono signed 16-bit PCM WAV. POST JSON with audioBase64 containing the full WAV, mimeType set to audio/wav and lang set as above to the configured SOOR /v1/transcribe route. For provider isolation add provider set to gemini. Inspect the response model and text even on HTTP 200. Only use non-sensitive, consented samples. No audio is included here.

The silence WAV had 32,000 zero samples. Checking for any nonzero decoded sample before upload correctly rejected it and retained all three distinct speech fixtures in a local experiment. Checking the whole WAV byte array would count the header. This guard is not deployed and cannot reject background noise. Before automatic insertion, test voice activity detection against room noise, breath, short Khmer replies and quiet speakers. Avoid blocking valid words based on a transcript blacklist.

The checkout's site/agy-relay-worker.ts calls transcribeWithGemini with a server key. The mobile request did not need an invite or Google login in this test. Verify authentication and spending controls before expanding access. Google sign-in for pairing does not demonstrate a personal Gemini API allowance.

## Dedicated model options

[Transcribe 1](https://aistudio.google.com/docs/models/gemini-transcribe-1) supports recorded Khmer (km-KH). [Transcribe Live 1](https://aistudio.google.com/docs/models/gemini-transcribe-live-1) lists Khmer and streaming PCM at 16 kHz with interim and final text. Both list free-tier data use for product improvement. [Project quotas](https://aistudio.google.com/docs/rate-limits) apply. The Live free tier lists 50,000 tokens per minute and no specified daily request cap. This is not an unlimited service guarantee.

Use the same consented native-speaker recordings for Flash-Lite, Transcribe 1, Live and offline ASR. Measure normalized Khmer character error rate, English proper-name retention, false insertions on silence, and p50/p95 stop-to-final delay. Separate time-to-first-text from final latency. Keep drafts editable until confirmed. The prerecorded Transcribe model remains untested.

## Direct Gemini Transcribe Live 1 experiment

The [Live API](https://aistudio.google.com/docs/live-api/live-transcribe) rejected unauthenticated setup with 1008. Authenticated sessions used the same synthetic WAV fixtures decoded to mono 16 kHz signed little-endian PCM, paced in 100 ms chunks. No microphone or personal speech was used. Times below exclude connection setup. First text is measured from the start of streaming. Final delay is measured from the nominal end of the audio.

| Mode and input | First text | Final delay | Observed behavior |
| --- | ---: | ---: | --- |
| Manual VERBATIM, km-KH, Khmer | 911 ms | 172 ms | Lao ຢູ່ replaced Khmer នៅ |
| Manual VERBATIM, automatic language, mixed | 1,123 ms | 195 ms | English clause only |
| Manual VERBATIM, km-KH and en-US, mixed | — | — | Both clauses in preview, only English finalized. No turnComplete within 10 s |
| Automatic VAD VERBATIM, km-KH and en-US, mixed | — | 642 ms | Only English finalized during a 2 s post-stream observation |
| Automatic VAD VERBATIM, km-KH and en-US, Khmer | — | 118 ms | Same Lao substitution |
| Manual SMART, km-KH and en-US, mixed | 949 ms | 496 ms | Both clauses retained with the Lao substitution |

For digital silence, manual VERBATIM timed out after 10 seconds. Automatic VAD VERBATIM emitted no final text within the 2-second observation window. Manual SMART generated a request for previous text to edit. Treat silence and missing finalization separately. SMART with a Khmer-only hint on mixed speech and both custom vocabulary trials encountered 1011 high demand. No vocabulary effect can be inferred.

These are individual observations. A timeout is not a successful empty transcript. Test native speakers, short pauses and proper names before rollout. Reject digital silence before upload, use voice detection for ambient noise, and require review when the final drops a language present in the preview. Do not blindly append previews to finals or replace Lao words globally.

## SMART with local speech detection and Khmer correction

This isolated experiment used Silero VAD 6.3 via ONNX Runtime 1.32 on a desktop. Feed 512 samples at 16 kHz per frame with 64 samples of left context and recurrent state reset between files. Admit a recording after three consecutive frames scoring at least 0.5. Test the buffered WAV before opening a connection, then replay the entire accepted recording at real-time speed. For a streaming implementation, buffer the onset so the first syllable survives. This test did not measure microphone-to-screen latency or continuous endpoint detection.

The detector admitted all seven synthetic speech clips and rejected silence, white noise, 60 Hz hum and a short impulse before upload. A separate stress test added five seeded white noise realizations at each of 15, 5, 0 and −5 dB SNR to three synthetic Khmer recordings. All 60 triggered detection and none of 20 noise-only controls did. These correlated trials measure detection only. They do not establish transcription accuracy in actual rooms.

SMART used manual activity boundaries with km-KH and en-US. The local rule replaced exactly ຢູ່ with នៅ only between Khmer characters, allowing whitespace. It passed five constructed tests including unchanged Lao and English controls. The rule targets the previously observed error and can still corrupt an intentional Lao insertion between Khmer words.

| First attempt | Speech detected at | First text | Delay after audio | Result |
| --- | ---: | ---: | ---: | --- |
| Mixed | 352 ms | 1551 ms | 477 ms | Both clauses preserved, Lao token corrected |
| Khmer | 352 ms | 1166 ms | 105 ms | Correct without replacement |
| បាទ | 192 ms | 644 ms | 338 ms | Correct short reply |
| New Siem Reap sentence | 224 ms | 723 ms | 206 ms | Both sentences correct |
| Khmer with 15 dB noise | 352 ms | 957 ms | 214 ms | Lao token corrected |
| Khmer at 5% amplitude | 352 ms | — | — | Google 1011 high demand |

First text and final delay are relative to the start and end of replay, excluding local screening and connection setup. The earlier silence hallucination was prevented by withholding the silent sample entirely.

The quiet retry succeeded (929 ms first text, 272 ms final delay). A mixed replay also succeeded (911 ms, 530 ms). Both needed the same Lao correction. English alone preserved the sentence with nine formatted as 9 (612 ms, 381 ms). Overall 8 of 9 Live attempts returned text, covering all 7 distinct speech fixtures. Four of the 8 responses needed the targeted replacement, all derived from the same Phnom Penh utterance. Median post-audio delay was 305 ms among the 8 successes. No changes to app or server behavior were deployed.
