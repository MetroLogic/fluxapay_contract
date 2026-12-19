#![cfg(test)]

//! Issue #940: `get_payment_summary` returns charge + refunds + linked stream.

use crate::{
    access_control::role_merchant,
    stream::{PaymentStream, StreamDataKey, StreamStatus},
    CreatePaymentArgs, DataKey, Error, PaymentProcessor, PaymentProcessorClient, Refund,
    RefundStatus,
};
use soroban_sdk::{testutils::Address as _, Address, Env, String, Symbol, Vec};

const AMOUNT: i128 = 1_000_000_000;

fn setup(env: &Env) -> (Address, Address, PaymentProcessorClient<'_>) {
    env.mock_all_auths();
    let contract_id = env.register(PaymentProcessor, ());
    let client = PaymentProcessorClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize_payment_processor(&admin);
    let merchant = Address::generate(env);
    client.grant_role(&admin, &role_merchant(env), &merchant);
    (contract_id, merchant, client)
}

fn create(env: &Env, client: &PaymentProcessorClient<'_>, merchant: &Address, id: &str) -> String {
    let payment_id = String::from_str(env, id);
    client.create_payment(&CreatePaymentArgs {
        payment_id: payment_id.clone(),
        merchant_id: merchant.clone(),
        amount: AMOUNT,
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
        payer: None,
        allow_partial: None,
        tip_enabled: false,
        settle_at: None,
    });
    payment_id
}

fn seed_refunds(
    env: &Env,
    contract_id: &Address,
    payment_id: &String,
    refunds: &[(&str, i128, RefundStatus)],
) {
    env.as_contract(contract_id, || {
        let mut ids: Vec<String> = Vec::new(env);
        for (id, amount, status) in refunds.iter() {
            let refund_id = String::from_str(env, id);
            let refund = Refund {
                refund_id: refund_id.clone(),
                payment_id: payment_id.clone(),
                amount: *amount,
                reason: String::from_str(env, "test"),
                status: status.clone(),
                requester: Address::generate(env),
                created_at: env.ledger().timestamp(),
                processed_at: None,
                receipt_hash: None,
                approved: false,
                expiry_at: env.ledger().timestamp() + 86_400,
            };
            env.storage()
                .persistent()
                .set(&DataKey::Refund(refund_id.clone()), &refund);
            ids.push_back(refund_id);
        }
        env.storage()
            .persistent()
            .set(&DataKey::PaymentRefunds(payment_id.clone()), &ids);
    });
}

fn seed_stream(env: &Env, contract_id: &Address, payment_id: &String) {
    env.as_contract(contract_id, || {
        let stream = PaymentStream {
            stream_id: payment_id.clone(),
            sender: Address::generate(env),
            receiver: Address::generate(env),
            destination: None,
            token: Address::generate(env),
            rate_per_second: 10,
            min_rate_per_second: 1,
            remaining_deposit: 1_000,
            last_checkpoint_at: env.ledger().timestamp(),
            accrued_at_checkpoint: 0,
            accrued_at_pause: 0,
            status: StreamStatus::Active,
            cliff_at: None,
            cliff_reached: false,
            milestones_approved: true,
        };
        env.storage()
            .persistent()
            .set(&StreamDataKey::Stream(payment_id.clone()), &stream);
    });
}

#[test]
fn summary_missing_payment_returns_not_found() {
    let env = Env::default();
    let (_, _, client) = setup(&env);
    let res = client.try_get_payment_summary(&String::from_str(&env, "nope"));
    assert_eq!(res, Err(Ok(Error::PaymentNotFound)));
}

#[test]
fn summary_no_refunds_no_stream() {
    let env = Env::default();
    let (_, merchant, client) = setup(&env);
    let id = create(&env, &client, &merchant, "sum_01");

    let s = client.get_payment_summary(&id);
    assert_eq!(s.charge.payment_id, id);
    assert_eq!(s.refunds.len(), 0);
    assert!(s.stream.is_none());
    assert_eq!(s.total_refunded, 0);
    assert_eq!(s.net_amount, AMOUNT);
}

#[test]
fn summary_partial_refunds_skips_cancelled_and_counts_completed_only() {
    let env = Env::default();
    let (contract_id, merchant, client) = setup(&env);
    let id = create(&env, &client, &merchant, "sum_02");
    seed_refunds(
        &env,
        &contract_id,
        &id,
        &[
            ("r1", 100, RefundStatus::Completed),
            ("r2", 200, RefundStatus::Pending),
            ("r3", 300, RefundStatus::Cancelled),
            ("r4", 50, RefundStatus::Completed),
        ],
    );

    let s = client.get_payment_summary(&id);
    assert_eq!(s.refunds.len(), 3);
    assert_eq!(s.total_refunded, 150);
    assert_eq!(s.net_amount, AMOUNT - 150);
    assert!(s.stream.is_none());
}

#[test]
fn summary_full_refund_with_stream() {
    let env = Env::default();
    let (contract_id, merchant, client) = setup(&env);
    let id = create(&env, &client, &merchant, "sum_03");
    seed_refunds(&env, &contract_id, &id, &[("r1", AMOUNT, RefundStatus::Completed)]);
    seed_stream(&env, &contract_id, &id);

    let s = client.get_payment_summary(&id);
    assert_eq!(s.refunds.len(), 1);
    assert_eq!(s.total_refunded, AMOUNT);
    assert_eq!(s.net_amount, 0);
    assert_eq!(s.stream.unwrap().stream_id, id);
}
