use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Vec};

use crate::errors::Error;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merchant {
    pub address: Address,
    pub active: bool,
}

#[contract]
pub struct MerchantRegistry;

#[contractimpl]
impl MerchantRegistry {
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

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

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
    }
}
