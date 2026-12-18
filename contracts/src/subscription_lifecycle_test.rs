#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env, Vec};

use crate::payment_processor::{
    PaymentProcessor, PaymentProcessorClient, SubscriptionStatus, MAX_DUNNING_RETRIES,
};

fn setup() -> (Env, PaymentProcessorClient<'static>, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register_contract(None, PaymentProcessor);
    let client = PaymentProcessorClient::new(&env, &contract_id);

    let merchant = Address::generate(&env);
    let subscriber = Address::generate(&env);

    (env, client, merchant, subscriber)
}

#[test]
fn test_full_subscription_lifecycle_create_through_cancel() {
    let (env, client, merchant, subscriber) = setup();

    // 1. Create plan
    let plan_id = client.create_plan(&merchant, &1_000i128, &30u64);
    let plan = client.get_plan(&plan_id);
    assert_eq!(plan.merchant, merchant);
    assert_eq!(plan.amount, 1_000i128);
    assert_eq!(plan.interval, 30u64);

    // 2. Subscribe
    let sub_id = client.subscribe(&subscriber, &plan_id);
    let sub = client.get_subscription(&sub_id);
    assert_eq!(sub.subscriber, subscriber);
    assert_eq!(sub.plan_id, plan_id);
    assert_eq!(sub.status, SubscriptionStatus::Active);
    assert_eq!(sub.current_cycle, 0u32);

    // 3. Charge three cycles
    for expected_cycle in 1..=3u32 {
        client.charge_subscription(&sub_id);
        let sub = client.get_subscription(&sub_id);
        assert_eq!(sub.status, SubscriptionStatus::Active);
        assert_eq!(sub.current_cycle, expected_cycle);
    }

    // 4. Pause
    client.pause_subscription(&sub_id);
    let sub = client.get_subscription(&sub_id);
    assert_eq!(sub.status, SubscriptionStatus::Paused);
    assert_eq!(sub.current_cycle, 3u32);

    // 5. Resume
    client.resume_subscription(&sub_id);
    let sub = client.get_subscription(&sub_id);
    assert_eq!(sub.status, SubscriptionStatus::Active);
    assert_eq!(sub.current_cycle, 3u32);

    // 6. Cancel within grace period
    client.cancel_subscription(&sub_id);
    let sub = client.get_subscription(&sub_id);
    assert_eq!(sub.status, SubscriptionStatus::Cancelled);
    assert_eq!(sub.current_cycle, 3u32);

    // Ensure no further charges are accepted after cancellation
    let result = client.try_charge_subscription(&sub_id);
    assert!(result.is_err());
}

#[test]
fn test_subscription_dunning_auto_cancels_after_max_retries() {
    let (env, client, merchant, subscriber) = setup();

    let plan_id = client.create_plan(&merchant, &1_000i128, &30u64);
    let sub_id = client.subscribe(&subscriber, &plan_id);

    // Force charge failures until dunning retries are exhausted
    for _ in 0..MAX_DUNNING_RETRIES {
        let _ = client.try_charge_subscription(&sub_id);
    }

    let sub = client.get_subscription(&sub_id);
    assert_eq!(sub.status, SubscriptionStatus::Cancelled);
    assert_eq!(sub.current_cycle, 0u32);

    // Subscription should no longer be chargeable
    let result = client.try_charge_subscription(&sub_id);
    assert!(result.is_err());
}
