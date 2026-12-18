import { Database } from "bun:sqlite"
import { SqlOrders } from "../src/order-store"

export function localOrders() {
  const db = new Database(":memory:")
  return new SqlOrders((query, ...args) => db.query(query).all(...args) as Record<string, unknown>[])
}
