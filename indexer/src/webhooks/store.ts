import { randomBytes, randomUUID } from "node:crypto";
import type { Pool } from "pg";
import type {
  DeliveryAttempt,
  DeliveryLogRow,
  WebhookEndpoint,
  WebhookEnvelope,
} from "./types";

/**
 * Persistence for webhook endpoints and the delivery log (Issues #808, #810).
 */

/**
 * Idempotency key included in every webhook payload so merchants can
 * deduplicate retried deliveries (Issue: duplicate webhook delivery).
 */
export function buildEventId(paymentId: string, eventType: string): string {
  return `${paymentId}:${eventType}`;
}

/** Test deliveries allowed per endpoint per hour (Issue #808). */
export const TEST_DELIVERY_LIMIT_PER_HOUR = 5;

/** Delivery log retention (Issue #810). */
export const DELIVERY_LOG_RETENTION_DAYS = 30;

/** Upper bound on a delivery listing page. */
export const MAX_DELIVERY_PAGE_SIZE = 100;
export const DEFAULT_DELIVERY_PAGE_SIZE = 20;

/**
 * DLQ claim lease (Issue #1258).
 *
 * A worker owns a claimed row until the lease lapses. The default is well
 * above the 10s delivery timeout plus a database round trip, so a live worker
 * never loses its claim mid-delivery, while a worker that exits still has its
 * rows reclaimed promptly by the next sweep.
 */
export const DEFAULT_WEBHOOK_CLAIM_LEASE_MS = 120_000;

/** Rows one sweep may claim. */
export const MAX_WEBHOOK_CLAIM_BATCH = 100;

/** A DLQ row this worker holds the lease for, with its fencing token. */
export interface ClaimedWebhookRetry {
  id: number;
  eventId: string;
  endpointId: string;
  payload: WebhookEnvelope;
  retryCount: number;
  /** Fences completion: writes only apply while the worker still owns the row. */
  claimToken: string;
}

export class WebhookStore {
  constructor(private readonly pool: Pool) {}

  async listEndpoints(merchantId: string): Promise<WebhookEndpoint[]> {
    const { rows } = await this.pool.query(
      `SELECT id, merchant_id, url, signing_secret, event_types, enabled,
              COALESCE(signing_algorithm, 'hmac_sha256') AS signing_algorithm,
              COALESCE(max_retries, 3) AS max_retries,
              COALESCE(initial_delay_ms, 1000) AS initial_delay_ms,
              COALESCE(backoff_multiplier, 2.0) AS backoff_multiplier,
              COALESCE(max_delay_ms, 300000) AS max_delay_ms
         FROM webhook_endpoints
        WHERE merchant_id = $1
        ORDER BY created_at ASC, id ASC`,
      [merchantId],
    ).catch(async () => this.pool.query(
      `SELECT id, merchant_id, url, signing_secret, event_types, enabled
         FROM webhook_endpoints
        WHERE merchant_id = $1
        ORDER BY created_at ASC, id ASC`,
      [merchantId],
    ));

    return rows.map((row) => this.mapEndpoint(row));
  }

  async createEndpoint(input: {
    merchantId: string;
    url: string;
    eventTypes: string[];
    signingSecret: string;
    signingAlgorithm?: "hmac_sha256" | "ed25519";
    maxRetries?: number;
    initialDelayMs?: number;
    backoffMultiplier?: number;
    maxDelayMs?: number;
  }): Promise<WebhookEndpoint> {
    const id = `wh_${randomUUID()}`;
    const algorithm = input.signingAlgorithm ?? "hmac_sha256";
    const maxRetries = input.maxRetries ?? 3;
    const initialDelayMs = input.initialDelayMs ?? 1000;
    const backoffMultiplier = input.backoffMultiplier ?? 2.0;
    const maxDelayMs = input.maxDelayMs ?? 300000;
    const { rows } = await this.pool.query(
      `INSERT INTO webhook_endpoints
         (id, merchant_id, url, signing_secret, event_types, enabled, signing_algorithm,
          max_retries, initial_delay_ms, backoff_multiplier, max_delay_ms)
       VALUES ($1, $2, $3, $4, $5, TRUE, $6, $7, $8, $9, $10)
       RETURNING id, merchant_id, url, signing_secret, event_types, enabled,
                 COALESCE(signing_algorithm, 'hmac_sha256') AS signing_algorithm,
                 COALESCE(max_retries, 3) AS max_retries,
                 COALESCE(initial_delay_ms, 1000) AS initial_delay_ms,
                 COALESCE(backoff_multiplier, 2.0) AS backoff_multiplier,
                 COALESCE(max_delay_ms, 300000) AS max_delay_ms`,
      [id, input.merchantId, input.url, input.signingSecret, input.eventTypes, algorithm,
        maxRetries, initialDelayMs, backoffMultiplier, maxDelayMs],
    ).catch(async () => {
      const result = await this.pool.query(
        `INSERT INTO webhook_endpoints
           (id, merchant_id, url, signing_secret, event_types, enabled)
         VALUES ($1, $2, $3, $4, $5, TRUE)
         RETURNING id, merchant_id, url, signing_secret, event_types, enabled`,
        [id, input.merchantId, input.url, input.signingSecret, input.eventTypes],
      );
      return result;
    });
    return this.mapEndpoint(rows[0]);
  }

