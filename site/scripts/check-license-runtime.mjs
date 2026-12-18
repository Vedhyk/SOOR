// Run with Node from site/. All external requests terminate at a local Bakong fixture.
import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { Miniflare, convertV4MiniflareOptions } from "miniflare"

const bundle = execFileSync("bun", [
  "build", "license-worker.ts", "--target=browser", "--external", "cloudflare:workers",
], { encoding: "utf8" })
const desktop = readFileSync("../src/license.rs", "utf8")
const pin = desktop.match(/const PRODUCTION_PUBKEY_HEX: &str =\s*"([a-f0-9]{64})"/)?.[1]
assert.ok(pin && bundle.includes(pin), "Worker and desktop verification keys must match")
// Replace only in the in-memory test bundle. Deployment bindings cannot change the pin.
const script = bundle.replace(pin, "248acbdbaf9e050196de704bea2d68770e519150d103b587dae2d9cad53dd930")
let checks = 0
const mf = new Miniflare(convertV4MiniflareOptions({
  modules: true, script, compatibilityDate: "2026-04-01",
  durableObjects: { LEDGER: { className: "OrderLedger", useSQLite: true } },
  bindings: {
    STAGE: "production", RATE_LIMIT_SECRET: "a".repeat(32), REVIEW_TOKEN: "b".repeat(32),
    BAKONG_API_TOKEN: "fixture", ABA_MERCHANT_ACCOUNT: "test@abaa",
    LICENSE_SIGNING_SEED_HEX: "ab".repeat(32),
  },
  outboundService: async request => {
    assert.equal(request.url, "https://api-bakong.nbc.gov.kh/v1/check_transaction_by_md5")
    checks++
    return Response.json({ responseCode: 0, data: {
      hash: "reference" + checks, currency: "USD", amount: 9.99, toAccountId: "test@abaa",
    } })
  },
}))
try {
  const base = "https://example.test/soor/api/license/khqr/"
  const res = await mf.dispatchFetch(base + "create", {
    method: "POST", body: JSON.stringify({ checkoutVersion: 2 }),
  })
  assert.equal(res.status, 201)
  const { orderId, accessToken } = await res.json()
  const status = base + "status?orderId=" + orderId
  assert.equal((await mf.dispatchFetch(status)).status, 401)
  const poll = async () => (await mf.dispatchFetch(status, {
    headers: { Authorization: "Bearer " + accessToken },
  })).json()
  await Promise.all([poll(), poll()])
  const paid = await poll()
  assert.equal(paid.status, "paid")
  assert.match(paid.licenseKey, /^SOOR-1\./)
  assert.equal(checks, 1)
  const recover = (token) => mf.dispatchFetch("https://example.test/soor/api/license/recover", {
    method: "POST", headers: { Authorization: "Bearer " + token }, body: JSON.stringify({ orderId }),
  })
  assert.equal((await (await recover(accessToken)).json()).licenseKey, paid.licenseKey)
  const attempts = await Promise.all(Array.from({ length: 14 }, () => recover("bad")))
  const rejected = attempts.find(response => response.status === 429)
  assert.ok(rejected && Number(rejected.headers.get("Retry-After")) > 0)
  const missed = await (await mf.dispatchFetch(base + "create", {
    method: "POST", body: JSON.stringify({ checkoutVersion: 2 }),
  })).json()
  const worker = await mf.getWorker()
  await worker.scheduled({ cron: "* * * * *" })
  const summary = await mf.dispatchFetch(base + "summary?orderId=" + missed.orderId)
  assert.equal((await summary.json()).status, "paid")
  assert.equal(checks, 2)
  console.log("Worker runtime checkout, recovery, throttling and cron passed")
} finally {
  await mf.dispose()
}

// Exercise the original bundle without replacing its production key.
const staging = new Miniflare(convertV4MiniflareOptions({
  modules: true, script: bundle, compatibilityDate: "2026-04-01",
  durableObjects: { LEDGER: { className: "OrderLedger", useSQLite: true } },
  bindings: {
    STAGE: "staging", RATE_LIMIT_SECRET: "x".repeat(32),
    STAGING_PUBLIC_KEY_HEX: "248acbdbaf9e050196de704bea2d68770e519150d103b587dae2d9cad53dd930",
    LICENSE_SIGNING_SEED_HEX: "ab".repeat(32),
  },
  outboundService: async () => { throw Error("staging must never contact the bank") },
}))
try {
  const base = "https://staging.example.test/soor/api/license/khqr/"
  const order = await (await staging.dispatchFetch(base + "create", {
    method: "POST", body: JSON.stringify({ checkoutVersion: 2 }),
  })).json()
  assert.match(order.khqrPayload, /^SOOR-STAGING-NONPAYABLE-/)
  const response = await staging.dispatchFetch(base + "status?orderId=" + order.orderId, {
    headers: { Authorization: "Bearer " + order.accessToken },
  })
  assert.equal((await response.json()).status, "paid")
  console.log("Staging simulation passed without bank credentials")
} finally {
  await staging.dispose()
}
