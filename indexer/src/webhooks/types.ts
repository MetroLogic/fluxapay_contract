/**
 * Webhook domain types (Issues #808, #810).
 *
 * The event type list mirrors the table in `docs/webhooks.md`. Keeping it a
 * closed union rather than a free string is what lets the test endpoint
 * return `UnsupportedEventType` instead of cheerfully signing a typo and
 * leaving the merchant to wonder why nothing arrived.
 */

export const WEBHOOK_EVENT_TYPES = [
  "payment.created",
  "payment.pending",
  "payment.confirmed",
  "payment.settled",
  "payment.expired",
  "payment.partially_paid",
  "payment.overpaid",
  "payment.failed",
  "payment.cancelled",
  "refund.created",
  "refund.completed",
  "refund.requested",
  "refund.processed",
  "refund.rejected",
  "dispute.created",
  "dispute.reviewed",
  "dispute.rejected",
  "dispute.batch_created",
  "dispute.opened",
  "dispute.responded",
  "dispute.escalated",
  "dispute.vote_cast",
  "dispute.resolved",
  "dispute.auto_resolved",
] as const;

export type WebhookEventType = (typeof WEBHOOK_EVENT_TYPES)[number];

export const WEBHOOK_EVENT_TYPES_BY_TOPIC: Record<string, WebhookEventType> = {
  "PAYMENT/CREATED": "payment.created",
  "PAYMENT/PENDING": "payment.pending",
  "PAYMENT/CONFIRMED": "payment.confirmed",
  "PAYMENT/VERIFIED": "payment.confirmed",
  "PAYMENT/SETTLED": "payment.settled",
  "PAYMENT/EXPIRED": "payment.expired",
  "PAYMENT/PARTIALLY_PAID": "payment.partially_paid",
  "PAYMENT/OVERPAID": "payment.overpaid",
  "PAYMENT/FAILED": "payment.failed",
  "PAYMENT/CANCELLED": "payment.cancelled",
  "REFUND/CREATED": "refund.created",
  "REFUND/COMPLETED": "refund.completed",
  "REFUND/REQUESTED": "refund.requested",
  "REFUND/PROCESSED": "refund.processed",
  "REFUND/REJECTED": "refund.rejected",
  "DISPUTE/CREATED": "dispute.created",
  "DISPUTE/REVIEWED": "dispute.reviewed",
  "DISPUTE/REJECTED": "dispute.rejected",
  "DISPUTE/BATCH_CREATED": "dispute.batch_created",
  "DISPUTE/ESCALATED": "dispute.escalated",
  "DISPUTE/VOTE_CAST": "dispute.vote_cast",
  "DISPUTE/RESOLVED": "dispute.resolved",
  "DISPUTE/AUTO_RESOLVED": "dispute.auto_resolved",
};

export function isWebhookEventType(value: string): value is WebhookEventType {
  return (WEBHOOK_EVENT_TYPES as readonly string[]).includes(value);
}

export type WebhookSigningAlgorithm = "hmac_sha256" | "ed25519";

export interface WebhookEndpoint {
  id: string;
  merchantId: string;
  url: string;
  signingSecret: string;
  eventTypes: string[];
  enabled: boolean;
  signingAlgorithm?: WebhookSigningAlgorithm;
  maxRetries: number;
  initialDelayMs: number;
  backoffMultiplier: number;
  maxDelayMs: number;
}

export interface WebhookEnvelope {
  /**
   * Unique per-event identifier. Also exposed as the top-level `event_id`
   * field in the delivered payload so merchants can deduplicate retried
   * deliveries (see docs/webhooks.md).
   */
  id: string;
  event_id: string;
  type: WebhookEventType;
  createdAt: string;
  replayed?: boolean;
  /**
   * False for synthetic deliveries from the test endpoint. Merchants are told
   * in the docs to branch on this so a test cannot move real money.
   */
  livemode: boolean;
  data: Record<string, unknown>;
}

export interface DeliveryAttempt {
  endpointId: string;
  eventType: string;
  paymentId: string | null;
  attemptNumber: number;
  httpStatus: number | null;
  responseBody: string | null;
  durationMs: number;
  success: boolean;
  livemode: boolean;
}

export interface DeliveryLogRow {
  id: string;
  endpoint_id: string;
  event_type: string;
  payment_id: string | null;
  attempt_number: number;
  delivered_at: string;
  http_status: number | null;
  response_body: string | null;
  duration_ms: number | null;
  success: boolean;
  livemode: boolean;
}
