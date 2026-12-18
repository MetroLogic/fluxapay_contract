import { describe, expect, it, jest } from "@jest/globals";
import { deliverOnce, parseRetryAfterMs } from "./delivery";
import { computeBackoffDelayMs, startWebhookRetryDaemon } from "./retry";
import type { WebhookEndpoint, WebhookEnvelope } from "./types";

const endpoint: WebhookEndpoint = {
  id: "ep_1",
  merchantId: "m_1",
  url: "https://merchant.example/webhook",
  signingSecret: "secret",
  eventTypes: ["payment.confirmed"],
  enabled: true,
};

const envelope: WebhookEnvelope = {
  id: "whd_1",
  event_id: "evt_1",
  type: "payment.confirmed",
  createdAt: new Date("2026-01-01T00:00:00Z").toISOString(),
  livemode: true,
  data: { payment_id: "pay_1" },
};

describe("webhook Retry-After handling (#1364)", () => {
  it("reads numeric Retry-After on 429 responses", async () => {
    const result = await deliverOnce(endpoint, envelope, 1, {
      fetch: async () => ({
        status: 429,
        text: async () => "slow down",
        headers: { get: (name: string) => (name.toLowerCase() === "retry-after" ? "30" : null) },
      }),
    });

    expect(result.attempt.success).toBe(false);
    expect(result.attempt.httpStatus).toBe(429);
    expect(result.retryAfterMs).toBe(30_000);
  });

  it("schedules retry no earlier than Retry-After seconds from a 429", async () => {
    const scheduled: Array<{ delayMs: number; retryCount: number }> = [];
    const store = {
      claimDueWebhookRetries: jest
        .fn()
        .mockResolvedValueOnce([
          {
            id: 1,
            eventId: "evt_1",
            endpointId: endpoint.id,
            payload: envelope,
            retryCount: 0,
            claimToken: "claim_1",
          },
        ])
        .mockResolvedValue([]),
      getEndpoint: jest.fn().mockResolvedValue(endpoint),
      recordAttempt: jest.fn().mockResolvedValue(undefined),
      markWebhookRetryDelivered: jest.fn().mockResolvedValue(true),
      scheduleWebhookRetry: jest.fn(async (_id: number, _token: string, opts: any) => {
        scheduled.push({ delayMs: opts.delayMs, retryCount: opts.retryCount });
        return true;
      }),
      failWebhookRetryPermanently: jest.fn().mockResolvedValue(true),
    };

    const daemon = startWebhookRetryDaemon(store as any, {
      fetch: async () => ({
        status: 429,
        text: async () => "slow down",
        headers: { get: (name: string) => (name.toLowerCase() === "retry-after" ? "30" : null) },
      }),
      logger: { info: () => {}, error: () => {} },
    });

    await daemon.runOnce();
    daemon.stop();

    expect(scheduled).toHaveLength(1);
    expect(scheduled[0].retryCount).toBe(1);
    expect(scheduled[0].delayMs).toBeGreaterThanOrEqual(30_000);
  });

  it("uses existing exponential backoff when Retry-After header is absent", async () => {
    const scheduled: Array<{ delayMs: number }> = [];
    const store = {
      claimDueWebhookRetries: jest
        .fn()
        .mockResolvedValueOnce([
          {
            id: 2,
            eventId: "evt_2",
            endpointId: endpoint.id,
            payload: envelope,
            retryCount: 0,
            claimToken: "claim_2",
          },
        ])
        .mockResolvedValue([]),
      getEndpoint: jest.fn().mockResolvedValue(endpoint),
      recordAttempt: jest.fn().mockResolvedValue(undefined),
      markWebhookRetryDelivered: jest.fn().mockResolvedValue(true),
      scheduleWebhookRetry: jest.fn(async (_id: number, _token: string, opts: any) => {
        scheduled.push({ delayMs: opts.delayMs });
        return true;
      }),
      failWebhookRetryPermanently: jest.fn().mockResolvedValue(true),
    };

    const daemon = startWebhookRetryDaemon(store as any, {
      fetch: async () => ({
        status: 500,
        text: async () => "server error",
        headers: { get: () => null },
      }),
      logger: { info: () => {}, error: () => {} },
    });

    await daemon.runOnce();
    daemon.stop();

    expect(scheduled).toHaveLength(1);
    expect(scheduled[0].delayMs).toBe(computeBackoffDelayMs(1));
  });

  it("parseRetryAfterMs ignores non-429 or missing header", () => {
    expect(parseRetryAfterMs({ status: 200, headers: { get: () => "30" } })).toBeNull();
    expect(parseRetryAfterMs({ status: 429, headers: { get: () => null } })).toBeNull();
  });
});
