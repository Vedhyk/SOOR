import { localOrders } from "./scripts/local-orders"
import { describe, expect, test } from "bun:test"
import { reconcile, signLicenseKey, type OrderRecord, type LicenseEnv, buildBakongKhqr, checkBakongPayment, crc16Ccitt, handleLicenseApi, md5Hex } from "./src/license"

async function hmacHex(secret: string, body: string): Promise<string> {
  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  )
  const sig = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(body))
  return Array.from(new Uint8Array(sig), (b) => b.toString(16).padStart(2, "0")).join("")
}

describe("SOOR ABA KHQR & Ed25519 Licensing Worker", () => {
  test("builds valid EMVCo Bakong KHQR payload with CRC-16 checksum", () => {
    const qr = buildBakongKhqr({
      merchantAccount: "soor@abaa",
      merchantName: "SOOR Khmer Voice",
      merchantCity: "Phnom Penh",
      amount: 9.99,
      currency: "USD",
      billNumber: "SOOR-TEST-01",
    })
    expect(qr.startsWith("000201010212")).toBe(true)
    expect(qr).toContain("5303840")
    expect(qr).toContain("54049.99")
    expect(qr).toContain("5802KH")
    const body = qr.slice(0, -4)
    const crc = qr.slice(-4)
    expect(crc).toBe(crc16Ccitt(body))
  })

  test("MD5 matches RFC 1321", () => {
    expect(md5Hex("abc")).toBe("900150983cd24fb0d6963f7d28e17f72")
  })
})

function fixture(): LicenseEnv {
  return {
    orders: localOrders(),
    verificationKey: "248acbdbaf9e050196de704bea2d68770e519150d103b587dae2d9cad53dd930",
    LICENSE_SIGNING_SEED_HEX: "ab".repeat(32),
    ABA_PAYWAY_WEBHOOK_SECRET: "test-webhook-secret",
    ABA_MERCHANT_ACCOUNT: "test@abaa",
    ABA_MERCHANT_ID: "12345",
    ABA_MERCHANT_NAME: "A&B",
    BAKONG_API_TOKEN: "fixture",
  }
}

const payment = { hash: "reference1", currency: "USD", amount: 9.99, toAccountId: "test@abaa" }
const provider = (data: unknown) => (async () => Response.json({ responseCode: data === null ? 1 : 0, data })) as unknown as typeof fetch
const base = "/api/license/khqr/"
async function api(env: LicenseEnv, path: string, body?: unknown, headers: Record<string, string> = {}, fetcher = provider(payment)) {
  const request = new Request("https://example.test" + path, {
    method: body === undefined ? "GET" : "POST", headers, body: JSON.stringify(body),
  })
  return (await handleLicenseApi(request, path.split("?")[0], env, fetcher))!
}
const create = (env: LicenseEnv, body = {}) => api(env, base + "create", { checkoutVersion: 2, ...body })
async function purchase(env: LicenseEnv, body = {}) {
  const res = await create(env, body)
  expect(res.status).toBe(201)
  const order = await res.json() as { orderId: string; accessToken: string; checkoutUrl: string; khqrPayload: string }
  const path = base + "status?orderId=" + order.orderId
  const headers = { Authorization: "Bearer " + order.accessToken }
  return { ...order, path, headers }
}

test("checkout fails closed for missing secrets, invalid input, test amounts and legacy clients", async () => {
  const env = fixture()
  for (const key of ["LICENSE_SIGNING_SEED_HEX", "BAKONG_API_TOKEN", "ABA_MERCHANT_ACCOUNT"]) {
    expect((await create({ ...env, [key]: "" })).status).toBe(503)
  }
  expect((await create({ ...env, LICENSE_SIGNING_SEED_HEX: "ab".repeat(31) + "cd" })).status).toBe(503)
  expect((await create({ ...env, LICENSE_SIGNING_SEED_HEX: "zz".repeat(32) })).status).toBe(503)
  expect((await api(env, base + "create", {})).status).toBe(409)
  for (const body of [{ holder: 1 }, { deviceId: [] }, { testAmountUsd: 0.01 }, { planId: "lifetime_global" },
    { currency: "EUR" }, { holder: "a".repeat(9000) }]) {
    expect((await create(env, body)).status).toBe(400)
  }
  expect((await api(env, base + "create", null)).status).toBe(400)
})

test("webhook requires a secret and a valid signature, then independently verifies payment", async () => {
  const env = fixture()
  const order = await purchase(env)
  const path = base + "webhook"
  const body = { orderId: order.orderId, status: "paid" }
  const headers = { "X-SOOR-Signature": await hmacHex(env.ABA_PAYWAY_WEBHOOK_SECRET!, JSON.stringify(body)) }
  expect((await api({ ...env, ABA_PAYWAY_WEBHOOK_SECRET: " " }, path, body, headers)).status).toBe(503)
  expect((await api(env, path, body)).status).toBe(401)
  expect((await api(env, path, { ...body, status: "0" }, headers)).status).toBe(401)
  const pending = await api(env, path, body, headers, provider(null))
  expect(await pending.json()).toEqual({ orderId: order.orderId, status: "pending", expiresAt: expect.any(Number) })
})

