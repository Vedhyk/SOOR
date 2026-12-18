import { SOOR_BASE_PATH, handleLicenseApi, hmacSha256Hex, reconcile, type LicenseEnv } from "./src/license"
import type { OrderLedger } from "./order-ledger"
export { OrderLedger } from "./order-ledger"

const productionPin = "dcbe90cd8d1877f04b4b00b0c3ff3a13a571acc2a84e8ed50a72ccb1ff3a3dcf"
type Env = Omit<LicenseEnv, "orders" | "verificationKey" | "staging" | "metric"> & {
  LEDGER: DurableObjectNamespace<OrderLedger>
  STAGE: "production" | "staging"
  STAGING_PUBLIC_KEY_HEX?: string
}

function environment(env: Env): LicenseEnv {
  if (env.STAGE !== "production" && env.STAGE !== "staging") throw new Error("Deployment stage required")
  const staging = env.STAGE === "staging"
  const verificationKey = staging ? env.STAGING_PUBLIC_KEY_HEX?.trim().toLowerCase() : productionPin
  if (!verificationKey || !/^[a-f0-9]{64}$/.test(verificationKey) || (staging && verificationKey === productionPin)) {
    throw new Error("Invalid stage key")
  }
  if (!env.RATE_LIMIT_SECRET || env.RATE_LIMIT_SECRET.length < 32) throw new Error("Rate limiter unavailable")
  return {
    ...env, staging, verificationKey,
    orders: env.LEDGER.getByName(staging ? "staging-orders-v1" : "orders-v1"),
    ABA_MERCHANT_ACCOUNT: staging ? "simulation" : env.ABA_MERCHANT_ACCOUNT,
    ABA_MERCHANT_NAME: staging ? "STAGING · DO NOT PAY" : env.ABA_MERCHANT_NAME,
    metric: event => console.log(JSON.stringify({ stage: env.STAGE, event })),
  }
}

const quotas: Record<string, number> = {
  create: 6, recover: 6, webhook: 120, reviews: 12, status: 90, summary: 90, page: 60, plans: 60,
}

function operation(path: string) {
  if (path.startsWith("/pay/")) return "page"
  switch (path) {
    case "/api/license/plans": return "plans"
    case "/api/license/recover": return "recover"
    case "/api/license/operations/reviews": return "reviews"
    case "/api/license/khqr/create": return "create"
    case "/api/license/khqr/webhook": return "webhook"
    case "/api/license/khqr/status": return "status"
    case "/api/license/khqr/summary": return "summary"
    default: return null
  }
}

async function serve(request: Request, env: Env) {
  const url = new URL(request.url)
  if (url.protocol !== "https:") return new Response("HTTPS required", { status: 403 })
  const path = url.pathname.startsWith(SOOR_BASE_PATH + "/") ? url.pathname.slice(SOOR_BASE_PATH.length) : url.pathname
  const service = environment(env)
  if (path === "/" || path === "/health") return Response.json({ ok: true, stage: env.STAGE })
  const route = operation(path)
  if (!route) return new Response("Not found", { status: 404 })
  const now = Math.floor(Date.now() / 1000)
  const minute = Math.floor(now / 60)
  // Cloudflare supplies this header at the edge. Never use caller-provided X-Forwarded-For.
  const source = request.headers.get("CF-Connecting-IP") ?? "unknown"
  const bucket = await hmacSha256Hex(env.RATE_LIMIT_SECRET!, JSON.stringify([route, minute, source]))
  const allowed = await service.orders.allow(bucket, minute, quotas[route])
  const response = allowed
    ? await handleLicenseApi(request, path, service) ?? new Response("Not found", { status: 404 })
    : new Response("Too many requests", {
        status: 429, headers: { "Retry-After": String(60 - now % 60), "Cache-Control": "no-store" },
      })
  console.log(JSON.stringify({ stage: env.STAGE, event: "request", route, status: response.status }))
  return response
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    try {
      return await serve(request, env)
    } catch {
      console.error('{"event":"service_unavailable"}')
      return new Response("Service unavailable", { status: 503, headers: { "Cache-Control": "no-store" } })
    }
  },
  async scheduled(_controller: ScheduledController, env: Env) {
    const totals = await reconcile(environment(env))
    console.log(JSON.stringify({ stage: env.STAGE, event: "reconciliation", ...totals }))
  },
}
