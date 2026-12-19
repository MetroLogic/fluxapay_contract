/// Fallback native-XLM sentinel used when no deployment-specific asset contract
/// address has been configured.
pub const NATIVE_XLM_SENTINEL: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM";

/// Issue #941: Default merchant score decay, in basis points retained per day
/// of inactivity (9_900 = 99% retained, i.e. 1% daily decay). Admins can
/// override it with `PaymentProcessor::set_score_decay_rate`.
pub const SCORE_DECAY_BPS_PER_DAY: u32 = 9_900;

/// Issue #941: Seconds in one decay period.
pub const SCORE_DECAY_PERIOD_SECS: u64 = 86_400;

/// Issue #941: Cap on the number of decay periods applied in one read, keeping
/// the per-merchant compute cost bounded (a score is effectively zero long
/// before this at any rate below 10_000 bps).
pub const SCORE_DECAY_MAX_DAYS: u64 = 3_650;
