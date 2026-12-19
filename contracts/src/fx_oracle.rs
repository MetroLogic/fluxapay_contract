//! FX Oracle Contract
//!
//! Provides foreign exchange rate data with staleness checks, deviation
//! guards, and batch submission support.

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env, Symbol, Vec};

/// Maximum number of rates accepted in a single batch submission.
pub const MAX_BATCH_SIZE: u32 = 20;

/// Default maximum allowed deviation between a new rate and the previous rate,
/// expressed in basis points (1% = 100 bps).
pub const DEFAULT_MAX_DEVIATION_BPS: u32 = 500;

/// Default staleness threshold in seconds.
pub const DEFAULT_STALENESS_THRESHOLD: u64 = 3600;

/// Errors returned by the FX oracle contract.
#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FXOracleError {
    /// No rate found for the requested pair.
    RateNotFound = 1,
    /// The stored rate is older than the staleness threshold.
    RateStale = 2,
    /// Caller is not authorized to perform this action.
    Unauthorized = 3,
    /// Batch submission exceeds the maximum allowed size.
    BatchTooLarge = 4,
    /// Submitted rate deviates too far from the previous rate.
    RateDeviationExceeded = 5,
    /// The requested currency pair does not exist.
    PairNotFound = 6,
    /// The provided staleness threshold is invalid.
    InvalidStalenessThreshold = 7,
    /// Batch submission was empty.
    EmptyBatch = 8,
    /// The token is not allowed for this operation.
    TokenNotAllowed = 9,
    /// Rate value must be positive
    InvalidRate = 10,
}

/// A single FX rate entry.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateEntry {
    pub rate: i128,
    pub timestamp: u64,
}

/// Storage keys for the FX oracle contract.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Admin,
    StalenessThreshold,
    MaxDeviationBps,
    Rate(Symbol, Symbol),
}

#[contract]
pub struct FXOracle;

#[contractimpl]
impl FXOracle {
    /// Initialize the contract with an admin address.
    pub fn initialize(env: Env, admin: Address) -> Result<(), FXOracleError> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(FXOracleError::Unauthorized);
        }
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage()
            .instance()
            .set(&DataKey::StalenessThreshold, &DEFAULT_STALENESS_THRESHOLD);
        env.storage()
            .instance()
            .set(&DataKey::MaxDeviationBps, &DEFAULT_MAX_DEVIATION_BPS);
        Ok(())
    }

    /// Set the staleness threshold (in seconds). Admin only.
    pub fn set_staleness_threshold(
        env: Env,
        admin: Address,
        threshold: u64,
    ) -> Result<(), FXOracleError> {
        Self::require_admin(&env, &admin)?;
        if threshold == 0 {
            return Err(FXOracleError::InvalidStalenessThreshold);
        }
        env.storage()
            .instance()
            .set(&DataKey::StalenessThreshold, &threshold);
        Ok(())
    }

    /// Set the maximum allowed deviation in basis points. Admin only.
    pub fn set_max_deviation_bps(
        env: Env,
        admin: Address,
        bps: u32,
    ) -> Result<(), FXOracleError> {
        Self::require_admin(&env, &admin)?;
        env.storage().instance().set(&DataKey::MaxDeviationBps, &bps);
        Ok(())
    }

    /// Store a single rate for a currency pair. Admin only.
    pub fn set_rate(
        env: Env,
        admin: Address,
        base: Symbol,
        quote: Symbol,
        rate: i128,
    ) -> Result<(), FXOracleError> {
        Self::require_admin(&env, &admin)?;
        Self::store_rate(&env, base, quote, rate)
    }

    /// Store a batch of rates. Admin only.
    pub fn set_rates(
        env: Env,
        admin: Address,
        rates: Vec<(Symbol, Symbol, i128)>,
    ) -> Result<(), FXOracleError> {
        Self::require_admin(&env, &admin)?;
        if rates.is_empty() {
            return Err(FXOracleError::EmptyBatch);
        }
        if rates.len() > MAX_BATCH_SIZE {
            return Err(FXOracleError::BatchTooLarge);
        }
        for entry in rates.iter() {
            let (base, quote, rate) = entry;
            Self::store_rate(&env, base, quote, rate)?;
        }
        Ok(())
    }

    /// Get the current rate for a currency pair, enforcing staleness.
    pub fn get_rate(
        env: Env,
        base: Symbol,
        quote: Symbol,
    ) -> Result<i128, FXOracleError> {
        let entry: RateEntry = env
            .storage()
            .persistent()
            .get(&DataKey::Rate(base, quote))
            .ok_or(FXOracleError::RateNotFound)?;
        let threshold: u64 = env
            .storage()
            .instance()
            .get(&DataKey::StalenessThreshold)
            .unwrap_or(DEFAULT_STALENESS_THRESHOLD);
        let now = env.ledger().timestamp();
        if now.saturating_sub(entry.timestamp) > threshold {
            return Err(FXOracleError::RateStale);
        }
        Ok(entry.rate)
    }

    /// Internal helper: validate and store a rate.
    fn store_rate(
        env: &Env,
        base: Symbol,
        quote: Symbol,
        rate: i128,
    ) -> Result<(), FXOracleError> {
        if rate <= 0 {
            return Err(FXOracleError::InvalidRate);
        }
        let key = DataKey::Rate(base, quote);
        if let Some(prev) = env
            .storage()
            .persistent()
            .get::<DataKey, RateEntry>(&key)
        {
            let max_bps: u32 = env
                .storage()
                .instance()
                .get(&DataKey::MaxDeviationBps)
                .unwrap_or(DEFAULT_MAX_DEVIATION_BPS);
            let diff = (rate - prev.rate).abs();
            let allowed = prev.rate * (max_bps as i128) / 10_000;
            if diff > allowed {
                return Err(FXOracleError::RateDeviationExceeded);
            }
        }
        let entry = RateEntry {
            rate,
            timestamp: env.ledger().timestamp(),
        };
        env.storage().persistent().set(&key, &entry);
        Ok(())
    }

    /// Internal helper: ensure the caller is the admin.
    fn require_admin(env: &Env, caller: &Address) -> Result<(), FXOracleError> {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(FXOracleError::Unauthorized)?;
        if &admin != caller {
            return Err(FXOracleError::Unauthorized);
        }
        caller.require_auth();
        Ok(())
    }
}
