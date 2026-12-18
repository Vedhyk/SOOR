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
  FILES?: R2Bucket
  ORDERS?: KVNamespace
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
  BAKONG_API_URL?: string
  LICENSE_SIGNING_SEED_HEX?: string
  ALLOW_TEST_AMOUNT?: string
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
  deviceId: string
  holder: string
  amountUsd: number
  amountKhr: number
  currency: "USD" | "KHR"
  khqrPayload: string
  khqrMd5: string
  checkoutUrl?: string
  payLink?: string
  status: "pending" | "paid" | "expired"
  createdAt: number
  expiresAt: number
  lastCheckedAt?: number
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
const memoryOrders = new Map<string, OrderRecord>()

// Deterministic dev/test Ed25519 PKCS#8 wrapper prefix for a 32-byte raw seed (RFC 8410).
const ED25519_PKCS8_PREFIX = new Uint8Array([
  0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06,
  0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
])

// Non-secret fallback test seed used ONLY when LICENSE_SIGNING_SEED_HEX is unset (local dev/tests).
const DEV_TEST_SEED_HEX = "534f4f522d6465762d6c6963656e73652d736565642d323032362d6b68717221"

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
export async function checkBakongPayment(
  order: OrderRecord,
  env: LicenseEnv,
  fetcher: typeof fetch = fetch,
): Promise<boolean> {
  const token = env.BAKONG_API_TOKEN?.trim()
  if (!token) return false
  const endpoint = env.BAKONG_API_URL?.trim() || DEFAULT_BAKONG_API_URL
  try {
    const res = await fetcher(endpoint, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ md5: order.khqrMd5 }),
    })
    if (!res.ok) return false
    const body = (await res.json()) as {
      responseCode?: number
      data?: { hash?: string; amount?: number; currency?: string; toAccountId?: string } | null
    }
    if (body.responseCode !== 0 || !body.data?.hash) return false
    const expectedAmount = order.currency === "KHR" ? order.amountKhr : order.amountUsd
    if (body.data.currency && body.data.currency.toUpperCase() !== order.currency) return false
    if (typeof body.data.amount === "number" && body.data.amount + 0.001 < expectedAmount) return false
    if (
      env.ABA_MERCHANT_ACCOUNT &&
      body.data.toAccountId &&
      body.data.toAccountId.toLowerCase() !== env.ABA_MERCHANT_ACCOUNT.toLowerCase()
    ) {
      return false
    }
    return true
  } catch {
    return false
  }
}

async function mintLicenseForOrder(order: OrderRecord, env: LicenseEnv): Promise<void> {
  if (!order.licenseKey) {
    const plan = PLANS.find((p) => p.id === order.planId) ?? PLANS[0]
    const now = Math.floor(Date.now() / 1000)
    const claims: LicenseClaims = {
      plan: plan.id,
      order_id: order.orderId,
      issued_at: now,
      expires_at: plan.durationDays ? now + plan.durationDays * 86_400 : null,
      holder: order.holder,
    }
    order.licenseKey = await signLicenseKey(claims, env)
  }
  order.status = "paid"
  await saveOrder(env, order)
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
  const seedHex = env.LICENSE_SIGNING_SEED_HEX ?? DEV_TEST_SEED_HEX
  const seed = hexToBytes(seedHex)
  if (seed.length !== 32) throw new Error("LICENSE_SIGNING_SEED_HEX must be 32 bytes")
  const pkcs8 = new Uint8Array(ED25519_PKCS8_PREFIX.length + 32)
  pkcs8.set(ED25519_PKCS8_PREFIX, 0)
  pkcs8.set(seed, ED25519_PKCS8_PREFIX.length)
  return crypto.subtle.importKey("pkcs8", pkcs8, { name: "Ed25519" }, false, ["sign"])
}

