// SOOR ABA PayWay / Bakong KHQR Licensing Backend (Cloudflare Worker module).
//
// Routes under `/soor/api/license/*` (and `/soor/pay/:orderId`):
// - GET  /soor/pay/:orderId               -> Self-hosted Khmer/English KHQR checkout page
// - GET  /soor/api/license/plans          -> Localized Cambodia (KHQR) & Global plans
// - POST /soor/api/license/khqr/create    -> Creates pending order + EMVCo Bakong KHQR payload
// - GET  /soor/api/license/khqr/status    -> Polls order status; returns Ed25519 license key once paid
// - POST /soor/api/license/khqr/webhook   -> Verifies ABA PayWay/Bakong webhook HMAC and mints license

import { renderCheckoutHtml } from "./license-checkout"

export const SOOR_BASE_PATH = "/soor"

export type LicenseEnv = {
  orders: import("./order-store").OrderStore
  verificationKey: string
  RATE_LIMIT_SECRET?: string
  REVIEW_TOKEN?: string
  staging?: boolean
  metric?: (event: string) => void
  ABA_MERCHANT_ACCOUNT?: string
  ABA_MERCHANT_ID?: string
  ABA_ACQUIRING_BANK?: string
  ABA_MERCHANT_NAME?: string
  ABA_MERCHANT_CITY?: string
  ABA_MCC?: string
  ABA_TAG62_EXTRA?: string
  ABA_PAY_LINK?: string
  ABA_PAYWAY_WEBHOOK_SECRET?: string
  BAKONG_API_TOKEN?: string
  LICENSE_SIGNING_SEED_HEX?: string
}

export type LicensePlan = {
  id: "lifetime_kh" | "pro_monthly_kh" | "pro_yearly_kh" | "lifetime_global"
  name: string
  region: "KH" | "GLOBAL"
  amountUsd: number
  amountKhr: number
  durationDays: number | null
  paymentRail: "ABA_KHQR" | "CARD"
}

export const PLANS: readonly LicensePlan[] = [
  {
    id: "lifetime_kh",
    name: "SOOR Lifetime (Cambodia Early Bird)",
    region: "KH",
    amountUsd: 9.99,
    amountKhr: 40_000,
    durationDays: null,
    paymentRail: "ABA_KHQR",
  },
  {
    id: "pro_monthly_kh",
    name: "SOOR Pro Monthly (Cambodia)",
    region: "KH",
    amountUsd: 1.99,
    amountKhr: 8_000,
    durationDays: 30,
    paymentRail: "ABA_KHQR",
  },
  {
    id: "pro_yearly_kh",
    name: "SOOR Pro Yearly (Cambodia)",
    region: "KH",
    amountUsd: 7.99,
    amountKhr: 32_000,
    durationDays: 365,
    paymentRail: "ABA_KHQR",
  },
  {
    id: "lifetime_global",
    name: "SOOR Lifetime (International)",
    region: "GLOBAL",
    amountUsd: 29.0,
    amountKhr: 116_000,
    durationDays: null,
    paymentRail: "CARD",
  },
] as const

export type OrderRecord = {
  orderId: string
  planId: LicensePlan["id"]
  holder: string
  amountUsd: number
  amountKhr: number
  currency: "USD" | "KHR"
  khqrPayload: string
  khqrMd5: string
  payLink?: string
  status: "pending" | "paid" | "expired" | "review"
  createdAt: number
  expiresAt: number
  accessHash: string
  licenseKey?: string
}

export type LicenseClaims = {
  plan: LicensePlan["id"]
  order_id: string
  issued_at: number
  expires_at: number | null
  holder: string
}

const ORDER_TTL_SECS = 15 * 60
const BAKONG_CHECK_COOLDOWN_SECS = 10


// Ed25519 PKCS#8 wrapper prefix for a 32-byte raw seed (RFC 8410).
const ED25519_PKCS8_PREFIX = new Uint8Array([
  0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06,
  0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
])

function hexToBytes(hex: string): Uint8Array {
  const clean = hex.trim()
  if (clean.length % 2 !== 0) throw new Error("Invalid hex length")
  const out = new Uint8Array(clean.length / 2)
  for (let i = 0; i < out.length; i++) {
    out[i] = Number.parseInt(clean.slice(i * 2, i * 2 + 2), 16)
  }
  return out
}

function bytesToHex(bytes: Uint8Array): string {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("")
}

export function base64UrlEncode(bytes: Uint8Array): string {
  let bin = ""
  for (const b of bytes) bin += String.fromCharCode(b)
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "")
}

