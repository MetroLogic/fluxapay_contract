/**
 * Health summary returned by `PaymentProcessor.get_contract_health`.
 */
export interface ContractHealth {
  version: string;
  isPaused: boolean;
  isCreationPaused: boolean;
  treasuryBalance: bigint;
  activePaymentCount: number;
  fxOracleConfigured: boolean;
  merchantRegistryConfigured: boolean;
}