  async updateEndpoint(
    endpointId: string,
    merchantId: string,
    input: {
      url?: string;
      eventTypes?: string[];
      enabled?: boolean;
      signingAlgorithm?: "hmac_sha256" | "ed25519";
      signingSecret?: string;
      maxRetries?: number;
      initialDelayMs?: number;
      backoffMultiplier?: number;
      maxDelayMs?: number;
    },
  ): Promise<WebhookEndpoint | null> {
    const sets: string[] = [];
    const params: unknown[] = [];
    const add = (value: unknown) => {
      params.push(value);
      return `$${params.length}`;
    };

    if (input.url !== undefined) sets.push(`url = ${add(input.url)}`);
    if (input.eventTypes !== undefined) sets.push(`event_types = ${add(input.eventTypes)}`);
    if (input.enabled !== undefined) sets.push(`enabled = ${add(input.enabled)}`);
    if (input.signingAlgorithm !== undefined) sets.push(`signing_algorithm = ${add(input.signingAlgorithm)}`);
    if (input.maxRetries !== undefined) sets.push(`max_retries = ${add(input.maxRetries)}`);
    if (input.initialDelayMs !== undefined) sets.push(`initial_delay_ms = ${add(input.initialDelayMs)}`);
    if (input.backoffMultiplier !== undefined) sets.push(`backoff_multiplier = ${add(input.backoffMultiplier)}`);
    if (input.maxDelayMs !== undefined) sets.push(`max_delay_ms = ${add(input.maxDelayMs)}`);
    if (input.signingSecret !== undefined) {
      sets.push(`signing_secret = ${add(input.signingSecret)}`);
    }
    if (sets.length === 0) return this.getEndpointForMerchant(endpointId, merchantId);

    sets.push("updated_at = NOW()");
    params.push(endpointId, merchantId);
    const idParam = `$${params.length - 1}`;
    const merchantParam = `$${params.length}`;
    const { rows } = await this.pool.query(
      `UPDATE webhook_endpoints
          SET ${sets.join(", ")}
        WHERE id = ${idParam} AND merchant_id = ${merchantParam}
        RETURNING id, merchant_id, url, signing_secret, event_types, enabled,
                   COALESCE(signing_algorithm, 'hmac_sha256') AS signing_algorithm,
                   COALESCE(max_retries, 3) AS max_retries,
                   COALESCE(initial_delay_ms, 1000) AS initial_delay_ms,
                   COALESCE(backoff_multiplier, 2.0) AS backoff_multiplier,
                   COALESCE(max_delay_ms, 300000) AS max_delay_ms`,
      params,
    ).catch(async () => {
      const fallback: string[] = [];
      const fallbackValues: unknown[] = [];
      const fallbackAdd = (value: unknown) => {
        fallbackValues.push(value);
        return `$${fallbackValues.length}`;
      };
      if (input.url !== undefined) fallback.push(`url = ${fallbackAdd(input.url)}`);
      if (input.eventTypes !== undefined) fallback.push(`event_types = ${fallbackAdd(input.eventTypes)}`);
      if (input.enabled !== undefined) fallback.push(`enabled = ${fallbackAdd(input.enabled)}`);
      if (input.signingSecret !== undefined) fallback.push(`signing_secret = ${fallbackAdd(input.signingSecret)}`);
      fallback.push("updated_at = NOW()");
      fallbackValues.push(endpointId, merchantId);
      const result = await this.pool.query(
        `UPDATE webhook_endpoints
            SET ${fallback.join(", ")}
          WHERE id = $${fallbackValues.length - 1} AND merchant_id = $${fallbackValues.length}
          RETURNING id, merchant_id, url, signing_secret, event_types, enabled`,
        fallbackValues,
      );
      return result;
    });
    return rows.length > 0 ? this.mapEndpoint(rows[0]) : null;
  }