export function base64UrlDecode(input: string): Uint8Array {
  const padded = input.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((input.length + 3) % 4)
  const bin = atob(padded)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i)
  return out
}

function tlv(tag: string, value: string): string {
  const len = new TextEncoder().encode(value).length.toString().padStart(2, "0")
  return `${tag}${len}${value}`
}

/** Pure RFC 1321 MD5 hex digest for NBC Bakong Open API `check_transaction_by_md5`. */
export function md5Hex(input: string): string {
  const bytes = new TextEncoder().encode(input)
  const bitLen = bytes.length * 8
  const paddedLen = (((bytes.length + 8) >> 6) + 1) << 6
  const buf = new Uint8Array(paddedLen)
  buf.set(bytes)
  buf[bytes.length] = 0x80
  const view = new DataView(buf.buffer)
  view.setUint32(paddedLen - 8, bitLen >>> 0, true)
  view.setUint32(paddedLen - 4, Math.floor(bitLen / 0x100000000) >>> 0, true)

  const s = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
    4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
    6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
  ]
  const k = new Uint32Array(64)
  for (let i = 0; i < 64; i++) k[i] = Math.floor(Math.abs(Math.sin(i + 1)) * 0x100000000) >>> 0

  let a0 = 0x67452301
  let b0 = 0xefcdab89
  let c0 = 0x98badcfe
  let d0 = 0x10325476

  for (let off = 0; off < paddedLen; off += 64) {
    const m = new Uint32Array(16)
    for (let j = 0; j < 16; j++) m[j] = view.getUint32(off + j * 4, true)
    let a = a0
    let b = b0
    let c = c0
    let d = d0
    for (let i = 0; i < 64; i++) {
      let f: number
      let g: number
      if (i < 16) {
        f = (b & c) | (~b & d)
        g = i
      } else if (i < 32) {
        f = (d & b) | (~d & c)
        g = (5 * i + 1) % 16
      } else if (i < 48) {
        f = b ^ c ^ d
        g = (3 * i + 5) % 16
      } else {
        f = c ^ (b | ~d)
        g = (7 * i) % 16
      }
      const sum = (a + f + k[i] + m[g]) >>> 0
      a = d
      d = c
      c = b
      b = (b + ((sum << s[i]) | (sum >>> (32 - s[i])))) >>> 0
    }
    a0 = (a0 + a) >>> 0
    b0 = (b0 + b) >>> 0
    c0 = (c0 + c) >>> 0
    d0 = (d0 + d) >>> 0
  }
  const out = new Uint8Array(16)
  const outView = new DataView(out.buffer)
  outView.setUint32(0, a0, true)
  outView.setUint32(4, b0, true)
  outView.setUint32(8, c0, true)
  outView.setUint32(12, d0, true)
  return bytesToHex(out)
}

const DEFAULT_BAKONG_API_URL = "https://api-bakong.nbc.gov.kh/v1/check_transaction_by_md5"

/** Queries NBC Bakong Open API (`check_transaction_by_md5`) to confirm a dynamic KHQR payment. */
type Verification = { result: "verified"; transaction: string } | { result: "pending" | "unavailable" | "mismatch" }

export async function checkBakongPayment(order: OrderRecord, env: LicenseEnv, fetcher: typeof fetch = fetch) {
  const result = await verifyPayment(order, env, fetcher)
  return result.result === "verified" ? result.transaction : null
}

async function verifyPayment(
  order: OrderRecord,
  env: LicenseEnv,
  fetcher: typeof fetch = fetch,
): Promise<Verification> {
  if (env.staging) {
    if (order.khqrPayload !== "SOOR-STAGING-NONPAYABLE-" + order.orderId) return { result: "unavailable" }
    return { result: "verified", transaction: "staging-" + order.orderId }
  }
  const merchant = env.ABA_MERCHANT_ACCOUNT?.trim().toLowerCase()
  if (!merchant || md5Hex(order.khqrPayload) !== order.khqrMd5) return { result: "unavailable" }
  const token = env.BAKONG_API_TOKEN?.trim()
  if (!token) return { result: "unavailable" }
  const endpoint = DEFAULT_BAKONG_API_URL
  try {
    const res = await fetcher(endpoint, {
      method: "POST",
      redirect: "manual",
      signal: AbortSignal.timeout(8000),
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ md5: order.khqrMd5 }),
    })
    if (!res.ok) return { result: "unavailable" }
    const body = await res.json() as { responseCode?: unknown; data?: Record<string, unknown> }
    const tx = body?.data
    if (body?.responseCode === 1 && tx == null) return { result: "pending" }
    if (body?.responseCode !== 0 || !tx || typeof tx.hash !== "string" || !tx.hash.trim()) return { result: "unavailable" }
    if (typeof tx.toAccountId !== "string" || typeof tx.currency !== "string" || typeof tx.amount !== "number") {
      return { result: "unavailable" }
    }
    const expected = order.currency === "KHR" ? order.amountKhr : order.amountUsd
    if (tx.toAccountId.toLowerCase() !== merchant || tx.currency !== order.currency || tx.amount !== expected || !(expected > 0)) {
      return { result: "mismatch" }
    }
    return { result: "verified", transaction: tx.hash.trim().toLowerCase() }
  } catch {
    return { result: "unavailable" }
  }
}

