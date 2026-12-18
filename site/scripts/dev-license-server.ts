// Local Bun dev server for SOOR's self-hosted KHQR Checkout & Ed25519 Licensing Worker.
// Usage:
//   bun run site/scripts/dev-license-server.ts
// Then launch SOOR pointed at it:
//   SOOR_LICENSE_API=http://127.0.0.1:8787/soor/api/license target/app/SOOR.app/Contents/MacOS/soor

import { SOOR_BASE_PATH, handleLicenseApi, type LicenseEnv } from "../src/license"

const port = Number(process.env.PORT ?? "8787")

const env: LicenseEnv = {
  ABA_MERCHANT_ACCOUNT: process.env.ABA_MERCHANT_ACCOUNT,
  ABA_MERCHANT_ID: process.env.ABA_MERCHANT_ID,
  ABA_ACQUIRING_BANK: process.env.ABA_ACQUIRING_BANK,
  ABA_MERCHANT_NAME: process.env.ABA_MERCHANT_NAME,
  ABA_MERCHANT_CITY: process.env.ABA_MERCHANT_CITY,
  ABA_MCC: process.env.ABA_MCC,
  ABA_TAG62_EXTRA: process.env.ABA_TAG62_EXTRA,
  ABA_PAY_LINK: process.env.ABA_PAY_LINK,
  ABA_PAYWAY_WEBHOOK_SECRET: process.env.ABA_PAYWAY_WEBHOOK_SECRET,
  BAKONG_API_TOKEN: process.env.BAKONG_API_TOKEN,
  BAKONG_API_URL: process.env.BAKONG_API_URL,
  LICENSE_SIGNING_SEED_HEX: process.env.LICENSE_SIGNING_SEED_HEX,
  ALLOW_TEST_AMOUNT: process.env.ALLOW_TEST_AMOUNT,
}

function stripSoorBase(pathname: string): string {
  if (pathname.startsWith(`${SOOR_BASE_PATH}/`)) return pathname.slice(SOOR_BASE_PATH.length)
  return pathname
}

const server = Bun.serve({
  port,
  hostname: "127.0.0.1",
  async fetch(request) {
    const url = new URL(request.url)
    const path = stripSoorBase(url.pathname)
    const res = await handleLicenseApi(request, path, env)
    if (res) return res
    return new Response(`SOOR License Dev Server running. Try ${SOOR_BASE_PATH}/api/license/plans`, { status: 404 })
  },
})

console.log(`SOOR KHQR License dev server listening on http://127.0.0.1:${server.port}${SOOR_BASE_PATH}/api/license`)
