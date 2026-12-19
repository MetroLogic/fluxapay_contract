//! Issue #945: treasury fees are tracked per settlement token.

use crate::{DataKey, Error, PaymentProcessor, PaymentProcessorClient};
use soroban_sdk::{testutils::Address as _, token, Address, Env};

struct Ctx {
    env: Env,
    client: PaymentProcessorClient<'static>,
    admin: Address,
    usdc: Address,
    xlm: Address,
}

fn setup() -> Ctx {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(PaymentProcessor, ());
    let client = PaymentProcessorClient::new(&env, &id);
    let admin = Address::generate(&env);
    client.initialize_payment_processor(&admin);

    let usdc = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let xlm = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    client.set_usdc_token(&admin, &usdc);
    token::StellarAssetClient::new(&env, &usdc).mint(&id, &1_000_000);
    token::StellarAssetClient::new(&env, &xlm).mint(&id, &1_000_000);
    Ctx {
        env,
        client,
        admin,
        usdc,
        xlm,
    }
}

fn credit(ctx: &Ctx, token: &Address, amount: i128) {
    let token = Some(token.clone());
    ctx.env.as_contract(&ctx.client.address, || {
        PaymentProcessor::credit_treasury(&ctx.env, &token, amount);
    });
}

#[test]
fn test_fees_are_tracked_per_token() {
    let ctx = setup();
    credit(&ctx, &ctx.usdc, 100);
    credit(&ctx, &ctx.xlm, 40);
    credit(&ctx, &ctx.xlm, 2);

    assert_eq!(ctx.client.get_treasury_balance(), 100);
    assert_eq!(ctx.client.get_treasury_balance_for_token(&ctx.usdc), 100);
    assert_eq!(ctx.client.get_treasury_balance_for_token(&ctx.xlm), 42);

    let summary = ctx.client.get_treasury_balances();
    assert_eq!(summary.len(), 2);
    let xlm = summary.iter().find(|s| s.token == ctx.xlm).unwrap();
    assert_eq!(xlm.balance, 42);
    assert_eq!(xlm.fees_collected, 42);
}

#[test]
fn test_withdraw_pays_out_in_the_fee_token_only() {
    let ctx = setup();
    credit(&ctx, &ctx.usdc, 100);
    credit(&ctx, &ctx.xlm, 50);
    let dest = Address::generate(&ctx.env);

    ctx.client
        .withdraw_treasury_for_token(&ctx.admin, &ctx.xlm, &30, &dest);
    assert_eq!(token::TokenClient::new(&ctx.env, &ctx.xlm).balance(&dest), 30);
    assert_eq!(token::TokenClient::new(&ctx.env, &ctx.usdc).balance(&dest), 0);
    assert_eq!(ctx.client.get_treasury_balance_for_token(&ctx.xlm), 20);
    assert_eq!(ctx.client.get_treasury_balance(), 100);

    // USDC balance cannot be drained via the XLM bucket and vice versa.
    assert_eq!(
        ctx.client
            .try_withdraw_treasury_for_token(&ctx.admin, &ctx.xlm, &21, &dest),
        Err(Ok(Error::InsufficientTreasuryBalance))
    );

    // Legacy entry point withdraws USDC.
    ctx.client.withdraw_treasury(&ctx.admin, &100, &dest);
    assert_eq!(token::TokenClient::new(&ctx.env, &ctx.usdc).balance(&dest), 100);
    assert_eq!(ctx.client.get_treasury_balance(), 0);
    assert_eq!(ctx.client.get_treasury_balance_for_token(&ctx.xlm), 20);
}

#[test]
fn test_legacy_single_balance_is_migrated_to_usdc() {
    let ctx = setup();
    ctx.env.as_contract(&ctx.client.address, || {
        ctx.env
            .storage()
            .persistent()
            .set(&DataKey::TreasuryBalance, &75i128);
    });

    // Visible as USDC before any migration write.
    assert_eq!(ctx.client.get_treasury_balance(), 75);
    assert_eq!(ctx.client.get_treasury_balance_for_token(&ctx.xlm), 0);

    // First treasury write migrates it into the USDC bucket.
    credit(&ctx, &ctx.xlm, 5);
    ctx.env.as_contract(&ctx.client.address, || {
        assert!(!ctx.env.storage().persistent().has(&DataKey::TreasuryBalance));
    });
    assert_eq!(ctx.client.get_treasury_balance(), 75);
    assert_eq!(ctx.client.get_treasury_balance_for_token(&ctx.xlm), 5);
}