/** Standard EMVCo CRC-16/CCITT-FALSE (poly 0x1021, init 0xFFFF) used by NBC Bakong KHQR. */
export function crc16Ccitt(data: string): string {
  const bytes = new TextEncoder().encode(data)
  let crc = 0xffff
  for (const b of bytes) {
    crc ^= b << 8
    for (let i = 0; i < 8; i++) {
      crc = (crc & 0x8000) !== 0 ? ((crc << 1) ^ 0x1021) & 0xffff : (crc << 1) & 0xffff
    }
  }
  return crc.toString(16).toUpperCase().padStart(4, "0")
}

/** Builds a dynamic EMVCo / NBC Bakong KHQR string (Tag 29 Individual or Tag 30 Merchant). */
export function buildBakongKhqr(params: {
  merchantAccount: string
  merchantId?: string
  acquiringBank?: string
  merchantName: string
  merchantCity: string
  mcc?: string
  tag62Extra?: string
  amount: number
  currency: "USD" | "KHR"
  billNumber: string
}): string {
  const isMerchant = Boolean(params.merchantId?.trim())
  const accountTag = isMerchant ? "30" : "29"
  const merchantInfo = isMerchant
    ? tlv("00", params.merchantAccount) +
      tlv("01", params.merchantId!.trim()) +
      tlv("02", (params.acquiringBank ?? "ABA Bank").trim())
    : tlv("00", params.merchantAccount)
  const currencyCode = params.currency === "KHR" ? "116" : "840"
  const amountStr = params.currency === "KHR" ? Math.round(params.amount).toString() : params.amount.toFixed(2)
  const additionalData =
    tlv("01", params.billNumber) +
    tlv("07", "SOOR-APP") +
    (params.tag62Extra?.trim() ?? "")
  const body =
    tlv("00", "01") + // Payload Format Indicator
    tlv("01", "12") + // Dynamic QR (one-time)
    tlv(accountTag, merchantInfo) + // Bakong Individual (29) or Merchant (30) Account
    tlv("52", params.mcc?.trim() || "5734") + // MCC
    tlv("53", currencyCode) +
    tlv("54", amountStr) +
    tlv("58", "KH") +
    tlv("59", params.merchantName.slice(0, 25)) +
    tlv("60", params.merchantCity.slice(0, 15)) +
    tlv("62", additionalData) +
    "6304"
  return `${body}${crc16Ccitt(body)}`
}

async function importSigningKey(env: LicenseEnv): Promise<CryptoKey> {
  const seedHex = env.LICENSE_SIGNING_SEED_HEX?.trim()
  if (!seedHex || !/^[0-9a-f]{64}$/i.test(seedHex)) throw new Error("Missing signing configuration")
  const seed = hexToBytes(seedHex)
  if (seed.length !== 32) throw new Error("LICENSE_SIGNING_SEED_HEX must be 32 bytes")
  const pkcs8 = new Uint8Array(ED25519_PKCS8_PREFIX.length + 32)
  pkcs8.set(ED25519_PKCS8_PREFIX, 0)
  pkcs8.set(seed, ED25519_PKCS8_PREFIX.length)
  const key = await crypto.subtle.importKey("pkcs8", pkcs8, { name: "Ed25519" }, false, ["sign"])
  // A valid but incorrect seed would otherwise take payments for unusable licenses.
  const verifier = await crypto.subtle.importKey("raw", hexToBytes(env.verificationKey), "Ed25519", false, ["verify"])
  const probe = new TextEncoder().encode("SOOR licensing key check")
  const proof = await crypto.subtle.sign("Ed25519", key, probe)
  if (!await crypto.subtle.verify("Ed25519", verifier, proof, probe)) throw new Error("Signing key mismatch")
  return key
}

