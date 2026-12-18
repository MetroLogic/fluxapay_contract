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
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Vec};

use crate::errors::Error;
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfig {
    pub platform_fee_bps: u32,
    pub merchant_fee_bps: u32,
}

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
impl MaybeFeeConfig {
    pub fn into_option(self) -> Option<FeeConfig> {
        match self {
            MaybeFeeConfig::None => None,
            MaybeFeeConfig::Some(config) => Some(config),
        }
    }
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merchant {
    pub address: Address,
    pub active: bool,
    pub fee_config: Option<FeeConfig>,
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
    pub fn register_merchant(env: Env, merchant: Address) {
        merchant.require_auth();
        let key = merchant.clone();
        env.storage().persistent().set(&key, &Merchant {
            address: merchant.clone(),
            active: true,
        });
        let mut list: Vec<Address> = env
            .storage()
            .persistent()
            .get(&DataKey::Merchants)
            .unwrap_or(Vec::new(&env));
        if !list.contains(&merchant) {
            list.push_back(merchant);
            env.storage().persistent().set(&DataKey::Merchants, &list);
        }
    }

    pub fn set_merchant_active(env: Env, merchant: Address, active: bool) {
        merchant.require_auth();
        let key = merchant.clone();
        let mut record: Merchant = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::MerchantNotFound)
            .unwrap();
        record.active = active;
        env.storage().persistent().set(&key, &record);
    }

    pub fn get_merchant(env: Env, merchant: Address) -> Result<Merchant, Error> {
        env.storage()
            .persistent()
            .get(&merchant)
            .ok_or(Error::MerchantNotFound)
    }

    pub fn is_active_merchant(env: Env, merchant: Address) -> bool {
        match Self::get_merchant(env, merchant) {
            Ok(record) => record.active,
            Err(_) => false,
        }
    }
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
enum DataKey {
    Merchants,
}

    pub fn register_merchant(
        env: Env,
        merchant: Address,
        fee_config: MaybeFeeConfig,
    ) -> Merchant {
        let fee_config = fee_config.into_option();
        let record = Merchant {
            address: merchant.clone(),
            fee_config,
        };
        env.storage().persistent().set(&merchant, &record);
        record
    }

    pub fn get_merchant(env: Env, merchant: Address) -> Option<Merchant> {
        env.storage().persistent().get(&merchant)
    }

    pub fn list_merchants(env: Env) -> Vec<Merchant> {
        Vec::new(&env)
    }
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
    #[test]
    fn test_get_merchant_unregistered_returns_not_found() {
        let env = Env::default();
        let contract_id = env.register_contract(None, MerchantRegistry);
        let client = MerchantRegistryClient::new(&env, &contract_id);
        let merchant = Address::generate(&env);

        assert_eq!(client.get_merchant(&merchant), Err(Error::MerchantNotFound));
    }

    #[test]
    fn test_get_merchant_registered_is_active() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, MerchantRegistry);
        let client = MerchantRegistryClient::new(&env, &contract_id);
        let merchant = Address::generate(&env);

        client.register_merchant(&merchant);
        let record = client.get_merchant(&merchant).unwrap();
        assert!(record.active);
        assert_eq!(record.address, merchant);
    }

    #[test]
    fn test_suspended_merchant_is_inactive() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, MerchantRegistry);
        let client = MerchantRegistryClient::new(&env, &contract_id);
        let merchant = Address::generate(&env);

        client.register_merchant(&merchant);
        client.set_merchant_active(&merchant, &false);
        let record = client.get_merchant(&merchant).unwrap();
        assert!(!record.active);
    fn register_merchant_without_fee_config() {
        let env = Env::default();
        let merchant = Address::generate(&env);
        let record = MerchantRegistry::register_merchant(&env, merchant.clone(), MaybeFeeConfig::None);
        assert_eq!(record.address, merchant);
        assert_eq!(record.fee_config, None);
    }

    #[test]
    fn register_merchant_with_fee_config() {
        let env = Env::default();
        let merchant = Address::generate(&env);
        let config = FeeConfig {
            platform_fee_bps: 100,
            merchant_fee_bps: 50,
        };
        let record = MerchantRegistry::register_merchant(
            &env,
            merchant.clone(),
            MaybeFeeConfig::Some(config.clone()),
        );
        assert_eq!(record.address, merchant);
        assert_eq!(record.fee_config, Some(config));
    }
}
