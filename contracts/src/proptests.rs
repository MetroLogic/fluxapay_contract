use proptest::prelude::*;

use crate::types::{ContractError, PaymentRequest};
use crate::{create_payment, KYC_TIER_CAPS};

proptest! {
    #[test]
    fn prop_create_payment_amount_boundaries(
        amount in any::<i128>(),
        tier in 0usize..KYC_TIER_CAPS.len(),
    ) {
        let cap = KYC_TIER_CAPS[tier];
        let request = PaymentRequest {
            amount,
            kyc_tier: tier as u32,
            ..Default::default()
        };

        let result = create_payment(request);

        if amount <= 0 {
            prop_assert_eq!(result, Err(ContractError::InvalidAmount));
        } else if amount > cap {
            prop_assert_eq!(result, Err(ContractError::VolumeLimitExceeded));
        } else {
            prop_assert!(result.is_ok());
        }
    }

    #[test]
    fn prop_create_payment_zero_and_negative(amount in i128::MIN..=0) {
        let request = PaymentRequest {
            amount,
            kyc_tier: 0,
            ..Default::default()
        };

        prop_assert_eq!(create_payment(request), Err(ContractError::InvalidAmount));
    }

    #[test]
    fn prop_create_payment_i128_max(kyc_tier in 0u32..KYC_TIER_CAPS.len() as u32) {
        let request = PaymentRequest {
            amount: i128::MAX,
            kyc_tier,
            ..Default::default()
        };

        prop_assert_eq!(
            create_payment(request),
            Err(ContractError::VolumeLimitExceeded)
        );
use soroban_sdk::{
    testutils::Address as _,
    Address, BytesN, Env, Symbol, Vec,
};

use crate::{Contract, ContractClient};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn test_register_and_get_contract(
        name in "[a-zA-Z0-9_]{1,32}",
        description in "[a-zA-Z0-9 _-]{0,128}",
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, Contract);
        let client = ContractClient::new(&env, &contract_id);

        let owner = Address::generate(&env);
        let name_sym = Symbol::new(&env, &name);
        let desc_sym = Symbol::new(&env, &description);

        client.register_contract(&owner, &name_sym, &desc_sym);

        let stored = client.get_contract(&name_sym);
        prop_assert_eq!(stored.name, name_sym);
        prop_assert_eq!(stored.description, desc_sym);
        prop_assert_eq!(stored.owner, owner);
    }

    #[test]
    fn test_contract_count_increments(
        count in 1usize..=8,
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, Contract);
        let client = ContractClient::new(&env, &contract_id);

        let owner = Address::generate(&env);

        for i in 0..count {
            let name = Symbol::new(&env, &format!("contract_{}", i));
            let desc = Symbol::new(&env, &format!("desc_{}", i));
            client.register_contract(&owner, &name, &desc);
        }

        prop_assert_eq!(client.get_contract_count(), count as u32);
    }

    #[test]
    fn test_list_contracts_returns_all(
        count in 1usize..=8,
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, Contract);
        let client = ContractClient::new(&env, &contract_id);

        let owner = Address::generate(&env);
        let mut expected: Vec<Symbol> = Vec::new(&env);

        for i in 0..count {
            let name = Symbol::new(&env, &format!("contract_{}", i));
            let desc = Symbol::new(&env, &format!("desc_{}", i));
            client.register_contract(&owner, &name, &desc);
            expected.push_back(name);
        }

        let listed = client.list_contracts();
        prop_assert_eq!(listed.len(), expected.len());
        for i in 0..expected.len() {
            prop_assert_eq!(listed.get(i).unwrap(), expected.get(i).unwrap());
        }
    }

    #[test]
    fn test_duplicate_registration_fails(
        name in "[a-zA-Z0-9_]{1,32}",
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, Contract);
        let client = ContractClient::new(&env, &contract_id);

        let owner = Address::generate(&env);
        let name_sym = Symbol::new(&env, &name);
        let desc_sym = Symbol::new(&env, "desc");

        client.register_contract(&owner, &name_sym, &desc_sym);

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            client.register_contract(&owner, &name_sym, &desc_sym);
        }));

        prop_assert!(result.is_err());
    }

    #[test]
    fn test_update_contract_preserves_owner(
        name in "[a-zA-Z0-9_]{1,32}",
        new_desc in "[a-zA-Z0-9 _-]{0,128}",
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, Contract);
        let client = ContractClient::new(&env, &contract_id);

        let owner = Address::generate(&env);
        let name_sym = Symbol::new(&env, &name);
        let desc_sym = Symbol::new(&env, "initial");

        client.register_contract(&owner, &name_sym, &desc_sym);

        let new_desc_sym = Symbol::new(&env, &new_desc);
        client.update_contract(&owner, &name_sym, &new_desc_sym);

        let stored = client.get_contract(&name_sym);
        prop_assert_eq!(stored.owner, owner);
        prop_assert_eq!(stored.description, new_desc_sym);
    }

    #[test]
    fn test_remove_contract_decrements_count(
        count in 1usize..=8,
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, Contract);
        let client = ContractClient::new(&env, &contract_id);

        let owner = Address::generate(&env);
        let mut names: Vec<Symbol> = Vec::new(&env);

        for i in 0..count {
            let name = Symbol::new(&env, &format!("contract_{}", i));
            let desc = Symbol::new(&env, &format!("desc_{}", i));
            client.register_contract(&owner, &name, &desc);
            names.push_back(name);
        }

        let to_remove = names.get(0).unwrap();
        client.remove_contract(&owner, &to_remove);

        prop_assert_eq!(client.get_contract_count(), (count - 1) as u32);
    }

    #[test]
    fn test_hash_determinism(
        data in proptest::collection::vec(any::<u8>(), 0..64),
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, Contract);
        let client = ContractClient::new(&env, &contract_id);

        let mut arr = [0u8; 32];
        for (i, b) in data.iter().enumerate().take(32) {
            arr[i] = *b;
        }
        let input = BytesN::from_array(&env, &arr);

        let h1 = client.hash_data(&input);
        let h2 = client.hash_data(&input);

        prop_assert_eq!(h1, h2);
    }
}
