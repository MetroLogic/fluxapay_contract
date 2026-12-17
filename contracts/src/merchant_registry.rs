use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Symbol};

/// Fee configuration for platform settlements.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfig {
    /// Fee in basis points (1 bps = 0.01%).
    pub fee_bps: u32,
    /// Address that receives the fee.
    pub fee_recipient: Address,
}

/// Optional fee config used for per-merchant overrides.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MaybeFeeConfig {
    None,
    Some(FeeConfig),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Admin,
    GlobalFee,
    MerchantFee(Address),
}

#[contract]
pub struct MerchantRegistry;

#[contractimpl]
impl MerchantRegistry {
    /// Initialize the registry with an admin and the global platform fee.
    pub fn initialize(env: Env, admin: Address, global_fee: FeeConfig) {
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::GlobalFee, &global_fee);
    }

    /// Return the configured admin.
    pub fn get_admin(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("admin not set")
    }

    /// Return the global platform fee.
    pub fn get_global_fee(env: Env) -> FeeConfig {
        env.storage()
            .instance()
            .get(&DataKey::GlobalFee)
            .expect("global fee not set")
    }

    /// Set or clear a per-merchant fee override. Admin only.
    pub fn set_merchant_fee_override(
        env: Env,
        admin: Address,
        merchant: Address,
        fee_config: MaybeFeeConfig,
    ) {
        admin.require_auth();
        let stored_admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("admin not set");
        assert!(admin == stored_admin, "not admin");

        match fee_config {
            MaybeFeeConfig::Some(config) => {
                env.storage()
                    .persistent()
                    .set(&DataKey::MerchantFee(merchant), &config);
            }
            MaybeFeeConfig::None => {
                env.storage()
                    .persistent()
                    .remove(&DataKey::MerchantFee(merchant));
            }
        }
    }

    /// Clear a per-merchant fee override. Admin only.
    pub fn clear_merchant_fee_override(env: Env, admin: Address, merchant: Address) {
        admin.require_auth();
        let stored_admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("admin not set");
        assert!(admin == stored_admin, "not admin");

        env.storage()
            .persistent()
            .remove(&DataKey::MerchantFee(merchant));
    }

    /// Return the active fee config for a merchant: override if present, else global.
    pub fn get_effective_fee(env: Env, merchant: Address) -> FeeConfig {
        if let Some(config) = env
            .storage()
            .persistent()
            .get::<DataKey, FeeConfig>(&DataKey::MerchantFee(merchant))
        {
            return config;
        }
        env.storage()
            .instance()
            .get(&DataKey::GlobalFee)
            .expect("global fee not set")
    }

    /// Return the per-merchant override, if any.
    pub fn get_merchant_fee_override(env: Env, merchant: Address) -> MaybeFeeConfig {
        match env
            .storage()
            .persistent()
            .get::<DataKey, FeeConfig>(&DataKey::MerchantFee(merchant))
        {
            Some(config) => MaybeFeeConfig::Some(config),
            None => MaybeFeeConfig::None,
        }
    }
}

/// Helper used by PaymentProcessor to resolve the fee for a merchant.
pub fn resolve_fee(env: &Env, merchant: &Address) -> FeeConfig {
    if let Some(config) = env
        .storage()
        .persistent()
        .get::<DataKey, FeeConfig>(&DataKey::MerchantFee(merchant.clone()))
    {
        return config;
    }
    env.storage()
        .instance()
        .get(&DataKey::GlobalFee)
        .expect("global fee not set")
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    fn setup() -> (Env, MerchantRegistryClient<'static>, Address, FeeConfig) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, MerchantRegistry);
        let client = MerchantRegistryClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let recipient = Address::generate(&env);
        let global = FeeConfig {
            fee_bps: 250,
            fee_recipient: recipient,
        };
        client.initialize(&admin, &global);
        (env, client, admin, global)
    }

    #[test]
    fn global_fee_applies_when_no_override() {
        let (env, client, _admin, global) = setup();
        let merchant = Address::generate(&env);
        assert_eq!(client.get_effective_fee(&merchant), global);
    }

    #[test]
    fn per_merchant_override_takes_precedence() {
        let (env, client, admin, global) = setup();
        let merchant = Address::generate(&env);
        let custom = FeeConfig {
            fee_bps: 50,
            fee_recipient: Address::generate(&env),
        };
        client.set_merchant_fee_override(&admin, &merchant, &MaybeFeeConfig::Some(custom.clone()));
        assert_eq!(client.get_effective_fee(&merchant), custom);
        assert_ne!(client.get_effective_fee(&merchant), global);
    }

    #[test]
    fn clear_override_falls_back_to_global() {
        let (env, client, admin, global) = setup();
        let merchant = Address::generate(&env);
        let custom = FeeConfig {
            fee_bps: 0,
            fee_recipient: Address::generate(&env),
        };
        client.set_merchant_fee_override(&admin, &merchant, &MaybeFeeConfig::Some(custom));
        client.clear_merchant_fee_override(&admin, &merchant);
        assert_eq!(client.get_effective_fee(&merchant), global);
    }
}
