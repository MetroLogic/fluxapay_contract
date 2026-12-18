/**
 * Issue #1374: getNetworkConfig helper.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";

import { getNetworkConfig } from "../src/network-profiles.js";

describe("getNetworkConfig (Issue #1374)", () => {
  test("returns config for testnet, mainnet, and local", () => {
    const testnet = getNetworkConfig("testnet");
    assert.equal(testnet.rpcUrl, "https://soroban-testnet.stellar.org");
    assert.equal(typeof testnet.networkPassphrase, "string");
    assert.ok(testnet.contractIds);
    assert.equal(typeof testnet.contractIds.paymentProcessor, "string");

    const mainnet = getNetworkConfig("mainnet");
    assert.equal(mainnet.rpcUrl, "https://soroban-rpc.stellar.org");
    assert.ok(mainnet.contractIds);

    const local = getNetworkConfig("local");
    assert.equal(local.rpcUrl, "http://localhost:8000/soroban/rpc");
    assert.ok(local.contractIds);
  });

  test("throws a descriptive error for unknown network", () => {
    assert.throws(
      () => getNetworkConfig("devnet" as any),
      /Unknown network "devnet"/,
    );
  });
});
