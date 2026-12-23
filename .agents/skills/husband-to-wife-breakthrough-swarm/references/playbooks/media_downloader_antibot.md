# Playbook: Multi-Site Media Downloader, Anti-Bot & Paywall Failures

Distilled from Samleng Studio's 81-commit Downloader Breakthrough across Hongguo, ReelShort, DramaBox, Bilibili, TikTok Short Drama, Hema, and Xifan.

## Trigger Signatures
- `HTTP 401 / 403 WAF / 404 / 412 / 567`, silent resolution downgrade (`1080p -> 720p`), black screen playback, locked episodes, dead 3rd-party extractor APIs.

## Decision Matrix by Failure Class

| Failure Class | Real Root Cause Pattern | Breakthrough Play |
| :--- | :--- | :--- |
| **3rd-Party API Dead (`401`)** | External wrapper retired/gated (e.g., Sansekai) | Replace with self-hosted extractor + TTL cache (`307ms -> 0ms` warm hit) |
| **WAF / TLS / Header Block (`403/412/567`)** | Bot fingerprint or missing client header | Research upstream (`donsetch`): `wbi/view`, **`Range: bytes=0-`**, exact `Referer`, mobile guest API (`curl_cffi`), or `Scrapling` TLS fallback |
| **CDN Mirror / ACL Block (`403/404`)** | Bad primary CDN (`akamaized.net`) or leaked `Referer` | Cascade `backupUrl` CDN mirrors (`bilivideo.com` beat `akamaized.net` ~2.67x: `1,448 KB/s` vs `542 KB/s`); strip disallowed `Referer` |
| **Silent Downgrade (`1080p -> 720p`)** | Fallback API silently serving lower tier | Fail loud (Hard Veto!) and route to verified 1080p bridge / disk cache / pure-JS signer |
| **Black Screen / Corrupt Stream** | Missing decryption token (e.g., `mSpadea`) or incomplete mux | Extract decryption token & verify output with `ffprobe` (codec, height, duration, non-silence) |
| **Paywall / Locked Episodes** | Web API caps chapters | Add cookie harvester (`Patchright`) + auto free-mirror cascade (`YouTube`, `Dailymotion`, `Hongguo`) |

## Mandatory Hygiene Rules
1. **Never trust status codes blindly** — inspect actual headers, CDN host, payload, and decryption tokens.
2. **Verify with real media & real browser** (`ffprobe` + `chrome-devtools-mcp`/`lightpanda`). Drop dead sources immediately (e.g., removing broken TokyVideo) so dead code does not rot.
3. **Speed up ONLY after 100% correctness:** Layer persistent workers (`uiautomator2`), TTL cache, and queue prefetch (e.g., prefetch next 5 episodes) only after genuine `1080p` playback passes.
