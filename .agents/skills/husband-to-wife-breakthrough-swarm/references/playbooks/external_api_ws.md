# Playbook: External API, WebSocket & Proxy Pool Failures

Distilled from Samleng Studio's Edge TTS Breakthrough (30 direct commits; `58.93s / 7 cues` with 4/7 failed → `5.28s / 24 cues` & `13.21s / 48 cues`, 0 errors, ~38x faster per cue).

## Trigger Signatures
- `NoAudioReceived`, `close 1006`, `connection reset by peer`, repeated WebSocket drops, proxy pool blacklisting, latency spiking under retries.

## Do NOT Do This (Comfort-Zone Traps)
- Do NOT keep stacking `retry`, `sleep`, `cooldown`, `backoff`, or lowering concurrency past Strike 2 (Edge TTS spent 11 commits in 1 day doing this with zero fix).
- Do NOT mask persistent empty responses with silent audio clips unless explicitly approved as a degraded fallback.
- Do NOT blacklist your main healthy proxy blindly on upstream host resets (`MarkFailed` locked `glider` out for 60s).

## Diagnostic & Breakthrough Sequence
1. **Measure Baseline:** Record `samples`, `passed/failed`, `duration_seconds`, and exact error text into `.agents/scratch/baseline.json`.
2. **Check Upstream First (`donsetch` + `context7` + GitHub Issues):** Verify endpoint migration, header changes, token/DRM changes, and **commit date** (e.g., `rany2/edge-tts#490`, commit `8a5844c` Oct 2026 moved host `speech.platform.bing.com` → `wss://api.msedgeservices.com/tts/cognitiveservices/websocket/v1`).
3. **Inspect Transport Layer:** Check connection/WS reuse, direct SOCKS5 pinning (e.g., `wireproxy` ports `40001..40012` instead of blind round-robin), TLS cache, and sidecar pooling (e.g., Go sidecar).
4. **Single-Variable Ablation:** Switch the upstream endpoint/header *alone* in isolation before adding infra complexity (a 1-line edit flipped `4/7 failed` → `24/24 in 5.28s`).
5. **Pattern-Sweep & Safety Net:** Once proven, sweep all entrypoints (`batch_processor`, `process_video`, defaults, pool size/concurrency) and keep a clean timeout-fallback safety net only for genuine network blips.
