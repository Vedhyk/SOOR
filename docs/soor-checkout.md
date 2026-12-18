# SOOR checkout and privacy

The desktop uses checkout protocol 2. Only the standalone licensing Worker accepts orders.
The public site Worker denies reads under the old R2 `licenses/` prefix, including HEAD requests.

## Rollout

1. Pause new checkouts and reconcile existing KV and R2 orders privately. Old orders have no desktop bearer token. The new ledger does not import them. Keep backups and review any previously public records, caches and direct bucket access. Existing signed licenses continue to verify offline with the same key.
2. Deploy the public site Worker protection and invalidate previously cached private responses. Restrict any direct public access to the old bucket independently.
3. Configure the standalone Worker using `site/wrangler.license.jsonc`. The v1 migration creates the private SQLite Durable Object. Keep its name and binding stable. Configure `RATE_LIMIT_SECRET`, `REVIEW_TOKEN`, `ABA_MERCHANT_ACCOUNT`, `BAKONG_API_TOKEN` and `LICENSE_SIGNING_SEED_HEX` via Cloudflare secrets. The seed must match the public key pinned in the desktop and Worker. Never place it in a repository or local test fixture.
4. Configure merchant name, ID and acquiring bank as appropriate. The staging simulator uses nonpayable codes. Confirm real QR acceptance, destination and amount separately with the payment provider in an authorized test environment. Never log request bodies, tokens, keys or complete order URLs.
5. Enable the webhook only with a trusted adapter that signs the exact UTF-8 JSON body with HMAC-SHA256 and `ABA_PAYWAY_WEBHOOK_SECRET`. Pass the hex digest as `X-SOOR-Signature` or `X-PayWay-Signature`. A notification only triggers an independent Bakong lookup. No provider-specific production callback format was verified here.
6. Release the matching desktop and Worker together. Older clients receive HTTP 409 before a payable QR is created. Test with an approved staging integration before accepting customer payments.

## Payment lifecycle

A create request includes `checkoutVersion: 2`, a KHQR plan ID and USD or KHR. The desktop stores the returned token in its private pending checkout file before displaying the QR. The server stores its SHA-256 digest. Only authenticated polling and recovery return a license. The browser page displays payment status and never receives the license or token. Keep the desktop open or reopen settings to resume polling. Canceling clears the local retrieval credential. Keep payment receipts for manual recovery.

Orders expire after 15 minutes. Unpaid records are purged by a daily alarm after 24 hours past expiration, or after 30 days for flagged cases. Paid records persist for reconciliation. Payments first observed after expiry require manual review. If credentials are lost, verify the receipt independently before recovery. Do not authorize a replacement from an order ID alone.

## Skills and selection privacy

Saving or importing a skill preserves its prompt locally. New files have random identifiers. Existing files keep their names. Quick Actions uses the configured local endpoint by default. Cloud Quick Actions requires enabled cloud cleanup, a configured key and an explicit `SOOR_QUICK_ACTIONS_CLOUD_ENDPOINT` matching the exact final HTTPS URL including `/chat/completions`. This permits sending selected text and skill instructions to that endpoint. Unset it to withdraw approval and restart the app. SOOR Signature and cloud dictation cleanup retain their separate settings.

## Local checks

From the repository root run `scripts/check license::tests`, `scripts/check skills::tests` and `scripts/check quick_actions::tests`. From `site/` run `bun test license.test.ts`, `bun test worker.test.ts -t "legacy license"` and `node scripts/check-license-runtime.mjs`. The runtime check uses a test key in an in-memory bundle and intercepts all provider requests.

## Free and Pro access

Free accounts retain local Khmer and English dictation, typed Quick Actions, personal and imported skills, and the three default pinned skills (`formal-khmer`, `client-email`, `telegram-reply`). Trial and Pro add voice commands in the macOS Selection Pill, app-aware cleanup and five additional bundled skills. Expiry leaves the Markdown files on disk. The menu and execution paths check the current entitlement so an action opened before expiry cannot start paid processing afterward.

The desktop checks payment after ten seconds and waits for each request to complete before scheduling the next one. A failed check retains the same order for retry. A canceled request cannot activate a later checkout. The browser only reads a redacted status summary.

## Phase 2 verification

From `site/`, run `bun test` to use the isolated release metadata fixture. Run `node scripts/check-checkout-ui.mjs` with Playwright Chromium installed, or set `CHROMIUM_EXECUTABLE_PATH` to a compatible browser executable. This checks Khmer plan text, exact clipboard contents, denied clipboard writes, narrow screens and recovery from a failed status request.

The desktop package is `soor`. The proposed workflow correction in [soor-compile.patch](patches/soor-compile.patch) needs the repository's designated reviewer for changes to `.github/`. Verify it from the repository root using `git apply --check docs/patches/soor-compile.patch`. Run `cargo clippy --locked --bin soor -- -D warnings` on each platform. Follow [desktop verification](design-system.md#verification) for Linux screenshot baselines.

## Phase 3 recovery

