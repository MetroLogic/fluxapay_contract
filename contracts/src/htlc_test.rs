use soroban_sdk::{testutils::Address as _, Address, BytesN, Env};

use crate::{contract::Contract, contract::ContractClient, error::ContractError};

fn setup() -> (Env, ContractClient<'static>, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, Contract);
    let client = ContractClient::new(&env, &contract_id);
    let sender = Address::generate(&env);
    let recipient = Address::generate(&env);
    (env, client, sender, recipient)
}

#[test]
fn test_htlc_claim_with_correct_preimage() {
    let (env, client, sender, recipient) = setup();
    let preimage = BytesN::from_array(&env, &[1u8; 32]);
    let hashlock = env.crypto().sha256(&preimage.into()).into();
    let amount = 1000i128;
    let timeout = 100u64;

    let htlc_id = client.create_htlc(&sender, &recipient, &amount, &hashlock, &timeout);

    client.claim_htlc(&htlc_id, &preimage);

    assert_eq!(client.get_balance(&recipient), amount);
    assert!(client.get_htlc(&htlc_id).is_none());
}

#[test]
fn test_htlc_claim_with_wrong_preimage_fails() {
    let (env, client, sender, recipient) = setup();
    let preimage = BytesN::from_array(&env, &[1u8; 32]);
    let wrong_preimage = BytesN::from_array(&env, &[2u8; 32]);
    let hashlock = env.crypto().sha256(&preimage.into()).into();
    let amount = 1000i128;
    let timeout = 100u64;

    let htlc_id = client.create_htlc(&sender, &recipient, &amount, &hashlock, &timeout);

    let result = client.try_claim_htlc(&htlc_id, &wrong_preimage);
    assert_eq!(result, Err(Ok(ContractError::InvalidPreimage)));
    assert_eq!(client.get_balance(&recipient), 0);
    assert!(client.get_htlc(&htlc_id).is_some());
}

#[test]
fn test_htlc_refund_before_timeout_fails() {
    let (env, client, sender, recipient) = setup();
    let preimage = BytesN::from_array(&env, &[1u8; 32]);
    let hashlock = env.crypto().sha256(&preimage.into()).into();
    let amount = 1000i128;
    let timeout = 100u64;

    let htlc_id = client.create_htlc(&sender, &recipient, &amount, &hashlock, &timeout);

    let result = client.try_refund_htlc(&htlc_id);
    assert_eq!(result, Err(Ok(ContractError::TimeoutNotReached)));
    assert!(client.get_htlc(&htlc_id).is_some());
}

#[test]
fn test_htlc_refund_after_timeout_succeeds() {
    let (env, client, sender, recipient) = setup();
    let preimage = BytesN::from_array(&env, &[1u8; 32]);
    let hashlock = env.crypto().sha256(&preimage.into()).into();
    let amount = 1000i128;
    let timeout = 100u64;

    let htlc_id = client.create_htlc(&sender, &recipient, &amount, &hashlock, &timeout);

    env.ledger().set_timestamp(timeout + 1);

    client.refund_htlc(&htlc_id);

    assert_eq!(client.get_balance(&sender), amount);
    assert!(client.get_htlc(&htlc_id).is_none());
}