  async deleteEndpoint(endpointId: string, merchantId: string): Promise<boolean> {
    const { rowCount } = await this.pool.query(
      `DELETE FROM webhook_endpoints WHERE id = $1 AND merchant_id = $2`,
      [endpointId, merchantId],
    );
    return (rowCount ?? 0) > 0;
  }

  async rotateSigningSecret(
    endpointId: string,
    merchantId: string,
  ): Promise<{ endpoint: WebhookEndpoint; signingSecret: string } | null> {
    const signingSecret = randomBytes(32).toString("base64url");
    const { rows } = await this.pool.query(
      `UPDATE webhook_endpoints
          SET signing_secret = $1, updated_at = NOW()
        WHERE id = $2 AND merchant_id = $3
        RETURNING id, merchant_id, url, signing_secret, event_types, enabled,
                  COALESCE(signing_algorithm, 'hmac_sha256') AS signing_algorithm,
                  COALESCE(max_retries, 3) AS max_retries,
                  COALESCE(initial_delay_ms, 1000) AS initial_delay_ms,
                  COALESCE(backoff_multiplier, 2.0) AS backoff_multiplier,
                  COALESCE(max_delay_ms, 300000) AS max_delay_ms`,
      [signingSecret, endpointId, merchantId],
    ).catch(async () => {
      const result = await this.pool.query(
        `UPDATE webhook_endpoints
            SET signing_secret = $1, updated_at = NOW()
          WHERE id = $2 AND merchant_id = $3
          RETURNING id, merchant_id, url, signing_secret, event_types, enabled`,
        [signingSecret, endpointId, merchantId],
      );
      return result;
    });
    if (rows.length === 0) return null;
    return { endpoint: this.mapEndpoint(rows[0]), signingSecret };
  }

  async getEndpointForMerchant(
    endpointId: string,
    merchantId: string,
  ): Promise<WebhookEndpoint | null> {
    const endpoint = await this.getEndpoint(endpointId);
    return endpoint?.merchantId === merchantId ? endpoint : null;
  }

  private mapEndpoint(row: Record<string, any>): WebhookEndpoint {
    return {
      id: row.id,
      merchantId: row.merchant_id,
      url: row.url,
      signingSecret: row.signing_secret,
      eventTypes: row.event_types ?? [],
      enabled: row.enabled,
      signingAlgorithm: (row.signing_algorithm as "hmac_sha256" | "ed25519") ?? "hmac_sha256",
      maxRetries: Number(row.max_retries ?? 3),
      initialDelayMs: Number(row.initial_delay_ms ?? 1000),
      backoffMultiplier: Number(row.backoff_multiplier ?? 2.0),
      maxDelayMs: Number(row.max_delay_ms ?? 300000),
    };
  }

  async getEndpoint(endpointId: string): Promise<WebhookEndpoint | null> {
    const { rows } = await this.pool.query(
      `SELECT id, merchant_id, url, signing_secret, event_types, enabled,
              COALESCE(signing_algorithm, 'hmac_sha256') AS signing_algorithm,
              COALESCE(max_retries, 3) AS max_retries,
              COALESCE(initial_delay_ms, 1000) AS initial_delay_ms,
              COALESCE(backoff_multiplier, 2.0) AS backoff_multiplier,
              COALESCE(max_delay_ms, 300000) AS max_delay_ms
         FROM webhook_endpoints
        WHERE id = $1`,
      [endpointId],
    ).catch(async () => {
      // Fallback for tables prior to signing_algorithm column
      return this.pool.query(
        `SELECT id, merchant_id, url, signing_secret, event_types, enabled
           FROM webhook_endpoints
          WHERE id = $1`,
        [endpointId],
      );
    });
    if (rows.length === 0) return null;

    const row = rows[0];
    return {
      id: row.id,
      merchantId: row.merchant_id,
      url: row.url,
      signingSecret: row.signing_secret,
      eventTypes: row.event_types ?? [],
      enabled: row.enabled,
      signingAlgorithm: (row.signing_algorithm as "hmac_sha256" | "ed25519") ?? "hmac_sha256",
      maxRetries: Number(row.max_retries ?? 3),
      initialDelayMs: Number(row.initial_delay_ms ?? 1000),
      backoffMultiplier: Number(row.backoff_multiplier ?? 2.0),
      maxDelayMs: Number(row.max_delay_ms ?? 300000),
    };
  }

