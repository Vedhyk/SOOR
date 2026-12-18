import { describe, expect, test } from "bun:test"
import { buildBakongKhqr, checkBakongPayment, crc16Ccitt, handleLicenseApi, md5Hex } from "./src/license"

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

  test("full KHQR lifecycle: create -> pending -> signed webhook -> paid + Ed25519 license key", async () => {
    const env = { ABA_PAYWAY_WEBHOOK_SECRET: "test-webhook-secret" }

    // 1. Fetch localized plans
    const plansRes = await handleLicenseApi(new Request("https://soor.kh/api/license/plans"), "/api/license/plans", env)
    expect(plansRes?.status).toBe(200)
    const plansJson = (await plansRes!.json()) as { plans: { id: string; amountUsd: number; durationDays: number | null }[] }
    expect(plansJson.plans.find((p) => p.id === "lifetime_kh")?.amountUsd).toBe(9.99)
    expect(plansJson.plans.find((p) => p.id === "pro_monthly_kh")?.amountUsd).toBe(1.99)
    expect(plansJson.plans.find((p) => p.id === "pro_yearly_kh")?.amountUsd).toBe(7.99)
    expect(plansJson.plans.find((p) => p.id === "pro_yearly_kh")?.durationDays).toBe(365)

    // 2. Create KHQR order
    const createRes = await handleLicenseApi(
      new Request("https://soor.kh/api/license/khqr/create", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ planId: "lifetime_kh", deviceId: "mac-001", holder: "Mengkhy" }),
      }),
      "/api/license/khqr/create",
      env,
    )
    expect(createRes?.status).toBe(201)
    const order = (await createRes!.json()) as { orderId: string; status: string; khqrPayload: string }
    expect(order.status).toBe("pending")
    expect(order.khqrPayload).toContain("54049.99")

    // 3. Reject unsigned webhook
    const badWebhook = await handleLicenseApi(
      new Request("https://soor.kh/api/license/khqr/webhook", {
        method: "POST",
        body: JSON.stringify({ orderId: order.orderId, status: "paid" }),
      }),
      "/api/license/khqr/webhook",
      env,
    )
    expect(badWebhook?.status).toBe(401)

    // 4. Accept signed webhook and mint Ed25519 license key
    const webhookBody = JSON.stringify({ orderId: order.orderId, status: "paid" })
    const sig = await hmacHex(env.ABA_PAYWAY_WEBHOOK_SECRET, webhookBody)
    const okWebhook = await handleLicenseApi(
      new Request("https://soor.kh/api/license/khqr/webhook", {
        method: "POST",
        headers: { "X-SOOR-Signature": sig },
        body: webhookBody,
      }),
      "/api/license/khqr/webhook",
      env,
    )
    expect(okWebhook?.status).toBe(200)

    // 5. Poll status returns paid + SOOR-1 Ed25519 license key
    const statusRes = await handleLicenseApi(
      new Request(`https://soor.kh/api/license/khqr/status?orderId=${order.orderId}`),
      "/api/license/khqr/status",
      env,
    )
    expect(statusRes?.status).toBe(200)
    const statusJson = (await statusRes!.json()) as { status: string; licenseKey: string }
    expect(statusJson.status).toBe("paid")
    expect(statusJson.licenseKey.startsWith("SOOR-1.")).toBe(true)
    expect(statusJson.licenseKey.split(".").length).toBe(3)
  })

  test("verifies NBC Bakong Open API check_transaction_by_md5 and rejects underpayment", async () => {
    // RFC 1321 standard test vector
    expect(md5Hex("abc")).toBe("900150983cd24fb0d6963f7d28e17f72")

    const order = {
      orderId: "SOOR-BAKONG-01",
      planId: "lifetime_kh" as const,
      deviceId: "mac-002",
      holder: "Mengkhy",
      amountUsd: 9.99,
      amountKhr: 40_000,
      currency: "USD" as const,
      khqrPayload: "000201010212...",
      khqrMd5: md5Hex("000201010212..."),
      status: "pending" as const,
      createdAt: 1_766_000_000,
      expiresAt: 1_766_000_900,
    }
    const env = { BAKONG_API_TOKEN: "test-bakong-jwt", ABA_MERCHANT_ACCOUNT: "soor@abaa" }

    // 1. Underpayment rejected
    const underpaid = await checkBakongPayment(order, env, (async () =>
      new Response(
        JSON.stringify({
          responseCode: 0,
          data: { hash: "abc123", amount: 1.0, currency: "USD", toAccountId: "soor@abaa" },
        }),
      )) as unknown as typeof fetch)
    expect(underpaid).toBe(false)

    // 2. Pending (responseCode 1) rejected
    const pending = await checkBakongPayment(order, env, (async () =>
      new Response(JSON.stringify({ responseCode: 1, data: null }))) as unknown as typeof fetch)
    expect(pending).toBe(false)

    // 3. Exact paid transaction verified
    const paid = await checkBakongPayment(order, env, (async () =>
      new Response(
        JSON.stringify({
          responseCode: 0,
          data: { hash: "txhash999", amount: 9.99, currency: "USD", toAccountId: "soor@abaa" },
        }),
      )) as unknown as typeof fetch)
    expect(paid).toBe(true)
  })

  test("renders self-hosted KHQR checkout page SVG with SOOR signature and ABA Merchant Tag 30", async () => {
    const env = {
      ABA_MERCHANT_ACCOUNT: "abaakhppxxx@abaa",
      ABA_MERCHANT_ID: "123456789012345",
      ABA_ACQUIRING_BANK: "ABA Bank",
      ABA_MERCHANT_NAME: "SOOR Studio",
      ABA_PAY_LINK: "https://link.payway.com.kh/TESTLINK",
    }

    const createRes = await handleLicenseApi(
      new Request("https://soor.kh/soor/api/license/khqr/create", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ planId: "lifetime_kh" }),
      }),
      "/api/license/khqr/create",
      env,
    )
    expect(createRes?.status).toBe(201)
    const order = (await createRes!.json()) as {
      orderId: string
      checkoutUrl: string
      payLink: string
      khqrPayload: string
    }
    expect(order.checkoutUrl).toBe(`https://soor.kh/soor/pay/${order.orderId}`)
    expect(order.payLink).toBe("https://link.payway.com.kh/TESTLINK")
    expect(order.khqrPayload).toContain("3051")

    const pageRes = await handleLicenseApi(new Request(order.checkoutUrl), `/pay/${order.orderId}`, env)
    expect(pageRes?.status).toBe(200)
    const html = await pageRes!.text()
    expect(html).toContain("<svg")
    expect(html).toContain(order.orderId)
    expect(html).toContain("https://link.payway.com.kh/TESTLINK")
    expect(html).toContain("soor-mark")
  })
})
