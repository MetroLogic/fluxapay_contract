//! Issue #939: per-payment overpayment policy (Accept / Reject / PartialAccept).

use crate::access_control::{role_merchant, role_oracle};
use crate::{
    CreatePaymentArgs, Error, OverpaymentPolicy, PaymentProcessor, PaymentProcessorClient,
    PaymentStatus,
};
use soroban_sdk::{
    testutils::{Address as _, BytesN as _},
    Address, BytesN, Env, String, Symbol,
};

struct Ctx {
    env: Env,
    client: PaymentProcessorClient<'static>,
    merchant: Address,
    oracle: Address,
}

fn setup() -> Ctx {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(PaymentProcessor, ());
    let client = PaymentProcessorClient::new(&env, &id);
    let admin = Address::generate(&env);
    client.initialize_payment_processor(&admin);

    let merchant = Address::generate(&env);
    let oracle = Address::generate(&env);
    client.grant_role(&admin, &role_merchant(&env), &merchant);
    client.grant_role(&admin, &role_oracle(&env), &oracle);
    Ctx {
        env,
        client,
        merchant,
        oracle,
    }
}

fn create(ctx: &Ctx, payment_id: &str, amount: i128, policy: Option<OverpaymentPolicy>) {
    let env = &ctx.env;
    ctx.client.create_payment(&CreatePaymentArgs {
        payment_id: String::from_str(env, payment_id),
        merchant_id: ctx.merchant.clone(),
        amount,
        currency: Symbol::new(env, "USDC"),
        deposit_address: Address::generate(env),
        expires_at: None,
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
        overpayment_policy: policy,
    });
}

fn try_verify(ctx: &Ctx, payment_id: &str, received: i128) -> Result<PaymentStatus, Error> {
    let env = &ctx.env;
    match ctx.client.try_verify_payment(
        &ctx.oracle,
        &String::from_str(env, payment_id),
        &BytesN::<32>::random(env),
        &Address::generate(env),
        &received,
        &None,
    ) {
        Ok(Ok(status)) => Ok(status),
        Err(Ok(e)) => Err(e),
        other => panic!("unexpected result: {:?}", other),
    }
}

#[test]
fn test_default_policy_is_accept_and_keeps_overpaid() {
    let ctx = setup();
    create(&ctx, "OP_DEFAULT", 1_000, None);
    assert_eq!(
        ctx.client
            .get_overpayment_policy(&String::from_str(&ctx.env, "OP_DEFAULT")),
        OverpaymentPolicy::Accept
    );
    assert_eq!(try_verify(&ctx, "OP_DEFAULT", 2_000), Ok(PaymentStatus::Overpaid));
}

#[test]
fn test_explicit_accept_policy_keeps_overpaid() {
    let ctx = setup();
    create(&ctx, "OP_ACCEPT", 1_000, Some(OverpaymentPolicy::Accept));
    assert_eq!(try_verify(&ctx, "OP_ACCEPT", 2_000), Ok(PaymentStatus::Overpaid));
}

#[test]
fn test_reject_policy_returns_overpaid_error_and_leaves_payment_pending() {
    let ctx = setup();
    create(&ctx, "OP_REJECT", 1_000, Some(OverpaymentPolicy::Reject));
    assert_eq!(try_verify(&ctx, "OP_REJECT", 2_000), Err(Error::Overpaid));

    let payment = ctx
        .client
        .get_payment(&String::from_str(&ctx.env, "OP_REJECT"));
    assert_eq!(payment.status, PaymentStatus::Pending);
    assert_eq!(payment.amount_received, None);

    // Payer can retry with the exact amount.
    assert_eq!(try_verify(&ctx, "OP_REJECT", 1_000), Ok(PaymentStatus::Confirmed));
}

#[test]
fn test_partial_accept_policy_confirms_payment() {
    let ctx = setup();
    create(&ctx, "OP_PARTIAL", 1_000, Some(OverpaymentPolicy::PartialAccept));
    assert_eq!(
        try_verify(&ctx, "OP_PARTIAL", 2_000),
        Ok(PaymentStatus::Confirmed)
    );
    let payment = ctx
        .client
        .get_payment(&String::from_str(&ctx.env, "OP_PARTIAL"));
    assert_eq!(payment.status, PaymentStatus::Confirmed);
    assert_eq!(payment.amount_received, Some(2_000));
}

#[test]
fn test_policy_not_applied_to_exact_payment() {
    let ctx = setup();
    create(&ctx, "OP_EXACT", 1_000, Some(OverpaymentPolicy::Reject));
    assert_eq!(try_verify(&ctx, "OP_EXACT", 1_000), Ok(PaymentStatus::Confirmed));
}