  async listEnabledEndpointsForEvent(
    merchantId: string,
    eventType: string,
  ): Promise<WebhookEndpoint[]> {
    const { rows } = await this.pool.query(
      `SELECT id, merchant_id, url, signing_secret, event_types, enabled,
              COALESCE(signing_algorithm, 'hmac_sha256') AS signing_algorithm,
              COALESCE(max_retries, 3) AS max_retries,
              COALESCE(initial_delay_ms, 1000) AS initial_delay_ms,
              COALESCE(backoff_multiplier, 2.0) AS backoff_multiplier,
              COALESCE(max_delay_ms, 300000) AS max_delay_ms
         FROM webhook_endpoints
        WHERE merchant_id = $1
          AND enabled = TRUE
          AND (cardinality(event_types) = 0 OR $2 = ANY(event_types))`,
      [merchantId, eventType],
    );

    return rows.map((row) => ({
      id: row.id,
      merchantId: row.merchant_id,
      url: row.url,
      signingSecret: row.signing_secret,
      eventTypes: row.event_types ?? [],
      enabled: row.enabled,
      signingAlgorithm: (row.signing_algorithm as "hmac_sha256" | "ed25519") ?? "hmac_sha256",
      maxRetries: Number(row.max_retries ?? 3),
      initialDelayMs: Number(row.initial_delay_ms ?? 1000),
      backoffMultiplier: Number(row.backoff_multiplier ?? 2.0),
      maxDelayMs: Number(row.max_delay_ms ?? 300000),
    }));
  }

  async recordAttempt(attempt: DeliveryAttempt): Promise<string> {
    const { rows } = await this.pool.query(
      `INSERT INTO webhook_delivery_log
         (endpoint_id, event_type, payment_id, attempt_number,
          http_status, response_body, duration_ms, success, livemode)
       VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
       RETURNING id`,
      [
        attempt.endpointId,
        attempt.eventType,
        attempt.paymentId,
        attempt.attemptNumber,
        attempt.httpStatus,
        attempt.responseBody,
        attempt.durationMs,
        attempt.success,
        attempt.livemode,
      ],
    );
    return rows[0].id;
  }

  /**
   * Deliveries for one endpoint, newest first.
   *
   * Always scoped to an endpoint the caller has been authorised for; there is
   * deliberately no "all deliveries" query, because one would need its own
   * authorisation story and nothing needs it.
   */
  async listDeliveries(options: {
    endpointId: string;
    paymentId?: string;
    limit?: number;
    before?: string;
  }): Promise<DeliveryLogRow[]> {
    const limit = Math.min(
      Math.max(options.limit ?? DEFAULT_DELIVERY_PAGE_SIZE, 1),
      MAX_DELIVERY_PAGE_SIZE,
    );

    const params: unknown[] = [options.endpointId];
    let sql = `SELECT id, endpoint_id, event_type, payment_id, attempt_number,
                      delivered_at, http_status, response_body, duration_ms,
                      success, livemode
                 FROM webhook_delivery_log
                WHERE endpoint_id = $1`;

    if (options.paymentId) {
      params.push(options.paymentId);
      sql += ` AND payment_id = $${params.length}`;
    }

    // Keyset pagination on the indexed ordering column. Offset pagination
    // would drift as new deliveries arrive mid-page, which on a debugging
    // surface means a merchant can miss the attempt they are looking for.
    if (options.before) {
      params.push(options.before);
      sql += ` AND delivered_at < $${params.length}`;
    }

    params.push(limit);
    sql += ` ORDER BY delivered_at DESC LIMIT $${params.length}`;

    const { rows } = await this.pool.query(sql, params);
    return rows as DeliveryLogRow[];
  }

