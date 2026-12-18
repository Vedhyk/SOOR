// Local browser fixture. No network or system clipboard is needed.
import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { chromium } from "playwright"

const bundle = execFileSync("bun", ["build", "src/license-checkout.ts", "--target=browser"])
const { renderCheckoutHtml } = await import("data:text/javascript;base64," + bundle.toString("base64"))
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_EXECUTABLE_PATH })
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 740 }, reducedMotion: "reduce" })
  const payload = "000201010212A&B<'test'>"
  const html = renderCheckoutHtml({
    khqrPayload: payload, orderId: "SOOR-01234567890123456789", amountUsd: 1.99, amountKhr: 8000,
    currency: "USD", planId: "pro_monthly_kh", expiresAt: Math.floor(Date.now() / 1000) + 900, status: "pending",
  }, "/summary", "Test & Merchant")
  await page.route("**/*", route => route.fulfill({ contentType: "text/html", body: html }))
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", { value: {
      async writeText(value) {
        if (window.copied) throw new Error("clipboard denied")
        window.copied = value
      },
    } })
    window.fetch = async () => {
      window.attempt = (window.attempt || 0) + 1
      return window.attempt === 1 ? new Response("", { status: 503 }) : Response.json({ status: "paid" })
    }
  })
  await page.clock.install()
  await page.goto("https://example.test/checkout")
  const copy = page.locator("#copy-khqr")
  await copy.click()
  assert.equal(await page.evaluate(() => window.copied), payload)
  await copy.click()
  assert.match(await copy.innerText(), /Copy failed/)
  assert.match(await page.locator(".price-sub").innerText(), /ប្រចាំខែ/)
  for (const width of [320, 390, 1024]) {
    await page.setViewportSize({ width, height: 740 })
    assert.ok(await page.locator(".card").evaluate(el => el.scrollWidth <= el.clientWidth))
  }
  await page.clock.fastForward(4100)
  await page.getByText(/Reconnecting/).waitFor({ timeout: 3000 })
  await page.clock.fastForward(10100)
  await page.getByText(/Payment confirmed/).waitFor({ timeout: 3000 })
  assert.ok(await copy.isHidden())
  assert.ok(await page.locator("#qr-section").isHidden())
  await page.clock.fastForward(20000)
  assert.equal(await page.evaluate(() => window.attempt), 2)
  console.log("Checkout clipboard, Khmer copy, layout, retry and paid state passed")
} finally {
  await browser.close()
}
