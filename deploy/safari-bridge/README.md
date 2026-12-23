# SOOR ↔ Safari Bridge Guide

This helper stays **outside** the SOOR iOS app so the SOOR UI remains 100% clean (no external app names or links inside SOOR).

## Honest Technical Boundary
On iOS, Safari sandboxing and Same-Origin Policy prevent any native app from reading Safari cookies, OAuth tokens, or DOM from `https://antigravity.google.com/remote`. This bridge uses Apple-supported handoff paths only:

1. **SOOR Keyboard → Safari (Direct dictation)**
   - Open `https://antigravity.google.com/remote` in Safari (or Add to Home Screen PWA).
   - Tap the input field, switch to **SOOR Keyboard**, and tap the **SOOR** key to dictate directly in Khmer or English.

2. **Safari → SOOR Share Sheet (Already built in `SOORShare`)**
   - Select any text in Safari → **Share…** → **SOOR**.
   - Fixes Khmer punctuation spacing (`។`, `៕`, `ៗ`) and copies cleanly.

3. **1-Tap Safari Bookmarklet → `soor://bridge`**
   - Create a Safari bookmark and paste the `javascript:` URL from `deploy/safari-bridge/bookmarklet.js`.
   - With text selected: sends `soor://bridge?text=<encoded>`, cleans Khmer punctuation, and copies to clipboard in SOOR.
   - With nothing selected: sends `soor://bridge?action=dictate` and opens SOOR Home ready to dictate.

4. **iOS Shortcut (Optional round-trip)**
   - Step 1: **Open URL** `soor://bridge?action=dictate`
   - Step 2: **Wait to Return**
   - Step 3: **Open URL** `https://antigravity.google.com/remote`

## Security Properties
- No external URLs or arbitrary redirects inside `soor://bridge`.
- No cookie/token scraping or WebView auth interception.
- Only accepts explicit user-triggered `soor://bridge?text=...` or `soor://bridge?action=dictate`.
