import { describe, expect, it, jest } from "@jest/globals";
import * as React from "react";
import { act } from "react";
import { createRoot } from "react-dom/client";
import type { FeeEstimateParams, FluxapayClient } from "@fluxapay/sdk";
import { useFeeEstimate } from "./useFeeEstimate.js";

// Minimal renderHook helper to avoid adding test dependencies.
function renderHook<T>(render: () => T) {
  const container = document.createElement("div");
  const root = createRoot(container);
  let value!: T;

  function Probe() {
    value = render();
    return null;
  }

  act(() => {
    root.render(React.createElement(Probe));
  });

  return {
    get current() {
      return value;
    },
    async rerender() {
      await act(async () => {
        root.render(React.createElement(Probe));
      });
    },
    unmount() {
      act(() => root.unmount());
    },
  };
}

const params: FeeEstimateParams = {
  operation: "create_payment",
  amount: 1000n,
  merchantId: "merchant_1",
};

describe("useFeeEstimate", () => {
  it("exposes loading then success state", async () => {
    const estimate = { baseFee: 1n, platformFee: 2n, totalFee: 3n, currency: "USDC" as const };
    const estimateFee = jest.fn(async () => estimate);
    const client = { estimateFee } as unknown as FluxapayClient;

    const hook = renderHook(() => useFeeEstimate(client, params, [params.amount]));

    expect(hook.current.loading).toBe(true);
    expect(hook.current.error).toBeNull();

    await hook.rerender();
    // allow microtask
    await act(async () => {
      await Promise.resolve();
    });

    expect(estimateFee).toHaveBeenCalledWith(params);
    expect(hook.current.loading).toBe(false);
    expect(hook.current.error).toBeNull();
    expect(hook.current.estimate).toEqual(estimate);
    hook.unmount();
  });

  it("exposes error state when estimateFee rejects", async () => {
    const estimateFee = jest.fn(async () => {
      throw new Error("boom");
    });
    const client = { estimateFee } as unknown as FluxapayClient;

    const hook = renderHook(() => useFeeEstimate(client, params, ["err-case"]));
    await act(async () => {
      await Promise.resolve();
    });
    await hook.rerender();

    expect(hook.current.loading).toBe(false);
    expect(hook.current.estimate).toBeNull();
    expect(hook.current.error).toBeInstanceOf(Error);
    expect(hook.current.error?.message).toBe("boom");
    hook.unmount();
  });
});
