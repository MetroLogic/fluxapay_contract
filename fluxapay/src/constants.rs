/// Fallback native-XLM sentinel used when no deployment-specific asset contract
/// address has been configured.
pub const NATIVE_XLM_SENTINEL: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM";

// ---------------------------------------------------------------------------
// Soroban resource fee schedule (Protocol 21 mainnet defaults)
// Used by the gas estimator (Issue #901).
// ---------------------------------------------------------------------------

/// Stroops charged per 10 000 CPU instructions.
pub const GAS_FEE_PER_10K_INSTRUCTIONS: i64 = 100;
/// Stroops charged per persistent ledger read entry.
pub const GAS_FEE_PER_LEDGER_READ: i64 = 6_250;
/// Stroops charged per persistent ledger write entry.
pub const GAS_FEE_PER_LEDGER_WRITE: i64 = 10_000;
/// Stroops charged per emitted contract event.
pub const GAS_FEE_PER_EVENT: i64 = 250;
/// Placeholder balance while the gas estimator's token balance lookup is not wired.
pub const GAS_TOKEN_BALANCE_UNAVAILABLE: i128 = 0;
/// Number of operations covered by the gas estimator's `Operation` enum.
pub const GAS_ESTIMATOR_OPERATION_COUNT: u32 = 16;
