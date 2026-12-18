// Standalone Cloudflare Worker entrypoint for SOOR KHQR Checkout & Ed25519 Licensing.
// Deployed independently to `https://soor-license.<account>.workers.dev` (zero custom domain needed).

import { SOOR_BASE_PATH, handleLicenseApi, type LicenseEnv } from "./src/license"

function normalizePath(pathname: string): string {
  if (pathname.startsWith(`${SOOR_BASE_PATH}/`)) {
    return pathname.slice(SOOR_BASE_PATH.length)
  }
  return pathname
}

export default {
  async fetch(request: Request, env: LicenseEnv): Promise<Response> {
    const url = new URL(request.url)
    const path = normalizePath(url.pathname)
    const res = await handleLicenseApi(request, path, env)
    if (res) return res
    if (path === "/" || path === "/health") {
      return new Response(
        JSON.stringify({ ok: true, service: "soor-license", routes: ["/soor/api/license/plans", "/soor/api/license/khqr/create", "/soor/pay/:orderId"] }),
        { status: 200, headers: { "Content-Type": "application/json; charset=utf-8" } },
      )
    }
    return new Response("Not found", { status: 404 })
  },
}
