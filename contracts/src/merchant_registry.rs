use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Vec};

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
    pub fee_config: Option<FeeConfig>,
}

#[contract]
pub struct MerchantRegistry;

#[contractimpl]
impl MerchantRegistry {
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

    #[test]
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
