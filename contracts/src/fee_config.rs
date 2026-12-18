use soroban_sdk::{contracttype, Address, Env, Map, Symbol};

/// Fee configuration for platform payments.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfig {
    /// Fee in basis points (1 bps = 0.01%).
    pub fee_bps: u32,
    /// Optional flat fee in stroops.
    pub flat_fee: i128,
}

/// Optional fee config wrapper used for overrides.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MaybeFeeConfig {
    None,
    Some(FeeConfig),
}

const GLOBAL_FEE_KEY: Symbol = Symbol::short("global_fee");
const MERCHANT_FEE_KEY: Symbol = Symbol::short("merchant_fee");

/// Storage key for the global fee config.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GlobalFeeKey;

/// Storage key for per-merchant fee overrides.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerchantFeeKey {
    pub merchant: Address,
}

/// Returns the global fee config, defaulting to zero fees if unset.
pub fn get_global_fee(env: &Env) -> FeeConfig {
    env.storage()
        .instance()
        .get(&GLOBAL_FEE_KEY)
        .unwrap_or(FeeConfig {
            fee_bps: 0,
            flat_fee: 0,
        })
}

/// Sets the global fee config.
pub fn set_global_fee(env: &Env, fee_config: FeeConfig) {
    env.storage().instance().set(&GLOBAL_FEE_KEY, &fee_config);
}

/// Returns the active fee config for a merchant: per-merchant override if set,
/// otherwise the global fee config.
pub fn get_effective_fee(env: &Env, merchant: &Address) -> FeeConfig {
    let key = MerchantFeeKey {
        merchant: merchant.clone(),
    };
    if let Some(override_cfg) = env.storage().instance().get::<_, FeeConfig>(&key) {
        override_cfg
    } else {
        get_global_fee(env)
    }
}

/// Sets a per-merchant fee override. Passing `MaybeFeeConfig::None` clears it.
pub fn set_merchant_fee_override(
    env: &Env,
    admin: &Address,
    merchant: &Address,
    fee_config: MaybeFeeConfig,
) {
    admin.require_auth();
    let key = MerchantFeeKey {
        merchant: merchant.clone(),
    };
    match fee_config {
        MaybeFeeConfig::Some(cfg) => {
            env.storage().instance().set(&key, &cfg);
        }
        MaybeFeeConfig::None => {
            env.storage().instance().remove(&key);
        }
    }
}

/// Clears a per-merchant fee override, reverting to the global fee.
pub fn clear_merchant_fee_override(env: &Env, admin: &Address, merchant: &Address) {
    admin.require_auth();
    let key = MerchantFeeKey {
        merchant: merchant.clone(),
    };
    env.storage().instance().remove(&key);
}

/// Computes the fee amount for a given payment amount using the effective fee
/// config for the merchant.
pub fn compute_fee(env: &Env, merchant: &Address, amount: i128) -> i128 {
    let cfg = get_effective_fee(env, merchant);
    let bps_fee = amount.saturating_mul(cfg.fee_bps as i128) / 10_000;
    bps_fee.saturating_add(cfg.flat_fee)
}