  /**
   * Test deliveries made for an endpoint in the trailing hour.
   *
   * Counted from the log rather than a separate counter, so there is one
   * source of truth. A counter that drifts from the log is worse than a
   * slightly more expensive query on a path capped at five calls an hour.
   */
  async countRecentTestDeliveries(endpointId: string): Promise<number> {
    const { rows } = await this.pool.query(
      `SELECT COUNT(*)::int AS count
         FROM webhook_delivery_log
        WHERE endpoint_id = $1
          AND livemode = FALSE
          AND delivered_at > NOW() - INTERVAL '1 hour'`,
      [endpointId],
    );
    return rows[0]?.count ?? 0;
  }

  /**
   * Atomically claim due webhook DLQ rows for delivery (Issue #1258).
   *
   * The candidate selection and the claim are one statement: `FOR UPDATE SKIP
   * LOCKED` inside the CTE makes a concurrent sweep skip rows another worker
   * has locked, and the `UPDATE` stamps a fresh fencing token and lease before
   * the statement commits. Two workers can never receive the same row.
   *
   * A row is claimable when it is due and either unclaimed or its lease has
   * lapsed, which is how rows held by a worker that exited are recovered.
   * Non-webhook DLQ rows are left alone for the event-retry path.
   */
  async claimDueWebhookRetries(
    workerId: string,
    options: { limit?: number; leaseMs?: number } = {},
  ): Promise<ClaimedWebhookRetry[]> {
    const limit = Math.min(
      Math.max(options.limit ?? MAX_WEBHOOK_CLAIM_BATCH, 1),
      MAX_WEBHOOK_CLAIM_BATCH,
    );
    const leaseMs = Math.max(options.leaseMs ?? DEFAULT_WEBHOOK_CLAIM_LEASE_MS, 1_000);

    const { rows } = await this.pool.query(
      `WITH due AS (
         SELECT id
           FROM dead_letter_events
          WHERE status IS DISTINCT FROM 'permanently_failed'
            AND raw_data->>'endpoint_id' IS NOT NULL
            AND (next_retry_at IS NULL OR next_retry_at <= NOW())
            AND (claim_expires_at IS NULL OR claim_expires_at <= NOW())
          ORDER BY COALESCE(next_retry_at, created_at) ASC
          LIMIT $2
          FOR UPDATE SKIP LOCKED
       )
       UPDATE dead_letter_events AS d
          SET claimed_by = $1,
              claim_token = gen_random_uuid(),
              claimed_at = NOW(),
              claim_expires_at = NOW() + ($3::bigint * INTERVAL '1 millisecond')
         FROM due
        WHERE d.id = due.id
       RETURNING d.id,
                 d.event_id,
                 d.raw_data,
                 d.raw_data->>'endpoint_id' AS endpoint_id,
                 COALESCE(d.retry_count, 0) AS retry_count,
                 d.claim_token`,
      [workerId, limit, leaseMs],
    );

    return rows.map((row) => ({
      id: row.id,
      eventId: row.event_id,
      endpointId: row.endpoint_id,
      payload: row.raw_data as WebhookEnvelope,
      retryCount: row.retry_count,
      claimToken: row.claim_token,
    }));
  }

  /**
   * Remove a claimed row after a successful delivery.
   *
   * Returns false when the claim is gone (lease reclaimed and the row claimed
   * by someone else, or already deleted), so the caller can report a stale
   * attempt instead of assuming the worker still owns the outcome.
   */
  async markWebhookRetryDelivered(id: number, claimToken: string): Promise<boolean> {
    const { rowCount } = await this.pool.query(
      `DELETE FROM dead_letter_events
        WHERE id = $1 AND claim_token = $2::uuid`,
      [id, claimToken],
    );
    return (rowCount ?? 0) > 0;
  }

