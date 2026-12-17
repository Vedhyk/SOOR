# សូរ · SOOR

**Built for Khmer** · v1.0.0

ចុច Option ឱ្យជាប់ រួចនិយាយជាភាសាខ្មែរ។ លែងគ្រាប់ចុច ដើម្បីបញ្ចូលអត្ថបទនៅត្រង់ទស្សន៍ទ្រនិច។

SOOR turns speech into text at the cursor. It starts in Khmer and keeps one multilingual Whisper model ready for both languages.

| Language | macOS | Windows and Linux |
| --- | --- | --- |
| ខ្មែរ | Option | Left Alt |
| English | Option + Command | Left Alt + Ctrl |

Hold the shortcut while speaking and release it to paste. For hands-free dictation, double-tap Option or Alt, speak, then tap again to paste. Choose **Hold or double-tap** in Shortcut mode to restore this behavior on an existing profile. In Tap mode, tap the same shortcut to start and stop. Press the two English modifiers together or press Command or Ctrl first. Option and Alt have a 90 ms grace period. On Wayland the compositor controls the shortcuts it grants and may require a regular key.

## SOOR Signature

នៅលើ macOS បើក **ការកំណត់ → ទូទៅ → SOOR Signature**។ បើមានសំណើ សូមចូលគណនី Google ឬពិនិត្យសិទ្ធិចូលប្រើថតឯកសារ `SOOR/Antigravity`។

ចុច Option ឱ្យជាប់ ឬចុចពីរដងដើម្បីថតដោយមិនបាច់ចុចជាប់។ រង់ចាំរូបពពកនៅក្បែរពាក្យ «ខ្មែរ» មុនពេលនិយាយ។ ពេលបញ្ឈប់ការថត សូរ នឹងបញ្ចូលអត្ថបទដោយស្វ័យប្រវត្តិ។ សំឡេងត្រូវបានផ្ញើទៅហ្គូហ្គលពេលកំពុងថត ទោះបីអ្នកមិនទាន់ផ្ញើសារក៏ដោយ។

On macOS, install the official Antigravity CLI. Enable **General → Speech engine → SOOR Signature**. If prompted, choose **Sign in** or **Review access** for the dedicated `SOOR/Antigravity` folder. Close the setup window when a blank prompt appears. The switch is off by default.

Hold Option or double-tap to lock. Speak when recording begins. The cloud beside ខ្មែរ shows when Google starts listening. If SOOR detects speech before then, it uses the complete local recording for that utterance. Release Option or tap again when locked. SOOR uses the CLI’s F5 and external editor shortcuts, never submits a prompt and pastes through the usual output pipeline. Each capture uses a fresh draft. While the CLI warms up, on errors, or after 3.5 seconds without a draft, SOOR uses its local recording. Option–Command stays local. The CLI uses its own microphone input, which may differ from SOOR’s selected device.

Google processes audio during dictation and controls availability, quotas and charges. No separate API key is required. This experimental integration depends on the CLI’s interactive status text. Keep a local model installed.

## SOOR Voice Enhancement

បើក **ការកំណត់ → មុខងារសាកល្បង → បង្កើនភាពច្បាស់នៃសំឡេង** ដើម្បីកាត់បន្ថយសំឡេងរំខាន ពេលបម្លែងសម្ដីជាអក្សរលើម៉ាស៊ីន។

Enable **Settings → Labs → Dictation → SOOR Voice Enhancement** to reduce steady noise and low rumble after recording. The switch defaults to off. Both shortcuts use it for local recognition, including local fallback. It leaves the original recording and cloud microphone input unchanged. Filtering uses the full clip, so long recordings may take longer to transcribe after release.

## Run on macOS

Build with Rust, CMake, Python 3.11 or later, and the Apple developer tools. The local build script targets macOS 15 or later. It uses the installed SDK and ad hoc signing. With SDK 15.5 the Apple Speech and Apple Translation integrations are unavailable. Local Whisper works independently.

```sh
scripts/soor-local-app.sh
python3 -m venv .venv
.venv/bin/python -m pip install torch transformers numpy safetensors huggingface_hub gguf==0.19.0
.venv/bin/python scripts/prepare-khmer.py --install target/app/SOOR.app/Contents/MacOS/soor
open target/app/SOOR.app
```