export async function signLicenseKey(claims: LicenseClaims, env: LicenseEnv = {}): Promise<string> {
  const key = await importSigningKey(env)
  const payloadBytes = new TextEncoder().encode(JSON.stringify(claims))
  const payloadB64 = base64UrlEncode(payloadBytes)
  const sigBuf = await crypto.subtle.sign("Ed25519", key, new TextEncoder().encode(payloadB64))
  const sigB64 = base64UrlEncode(new Uint8Array(sigBuf))
  return `SOOR-1.${payloadB64}.${sigB64}`
}

async function hmacSha256Hex(secret: string, message: string): Promise<string> {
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

async function saveOrder(env: LicenseEnv, order: OrderRecord): Promise<void> {
  memoryOrders.set(order.orderId, order)
  if (env.ORDERS) {
    await env.ORDERS.put(`order:${order.orderId}`, JSON.stringify(order), {
      expirationTtl: 86_400,
    })
  }
  if (env.FILES) {
    await env.FILES.put(`licenses/orders/${order.orderId}.json`, JSON.stringify(order), {
      httpMetadata: { contentType: "application/json" },
    })
  }
}

async function loadOrder(env: LicenseEnv, orderId: string): Promise<OrderRecord | null> {
  const cached = memoryOrders.get(orderId)
  if (cached) return cached
  if (env.ORDERS) {
    const raw = await env.ORDERS.get(`order:${orderId}`)
    if (raw) {
      const parsed = JSON.parse(raw) as OrderRecord
      memoryOrders.set(orderId, parsed)
      return parsed
    }
  }
  if (env.FILES) {
    const obj = await env.FILES.get(`licenses/orders/${orderId}.json`)
    if (obj) {
      const parsed = (await obj.json()) as OrderRecord
      memoryOrders.set(orderId, parsed)
      return parsed
    }
  }
  return null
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

export async function handleLicenseApi(request: Request, path: string, env: LicenseEnv): Promise<Response | null> {
  if (path.startsWith("/pay/") && request.method === "GET") {
    const orderId = decodeURIComponent(path.slice("/pay/".length)).trim()
    if (!orderId) return new Response("Missing order ID", { status: 400 })
    const order = await loadOrder(env, orderId)
    if (!order) return new Response("Order not found", { status: 404 })
    const html = renderCheckoutHtml(
      order,
      `${SOOR_BASE_PATH}/api/license/khqr/status`,
      env.ABA_MERCHANT_NAME ?? "SOOR Khmer Voice",
    )
    return new Response(html, {
      status: 200,
      headers: {
        "Content-Type": "text/html; charset=utf-8",
        "Cache-Control": "no-store",
      },
    })
  }

  if (!path.startsWith("/api/license")) return null

  if (path === "/api/license/plans" && request.method === "GET") {
    return json({ plans: PLANS })
  }

  if (path === "/api/license/khqr/create" && request.method === "POST") {
    let body: { planId?: string; deviceId?: string; holder?: string; currency?: "USD" | "KHR"; testAmountUsd?: number }
    try {
      body = (await request.json()) as typeof body
    } catch {
      return json({ error: "Invalid JSON body" }, 400)
    }
    const plan = PLANS.find((p) => p.id === (body.planId ?? "lifetime_kh"))
    if (!plan) return json({ error: "Unknown planId" }, 400)

    const now = Math.floor(Date.now() / 1000)
    const rand = bytesToHex(crypto.getRandomValues(new Uint8Array(4))).toUpperCase()
    const orderId = `SOOR-${now.toString(36).toUpperCase()}-${rand}`
    const currency = body.currency === "KHR" ? "KHR" : "USD"
    const overrideUsd =
      env.ALLOW_TEST_AMOUNT === "1" && typeof body.testAmountUsd === "number" && body.testAmountUsd > 0
        ? Math.round(body.testAmountUsd * 100) / 100
        : null
    const amountUsd = overrideUsd ?? plan.amountUsd
    const amountKhr = overrideUsd ? Math.max(100, Math.round(overrideUsd * 4000)) : plan.amountKhr
    const amount = currency === "KHR" ? amountKhr : amountUsd

    const khqrPayload = buildBakongKhqr({
      merchantAccount: env.ABA_MERCHANT_ACCOUNT ?? "soor@abaa",
      merchantId: env.ABA_MERCHANT_ID,
      acquiringBank: env.ABA_ACQUIRING_BANK,
      merchantName: env.ABA_MERCHANT_NAME ?? "SOOR Khmer Voice",
      merchantCity: env.ABA_MERCHANT_CITY ?? "PHNOM PENH",
      mcc: env.ABA_MCC,
      tag62Extra: env.ABA_TAG62_EXTRA,
      amount,
      currency,
      billNumber: orderId,
    })

    const reqUrl = new URL(request.url)
    const order: OrderRecord = {
      orderId,
      planId: plan.id,
      deviceId: (body.deviceId ?? "anonymous").slice(0, 64),
      holder: (body.holder ?? "SOOR User").slice(0, 64),
      amountUsd,
      amountKhr,
      currency,
      khqrPayload,
      khqrMd5: md5Hex(khqrPayload),
      checkoutUrl: `${reqUrl.origin}${SOOR_BASE_PATH}/pay/${encodeURIComponent(orderId)}`,
      payLink: env.ABA_PAY_LINK?.trim() || undefined,
      status: "pending",
      createdAt: now,
      expiresAt: now + ORDER_TTL_SECS,
    }
    await saveOrder(env, order)
    return json(order, 201)
  }

  if (path === "/api/license/khqr/status" && request.method === "GET") {
    const orderId = new URL(request.url).searchParams.get("orderId")?.trim()
    if (!orderId) return json({ error: "Missing orderId" }, 400)
    const order = await loadOrder(env, orderId)
    if (!order) return json({ error: "Order not found" }, 404)
    const now = Math.floor(Date.now() / 1000)
    if (order.status === "pending" && now > order.expiresAt) {
      order.status = "expired"
      await saveOrder(env, order)
    } else if (
      order.status === "pending" &&
      env.BAKONG_API_TOKEN &&
      now - (order.lastCheckedAt ?? 0) >= BAKONG_CHECK_COOLDOWN_SECS
    ) {
      order.lastCheckedAt = now
      const paid = await checkBakongPayment(order, env)
      if (paid) await mintLicenseForOrder(order, env)
      else await saveOrder(env, order)
    }
    return json({
      orderId: order.orderId,
      planId: order.planId,
      status: order.status,
      expiresAt: order.expiresAt,
      licenseKey: order.licenseKey ?? null,
    })
  }

  if (path === "/api/license/khqr/webhook" && request.method === "POST") {
    const rawBody = await request.text()
    const secret = env.ABA_PAYWAY_WEBHOOK_SECRET
    if (secret) {
      const provided = request.headers.get("X-SOOR-Signature") ?? request.headers.get("X-PayWay-Signature") ?? ""
      const expected = await hmacSha256Hex(secret, rawBody)
      if (!timingSafeEqual(provided.toLowerCase(), expected.toLowerCase())) {
        return json({ error: "Invalid webhook signature" }, 401)
      }
    }
    let payload: { orderId?: string; status?: string }
    try {
      payload = JSON.parse(rawBody) as typeof payload
    } catch {
      return json({ error: "Invalid JSON" }, 400)
    }
    const orderId = payload.orderId?.trim()
    if (!orderId) return json({ error: "Missing orderId" }, 400)
    const order = await loadOrder(env, orderId)
    if (!order) return json({ error: "Order not found" }, 404)

    if (payload.status === "paid" || payload.status === "APPROVED" || payload.status === "0") {
      await mintLicenseForOrder(order, env)
    }
    return json({ ok: true, orderId: order.orderId, status: order.status })
  }

  return json({ error: "Not found" }, 404)
}