export async function signLicenseKey(claims: LicenseClaims, env: LicenseEnv): Promise<string> {
  const key = await importSigningKey(env)
  const payloadBytes = new TextEncoder().encode(JSON.stringify(claims))
  const payloadB64 = base64UrlEncode(payloadBytes)
  const sigBuf = await crypto.subtle.sign("Ed25519", key, new TextEncoder().encode(payloadB64))
  const sigB64 = base64UrlEncode(new Uint8Array(sigBuf))
  return `SOOR-1.${payloadB64}.${sigB64}`
}

export async function hmacSha256Hex(secret: string, message: string): Promise<string> {
  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  )
  const sig = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(message))
  return bytesToHex(new Uint8Array(sig))
}

function timingSafeEqual(a: string, b: string): boolean {
  if (a.length !== b.length) return false
  let diff = 0
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i)
  return diff === 0
}

function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
    },
  })
}

async function digest(token: string) {
  return bytesToHex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(token))))
}

async function boundedBody(request: Request): Promise<string | null> {
  const reader = request.body?.getReader()
  if (!reader) return null
  const bytes = new Uint8Array(8192)
  let size = 0
  while (true) {
    const { done, value } = await reader.read()
    if (done) break
    if (size + value.length > bytes.length) {
      await reader.cancel()
      return null
    }
    bytes.set(value, size)
    size += value.length
  }
  return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes.subarray(0, size))
}

function parseObject(text: string): Record<string, unknown> | null {
  try {
    const body = JSON.parse(text)
    return body && typeof body === "object" && !Array.isArray(body) ? body : null
  } catch {
    return null
  }
}

async function createOrder(request: Request, env: LicenseEnv, body: Record<string, unknown>) {
  if (body.checkoutVersion !== 2) return json({ error: "Update SOOR before paying" }, 409)
  const plan = PLANS.find(p => p.id === (body.planId === undefined ? "lifetime_kh" : body.planId))
  const currency = body.currency === undefined ? "USD" : body.currency
  if (!plan || plan.paymentRail !== "ABA_KHQR" || (currency !== "KHR" && currency !== "USD") ||
      Object.keys(body).some(k => !["checkoutVersion", "planId", "currency", "holder", "deviceId"].includes(k)) ||
      [body.holder, body.deviceId].some(v => v !== undefined && (typeof v !== "string" || v.length > 64))) {
    return json({ error: "Invalid order" }, 400)
  }
  const merchantAccount = env.ABA_MERCHANT_ACCOUNT?.trim()
  if (!merchantAccount || (!env.staging && !env.BAKONG_API_TOKEN?.trim())) return json({ error: "Checkout unavailable" }, 503)
  // Check key availability before displaying a payable QR.
  await importSigningKey(env)
  const now = Math.floor(Date.now() / 1000)
  const orderId = "SOOR-" + bytesToHex(crypto.getRandomValues(new Uint8Array(10)))
  const accessToken = bytesToHex(crypto.getRandomValues(new Uint8Array(32)))
  const khqrPayload = env.staging ? "SOOR-STAGING-NONPAYABLE-" + orderId : buildBakongKhqr({
    merchantAccount, merchantId: env.ABA_MERCHANT_ID, acquiringBank: env.ABA_ACQUIRING_BANK,
    merchantName: env.ABA_MERCHANT_NAME ?? "SOOR Khmer Voice",
    merchantCity: env.ABA_MERCHANT_CITY ?? "PHNOM PENH",
    mcc: env.ABA_MCC, tag62Extra: env.ABA_TAG62_EXTRA,
    amount: currency === "KHR" ? plan.amountKhr : plan.amountUsd, currency, billNumber: orderId,
  })
  const payLink = env.staging ? undefined : env.ABA_PAY_LINK?.trim()
  const order: OrderRecord = {
    orderId, planId: plan.id, holder: typeof body.holder === "string" ? body.holder : "SOOR User",
    amountUsd: plan.amountUsd, amountKhr: plan.amountKhr, currency,
    khqrPayload, khqrMd5: md5Hex(khqrPayload),
    payLink: payLink?.startsWith("https://") ? payLink : undefined,
    status: "pending", createdAt: now, expiresAt: now + ORDER_TTL_SECS,
    accessHash: await digest(accessToken),
  }
  await env.orders.create(orderId, JSON.stringify(order), order.expiresAt)
  env.metric?.("created")
  return json({
    orderId, accessToken, planId: plan.id, currency, amountUsd: plan.amountUsd, amountKhr: plan.amountKhr,
    khqrPayload, payLink: order.payLink, status: order.status, expiresAt: order.expiresAt,
    checkoutUrl: new URL(`${SOOR_BASE_PATH}/pay/${orderId}`, request.url).href,
  }, 201)
}

