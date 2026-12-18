// Only the private licensing Worker binds the ledger. Each transition is one atomic SQL statement.
export type ReviewReason = "late_payment" | "duplicate_reference" | "payment_mismatch"
export type Review = { orderId: string; reason: ReviewReason; detectedAt: number }
export interface OrderStore {
  allow(bucket: string, minute: number, limit: number): Promise<boolean>
  due(now: number, limit: number, late: boolean): Promise<string[]>
  flag(id: string, reason: ReviewReason, now: number): Promise<void>
  reviews(after: string): Promise<Review[]>
  create(id: string, record: string, expires: number): Promise<void>
  read(id: string): Promise<string | null>
  reserve(id: string, now: number, cooldown: number, late?: boolean): Promise<boolean>
  settle(id: string, transaction: string, record: string, now: number): Promise<boolean>
}

type Execute = (sql: string, ...args: (string | number)[]) => Iterable<Record<string, unknown>>

export class SqlOrders implements OrderStore {
  constructor(private readonly execute: Execute) {
    execute(`CREATE TABLE IF NOT EXISTS orders (
      id TEXT PRIMARY KEY, record TEXT NOT NULL, expires INTEGER NOT NULL,
      next_check INTEGER DEFAULT 0, payment TEXT UNIQUE
    )`)
    execute("CREATE INDEX IF NOT EXISTS pending_expiry ON orders(expires) WHERE payment IS NULL")
    this.execute("CREATE INDEX IF NOT EXISTS pending_check ON orders(next_check,expires) WHERE payment IS NULL")
    this.execute("CREATE TABLE IF NOT EXISTS limits (bucket TEXT PRIMARY KEY, minute INTEGER, hits INTEGER)")
    this.execute("CREATE INDEX IF NOT EXISTS limit_expiry ON limits(minute)")
    this.execute("CREATE TABLE IF NOT EXISTS review (id TEXT PRIMARY KEY, reason TEXT, detected INTEGER)")
  }

  async allow(bucket: string, minute: number, limit: number) {
    const rows = this.execute(`INSERT INTO limits VALUES (?,?,1)
      ON CONFLICT(bucket) DO UPDATE SET hits=hits+1 WHERE hits < ? RETURNING hits`, bucket, minute, limit)
    return [...rows].length === 1
  }

  // Distinct queues keep a provider outage from starving still-payable orders.
  async due(now: number, limit: number, late: boolean) {
    const range = late ? "expires<=? AND expires>?" : "expires>?"
    const times = late ? [now, now - 86400] : [now]
    return [...this.execute(`SELECT id FROM orders WHERE payment IS NULL AND ${range}
      AND next_check<=? AND id NOT IN (SELECT id FROM review)
      ORDER BY next_check, expires, id LIMIT ?`, ...times, now, limit)].map(row => String(row.id))
  }

  async flag(id: string, reason: ReviewReason, now: number) {
    this.execute(`INSERT OR IGNORE INTO review SELECT id,?,? FROM orders
      WHERE id=? AND payment IS NULL`, reason, now, id)
  }

  async reviews(after: string) {
    return [...this.execute(`SELECT review.id,reason,detected FROM review JOIN orders USING(id)
      WHERE payment IS NULL AND review.id>? ORDER BY review.id LIMIT 50`, after)]
      .map(row => ({ orderId: String(row.id), reason: row.reason as ReviewReason, detectedAt: Number(row.detected) }))
  }

  pruneLimits(minute: number) {
    this.execute("DELETE FROM limits WHERE minute < ?", minute - 1)
  }

  async create(id: string, record: string, expires: number) {
    this.execute("INSERT INTO orders(id,record,expires) VALUES (?,?,?)", id, record, expires)
  }

  async read(id: string) {
    const [row] = this.execute(`SELECT record,reason FROM orders LEFT JOIN review USING(id) WHERE id=?`, id)
    if (row?.reason) return JSON.stringify({ ...JSON.parse(String(row.record)), status: "review" })
    return row ? String(row.record) : null
  }

  async reserve(id: string, now: number, cooldown: number, late = false) {
    return [...this.execute(`UPDATE orders SET next_check=?
      WHERE id=? AND payment IS NULL AND expires>? AND next_check<=?
      AND id NOT IN (SELECT id FROM review) RETURNING id`,
      now + cooldown, id, late ? now - 86400 : now, now)].length === 1
  }

  async settle(id: string, transaction: string, record: string, now: number) {
    return [...this.execute(`UPDATE OR IGNORE orders SET payment=?,record=?
      WHERE id=? AND payment IS NULL AND expires>? RETURNING id`,
      transaction, record, id, now)].length === 1
  }

  purge(now: number) {
    this.pruneLimits(Math.floor(now / 60))
    this.execute("DELETE FROM orders WHERE payment IS NULL AND expires < ? AND id NOT IN (SELECT id FROM review)", now - 86400)
    this.execute("DELETE FROM orders WHERE payment IS NULL AND expires < ?", now - 30 * 86400)
    this.execute("DELETE FROM review WHERE id NOT IN (SELECT id FROM orders WHERE payment IS NULL)")
  }
}
