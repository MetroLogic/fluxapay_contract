import { deliverOnce, type FetchLike } from "./delivery";
import type { WebhookStore } from "./store";
import type { WebhookEnvelope } from "./types";

/**
 * DB-backed scheduler for pending webhook retries (Issue #1363).
 *
 * The webhook_delivery_log row is the source of truth. In-memory timers only
 * trigger work; on restart we reload due rows from the DB.
 */
export class PendingWebhookRetryScheduler {
  private timers = new Set<NodeJS.Timeout>();
  private readonly fetch: FetchLike;
  private readonly now: () => number;

  constructor(
    private readonly store: WebhookStore,
    deps: { fetch?: FetchLike; now?: () => number } = {},
  ) {
    this.fetch = deps.fetch ?? (globalThis.fetch as unknown as FetchLike);
    this.now = deps.now ?? Date.now;
  }

  scheduleRetry(input: {
    endpointId: string;
    eventType: string;
    paymentId: string | null;
    payload: WebhookEnvelope;
    delayMs: number;
    retryCount: number;
    livemode: boolean;
    error?: string | null;
  }): Promise<string> {
    const nextRetryAt = new Date(this.now() + Math.max(0, input.delayMs));
    return this.store.enqueuePendingWebhookRetry({
      endpointId: input.endpointId,
      eventType: input.eventType,
      paymentId: input.paymentId,
      payload: input.payload,
      nextRetryAt,
      retryCount: input.retryCount,
      livemode: input.livemode,
      error: input.error ?? null,
    }).then((id) => {
      this.scheduleTimer(id, Math.max(0, input.delayMs));
      return id;
    });
  }

  /** Load pending retries from DB (used on startup / restart recovery). */
  async recoverPendingRetries(limit = 100): Promise<number> {
    const due = await this.store.listDuePendingWebhookRetries(limit);
    for (const row of due) {
      // Due now (or past due) — schedule immediate retry.
      this.scheduleTimer(row.id, 0);
    }
    return due.length;
  }

  private scheduleTimer(id: string, delayMs: number): void {
    const timer = setTimeout(() => {
      this.timers.delete(timer);
      void this.runOne(id).catch(() => {
        // Leave row pending for next recovery/sweep; DB remains source of truth.
      });
    }, delayMs);
    this.timers.add(timer);
  }

  private async runOne(id: string): Promise<void> {
    const due = await this.store.listDuePendingWebhookRetries(1000);
    const row = due.find((r) => r.id === id);
    if (!row || !row.payload) return;

    const endpoint = await this.store.getEndpoint(row.endpoint_id);
    if (!endpoint || !endpoint.enabled) {
      await this.store.markPendingWebhookRetryDone(id, "endpoint unavailable");
      return;
    }

    const result = await deliverOnce(endpoint, row.payload, row.retry_count + 1, {
      fetch: this.fetch,
      now: this.now,
    });
    await this.store.recordAttempt(result.attempt);
    if (result.attempt.success) {
      await this.store.markPendingWebhookRetryDone(id, null);
      return;
    }

    // Re-persist next retry (DB source of truth). Keep simple backoff.
    const nextDelay = Math.min(60_000 * Math.max(1, row.retry_count + 1), 300_000);
    await this.store.markPendingWebhookRetryDone(id, result.attempt.responseBody);
    await this.scheduleRetry({
      endpointId: row.endpoint_id,
      eventType: row.event_type,
      paymentId: row.payment_id,
      payload: row.payload,
      delayMs: nextDelay,
      retryCount: row.retry_count + 1,
      livemode: row.livemode,
      error: result.attempt.responseBody,
    });
  }

  stop(): void {
    for (const timer of this.timers) clearTimeout(timer);
    this.timers.clear();
  }
}
