# SOOR Phase 6 — Production & Commercial Launch Runbook

This runbook covers the remaining operational, infrastructure, and commercial
steps to take SOOR from local verification to a controlled public release.

---

## 1. Automated Pre-Launch Gate

Run the local launch readiness script before every release candidate:

```sh
bash scripts/check-soor-launch.sh
```

This verifies:
- `app/Info.plist` SOOR bundle identity (`com.soor.app`, `soor`, `SOOR`, `soor://`)
- Rust formatting, `code-shape`, `git diff --check`, and `cargo clippy --locked --bin soor -- -D warnings`
- Rust licensing, skills, Quick Actions, Khmer intelligence, onboarding, HUD, and diagnostics tests
- Python Khmer validation, vocabulary, and native-corpus collection tests
- Website and licensing Worker unit tests (`site/` — 126 tests) and `tsc --noEmit`
- Cloudflare Worker dry-run builds for both `staging` and `production`

---

## 2. Cloudflare Licensing Worker Deployment

See [docs/soor-checkout.md](soor-checkout.md) for the full security model and
storage migration details.

### Required Secrets (provision separately for `staging` and `production`)

| Secret | Purpose |
|---|---|
| `LICENSE_SIGNING_SEED_HEX` | 64-hex Ed25519 signing seed matching the desktop's embedded public key |
| `BAKONG_API_TOKEN` | NBC Bakong Open API bearer token for independent transaction verification |
| `ABA_PAYWAY_WEBHOOK_SECRET` | HMAC-SHA256 secret for webhook authentication |
| `RATE_LIMIT_SECRET` | Keyed digest secret for privacy-safe IP rate limiting |
| `REVIEW_TOKEN` | Bearer token for private manual-review queue inspection |

Provisioning commands:

```sh
cd site
# Staging
bunx wrangler secret put LICENSE_SIGNING_SEED_HEX --config wrangler.license.jsonc --env staging
bunx wrangler secret put BAKONG_API_TOKEN --config wrangler.license.jsonc --env staging
bunx wrangler secret put ABA_PAYWAY_WEBHOOK_SECRET --config wrangler.license.jsonc --env staging
bunx wrangler secret put RATE_LIMIT_SECRET --config wrangler.license.jsonc --env staging
bunx wrangler secret put REVIEW_TOKEN --config wrangler.license.jsonc --env staging
bunx wrangler deploy --config wrangler.license.jsonc --env staging

# Production (after staging verification passes)
bunx wrangler secret put LICENSE_SIGNING_SEED_HEX --config wrangler.license.jsonc
bunx wrangler secret put BAKONG_API_TOKEN --config wrangler.license.jsonc
bunx wrangler secret put ABA_PAYWAY_WEBHOOK_SECRET --config wrangler.license.jsonc
bunx wrangler secret put RATE_LIMIT_SECRET --config wrangler.license.jsonc
bunx wrangler secret put REVIEW_TOKEN --config wrangler.license.jsonc
bunx wrangler deploy --config wrangler.license.jsonc
```

### Historical Data Hygiene (before enabling public checkout)

- [ ] Export and reconcile any historical orders stored in legacy KV or R2 (`licenses/orders/*`).
- [ ] Confirm private order records are removed from any publicly served R2 bucket.
- [ ] Verify the Durable Object SQLite ledger migration completed cleanly.

---

## 3. Live Payment & Recovery Verification

Perform these checks in order before opening checkout to customers:

1. **Staging dry-run:** Confirm staging checkout generates a non-payable QR, enforces rate limits (`429`), and rejects unsigned webhooks (`401`/`503`).
2. **Production live KHQR test:**
   - Start checkout from a release build of SOOR Desktop.
   - Save the **private recovery code** shown before payment.
   - Complete one real ABA KHQR payment (e.g., Monthly `$1.99`).
   - Confirm SOOR activates **Pro** automatically with the exact plan name and expiry date.
   - Back up the signed offline license key.
3. **Cross-device / reinstall recovery test:**
   - Clear local license state on a second test profile.
   - Restore access using the saved **recovery code**, then again using the **offline license key**.
   - Confirm original expiry date is preserved and no duplicate license is issued.
4. **Manual review queue check:** Confirm flagged transactions (late, mismatched, or duplicate) surface cleanly via `REVIEW_TOKEN` without auto-issuing.

---

## 4. Desktop Build, CI & Physical-Device Matrix

- [ ] **Protected CI workflow:** Submit [docs/patches/soor-compile.patch](patches/soor-compile.patch) for `@thdxr` review so `.github/workflows/compile.yml` checks `--bin soor` instead of `--bin hex`.
- [ ] **Linux UI goldens:** Run `./scripts/check-onboarding.sh` and update Linux screenshot goldens on a Linux runner.
- [ ] **Physical-device validation:**
  - macOS Apple Silicon (Metal) & Intel — dictation, Khmer cleanup/formatting, HUD, Quick Actions, auto-update
  - Windows x64 / ARM64 — hotkey suppression, paste, HUD, model download
  - Linux (X11 & Wayland) — portal GlobalShortcuts, `wl-copy`/`wtype`, HUD
- [ ] **Resource benchmarks:** Record idle CPU (<1%), warm short-phrase latency (<1s), and memory footprint via `soor status --json`.

---

## 5. Commercial Launch & Controlled Beta (20–50 Users)

### Commercial Readiness

| Item | Target |
|---|---|
| Pricing | Monthly `$1.99` · Yearly `$7.99` · Lifetime `$9.99` (KH) · International `$29.00` |
| Landing page & docs | Khmer + English guide, privacy policy, terms of service, refund SOP |
| Demo materials | 60-second Khmer + English mixed dictation video & KHQR checkout walkthrough |
| Support channel | Telegram / email support with recovery-code & review-queue playbook |

### Controlled Beta Rollout

1. Invite **20–50 Cambodian professionals** (developers, founders, office teams, writers).
2. Share [docs/khmer-collection/README.md](khmer-collection/README.md) with volunteers who opt in to native-speaker accuracy benchmarking.
3. Track crash-free sessions, activation/recovery issues, and opt-in diagnostics (`soor status --json` — zero transcript text).
4. Resolve any launch-blocking issues before general availability.
