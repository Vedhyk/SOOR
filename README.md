# សូរ · SOOR

![SOOR banner](docs/images/banner.png)

**Built for Khmer.** SOOR turns speech into text at the cursor. It focuses on Khmer and English dictation with local speech models, optional hosted engines, per-app output processing, local history, meeting transcripts, annotated screen captures, and a scriptable CLI.

ចុច Option ឱ្យជាប់ រួចនិយាយជាភាសាខ្មែរ។ លែងគ្រាប់ចុច ដើម្បីបញ្ចូលអត្ថបទនៅត្រង់ទស្សន៍ទ្រនិច។

| | |
| --- | --- |
| Version | 1.0.0 |
| Desktop | macOS (Apple Silicon), Windows (x64, ARM64), Linux (x64, ARM64) |
| Mobile | iOS (internal TestFlight), Android |
| License | MIT |

**Jump to:** [Screenshots](#screenshots) · [Shortcuts](#shortcuts) · [Features](#features) · [Plans and licensing](#plans-and-licensing) · [Install and build](#install-and-build) · [Repository map](#repository-map) · [Paths and privacy](#paths-and-privacy) · [Command line](#command-line) · [Development](#development) · [Community](#community-and-contributing) · [Documentation](#documentation)

## Screenshots

Desktop settings and feature panes, in English and Khmer:

| General (English) | General (Khmer) |
| :---: | :---: |
| <img src="docs/images/desktop-general-en.png" width="420" alt="SOOR General settings in English"> | <img src="docs/images/desktop-general-km.png" width="420" alt="SOOR General settings in Khmer"> |
| Speech engine, shortcuts, and shortcut behavior. | The same pane with the Khmer interface. |

| Onboarding (Khmer) | History |
| :---: | :---: |
| <img src="docs/images/desktop-onboarding-km.png" width="420" alt="SOOR first-run onboarding in Khmer"> | <img src="docs/images/desktop-history.png" width="420" alt="SOOR History pane"> |
| First-run permissions and setup. | Search retained dictations. |

| Vocabulary | Annotate |
| :---: | :---: |
| <img src="docs/images/desktop-vocabulary.png" width="420" alt="SOOR Vocabulary settings"> | <img src="docs/images/desktop-annotate.png" width="420" alt="SOOR Annotate pane"> |
| Saved terms and "Sounds like" spellings. | Screen capture review and handoff. |

| Voice Filter | Labs |
| :---: | :---: |
| <img src="docs/images/desktop-voice-filter.png" width="420" alt="SOOR Voice Filter pane"> | <img src="docs/images/desktop-labs.png" width="420" alt="SOOR Labs settings"> |
| SOOR Microphone driver and voice effects (dev-build lab). | Optional features, off unless enabled. |

Mobile apps:

| iOS | Android |
| :---: | :---: |
| <img src="docs/images/mobile-ios-en.png" width="240" alt="SOOR for iOS home screen in English"> | <img src="docs/images/mobile-android-km.png" width="240" alt="SOOR for Android home screen in Khmer"> |
| iOS home. | Android home (Khmer). |

## Shortcuts

| Action | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Khmer dictation | `Option` | `Left Alt` | `Alt + Space` (`Ctrl + Alt + Space` on GNOME and KDE Plasma where `Alt + Space` is reserved) |
| English dictation | `Option + Command` | `Left Alt + Ctrl` | `Ctrl + Alt` |
| Paste last dictation | `Option + Shift + V` | `Ctrl + Alt + V` | `Ctrl + Alt + V` |
| Annotate capture | `Option + Shift + S` | `F9` | `F9` |
| Cancel recording | `Esc` | `Esc` | `Esc` |

Hold the Khmer shortcut while speaking and release to transcribe and paste. Double-tap it to lock hands-free recording, then tap again to finish. In General, **Shortcut mode** chooses between **Hold or double-tap**, **Hold**, **Tap** (tap to start, tap again to paste), and **Double-tap**.

The English shortcut runs the English path and stays local on macOS even when SOOR Signature is selected. Press `Command` or `Ctrl` before the dictation key, or press both modifiers together.

Shortcuts are editable in General or with `soor settings set dictation_hotkey ...`. On Wayland the desktop's compositor or GlobalShortcuts portal grants shortcuts and may require a regular key; Settings lists what was granted. On Windows the default is the left Alt key only, because AltGr arrives as Left Ctrl plus Right Alt.

## Features

### Bilingual dictation

SOOR keeps one multilingual model warm for Khmer and English. The Khmer shortcut dictates in Khmer, the English shortcut in English, and mixed speech can be dictated with either path depending on the model.

- **SOOR Khmer** is built by `scripts/prepare-khmer.py`: it downloads the pinned `Thareah/Tha-ASR` fine-tune over `openai/whisper-small`, restores the multilingual prompt metadata from the pinned base model, verifies SHA-256 digests, converts to an FP16 GGUF (about 466 MiB), and imports it as **SOOR Khmer**.
- Local Khmer dictation appends a short Khmer example prompt containing the English spellings **computer**, **microphone**, **meeting**, and **team**. Saved vocabulary takes priority, and the example is skipped if it would exceed the prompt budget.
- A bundled 25.5 MiB VoxLingua107 voice-activity/language detector chooses Khmer or English per speech window for multilingual Whisper. The English shortcut bypasses it; uncertain windows default to Khmer; two overlapping borderline windows check their shared audio before switching. A brief pause between languages helps separate windows.
- Normal Khmer dictation inserts spaces at Khmer–Latin and Khmer–ASCII digit boundaries after mode processing. Paste, Paste Last, and the final History entry share that text; raw dictation and the original History transcript stay unchanged.
- One `TranscriptionEngine` thread owns the loaded dictation model. Meetings, Annotate captures, and live `/streams` requests yield to dictation and never load a second copy of the weights.

### Speech models

Model definitions live in `src/transcription/`. Run `soor model list` for the current catalog, languages, size, and installed state.

| Source | Models |
| --- | --- |
| Imported Khmer model | **SOOR Khmer**, imported from `scripts/prepare-khmer.py` |
| Built-in catalog | Parakeet Unified English, Parakeet v2 and v3, Whisper large-v3-turbo, Qwen3-ASR 0.6B and 1.7B, Cohere Transcribe and Cohere Transcribe 2, Granite Speech 5, Nemotron 3.5 ASR, Apple Speech, and others |
| Custom | Any compatible GGUF through `soor model import <path> [--name <name>]`; checked, copied into the models folder, and given a `custom-...` id |
| Downloads | Through the model picker or `soor model install [id]`; files are pinned and verified by SHA-256 |

`HF_ENDPOINT` may name an HTTPS Hugging Face mirror for model and detector downloads. Every file is still verified against its pinned digest. Model repair, removal, switching, language selection, and device selection are available from the picker and the CLI.

### Cleanup and speech options

Settings that shape recognition and cleanup, and where to find them:

| Feature | Location | Behavior |
| --- | --- | --- |
| Vocabulary | Settings → Vocabulary; `soor vocabulary` | Saved spellings and **Sounds like** aliases. Example: add `Where` with the alias `វែរ`. Aliases are best limited to unambiguous phrases. |
| Learn from corrections | General (macOS, on by default) | Learns isolated edits from pasted fields and saves a matching spelling into Vocabulary after a repeated correction. Watches one field after paste for up to five minutes; copy-only output does not trigger it. |
| Khmer speech formatting | Labs → Output (`labs.khmer_formatting`, off) | Local pass for spoken Khmer numbers, currency, percentages, times, and Gregorian dates, e.g. `ប្រាំ ពាន់ រៀល` → `5000 ៛`, `ដប់ពីរដុល្លារហាសិបសេន` → `$12.50`, `ដប់ប្រាំ ភាគរយ` → `15%`. Also contributes business and technical terms to the prompt. Review amounts and dates before sending. |
| Clean up Khmer | Labs → Output (`labs.khmer_cleanup`, off) | Local Khmer pass: punctuation spacing, a final `។`, conversational fillers such as `អឺ`, and preferred vocabulary spellings. English bypasses it. No network requests. |
| SOOR Voice Enhancement | Labs → Dictation (on by default) | Reduces steady noise and low rumble after recording for local dictation and local fallback. Uses the full clip; leaves the original recording and cloud microphone input unchanged. |
| Smart Bilingual Cleanup | General (off by default) | Sends the transcript to an OpenAI-compatible chat-completions server. Local default: `http://127.0.0.1:11434/v1`, model `qwen3:4b`, timeout 2500 ms (range 1–10000 ms). Turn on **Cloud API** only to use your own HTTPS provider, base URL, model, and key. A failed request, empty reply, or timeout keeps the spaced transcript. SOOR does not install a cleanup model. |
| Cloud bilingual speech | General (off by default) | Sends Khmer shortcut audio to ElevenLabs Scribe for automatic language recognition. Use the Settings key or `ELEVENLABS_API_KEY`. Missing credentials or a failed request fall back to the local model; keep one installed. |
| SOOR Signature | General → Khmer speech engine → SOOR Signature (macOS) | Google-backed streaming speech engine. Choose **Sign in** to connect a Google account. While recording, audio streams to Google and the cloud appears beside the language once Google starts listening; if speech is detected before then, or on errors, SOOR uses the complete local recording. Each capture uses a fresh session, and text goes through the normal output pipeline. `Option + Command` stays local. Google controls availability, quotas, and charges; no separate API key is needed. Keep a local model installed. Choose **Offline** in the picker or turn on Cloud bilingual speech to leave SOOR Signature. |
| Voice Filter | Labs → Dictation (`voice-filter`, Dev audience, macOS and Linux) | Installs the SOOR Microphone virtual input driver, with **Clear voice** noise suppression and live call/dictation effects. See [Voice Filter](#voice-filter). |

API keys are kept apart from settings in the support folder's `private/` directory, with owner-only permissions on Unix and inherited profile permissions on Windows. They are stored unencrypted. Cleanup keys are bound to the saved endpoint. Copying a key can leave it in clipboard history.

### Output, Modes, and transformations

Output settings choose what happens between recognition and paste: built-in corrections and replacements, optional OpenCode rewriting, and transformations selected in the Output pane or a Mode.

- **Modes** apply a Global mode or a custom mode chosen by the frontmost application. Each mode carries corrections, optional OpenCode rewriting, and built-in or user transformations. The pane is `src/rune_ui/modes.rs`; settings live under `dictation_processing.default_mode` and `dictation_processing.modes`.
- **OpenCode rewriting** connects only to an already running OpenCode HTTP service registered on the machine. SOOR never starts, probes for, or searches for an OpenCode binary. See [docs/opencode-compatibility.md](docs/opencode-compatibility.md).
- **User transformations** live in `~/.config/soor/soor.config.ts` (or `soor.config.js`; keep one file):

```ts
import { defineSoorConfig } from "@soor/commands"

export default defineSoorConfig({
  transformations: {
    "trim-whitespace": {
      name: "Trim whitespace",
      description: "Remove leading and trailing whitespace",
      timeout: 1000,
      transform: (text) => text.trim(),
    },
  },
})
```

`soor commands init` creates the config folder with `soor.d.ts`, `tsconfig.json`, and `AGENTS.md`. `soor commands check` validates the file, and `npx -y -p typescript tsc` typechecks it. SOOR runs configs in QuickJS (ES2023 modules) and reloads roughly a third of a second after a file in the folder changes; a config that fails to load keeps the previous one. Imports are limited to `@soor/commands`, `node:child_process`, `node:util`, and relative files. There are no npm packages, filesystem, or environment access, and the config gets 64 MiB of memory. `fetch` and child processes require approval for the exact config content hash, which the Output pane shows. A transform receives `(text, context)` with optional foreground app, browser host/URL, window title, and source, runs only when selected, and returns a string or a promise. See [site/public/docs/transforms.md](site/public/docs/transforms.md).

### History

History stores dictated text locally. Default retention is seven days, capped at 10,000 entries or 16 MiB. The pane supports search, app filters, and per-entry actions; Labs › History stats adds the stats views. Audio is not saved by default. `soor history --since 7d --json` and `soor history stats` read the store without launching SOOR; `soor history clear --yes` deletes every retained dictation. Details: [docs/transcript-cli.md](docs/transcript-cli.md).

### Meetings

Meetings is off until enabled in Settings or with `soor settings set meetings.enabled on`. Once on, SOOR records a call's audio and transcript, shows recorded meetings by day, and provides search, speaker turns, chapters, notes, summaries, rename, copy, and delete. Expired meetings and explicit deletes move folders to the Trash; exported Markdown is never touched. Optional settings cover when recording starts, what happens after a meeting, export paths, and audio retention. Read-only CLI access:

```sh
soor meetings list --since 7d --json
soor meetings show latest --md
soor meetings show latest --srt > call.srt
soor meetings chapters latest --json
soor meetings search 'release schedule'
```

The calendar integration, live chapters, meeting tags, MCP server (`soor mcp`), and speaker features are documented in [docs/cli.md](docs/cli.md), [docs/transcript-cli.md](docs/transcript-cli.md), and [docs/README.md](docs/README.md).

### Annotate

Annotate is on by default (`capture.enabled`). Capture a screen, window, or area, draw on it while speaking, and let SOOR turn the session into a reviewable package: a manifest (`annotation.json`, written atomically last), a human-readable `summary.md`, keyframes, a contact sheet, and optional recording and audio files. Packages are directory folders (not ZIP archives), created under `<support>/annotations` with owner-only permissions on Unix. SOOR can route a finished capture and its context to an OpenCode session, and the pane offers a send, reveal, and review flow.

```sh
soor annotate start
soor annotate stop
soor annotate list --limit 10
soor annotate show <capture>
soor annotate send <capture> --to <session>
soor annotate route <capture>
```

The default shortcut is `Option + Shift + S` on macOS and `F9` on Windows and Linux. Annotate's documentation is linked from [docs/README.md](docs/README.md).

### Voice Filter

Voice Filter is a Labs feature for dev builds on macOS and Linux. It installs the **SOOR Microphone** virtual input driver so call apps can select it as their microphone. **Clear voice** cuts fan hum, hiss, and keyboard clicks. Dictation can carry live effects (muffled, muted, quiet, chipmunk, robot, walkie-talkie, underwater, far) with a preview button; your voice returns to normal between dictations. Effects change what callers hear during dictation, not your microphone's clean signal, and the pane also handles uninstalling the driver. Turn the lab off by uninstalling the driver in its pane.

### Labs

Labs holds optional features that are not on by default. The registry is `src/labs/feature.rs`, which records each feature's settings key, group, supported systems, audience, and default. There are more than 120 entries across Dictation, Output, Models, Shortcuts, History, Meetings, Annotate, and Advanced. Stable builds hide and never run Dev-audience labs.

```sh
soor labs                       # list features and state
soor labs on khmer-cleanup      # turn a lab on
soor labs off khmer-cleanup     # turn it off
soor labs link khmer-cleanup    # macOS: print the soor:// link to that Labs group
```

New experimental work belongs in Labs, off by default, until it is proven and graduated. See [AGENTS.md](AGENTS.md) for the repo rules.

## Plans and licensing

SOOR runs locally for free. Paid plans unlock hosted-assistant conveniences on top of local dictation.

| Plan | Includes |
| --- | --- |
| Free | Local Khmer and English dictation, typed Quick Actions, personal and imported skills, and the three default pinned skills (`formal-khmer`, `client-email`, `telegram-reply`) |
| Trial and Pro (`SOOR Pro · Monthly`, `SOOR Pro · Yearly`) | Voice commands in the macOS Selection Pill, app-aware cleanup, and five more bundled skills |
| `SOOR Lifetime` | Lifetime entitlement with the same Pro features |

SKILLs are plain Markdown in `~/.config/soor/skills/*.md` with frontmatter such as `name`, `description`, `effort`, and `pinned`. Expiry or downgrade leaves your Markdown files on disk; the menu and execution paths check entitlement before starting paid work. Keys are Ed25519-signed and verified offline. Settings offers ABA KHQR checkout (ABA PayWay) and license recovery on desktop. The complete protocol, plans, and rollout notes are in [docs/soor-checkout.md](docs/soor-checkout.md).

## Install and build

Ready-made community builds for macOS, Windows, Linux, and Android are listed in [docs/community-install.md](docs/community-install.md). iOS is distributed through internal TestFlight.

### macOS

Requirements: Rust, CMake, Python 3.11 or later, and the Apple developer tools. `scripts/soor-local-app.sh` builds `target/app/SOOR.app` with the installed SDK, ad-hoc signs it, and targets macOS 15 or later. With SDK 15.5 the Apple Speech and Apple Translation integrations are unavailable; local Whisper works independently.

```sh
scripts/soor-local-app.sh
python3 -m venv .venv
.venv/bin/python -m pip install torch transformers numpy safetensors huggingface_hub gguf==0.19.0
.venv/bin/python scripts/prepare-khmer.py --install target/app/SOOR.app/Contents/MacOS/soor
open target/app/SOOR.app
```

The model preparation step runs once per profile. It needs a network connection for missing files; afterwards dictation works offline. A fresh profile prefers the imported **SOOR Khmer** model. Without that import, onboarding offers the catalog's multilingual Whisper model, and an existing profile keeps its saved choice. Select **SOOR Khmer** and **Khmer** in General to use both shortcuts. Grant Microphone and Accessibility access when macOS asks, then click into a text field and try both shortcuts; the recording indicator shows `ខ្មែរ` or `EN`. A local build has no update feed and is not notarized.

To test a file without pasting or writing History:

```sh
target/app/SOOR.app/Contents/MacOS/soor transcribe sample-km.wav --language km
target/app/SOOR.app/Contents/MacOS/soor transcribe sample-en.wav --language en
```

### Windows

Requirements for source builds: 64-bit Windows 10 or 11 (x64 or ARM64), PowerShell, [winget], Visual Studio C++ Build Tools, CMake, and the stable MSVC Rust toolchain. x64 also needs the Vulkan SDK with `VULKAN_SDK` set. ARM64 builds with Visual Studio's `clang-cl` and Ninja:

```powershell
.\scripts\setup-windows.ps1          # installs missing tools through winget and rustup
.\scripts\build-windows.sh           # run from Git Bash
```

For ARM64, set `CC=clang-cl`, `CXX=clang-cl`, `CMAKE_GENERATOR=Ninja`, and `TRANSCRIBE_CMAKE_ARGS="-DGGML_NATIVE=OFF -DGGML_OPENMP=OFF"`. `scripts/build-windows-installer.ps1` builds the installer. Full requirements, CPU floor notes, and settings paths are in [docs/windows.md](docs/windows.md).

### Linux

`scripts/install-linux.sh` builds the release `soor` binary, installs it to `~/.local/bin/soor`, and writes a desktop entry. `scripts/install-linux.sh uninstall` removes a local build. Requirements:

- x86_64 with AVX2 (Intel Haswell, AMD Excavator, or newer) or ARM64. Older x86_64 chips can build from source with a lower baseline; see [docs/linux.md](docs/linux.md).
- X11 or compatible wlroots-based Wayland compositors such as Hyprland and Sway. Wayland uses layer-shell, `wl-copy`, and `wtype`/RemoteDesktop where available; GNOME and KDE Plasma shortcut portals are supported.
- ALSA (including PipeWire's ALSA compatibility) and a Vulkan driver for the window. CPU inference is available as a fallback; `vulkan-icd-loader` alone is not a driver.

Nix users can build from the flake (`x86_64-linux` and `aarch64-linux`):

```sh
nix build
nix run . -- app
nix develop
```

The flake includes the `soor` command, desktop launcher, and runtime libraries. See [docs/linux.md](docs/linux.md) and [docs/nix.md](docs/nix.md). On Linux and Windows, pass the built `soor` executable to `scripts/prepare-khmer.py --install <path-to-soor>` (or import the generated GGUF with `soor model import`).

### Mobile

- **iOS**: Swift app with a custom keyboard extension, Live Activity, and Control Center widgets. The Xcode project is generated from `ios/project.yml` with XcodeGen. Build, test, and release notes are in [ios/README.md](ios/README.md).
- **Android**: Kotlin input method and home app with on-device speech models. Build the debug APK with `./android/gradlew -p android :app:assembleDebug`. Architecture, privacy, and keyboard details are in [android/README.md](android/README.md).

### Website and SDK

- `site/` is the Vite/React site and Cloudflare Workers backend (Bun). See [site/README.md](site/README.md).
- `sdk/typescript/` is the TypeScript SDK workspace (`bun run check`, `bun run test`, `bun run build`). See [sdk/typescript/README.md](sdk/typescript/README.md).

## Repository map

Core Rust desktop and service code lives under `src/`:

| Area | Paths |
| --- | --- |
| Dictation capture | `src/dictation/`, `src/audio/`, `src/suppression/`, `src/recognition/`, `src/parakeet/`, `src/paste/` |
| Models and inference | `src/transcription/`, `src/transcription/engine/`, `src/transcription/pieces/` |
| Desktop UI | `src/rune_ui/`, `src/rune_hud/`, `src/rune_hud.wgsl`, `src/desktop/i18n/` |
| Platform hosts | `src/desktop/`, `src/macos_rune.rs`, `src/windows/`, `src/linux/` |
| History and meetings | `src/history/`, `src/meeting/`, `src/calendar.rs`, `src/calendar_menu.rs`, `src/microphone_activity/` |
| Annotate and screenshots | `src/capture_host/`, `src/screenshots/`, `src/screenshot_ocr.rs` |
| Output and scripts | `src/personal_commands/`, `src/skills.rs`, `src/quick_actions.rs`, `src/smart_cleanup.rs`, `src/translate.rs`, `src/voice_enhancement.rs` |
| Control and settings | `src/control/`, `src/local_api.rs`, `src/cli.rs`, `src/app_settings/`, `src/app_paths.rs`, `src/net/` |
| Licensing, Labs, updates | `src/license.rs`, `src/license/`, `src/labs/`, `src/updater/`, `src/feedback.rs` |
| Cloud and privacy helpers | `src/cloud.rs`, `src/api_key.rs`, `src/policy.rs`, `src/continuation.rs`, `src/shortcut_pause.rs` |

Other directories:

| Path | What is there |
| --- | --- |
| `crates/capture/`, `crates/capture-core/` | Annotate capture packages, capture model, audio, frames, and agent context |
| `crates/router/` | OpenCode session discovery, capture routing, rules, and delivery |
| `crates/console/` | Windows console launcher that forwards CLI arguments and output |
| `crates/hex-typing/` | Keyboard/typing helper crate |
| `native/` | macOS Objective-C shims for permission guidance and voice processing |
| `macos/` | Virtual microphone driver sources for SOOR Microphone |
| `app/` | App bundle metadata, icons, and plist templates |
| `ios/`, `android/` | Mobile apps for iPhone and Android |
| `site/` | Public website and Cloudflare Workers (relay, licensing, downloads, docs) |
| `sdk/` | TypeScript SDK and bundled native service package |
| `skills/` | Agent-facing skill guides for the SOOR CLI, Annotate, and personal commands |
| `tools/` | `soor-draft` (macOS companion) and `typing-lm` evaluation tooling |
| `resources/` | Fonts, sound assets, language detector model, tray and platform resources |
| `scripts/` | Build, packaging, model preparation, snapshot, and verification scripts |
| `tests/` | Keyboard layout tests, MCP tests, fixtures, and golden snapshots |
| `perf/` | Strobe benchmark harness and benchmark cases |
| `docs/` | User, build, and engineering documentation (`docs/README.md` is the index) |
| `packaging/` | macOS, Windows, Linux, Homebrew, AUR, and desktop service packaging |
| `nix/`, `flake.nix` | Nix package, checks, module, and Home Manager integration |
| `deploy/` | Android Termux, Oracle ARM, and Safari bridge deployment helpers |
| `.github/` | CI, release, deploy, and signing workflows |

## Paths and privacy

| What | Where |
| --- | --- |
| Settings | macOS `~/Library/Application Support/soor/settings.json`; Linux `~/.local/share/soor/settings.json`; Windows `%APPDATA%\soor\settings.json` |
| Models | `<support>/models`; on Windows `%LOCALAPPDATA%\soor\models` |
| Logs | `<support>/logs`; on Windows `%LOCALAPPDATA%\soor\logs` |
| Annotate captures | `<support>/annotations`; on Windows `%LOCALAPPDATA%\soor\annotations` |
| API keys | `<support>/private/`, owner-only; unencrypted |
| Transform config | `~/.config/soor/soor.config.ts` (or `soor.config.js`) |
| User skills | `~/.config/soor/skills/*.md` |
| History | Local store; 7-day default retention, 10,000 entries or 16 MiB caps |
| Meetings | Local Markdown, metadata, and optional recordings under the support folder; expiry and delete move them to the Trash |

Event logs (`live.ndjson`, `process.log`) are owner-only and trimmed under 10 MB. They never record dictated text, full URLs, or window titles. History is the only store of dictated text. Capture audio is not persisted by default; retention is explicit through Labs settings. SOOR derives user, model, log, and annotation directories through `src/app_paths.rs`, uses `src/net` for outbound HTTPS with OS certificate handling, and stores no keys in `settings.json`. On Windows, logs, models, and annotations live in the local app-data folder so roaming profiles do not copy them.

## Command line

The `soor` binary controls the running desktop app and reads transcript files directly. The full tree, exit codes, settings catalog, and wire protocol are in [docs/cli.md](docs/cli.md).

| Command | Purpose |
| --- | --- |
| `soor status --json` | Live state, selected model, and OS capabilities |
| `soor start` / `soor quit` / `soor restart` | Open, close, or restart the desktop app |
| `soor dictation start\|stop\|toggle\|cancel` | Drive recordings; `stop --print` writes the processed transcript to stdout instead of pasting |
| `soor transcribe <file> [--model id] [--language L]` | Print the transcript of an audio or video file |
| `soor settings list\|get\|set\|apply` | Read and change persisted settings; `list --json` includes choices |
| `soor model list\|install\|use\|switch\|import\|rename\|repair\|remove` | Manage catalog and imported models |
| `soor vocabulary list\|add\|remove` | Manage shared terms and "Sounds like" spellings |
| `soor history [--since 7d] [--search Q] [--json]` | Read retained dictations |
| `soor meetings list\|show\|chapters\|search\|tags` | Read and tag meeting transcripts |
| `soor annotate start\|stop\|list\|show\|send\|route` | Record and route Annotate captures |
| `soor labs [on\|off\|link] [feature]` | Inspect and toggle Labs features |
| `soor commands init\|check` | Create and validate the transforms config |
| `soor logs [--process] [-n N] [-f]` | Tail event or process logs |
| `soor mcp` | Start the read-only MCP server for history and meetings |

Read-only commands (`soor history`, `soor meetings list|show|chapters|search`, and `soor mcp`) read files without launching SOOR. `soor start` and `soor restart` launch it. `soor dictation start --print` locks a recording like a double-tap and returns the transcript when it ends; `soor dictation stop --print` stops and prints in one step.

## Development

Read [AGENTS.md](AGENTS.md) before changing code. It covers repo workflow, Labs gating, UI conventions, i18n, privacy boundaries, and platform parity rules. The most-used checks:

```sh
scripts/check                       # fmt, clippy, code shape, Nix pins, nextest
scripts/check khmer                 # Khmer cleanup and spacing regression tests
scripts/check labs control::settings every_lab_card_string_has_every_language
scripts/check license::tests
scripts/check quick_actions::tests
scripts/check skills::tests
```

- Use `scripts/check [filter]` rather than raw `cargo test`; it applies the repository's nextest timeouts and formatting checks.
- Labs changes must keep saved settings loading, update `site/src/labs.json` for the website, and pass the lab checks. See `AGENTS.md` for the regeneration command.
- Any change to what the window draws must update the goldens in the same change. Render a fixture scene without starting the runtime:

```sh
target/app/SOOR.app/Contents/MacOS/soor app -- --snap /tmp/soor-settings.png --scene mac-settings --theme dark
target/app/SOOR.app/Contents/MacOS/soor app -- --list-scenes
```

  `scripts/snap-set.sh` captures sets of scenes. UI conventions, spacing, tokens, and scene names are in [docs/design-system.md](docs/design-system.md). Never play live audio or wake displays during automated checks.
- Website checks: `cd site && bun install && bun test`; the SDK checks run from `sdk/` and `sdk/typescript/` as described in [sdk/typescript/README.md](sdk/typescript/README.md).
- Performance benchmarks and hardware guidance: [docs/perf.md](docs/perf.md) and the `perf/` directory.
- Khmer evaluation and corpus comparisons: [docs/soor-khmer.md](docs/soor-khmer.md), [docs/soor-validation.md](docs/soor-validation.md), and [docs/soor-model-accuracy-results.md](docs/soor-model-accuracy-results.md).

## Community and contributing

You can contribute to SOOR in 5 minutes without compiling Rust by adding bilingual Khmer-English terms to [packs/vocabulary/](packs/vocabulary/) or improving Khmer UI copy and documentation.

- Read [CONTRIBUTING.md](CONTRIBUTING.md) for the quickstart (English and Khmer) and PR checklist.
- Browse [packs/vocabulary/README.md](packs/vocabulary/README.md) to import community CSV dictionaries into SOOR today.
- Check open [`good first issue`](https://github.com/Vedhyk/SOOR/labels/good%20first%20issue) tickets to claim a starter pack or task.

## Documentation

| Document | Contents |
| --- | --- |
| [docs/README.md](docs/README.md) | Master documentation index |
| [docs/design-system.md](docs/design-system.md) | Desktop UI rules, tokens, layout, copy, and snapshot verification |
| [docs/cli.md](docs/cli.md) | Full CLI reference, settings keys, exit codes, and `/control` protocol |
| [docs/transcript-cli.md](docs/transcript-cli.md) | Read-only History and Meetings JSON contracts |
| [docs/streams.md](docs/streams.md) | Streaming audio transcription contract |
| [docs/opencode-compatibility.md](docs/opencode-compatibility.md) | OpenCode service discovery and generation contract |
| [site/public/docs/transforms.md](site/public/docs/transforms.md) | TypeScript transformation API and permissions |
| [docs/soor-khmer.md](docs/soor-khmer.md) | Khmer cleanup, formatting, conversational behavior, benchmarking |
| [docs/soor-validation.md](docs/soor-validation.md) | Khmer model validation protocol |
| [docs/soor-model-accuracy-results.md](docs/soor-model-accuracy-results.md) | Model accuracy measurements |
| [docs/soor-conversation-results.md](docs/soor-conversation-results.md) | Conversational Khmer results |
| [docs/soor-checkout.md](docs/soor-checkout.md) | Plans, offline license keys, KHQR checkout, and recovery |
| [docs/windows.md](docs/windows.md) | Windows requirements, installation, source builds, and shortcuts |
| [docs/linux.md](docs/linux.md) | Linux requirements, X11/Wayland behavior, shortcuts, and installation |
| [docs/nix.md](docs/nix.md) | Nix flake, development shell, and Home Manager module |
| [docs/community-install.md](docs/community-install.md) | Community download builds for each platform |
| [docs/downloads.md](docs/downloads.md) | Download hosting, mirrors, and network recovery |
| [docs/releasing.md](docs/releasing.md) | Release/deploy workflows and security boundary |
| [docs/windows-signing.md](docs/windows-signing.md) | Windows installer signing |
| [docs/perf.md](docs/perf.md) | Benchmark harness and benchmark cases |
| [ios/README.md](ios/README.md) | iOS keyboard, app, engine, and TestFlight notes |
| [android/README.md](android/README.md) | Android keyboard, speech models, privacy, and build notes |
| [site/README.md](site/README.md) | Website and Worker development |
| [sdk/typescript/README.md](sdk/typescript/README.md) | TypeScript SDK |
| [AGENTS.md](AGENTS.md) | Engineering rules and invariants |
| [ROADMAP.md](ROADMAP.md) | Validation gates and unshipped work |
| [SECURITY.md](SECURITY.md) | Security reporting |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | Third-party notices |

## License

MIT. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