1. In General → License, select **Copy recovery code** before paying. Save the code in a password manager. It contains the checkout credential. Anyone with the code can retrieve the license after settlement. Avoid shared clipboard history.
2. After activation, **Copy license key** saves the signed key to the clipboard for an offline backup. Keep the backup private. Removing a local key does not revoke it or cancel a payment.
3. On another installation, select **Enter key**, paste the recovery code or signed key, then select **Activate**. Recovery codes require connectivity. Signed keys work offline. Recovery returns the existing license with its original expiry and never starts another subscription.
4. If the code and signed key are both lost, use manual receipt verification. Support must never ask for a signing secret, recovery code or license key. Orders created before checkout v2 cannot use this recovery flow.

The recovery request is a POST to `/soor/api/license/recover`. It sends the order ID as JSON and the private retrieval token in an Authorization bearer header. Missing, unpaid and unauthorized orders return the same 403 response for a well-formed request. Never include the token in a URL.

## Environment checklist

From `site/`, use `wrangler deploy --dry-run --config wrangler.license.jsonc --env staging` to inspect staging. Use `--env=""` for the top-level production configuration. Dry runs do not provision secrets, execute migrations or confirm the live merchant account.

| Setting | Staging | Production |
|---|---|---|
| Worker and ledger | `soor-license-staging`, `staging-orders-v1` | `api`, `orders-v1` |
| Signing | Separate secret seed and matching `STAGING_PUBLIC_KEY_HEX` | Secret seed matching the public key compiled into the app |
| Payment | Automatic simulation on the first check, nonpayable QR, no external bank calls | Verified Bakong transaction, merchant and currency |
| Rate and review credentials | Separate random secrets | Separate random secrets |

Provision unique `LICENSE_SIGNING_SEED_HEX`, `RATE_LIMIT_SECRET` and `REVIEW_TOKEN` for each environment through Cloudflare secrets. Generate each from 32 random bytes and encode as 64 hex characters. Never use test fixture values. Staging also requires a 64-character hex Ed25519 public key distinct from production. Do not configure bank credentials or live pay links in staging. Staging keys will not activate production desktops. The rate limiter fails closed if its secret is missing. Without a review token the review endpoint is disabled. The health endpoint reports the configured stage and basic service availability, not bank or signing readiness.

Production needs a valid Bakong token and merchant account. The payment webhook is optional. Keep the v1 Durable Object migration and the original production ledger name through upgrades. New indexes, rate buckets and the review queue are created idempotently. Before accepting payments, verify a backup and restore procedure for the private ledger. Do not restore the former public order handler during a rollback.

## Reconciliation and monitoring

A scheduled run every minute selects up to eight due active orders and two expired orders with up to three simultaneous verifications. The active queue shares a ten-second reservation with desktop polls and authenticated webhooks. The expired queue rechecks at most hourly for the first 24 hours after expiry. These are capacity limits. Monitor repeated full batches and provider quota before increasing intake. The original transaction reference is unique across the ledger and paid records are immutable through the API.

The Worker emits structured request events with a fixed route label, stage and response status. Business events include `created`, `settled`, `recovered`, `unavailable` and review reasons. Scheduled summaries use `event=reconciliation` with counts including `scanned`, `settled`, `failed`, `pending` and `unavailable` when applicable. Treat missing counts as zero. Invocation logging is disabled in the Worker configuration. Check any account-level access logs independently. Never forward credentials, raw order IDs, URL paths, customer input or provider responses to analytics.

Set alerts for missing scheduled summaries over five minutes, repeated unavailable/failed verifications, any review event and sustained rate limiting. Each route uses fixed UTC minute windows per Cloudflare client IP. Limits are 6 each for creation and recovery, 12 for reviews, 120 for webhooks, 90 each for polling and summary, and 60 each for plans and checkout pages. A 429 includes `Retry-After` in seconds. Only short-lived keyed digests are used for rate buckets. Shared networks can hit the same budget. Add upstream abuse protection before increasing production traffic.

### Operator procedure

1. At least daily and after any provider incident, compare merchant receipts with the private ledger using exact bill number, destination, currency, amount and transaction reference. Investigate outstanding receipts even when the scheduled queue is empty. Provider outages can outlast the automatic retry period.
2. With the operator bearer credential, GET `/soor/api/license/operations/reviews` over HTTPS. Each page contains at most 50 order IDs, reasons and UTC Unix detection times. Pass the last ID as `after` to continue. The endpoint is read-only. Restrict operator access independently and keep the returned data private.
3. For `late_payment`, verify the original settlement time and payer receipt. For `payment_mismatch`, compare every merchant and amount field. For `duplicate_reference`, identify the existing settled order first. Never issue twice for the same payment.
4. Do not ask the customer to pay again while investigating. Document the reviewed outcome in the private support record. Arrange any approved refund or corrective fulfillment through the authorized merchant process. This build does not automate refunds, revoke keys or override a flagged payment. Review records age out after 30 days.
5. After remediation, check the next scheduled summary and run the simulated checkout, recovery and concurrency tests before reopening checkout if it was paused.

Run `scripts/check license` at the repository root and `bun test`, `node scripts/check-license-runtime.mjs` and `node scripts/check-checkout-ui.mjs` from `site/`. Rust and Bun both consume `tests/fixtures/soor-license-contract.json`. It uses test-only credentials and Khmer text.
