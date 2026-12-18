import { DurableObject } from "cloudflare:workers"
import { SqlOrders, type OrderStore, type ReviewReason } from "./src/order-store"

// Keep the payment reference constraint global across all orders.
export class OrderLedger extends DurableObject implements OrderStore {
  private orders = new SqlOrders((query, ...args) => this.ctx.storage.sql.exec(query, ...args))

  private lastMinute = -1

  async allow(bucket: string, minute: number, limit: number) {
    if (minute !== this.lastMinute) {
      this.orders.pruneLimits(minute)
      this.lastMinute = minute
    }
    return this.orders.allow(bucket, minute, limit)
  }

  async due(now: number, limit: number, late: boolean) {
    return this.orders.due(now, limit, late)
  }

  async flag(id: string, reason: ReviewReason, now: number) {
    return this.orders.flag(id, reason, now)
  }

  async reviews(after: string) {
    return this.orders.reviews(after)
  }

  async create(id: string, record: string, expires: number) {
    if (await this.ctx.storage.getAlarm() === null) {
      await this.ctx.storage.setAlarm(Date.now() + 86400000)
    }
    await this.orders.create(id, record, expires)
  }

  async alarm() {
    this.orders.purge(Math.floor(Date.now() / 1000))
    await this.ctx.storage.setAlarm(Date.now() + 86400000)
  }

  async read(id: string) {
    return this.orders.read(id)
  }

  async reserve(id: string, now: number, cooldown: number, late = false) {
    return this.orders.reserve(id, now, cooldown, late)
  }

  async settle(id: string, transaction: string, record: string, now: number) {
    return this.orders.settle(id, transaction, record, now)
  }
}