test("strict Bakong matching rejects incomplete, wrong, imprecise and overpaid transactions", async () => {
  const env = fixture()
  const { orderId } = await purchase(env)
  const record: OrderRecord = JSON.parse((await env.orders.read(orderId))!)
  for (const change of [{ hash: " " }, { amount: undefined }, { currency: null }, { toAccountId: undefined },
      { toAccountId: "other" }, { currency: "KHR" }, { amount: "9.99" }, { amount: 9.9899 }, { amount: 10 }]) {
    expect(await checkBakongPayment(record, env, provider({ ...payment, ...change }))).toBeNull()
  }
  expect(await checkBakongPayment(record, env, provider(payment))).toBe("reference1")
})

test("paid orders disclose keys only to their desktop bearer, never to checkout HTML or webhooks", async () => {
  const env = fixture()
  const order = await purchase(env)
  const other = await purchase(env)
  expect(order.checkoutUrl).toBe("https://example.test/soor/pay/" + order.orderId)
  expect(order.khqrPayload).toContain("54049.99")
  expect(await env.orders.read(order.orderId)).not.toContain(order.accessToken)
  const body = { orderId: order.orderId, status: "paid" }
  const headers = { "X-SOOR-Signature": await hmacHex(env.ABA_PAYWAY_WEBHOOK_SECRET!, JSON.stringify(body)) }
  const hook = await api(env, base + "webhook", body, headers)
  expect(await hook.json()).toEqual({ orderId: order.orderId, status: "paid", expiresAt: expect.any(Number) })
  for (const auth of [{}, other.headers]) expect((await api(env, order.path, undefined, auth)).status).toBe(401)
  const res = await api(env, order.path, undefined, order.headers)
  const paid = await res.json() as { licenseKey: string }
  expect(paid.licenseKey).toMatch(/^SOOR-1\./)
  const html = await (await api(env, "/pay/" + order.orderId)).text()
  expect(html).toContain("<svg")
  expect(html).toContain("A&amp;B")
  expect(html).not.toContain(paid.licenseKey)
  expect(html).not.toContain(order.accessToken)
  expect(await (await api(env, base + "summary?orderId=" + order.orderId)).json()).toEqual({ status: "paid" })
  expect(await (await api(env, order.path, undefined, order.headers)).json()).toEqual(paid)
  expect(await (await api(env, other.path, undefined, other.headers)).text()).not.toContain("SOOR-1.")
})

test("atomic reservation, unique transactions, expiry, and durable paid records", async () => {
  const orders = localOrders()
  await orders.create("a", "pending", 100)
  await orders.create("b", "pending", 100)
  expect(await Promise.all([orders.reserve("a", 10, 10), orders.reserve("a", 10, 10)])).toEqual([true, false])
  expect(await orders.settle("a", "tx", "paid", 20)).toBe(true)
  expect(await orders.settle("a", "other", "duplicate", 21)).toBe(false)
  expect(await orders.settle("b", "tx", "replay", 21)).toBe(false)
  expect(await orders.settle("b", "new", "late", 100)).toBe(false)
  orders.purge(90000)
  expect(await orders.read("a")).toBe("paid")
  expect(await orders.read("b")).toBeNull()
})

test("KHQR plans retain their catalog prices and KHR requires the exact amount", async () => {
  const env = fixture()
  const catalog = await (await api(env, "/api/license/plans")).json() as { plans: { amountUsd: number }[] }
  expect(catalog.plans.map(p => p.amountUsd)).toEqual([9.99, 1.99, 7.99, 29])
  const order = await purchase(env, { currency: "KHR", planId: "pro_yearly_kh" })
  expect(order.khqrPayload).toContain("5303116")
  expect(order.khqrPayload).toContain("540532000")
  const record: OrderRecord = JSON.parse((await env.orders.read(order.orderId))!)
  expect(await checkBakongPayment(record, env, provider(payment))).toBeNull()
  const result = await api(env, order.path, undefined, order.headers, provider({ ...payment, amount: 32000, currency: "KHR" }))
  const { licenseKey } = await result.json() as { licenseKey: string }
  const claims = JSON.parse(Buffer.from(licenseKey.split(".")[1], "base64url").toString())
  expect(claims.order_id).toBe(order.orderId)
  expect(claims.expires_at - claims.issued_at).toBe(365 * 86400)
})

test("expired orders cannot be paid or render a payable QR", async () => {
  const env = fixture()
  const order = await purchase(env)
  const record = JSON.parse((await env.orders.read(order.orderId))!)
  env.orders = localOrders()
  await env.orders.create(order.orderId, JSON.stringify({ ...record, expiresAt: 1 }), 1)
  expect((await api(env, "/pay/" + order.orderId)).status).toBe(410)
  const result = await api(env, order.path, undefined, order.headers)
  expect(await result.json()).toEqual({ orderId: order.orderId, status: "expired", expiresAt: 1, licenseKey: null })
})