  /**
   * Re-schedule a claimed row after a failed attempt, releasing the claim so
   * the next sweep can pick it up once the backoff elapses.
   */
  async scheduleWebhookRetry(
    id: number,
    claimToken: string,
    options: { retryCount: number; error: string; delayMs: number },
  ): Promise<boolean> {
    const { rowCount } = await this.pool.query(
      `UPDATE dead_letter_events
          SET retry_count = $3,
              next_retry_at = NOW() + ($4::bigint * INTERVAL '1 millisecond'),
              error = $5,
              claimed_by = NULL,
              claim_token = NULL,
              claimed_at = NULL,
              claim_expires_at = NULL
        WHERE id = $1 AND claim_token = $2::uuid`,
      [id, claimToken, options.retryCount, options.delayMs, options.error],
    );
    return (rowCount ?? 0) > 0;
  }

  /**
   * Promote a claimed row to permanent failure and release the claim. It is
   * excluded from every later claim sweep by its status.
   */
  async failWebhookRetryPermanently(
    id: number,
    claimToken: string,
    options: { retryCount: number; error: string },
  ): Promise<boolean> {
    const { rowCount } = await this.pool.query(
      `UPDATE dead_letter_events
          SET retry_count = $3,
              status = 'permanently_failed',
              error = $4,
              claimed_by = NULL,
              claim_token = NULL,
              claimed_at = NULL,
              claim_expires_at = NULL
        WHERE id = $1 AND claim_token = $2::uuid`,
      [id, claimToken, options.retryCount, options.error],
    );
    return (rowCount ?? 0) > 0;
  }

  /** Delete log rows past the retention window. Returns rows removed. */
  async purgeExpiredDeliveries(
    retentionDays: number = DELIVERY_LOG_RETENTION_DAYS,
  ): Promise<number> {
    const { rowCount } = await this.pool.query(
      `DELETE FROM webhook_delivery_log
        WHERE delivered_at < NOW() - ($1 || ' days')::interval`,
      [String(retentionDays)],
    );
    return rowCount ?? 0;
  }

  /**
   * Persist a pending webhook retry in webhook_delivery_log (Issue #1363).
   * DB is the source of truth; timers only schedule work.
   */
  async enqueuePendingWebhookRetry(input: {
    endpointId: string;
    eventType: string;
    paymentId: string | null;
    payload: WebhookEnvelope;
    nextRetryAt: Date;
    retryCount: number;
    error?: string | null;
    livemode: boolean;
  }): Promise<string> {
    const { rows } = await this.pool.query(
      `INSERT INTO webhook_delivery_log
         (endpoint_id, event_type, payment_id, attempt_number, http_status, response_body,
          duration_ms, success, livemode, next_retry_at, payload, retry_count, last_error, pending)
       VALUES ($1, $2, $3, $4, NULL, NULL, NULL, FALSE, $5, $6, $7, $8, $9, TRUE)
       RETURNING id`,
      [
        input.endpointId,
        input.eventType,
        input.paymentId,
        input.retryCount,
        input.livemode,
        input.nextRetryAt.toISOString(),
        JSON.stringify(input.payload),
        input.retryCount,
        input.error ?? null,
      ],
    );
    return rows[0].id as string;
  }

  /** List pending retries due now (or earlier). Used on startup/restart recovery. */
  async listDuePendingWebhookRetries(limit = 100): Promise<Array<{
    id: string;
    endpoint_id: string;
    event_type: string;
    payment_id: string | null;
    payload: WebhookEnvelope | null;
    retry_count: number;
    livemode: boolean;
  }>> {
    const { rows } = await this.pool.query(
      `SELECT id, endpoint_id, event_type, payment_id, payload, COALESCE(retry_count, 0) AS retry_count, livemode
         FROM webhook_delivery_log
        WHERE pending = TRUE
          AND next_retry_at IS NOT NULL
          AND next_retry_at <= NOW()
        ORDER BY next_retry_at ASC
        LIMIT $1`,
      [limit],
    );
    return rows.map((r: any) => ({
      id: r.id,
      endpoint_id: r.endpoint_id,
      event_type: r.event_type,
      payment_id: r.payment_id ?? null,
      payload: (r.payload as WebhookEnvelope | null) ?? null,
      retry_count: Number(r.retry_count ?? 0),
      livemode: Boolean(r.livemode),
    }));
  }

  async markPendingWebhookRetryDone(id: string, error?: string | null): Promise<void> {
    await this.pool.query(
      `UPDATE webhook_delivery_log
          SET pending = FALSE,
              next_retry_at = NULL,
              last_error = COALESCE($2, last_error)
        WHERE id = $1`,
      [id, error ?? null],
    );
  }
}
