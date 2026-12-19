#![cfg(test)]

//! Issue #628: unit tests for `PaymentProcessor::get_top_merchants`.

use crate::{
    access_control::role_merchant, CreatePaymentArgs, PaymentProcessor, PaymentProcessorClient,
};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env, String, Symbol,
};

fn setup(env: &Env) -> (Address, PaymentProcessorClient<'_>) {
    let contract_id = env.register(PaymentProcessor, ());
    let client = PaymentProcessorClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize_payment_processor(&admin);
    (admin, client)
}

fn payment_args(
    env: &Env,
    payment_id: &str,
    merchant: &Address,
    amount: i128,
) -> CreatePaymentArgs {
    overpayment_policy: None,
    CreatePaymentArgs {
        overpayment_policy: None,
        payment_id: String::from_str(env, payment_id),
        merchant_id: merchant.clone(),
        payer: None,
        amount,
        currency: Symbol::new(env, "USDC"),
        deposit_address: Address::generate(env),
        expires_at: Some(env.ledger().timestamp() + 3600),
        duration_secs: None,
        memo: None,
        memo_type: None,
        token_address: None,
        client_token: None,
        idempotency_key: None,
        metadata_hash: None,
        metadata: None,
        fee_waiver_code: None,
        retry_of_payment_id: None,
        payer_muxed_id: None,
            tip_enabled: false,
    }
}

#[test]
fn test_get_top_merchants_ranks_by_volume_descending() {
    let env = Env::default();
    env.mock_all_auths();
    let (admin, client) = setup(&env);

    // Three merchants with distinct total volumes:
    //   merchant_b: 1_000              (1 payment)
    //   merchant_a: 100 + 300  = 400   (2 payments)
    //   merchant_c: 50 + 50 + 50 = 150 (3 payments)
    let merchant_a = Address::generate(&env);
    let merchant_b = Address::generate(&env);
    let merchant_c = Address::generate(&env);
    for m in [&merchant_a, &merchant_b, &merchant_c] {
        client.grant_role(&admin, &role_merchant(&env), m);
    }

    client.create_payment(&payment_args(&env, "a_1", &merchant_a, 100));
    client.create_payment(&payment_args(&env, "a_2", &merchant_a, 300));
    client.create_payment(&payment_args(&env, "b_1", &merchant_b, 1_000));
    client.create_payment(&payment_args(&env, "c_1", &merchant_c, 50));
    client.create_payment(&payment_args(&env, "c_2", &merchant_c, 50));
    client.create_payment(&payment_args(&env, "c_3", &merchant_c, 50));

    let ranked = client.get_top_merchants(&10);
    assert_eq!(ranked.len(), 3);

    let first = ranked.get(0).unwrap();
    let second = ranked.get(1).unwrap();
    let third = ranked.get(2).unwrap();

    assert_eq!(first.merchant_id, merchant_b);
    assert_eq!(first.total_volume, 1_000);
    assert_eq!(first.payment_count, 1);

    assert_eq!(second.merchant_id, merchant_a);
    assert_eq!(second.total_volume, 400);
    assert_eq!(second.payment_count, 2);

    assert_eq!(third.merchant_id, merchant_c);
    assert_eq!(third.total_volume, 150);
    assert_eq!(third.payment_count, 3);
}

#[test]
fn test_get_top_merchants_respects_limit() {
    let env = Env::default();
    env.mock_all_auths();
    let (admin, client) = setup(&env);

    let merchant_a = Address::generate(&env);
    let merchant_b = Address::generate(&env);
    let merchant_c = Address::generate(&env);
    for m in [&merchant_a, &merchant_b, &merchant_c] {
        client.grant_role(&admin, &role_merchant(&env), m);
    }

    client.create_payment(&payment_args(&env, "a_1", &merchant_a, 400));
    client.create_payment(&payment_args(&env, "b_1", &merchant_b, 1_000));
    client.create_payment(&payment_args(&env, "c_1", &merchant_c, 150));

    // limit smaller than the merchant count -> only the top `limit` entries.
    let top_two = client.get_top_merchants(&2);
    assert_eq!(top_two.len(), 2);
    assert_eq!(top_two.get(0).unwrap().merchant_id, merchant_b);
    assert_eq!(top_two.get(1).unwrap().merchant_id, merchant_a);

    // limit == 0 is treated as the cap -> every tracked merchant is returned.
    let all = client.get_top_merchants(&0);
    assert_eq!(all.len(), 3);

    // limit above the 100 cap is clamped, not rejected.
    let clamped = client.get_top_merchants(&5_000);
    assert_eq!(clamped.len(), 3);
}

#[test]
fn test_get_top_merchants_empty_when_no_payments() {
    let env = Env::default();
    env.mock_all_auths();
    let (_admin, client) = setup(&env);

    let ranked = client.get_top_merchants(&10);
    assert_eq!(ranked.len(), 0);
}

// Issue #941: score decays lazily with inactivity.
#[test]
fn test_merchant_score_decays_after_inactivity() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.timestamp = 1_000);
    let (admin, client) = setup(&env);

    let idle = Address::generate(&env);
    let active = Address::generate(&env);
    for m in [&idle, &active] {
        client.grant_role(&admin, &role_merchant(&env), m);
    }

    client.create_payment(&payment_args(&env, "idle_1", &idle, 1_000_000));
    assert_eq!(client.get_merchant_score(&idle), 1_000_000);

    // 30 days pass with no activity for `idle`.
    env.ledger().with_mut(|li| li.timestamp += 30 * 86_400);
    client.create_payment(&payment_args(&env, "active_1", &active, 900_000));

    let idle_score = client.get_merchant_score(&idle);
    assert!(idle_score < 1_000_000);
    assert!(idle_score < client.get_merchant_score(&active));
    assert_eq!(client.get_merchant_score(&active), 900_000);

    // Ranking uses the decayed score: active merchant now leads.
    let ranked = client.get_top_merchants(&10);
    assert_eq!(ranked.get(0).unwrap().merchant_id, active);
    assert_eq!(ranked.get(1).unwrap().merchant_id, idle);
    // Raw volume is still reported unchanged.
    assert_eq!(ranked.get(1).unwrap().total_volume, 1_000_000);
}

#[test]
fn test_set_score_decay_rate_admin_only_and_bounds() {
    let env = Env::default();
    env.mock_all_auths();
    let (admin, client) = setup(&env);

    assert_eq!(client.get_score_decay_rate(), crate::SCORE_DECAY_BPS_PER_DAY);
    client.set_score_decay_rate(&admin, &10_000);
    assert_eq!(client.get_score_decay_rate(), 10_000);

    assert!(client.try_set_score_decay_rate(&admin, &0).is_err());
    assert!(client.try_set_score_decay_rate(&admin, &10_001).is_err());
    let stranger = Address::generate(&env);
    assert!(client.try_set_score_decay_rate(&stranger, &9_000).is_err());
}
