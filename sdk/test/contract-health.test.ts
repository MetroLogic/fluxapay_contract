import test from "node:test";
import assert from "node:assert/strict";
import { FluxapayClient, type ContractHealth } from "../src/index.js";

test("getContractHealth normalizes a contract health response", async () => {
  const client = new FluxapayClient({ network: "testnet", contractId: "C".repeat(56) });
  (client as any).contract = {
    get_contract_health: async () => ({
      result: {
        version: "1.2.3",
        is_paused: true,
        is_creation_paused: false,
        treasury_balance: 5000n,
        active_payment_count: 7,
        fx_oracle_configured: true,
        merchant_registry_configured: false,
      },
    }),
  };

  const health = await client.getContractHealth();

  const expected: ContractHealth = {
    version: "1.2.3",
    isPaused: true,
    isCreationPaused: false,
    treasuryBalance: 5000n,
    activePaymentCount: 7,
    fxOracleConfigured: true,
    merchantRegistryConfigured: false,
  };

  assert.deepEqual(health, expected);
});
