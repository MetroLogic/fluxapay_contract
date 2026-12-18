import { describe, expect, it } from "@jest/globals";
import { nativeToScVal } from "stellar-sdk";
import { EventSubscriber } from "./index";

describe("EventSubscriber.scValToObject (issue #1357)", () => {
  it("decodes a mock PAYMENT/CONFIRMED ScVal into a plain JS object", () => {
    const subscriber = Object.create((EventSubscriber as any).prototype) as any;

    // Mock a complex ScVal-like payload: nativeToScVal produces an ScVal that
    // scValToNative can fully decode.
    const scval = nativeToScVal({
      payment_id: "pay_123",
      amount: 5000,
      merchant_id: "merchant_abc",
    });

    const value = subscriber.scValToObject(scval, ["PAYMENT", "CONFIRMED"]);

    expect(value.payment_id).toBe("pay_123");
    expect(value.amount).toBe(5000);
    expect(value.merchant_id).toBe("merchant_abc");
    expect(value).not.toHaveProperty("raw");
  });
});
