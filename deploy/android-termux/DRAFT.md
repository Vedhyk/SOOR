# Android draft experiment

Run the official Android ARM64 Antigravity CLI in foreground Termux. This opt-in experiment needs no desktop, SOOR Worker, Gemini API key or relay pairing. It does not integrate the SOOR keyboard. It still needs connectivity and an eligible Antigravity account. Google sign-in for the SOOR relay does not grant CLI access.

## Try it

1. Install Termux and Termux:API from the same distribution. Allow Termux microphone access. Use a private Termux home checkout, not shared Android storage. Install the [official CLI](https://antigravity.google/docs/install?tab=cli).
2. In Termux, run these commands from the project root.

   ```sh
   pkg install pulseaudio termux-api
   agy login
   bash deploy/android-termux/soor-termux-draft.sh
   ```

3. Keep Termux visible. Use a blank prompt. Start with F5 or type `/voice dictate` and press Enter. Wait for Recording. Say a non-sensitive test phrase such as “សួស្តី SOOR ២”. Press F5 to finish. Check the draft. Press Ctrl+G to copy it, then paste in a scratch note. Never press Enter on the completed draft. Esc cancels during recording.
4. Exit the CLI when finished. Android can show microphone activity while the PulseAudio input is loaded. The launcher unloads only the input it added on normal exit. The clipboard can be visible to other apps or synced devices. Clear it after use.

## What to verify

[Issue 1222](https://github.com/google-antigravity/antigravity-cli/issues/1222) reports missing Linux recorders on native Termux 1.3.4. The experiment gives only this CLI process tree an arecord adapter backed by [Termux OpenSL ES](https://github.com/termux/termux-packages/blob/master/packages/pulseaudio/module-sles-source.c). It asks parec for raw mono signed 16-bit little-endian PCM at 16 kHz. It uses [Ctrl+G](https://antigravity.google/docs/cheatsheet/) to read the draft and clears the file only on clipboard command success. No screen parsing, simulated Enter or automatic prompt submission.

[Dictation](https://antigravity.google/docs/cli/commands/voice/) processes audio before submission. Treat speech as cloud data. No evidence establishes unlimited free transcription. Business and enterprise accounts are excluded in the CLI docs. Use an offline model for sensitive audio.

Run `bash deploy/android-termux/test-termux-draft.sh` for a simulated contract test. The desktop bridge self-test also passed 6,400 synthetic bytes and two mock drafts. The existing PTY driver did not emit ready within a 15-second desktop startup probe with agy 1.6.1. That observation alone does not diagnose the timeout.

Physical Android validation is outstanding. Check the selected recorder, actual flags, permission prompts, clipboard readback, cancellation, and three consecutive Khmer drafts. If recording fails, inspect `pactl list short sources` for an OpenSL input and check the microphone permission. If Ctrl+G opens another editor, cancel and check CLI settings. Do not collect audio or transcript logs. Do not enable this by default based on fixture tests.