The app and speech model are separate. Run the model preparation step once per profile. It downloads the pinned [Whisper Small Khmer v2](https://huggingface.co/seanghay/whisper-small-khmer-v2) checkpoint, verifies SHA-256, restores the multilingual prompt metadata and produces an FP16 GGUF of about 466 MiB. The runtime also uses a small voice activity detector. Setup needs a connection for missing files. After setup the dictation path works offline.

A fresh profile prefers the imported **SOOR Khmer** model. Without that import, setup offers the catalog's multilingual Whisper model. An existing profile keeps its choice. To enable both shortcuts, select SOOR Khmer and ខ្មែរ in General. The separate interface language setting switches between Khmer and English. Some advanced tools use English labels.

Grant Microphone and Accessibility access when macOS asks. Open a text field and try both shortcuts. The gold recording indicator shows ខ្មែរ or EN. A local build has no release update feed. The app is not notarized.

For a file-only check that does not paste or save to History, run the following from this checkout.

```sh
SOOR=target/app/SOOR.app/Contents/MacOS/soor
"$SOOR" transcribe example-km.wav --language km
"$SOOR" transcribe example-en.wav --language en
```

Linux has a source installer at `scripts/install-linux.sh`. Windows builds use `scripts/build-windows.sh` and `scripts/build-windows-installer.ps1`. Pass the platform's built soor executable to the same model preparation script.

## Khmer and English in one dictation

Use Option or Alt for mixed speech. In Vocabulary, add the spellings you want to see, such as **Where**, **Slack** and **SOOR**. For a recurring mishearing, add **វែរ** under **Sounds like** for **Where**. Use aliases only for unambiguous phrases. The English shortcut continues to use the warm model with the English token.

For local Khmer dictation, Whisper gets a short Khmer example containing the English spellings **computer**, **microphone**, **meeting**, and **team**. Saved vocabulary takes priority. SOOR skips the example if it would exceed the prompt budget. The example guides decoding without replacing words in the transcript.

With multilingual Whisper, SOOR uses a bundled 25.5 MiB VoxLingua107 detector to choose between Khmer and English for each speech window. The detector runs locally and the English shortcut bypasses it. When two overlapping windows both have borderline English scores, SOOR checks the audio they share before switching. Uncertain windows default to Khmer. A brief pause between languages helps separate the windows. Recognition quality depends on the model. A short English word inside Khmer speech can still be transliterated.

Normal Khmer dictation inserts spaces at Khmer–Latin and Khmer–ASCII digit boundaries after mode processing. Paste, Paste Last and the final History entry share this text. Raw dictation and the original History transcript stay unchanged.

## Speech engine and privacy

Both switches under **General → Speech engine** start off. They work independently.

- **Cloud bilingual speech** sends Khmer shortcut audio to ElevenLabs Scribe for automatic language recognition. Paste your ElevenLabs key or set `ELEVENLABS_API_KEY`. Missing credentials or a failed request use the local model. Keep it installed.
- **Smart Bilingual Cleanup** sends the spaced transcript to an OpenAI-compatible chat completions server. Start a local server and enter its model name and base URL. The defaults are `qwen3:4b` and `http://127.0.0.1:11434/v1`. SOOR does not install a cleanup model. Enable **Cloud API** only to send text to your HTTPS provider. Enter its base URL and model, then choose **Paste key**. A failed request, empty reply, or timeout keeps the spaced transcript. The default deadline is 2500 ms.

Keys are stored separately from settings in the app support directory under `private/`. These are local files with owner-only permissions on Unix and inherited user-profile permissions on Windows. They are unencrypted. Cleanup keys are bound to the saved endpoint. Copying a key can leave it in clipboard history. The app keeps dictation history locally for seven days by default.

## Implementation

- Audio and shortcut ownership live in `src/dictation.rs`, `src/recognition.rs`, `src/windows/input.rs` and `src/linux/input/`. The HUD reads the accepted language. The job keeps its own hint so the next press cannot change queued speech.
- `src/transcription/models.rs` and `custom_models.rs` provide the model catalog and import checks. The inference worker sets the language per run. There is no second resident weight set. Longer holds can reuse completed pause chunks. Local Whisper dictation tries to keep Khmer spans of up to twelve seconds together. For longer spans or incomplete decodes, it splits near quiet points at most seven seconds apart to limit token truncation. Results are finalized on release.
- `src/rune_hud.wgsl` draws the five towers and badge. `src/desktop/i18n/khmer.rs` contains the Khmer copy. Fonts and their OFL notices are in `resources/fonts/`.
- `scripts/check khmer` selects the desktop regression tests. An additional opt-in test, `khmer_english_khmer_on_one_warm_session`, takes SOOR_KM_WAV and SOOR_EN_WAV paths and requires an installed model. The optional `mixed_language_corpus` test reads a JSON array of `[WAV path, expected phrase]` pairs from the file named by `SOOR_EVAL_MANIFEST`. It checks the phrases after decoding and never supplies them as hints. Set `SOOR_SHOW_TRANSCRIPTS=1` only for a private comparison.

Forked from [anomalyco/hex](https://github.com/anomalyco/hex/tree/2bf034f55949a34fa89797bdc426e202c4948dcd). The original MIT license and third-party notices remain in this repository. Older technical documentation and internal environment variables retain upstream names.