async function readOrder(env: LicenseEnv, id: string): Promise<OrderRecord | null> {
  const raw = await env.orders.read(id)
  if (!raw) return null
  const order: OrderRecord = JSON.parse(raw)
  if (order.status === "pending" && Date.now() >= order.expiresAt * 1000) order.status = "expired"
  return order
}

async function confirm(order: OrderRecord, env: LicenseEnv, fetcher: typeof fetch, late = false) {
  const now = Math.floor(Date.now() / 1000)
  if (order.status === "paid" || (!late && order.status !== "pending") ||
      !await env.orders.reserve(order.orderId, now, late ? 3600 : BAKONG_CHECK_COOLDOWN_SECS, late)) return "skipped"
  const payment = await verifyPayment(order, env, fetcher)
  const issued = Math.floor(Date.now() / 1000)
  if (payment.result === "mismatch") {
    await env.orders.flag(order.orderId, "payment_mismatch", issued)
    return "payment_mismatch"
  }
  if (payment.result !== "verified") return payment.result
  if (late || issued >= order.expiresAt) {
    await env.orders.flag(order.orderId, "late_payment", issued)
    return "late_payment"
  }
  const plan = PLANS.find(p => p.id === order.planId)
  if (!plan || plan.paymentRail !== "ABA_KHQR") return "unavailable"
  const licenseKey = await signLicenseKey({
    plan: plan.id, order_id: order.orderId, issued_at: issued,
    expires_at: plan.durationDays ? issued + plan.durationDays * 86400 : null,
    holder: order.holder,
  }, env)
  // Only the winning update is visible to clients. A transaction can settle one order.
  if (await env.orders.settle(order.orderId, payment.transaction, JSON.stringify({ ...order, status: "paid", licenseKey }), issued)) return "settled"
  if ((await readOrder(env, order.orderId))?.status === "paid") return "skipped"
  await env.orders.flag(order.orderId, "duplicate_reference", issued)
  return "duplicate_reference"
}

// Limit both provider calls and subrequests per invocation. Foreground polls
// and cron share the same atomic lease and unique transaction constraint.
export async function reconcile(env: LicenseEnv, fetcher: typeof fetch = fetch) {
  const now = Math.floor(Date.now() / 1000)
  const [active, expired] = await Promise.all([env.orders.due(now, 8, false), env.orders.due(now, 2, true)])
  const queue = [...active, ...expired]
  const totals: Record<string, number> = { scanned: queue.length }
  async function work() {
    for (let id = queue.shift(); id; id = queue.shift()) {
      try {
        const order = await readOrder(env, id)
        const outcome = order ? await confirm(order, env, fetcher, order.status === "expired") : "skipped"
        totals[outcome] = (totals[outcome] ?? 0) + 1
      } catch {
        totals.failed = (totals.failed ?? 0) + 1
      }
    }
  }
  await Promise.all([work(), work(), work()])
  return totals
}

async function recover(request: Request, env: LicenseEnv) {
  const raw = await boundedBody(request).catch(() => null)
  const id = raw && parseObject(raw)?.orderId
  const token = request.headers.get("Authorization")?.match(/^Bearer ([0-9a-f]{64})$/)?.[1]
  const denied = () => json({ error: "Recovery unavailable" }, 403)
  if (!token || typeof id !== "string" || !/^SOOR-[0-9a-f]{20}$/.test(id)) return denied()
  const order = await readOrder(env, id)
  const valid = timingSafeEqual(await digest(token), order?.accessHash ?? "0".repeat(64))
  if (!valid || !order || order.status !== "paid" || !order.licenseKey) return denied()
  env.metric?.("recovered")
  return json({ orderId: id, status: "paid", planId: order.planId, licenseKey: order.licenseKey })
}

export async function handleLicenseApi(request: Request, path: string, env: LicenseEnv, fetcher: typeof fetch = fetch): Promise<Response | null> {
  try {
    return await route(request, path, env, fetcher)
  } catch {
    return json({ error: "Checkout unavailable" }, 503)
  }
}

