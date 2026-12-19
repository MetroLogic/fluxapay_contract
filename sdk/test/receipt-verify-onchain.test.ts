/**
 * Issue #1373: on-chain receipt hash verification on FluxapayClient.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";

import { FluxapayClient } from "../src/index.js";

describe("FluxapayClient.verifyReceipt on-chain (Issue #1373)", () => {
  test("returns valid: true for matching receipt hash and valid: false for mismatch", async () => {
    const client = Object.create((FluxapayClient as any).prototype) as any;
    client.contract = {
      get_payment: async ({ payment_id }: { payment_id: string }) => ({
        payment_id,
        amount: 100n,
        transaction_hash: Buffer.from("a".repeat(64), "hex"),
      }),
    };

    const match = await client.verifyReceipt("pay_1", "a".repeat(64));
    assert.deepEqual(
      { valid: match.valid, payment_id: match.payment.payment_id },
      { valid: true, payment_id: "pay_1" },
    );

    const mismatch = await client.verifyReceipt("pay_1", "b".repeat(64));
    assert.equal(mismatch.valid, false);
    assert.equal(mismatch.payment.payment_id, "pay_1");
  });

  test("rejects invalid receipt hash format", async () => {
    const client = Object.create((FluxapayClient as any).prototype) as any;
    client.contract = { get_payment: async () => ({}) };

    await assert.rejects(
      () => client.verifyReceipt("pay_1", "not-a-hex-hash"),
      /64-character hex string/,
    );
  });
});
