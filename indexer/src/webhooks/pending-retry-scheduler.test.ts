import { describe, expect, it, jest } from "@jest/globals";
import { PendingWebhookRetryScheduler } from "./pending-retry-scheduler";

describe("PendingWebhookRetryScheduler (issue #1363)", () => {
  it("recovers pending retries from DB after restart (re-instantiation)", async () => {
    const pendingRow = {
      id: "log-1",
      endpoint_id: "wh_1",
      event_type: "payment.confirmed",
      payment_id: "pay_1",
      payload: {
        id: "evt_1",
        event_id: "evt_1",
        type: "payment.confirmed",
        createdAt: new Date().toISOString(),
        livemode: true,
        data: { payment_id: "pay_1" },
      },
      retry_count: 1,
      livemode: true,
    };

    const store: any = {
      listDuePendingWebhookRetries: jest.fn(async () => [pendingRow]),
      getEndpoint: jest.fn(async () => ({
        id: "wh_1",
        merchantId: "m1",
        url: "https://example.com/hook",
        signingSecret: "secret",
        eventTypes: [],
        enabled: true,
      })),
      recordAttempt: jest.fn(async () => "a1"),
      markPendingWebhookRetryDone: jest.fn(async () => undefined),
      enqueuePendingWebhookRetry: jest.fn(async () => "log-2"),
    };

    // "Process restart": new scheduler instance, same DB-backed store.
    const scheduler = new PendingWebhookRetryScheduler(store, {
      fetch: (async () => ({ status: 200, text: async () => "ok" })) as any,
      now: () => 1000,
    });

    const recovered = await scheduler.recoverPendingRetries();
    expect(recovered).toBe(1);

    // Allow scheduled immediate timer to run.
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(store.listDuePendingWebhookRetries).toHaveBeenCalled();
    expect(store.recordAttempt).toHaveBeenCalled();
    expect(store.markPendingWebhookRetryDone).toHaveBeenCalledWith("log-1", null);
    scheduler.stop();
  });
});
