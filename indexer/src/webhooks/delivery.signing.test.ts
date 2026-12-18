import { deliverOnce } from "./delivery";
import type { WebhookEndpoint, WebhookEnvelope } from "./types";
import { verifyWebhookSignature as verifyWithIndexer } from "./signing";
import { createHmac } from "node:crypto";

describe("webhook delivery signing (#1358)", () => {
  it("sets X-FluxaPay-Signature as t=<unix>,v1=<hmac> and payload verifies", async () => {
    const endpoint = {
      id: "ep1",
      url: "https://example.test/hook",
      signingSecret: "whsec_test_secret",
      signingAlgorithm: "hmac_sha256",
      enabled: true,
      eventTypes: ["payment.confirmed"],
    } as WebhookEndpoint;

    const envelope: WebhookEnvelope = {
      id: "whd_1",
      event_id: "evt_1",
      type: "payment.confirmed",
      createdAt: new Date("2026-01-01T00:00:00Z").toISOString(),
      livemode: true,
      data: { payment_id: "pay_123" },
    };

    let capturedHeaders: Record<string, string> = {};
    let capturedBody = "";

    await deliverOnce(endpoint, envelope, 1, {
      fetch: async (_url, init: any) => {
        capturedHeaders = init.headers;
        capturedBody = init.body;
        return { status: 200, text: async () => "ok" };
      },
    });

    const signatureHeader = capturedHeaders["x-fluxapay-signature"];
    expect(signatureHeader).toMatch(/^t=\d+,v1=[a-f0-9]{64}$/);

    // Timestamp is included for replay-protection compatibility.
    const [, tPart, v1Part] = signatureHeader.match(/^t=(\d+),v1=([a-f0-9]+)$/)!;
    const expected = createHmac("sha256", endpoint.signingSecret)
      .update(`${tPart}.${capturedBody}`)
      .digest("hex");
    expect(v1Part).toBe(expected);

    // Accepted by indexer verifier (same scheme as SDK verifyWebhookSignature).
    expect(
      verifyWithIndexer(endpoint.signingSecret, signatureHeader, capturedBody, Number(tPart), 300),
    ).toBe(true);
  });
});