test("recovery requires the matching bearer and returns the original license without reissuing", async () => {
  const env = fixture()
  const order = await purchase(env)
  const other = await purchase(env)
  const body = { orderId: order.orderId }
  const recover = (headers = {}) => api(env, "/api/license/recover", body, headers)
  expect((await recover(order.headers)).status).toBe(403)
  const paid = await (await api(env, order.path, undefined, order.headers)).json()
  for (const headers of [{}, other.headers, { Authorization: "Bearer " + order.orderId }]) {
    expect((await recover(headers)).status).toBe(403)
  }
  const response = await recover(order.headers)
  expect(response.headers.get("Cache-Control")).toBe("no-store")
  expect(await response.json()).toEqual({ ...body, status: "paid", planId: "lifetime_kh", licenseKey: paid.licenseKey })
})

test("cron, webhook and authenticated poll share one verification lease", async () => {
  const env = fixture()
  const order = await purchase(env)
  let calls = 0
  const fetcher = (async () => {
    calls++
    return Response.json({ responseCode: 0, data: payment })
  }) as unknown as typeof fetch
  const body = { orderId: order.orderId, status: "paid" }
  const headers = { "X-SOOR-Signature": await hmacHex(env.ABA_PAYWAY_WEBHOOK_SECRET!, JSON.stringify(body)) }
  await Promise.all([
    reconcile(env, fetcher), api(env, order.path, undefined, order.headers, fetcher),
    api(env, base + "webhook", body, headers, fetcher),
  ])
  expect(calls).toBe(1)
  expect(await reconcile(env, fetcher)).toEqual({ scanned: 0 })
  expect(JSON.parse((await env.orders.read(order.orderId))!).status).toBe("paid")
})

test("missed payments settle once and duplicate references enter a restricted review queue", async () => {
  const env = fixture()
  const first = await purchase(env)
  expect(await reconcile(env, provider(payment))).toEqual({ scanned: 1, settled: 1 })
  const second = await purchase(env)
  expect(await reconcile(env, provider(payment))).toEqual({ scanned: 1, duplicate_reference: 1 })
  const reviewPage = await (await api(env, "/pay/" + second.orderId)).text()
  expect(reviewPage).toContain("Do not pay again")
  expect(reviewPage).not.toContain("<svg")
  expect(await (await api(env, base + "summary?orderId=" + second.orderId)).json()).toEqual({ status: "review" })
  const path = "/api/license/operations/reviews"
  expect((await api(env, path)).status).toBe(401)
  env.REVIEW_TOKEN = "b".repeat(48)
  expect((await api(env, path, undefined, first.headers)).status).toBe(401)
  const result = await api(env, path, undefined, { Authorization: "Bearer " + env.REVIEW_TOKEN })
  expect(await result.json()).toEqual({ reviews: [
    { orderId: second.orderId, reason: "duplicate_reference", detectedAt: expect.any(Number) },
  ] })
  expect(await reconcile(env, provider(payment))).toEqual({ scanned: 0 })
})

test("late, mismatched and unavailable payments never silently grant access", async () => {
  const env = fixture()
  const late = await purchase(env)
  const record = JSON.parse((await env.orders.read(late.orderId))!)
  const now = Math.floor(Date.now() / 1000)
  const store = localOrders()
  env.orders = store
  await store.create(late.orderId, JSON.stringify({ ...record, expiresAt: now - 1 }), now - 1)
  expect(await reconcile(env, provider(payment))).toEqual({ scanned: 1, late_payment: 1 })
  const mismatch = await purchase(env)
  expect(await reconcile(env, provider({ ...payment, amount: 1 }))).toEqual({ scanned: 1, payment_mismatch: 1 })
  const outage = await purchase(env)
  const down = (async () => new Response(null, { status: 503 })) as unknown as typeof fetch
  expect(await reconcile(env, down)).toEqual({ scanned: 1, unavailable: 1 })
  for (const order of [late, mismatch, outage]) {
    expect(JSON.parse((await store.read(order.orderId))!).licenseKey).toBeUndefined()
  }
  store.purge(now + 2 * 86400)
  expect((await store.reviews("")).length).toBe(2)
  store.purge(now + 31 * 86400)
  expect(await store.reviews("")).toEqual([])
})

test("a fixed window admits exactly its budget under concurrent requests", async () => {
  const store = localOrders()
  const results = await Promise.all(Array.from({ length: 25 }, () => store.allow("bucket", 123, 6)))
  expect(results.filter(Boolean)).toHaveLength(6)
  expect(await store.allow("other", 123, 6)).toBe(true)
  store.pruneLimits(125)
  expect(await store.allow("bucket", 125, 6)).toBe(true)
})

test("Rust and Worker use the same Ed25519 serialization including Khmer text", async () => {
  const contract = await Bun.file(new URL("../tests/fixtures/soor-license-contract.json", import.meta.url)).json()
  const env = { ...fixture(), verificationKey: contract.verificationKey,
    LICENSE_SIGNING_SEED_HEX: Buffer.from("SOOR-dev-license-seed-2026-khqr!").toString("hex") }
  expect(await signLicenseKey(contract.claims, env)).toEqual(contract.response.licenseKey)
})