async function route(request: Request, path: string, env: LicenseEnv, fetcher: typeof fetch) {
  const get = request.method === "GET"
  if (request.method === "POST" && path === "/api/license/recover") return recover(request, env)
  if (get && path === "/api/license/operations/reviews") {
    const secret = env.REVIEW_TOKEN?.trim()
    if (!secret || secret.length < 32 || !timingSafeEqual(request.headers.get("Authorization") ?? "", "Bearer " + secret)) {
      return json({ error: "Unauthorized" }, 401)
    }
    const after = new URL(request.url).searchParams.get("after") ?? ""
    if (after && !/^SOOR-[0-9a-f]{20}$/.test(after)) return json({ error: "Invalid cursor" }, 400)
    return json({ reviews: await env.orders.reviews(after) })
  }
  if (get && path === "/api/license/plans") return json({ plans: PLANS })
  const page = get && path.startsWith("/pay/")
  const status = get && path === "/api/license/khqr/status"
  const summary = get && path === "/api/license/khqr/summary"
  const webhook = request.method === "POST" && path === "/api/license/khqr/webhook"
  const create = request.method === "POST" && path === "/api/license/khqr/create"
  if (!page && !status && !summary && !webhook && !create) return null

  let id: unknown = page ? path.slice(5) : new URL(request.url).searchParams.get("orderId")
  if (webhook || create) {
    const secret = env.ABA_PAYWAY_WEBHOOK_SECRET?.trim()
    if (webhook && !secret) return json({ error: "Webhook disabled" }, 503)
    const raw = await boundedBody(request).catch(() => null)
    if (raw === null) return json({ error: "Invalid request body" }, 400)
    if (webhook && secret) {
      const sig = request.headers.get("X-SOOR-Signature") ?? request.headers.get("X-PayWay-Signature") ?? ""
      if (!/^[a-f0-9]{64}$/i.test(sig) || !timingSafeEqual(sig.toLowerCase(), await hmacSha256Hex(secret, raw))) {
        return json({ error: "Invalid signature" }, 401)
      }
    }
    const body = parseObject(raw)
    if (!body) return json({ error: "Invalid body" }, 400)
    if (create) return createOrder(request, env, body)
    if (typeof body.status !== "string" || !["paid", "APPROVED", "0"].includes(body.status)) {
      return json({ error: "Invalid payment status" }, 400)
    }
    id = body.orderId
  }
  if (typeof id !== "string" || !/^SOOR-[0-9a-f]{20}$/.test(id)) return json({ error: "Invalid order" }, 400)
  const order = await readOrder(env, id)
  if (!order) return json({ error: "Unknown order" }, 404)
  if (page) {
    if (order.status === "review") return new Response("កំពុងពិនិត្យការទូទាត់។ សូមកុំទូទាត់ម្ដងទៀត។ · Payment under review. Do not pay again. Keep your receipt.", {
      status: 200, headers: { "Cache-Control": "no-store" },
    })
    if (order.status === "expired") return new Response("ផុតកំណត់ហើយ។ សូមបង្កើត KHQR ថ្មីក្នុង SOOR។ · Order expired. Return to SOOR to generate a new KHQR.", {
      status: 410, headers: { "Cache-Control": "no-store" },
    })
    const { licenseKey: _key, accessHash: _hash, holder: _holder, ...publicOrder } = order
    return new Response(renderCheckoutHtml(publicOrder, "/soor/api/license/khqr/summary", env.ABA_MERCHANT_NAME ?? "SOOR Khmer Voice"), {
      headers: { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
        "Referrer-Policy": "no-referrer", "Content-Security-Policy": "frame-ancestors 'none'; base-uri 'none'" },
    })
  }
  if (summary) return json({ status: order.status })
  if (status) {
    const token = request.headers.get("Authorization")?.match(/^Bearer ([0-9a-f]{64})$/)?.[1]
    if (!token || !timingSafeEqual(await digest(token), order.accessHash)) return json({ error: "Unauthorized" }, 401)
  }
  if (order.status === "pending") {
    const outcome = await confirm(order, env, fetcher)
    env.metric?.(outcome)
    if (outcome === "unavailable") return json({ error: "Payment verification unavailable" }, 503)
  }
  const current = order.status === "pending" ? await readOrder(env, id) : order
  if (!current) return json({ error: "Unknown order" }, 404)
  return json({
    orderId: id, status: current.status, expiresAt: current.expiresAt,
    ...(status ? { licenseKey: current.licenseKey ?? null } : {}),
  })
}
