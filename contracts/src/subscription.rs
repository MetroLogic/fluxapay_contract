//! Subscription contract for recurring payments.
//!
//! Manages subscription lifecycle: creation, pausing, resuming, cancellation,
//! and payment processing with dunning support.

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env, Vec};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubscriptionError {
    NotFound = 1,
    InvalidState = 2,
    Unauthorized = 3,
    InvalidAmount = 4,
    AlreadyExists = 5,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubscriptionStatus {
    Active = 0,
    Paused = 1,
    PastDue = 2,
    Completed = 3,
    Cancelled = 4,
    CancelledDueToPaymentFailure = 5,
use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env};
use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env, Symbol, Vec};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum SubscriptionError {
    NotFound = 1,
    NotActive = 2,
    ChargeFailed = 3,
    Unauthorized = 4,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Subscription {
    pub subscriber: Address,
    pub merchant: Address,
    pub amount: i128,
    pub interval: u64,
    pub next_payment: u64,
    pub status: SubscriptionStatus,
    pub retry_count: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubscriptionKey {
    pub subscriber: Address,
    pub merchant: Address,
    pub interval_secs: u64,
    pub last_charge_at: u64,
    pub paused: bool,
    pub active: bool,
}

#[contract]
pub struct SubscriptionContract;

#[contractimpl]
impl SubscriptionContract {
    pub fn create_subscription(
        env: Env,
        subscriber: Address,
        merchant: Address,
        amount: i128,
        interval: u64,
    ) -> Result<Subscription, SubscriptionError> {
        subscriber.require_auth();
        if amount <= 0 {
            return Err(SubscriptionError::InvalidAmount);
        }
        let key = SubscriptionKey {
            subscriber: subscriber.clone(),
            merchant: merchant.clone(),
        };
        if env.storage().persistent().has(&key) {
            return Err(SubscriptionError::AlreadyExists);
        }
        let now = env.ledger().timestamp();
        interval_secs: u64,
    ) -> u64 {
        subscriber.require_auth();
        let id = env.storage().instance().get(&"next_id").unwrap_or(0u64) + 1;
        let sub = Subscription {
            subscriber,
            merchant,
            amount,
            interval,
            next_payment: now + interval,
            status: SubscriptionStatus::Active,
            retry_count: 0,
        };
        env.storage().persistent().set(&key, &sub);
        Ok(sub)
    }

    pub fn get_subscription(
        env: Env,
        subscriber: Address,
        merchant: Address,
    ) -> Result<Subscription, SubscriptionError> {
        let key = SubscriptionKey {
            subscriber,
            merchant,
        };
        env.storage()
            .persistent()
            .get(&key)
            .ok_or(SubscriptionError::NotFound)
    }

    pub fn pause_subscription(
        env: Env,
        subscriber: Address,
        merchant: Address,
    ) -> Result<Subscription, SubscriptionError> {
        subscriber.require_auth();
        let key = SubscriptionKey {
            subscriber: subscriber.clone(),
            merchant: merchant.clone(),
        };
        let mut sub: Subscription = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(SubscriptionError::NotFound)?;

        match sub.status {
            SubscriptionStatus::Active => {}
            SubscriptionStatus::PastDue
            | SubscriptionStatus::Completed
            | SubscriptionStatus::Cancelled
            | SubscriptionStatus::CancelledDueToPaymentFailure => {
                return Err(SubscriptionError::InvalidState);
            }
            SubscriptionStatus::Paused => return Err(SubscriptionError::InvalidState),
        }

        sub.status = SubscriptionStatus::Paused;
        env.storage().persistent().set(&key, &sub);
        Ok(sub)
    }

    pub fn resume_subscription(
        env: Env,
        subscriber: Address,
        merchant: Address,
    ) -> Result<Subscription, SubscriptionError> {
        subscriber.require_auth();
        let key = SubscriptionKey {
            subscriber: subscriber.clone(),
            merchant: merchant.clone(),
        };
        let mut sub: Subscription = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(SubscriptionError::NotFound)?;

        if sub.status != SubscriptionStatus::Paused {
            return Err(SubscriptionError::InvalidState);
        }

        sub.status = SubscriptionStatus::Active;
        env.storage().persistent().set(&key, &sub);
        Ok(sub)
    }

    pub fn cancel_subscription(
        env: Env,
        subscriber: Address,
        merchant: Address,
    ) -> Result<Subscription, SubscriptionError> {
        subscriber.require_auth();
        let key = SubscriptionKey {
            subscriber: subscriber.clone(),
            merchant: merchant.clone(),
        };
        let mut sub: Subscription = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(SubscriptionError::NotFound)?;

        match sub.status {
            SubscriptionStatus::Active | SubscriptionStatus::Paused | SubscriptionStatus::PastDue => {
                sub.status = SubscriptionStatus::Cancelled;
            }
            _ => return Err(SubscriptionError::InvalidState),
        }

        env.storage().persistent().set(&key, &sub);
        Ok(sub)
    }

    /// Allows a merchant to cancel any subscriber on a plan they own.
    ///
    /// The calling merchant must authenticate and the subscription must belong
    /// to that merchant. On success the subscription is marked `Cancelled` and
    /// a `SUBSCRIPTION/MERCHANT_CANCELLED` event is emitted with the plan ID
    /// and subscriber address.
    pub fn cancel_subscription_as_merchant(
        env: Env,
        merchant: Address,
        plan_id: u64,
        subscriber: Address,
    ) -> Result<Subscription, SubscriptionError> {
        merchant.require_auth();

        let key = SubscriptionKey {
            subscriber: subscriber.clone(),
            merchant: merchant.clone(),
        };
        let mut sub: Subscription = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(SubscriptionError::NotFound)?;

        // Verify the plan belongs to the calling merchant.
        if sub.merchant != merchant {
            return Err(SubscriptionError::Unauthorized);
        }

        match sub.status {
            SubscriptionStatus::Active | SubscriptionStatus::Paused | SubscriptionStatus::PastDue => {
                sub.status = SubscriptionStatus::Cancelled;
            }
            _ => return Err(SubscriptionError::InvalidState),
        }

        env.storage().persistent().set(&key, &sub);

        env.events().publish(
            (soroban_sdk::symbol_short!("SUBSCRIPTION"), soroban_sdk::symbol_short!("MERCHANT_CANCELLED")),
            (plan_id, subscriber),
        );

        Ok(sub)
    }

    pub fn list_subscriptions(env: Env, subscriber: Address) -> Vec<Subscription> {
        let _ = (env, subscriber);
        Vec::new(&env)
            interval_secs,
            last_charge_at: env.ledger().timestamp(),
            paused: false,
        };
        env.storage().persistent().set(&id, &sub);
        env.storage().instance().set(&"next_id", &id);
        id
    }

    pub fn pause_subscription(env: Env, id: u64) {
        let mut sub: Subscription = env.storage().persistent().get(&id).unwrap();
        sub.subscriber.require_auth();
        sub.paused = true;
        env.storage().persistent().set(&id, &sub);
    }

    pub fn resume_subscription(env: Env, id: u64) {
        let mut sub: Subscription = env.storage().persistent().get(&id).unwrap();
        sub.subscriber.require_auth();
        sub.paused = false;
        env.storage().persistent().set(&id, &sub);
    }

    pub fn charge_subscription(env: Env, id: u64) {
        let mut sub: Subscription = env.storage().persistent().get(&id).unwrap();
        assert!(!sub.paused, "subscription is paused");

        let now = env.ledger().timestamp();
        let next_charge_at = sub.last_charge_at + sub.interval_secs;
        assert!(now >= next_charge_at, "subscription not due");

        let token_client = token::Client::new(&env, &sub.merchant);
        token_client.transfer(&sub.subscriber, &sub.merchant, &sub.amount);

        // Advance the billing baseline by exactly one interval so that a late
        // charge does not permanently shift the billing cadence.
        sub.last_charge_at += sub.interval_secs;
        env.storage().persistent().set(&id, &sub);
    }

    pub fn get_subscription(env: Env, id: u64) -> Subscription {
        env.storage().persistent().get(&id).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::Env;

    fn setup() -> (Env, SubscriptionContractClient<'static>, Address, Address) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, SubscriptionContract);
        let client = SubscriptionContractClient::new(&env, &contract_id);
        let subscriber = Address::generate(&env);
        let merchant = Address::generate(&env);
        (env, client, subscriber, merchant)
    }

    #[test]
    fn test_pause_active_subscription() {
        let (_env, client, subscriber, merchant) = setup();
        client.create_subscription(&subscriber, &merchant, &100, &3600);

        let paused = client.pause_subscription(&subscriber, &merchant);
        assert_eq!(paused.status, SubscriptionStatus::Paused);

        let fetched = client.get_subscription(&subscriber, &merchant);
        assert_eq!(fetched.status, SubscriptionStatus::Paused);
    }

    #[test]
    fn test_resume_paused_subscription() {
        let (_env, client, subscriber, merchant) = setup();
        client.create_subscription(&subscriber, &merchant, &100, &3600);
        client.pause_subscription(&subscriber, &merchant);

        let resumed = client.resume_subscription(&subscriber, &merchant);
        assert_eq!(resumed.status, SubscriptionStatus::Active);
    }

    #[test]
    fn test_pause_past_due_subscription_fails() {
        let (env, client, subscriber, merchant) = setup();
        client.create_subscription(&subscriber, &merchant, &100, &3600);

        // Simulate a PastDue subscription directly in storage.
        let key = SubscriptionKey {
            subscriber: subscriber.clone(),
            merchant: merchant.clone(),
        };
        let mut sub = client.get_subscription(&subscriber, &merchant);
        sub.status = SubscriptionStatus::PastDue;
        env.as_contract(&client.address, || {
            env.storage().persistent().set(&key, &sub);
        });

        let result = client.try_pause_subscription(&subscriber, &merchant);
        assert_eq!(result, Err(Ok(SubscriptionError::InvalidState)));

        let fetched = client.get_subscription(&subscriber, &merchant);
        assert_eq!(fetched.status, SubscriptionStatus::PastDue);
    }

    #[test]
    fn test_pause_completed_subscription_fails() {
        let (env, client, subscriber, merchant) = setup();
        client.create_subscription(&subscriber, &merchant, &100, &3600);

        let key = SubscriptionKey {
            subscriber: subscriber.clone(),
            merchant: merchant.clone(),
        };
        let mut sub = client.get_subscription(&subscriber, &merchant);
        sub.status = SubscriptionStatus::Completed;
        env.as_contract(&client.address, || {
            env.storage().persistent().set(&key, &sub);
        });

        let result = client.try_pause_subscription(&subscriber, &merchant);
        assert_eq!(result, Err(Ok(SubscriptionError::InvalidState)));
    }

    #[test]
    fn test_merchant_can_cancel_subscriber_on_own_plan() {
        let (_env, client, subscriber, merchant) = setup();
        client.create_subscription(&subscriber, &merchant, &100, &3600);

        let cancelled = client.cancel_subscription_as_merchant(&merchant, &1, &subscriber);
        assert_eq!(cancelled.status, SubscriptionStatus::Cancelled);

        let fetched = client.get_subscription(&subscriber, &merchant);
        assert_eq!(fetched.status, SubscriptionStatus::Cancelled);
    }

    #[test]
    fn test_merchant_cannot_cancel_subscriber_on_other_merchants_plan() {
        let (env, client, subscriber, merchant) = setup();
        let other_merchant = Address::generate(&env);
        client.create_subscription(&subscriber, &merchant, &100, &3600);

        let result = client.try_cancel_subscription_as_merchant(&other_merchant, &1, &subscriber);
        assert_eq!(result, Err(Ok(SubscriptionError::NotFound)));

        let fetched = client.get_subscription(&subscriber, &merchant);
        assert_eq!(fetched.status, SubscriptionStatus::Active);
    }

    #[test]
    fn test_non_merchant_cannot_cancel_subscription_as_merchant() {
        let (env, client, subscriber, merchant) = setup();
        let non_merchant = Address::generate(&env);
        client.create_subscription(&subscriber, &merchant, &100, &3600);

        let result = client.try_cancel_subscription_as_merchant(&non_merchant, &1, &subscriber);
        assert_eq!(result, Err(Ok(SubscriptionError::NotFound)));
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::{token, Env};

    fn setup(env: &Env, interval_secs: u64) -> (SubscriptionContractClient, u64, Address, Address) {
        let subscriber = Address::generate(env);
        let merchant = Address::generate(env);
        let token_id = env.register_stellar_asset_contract(merchant.clone());
        let token_admin = token::StellarAssetClient::new(env, &token_id);
        token_admin.mint(&subscriber, &1_000_000);

        let contract_id = env.register_contract(None, SubscriptionContract);
        let client = SubscriptionContractClient::new(env, &contract_id);
        let id = client.create_subscription(&subscriber, &merchant, &100, &interval_secs);
        (client, id, subscriber, merchant)
    }

    #[test]
    fn late_charge_does_not_shift_billing_window() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(1_000);

        let (client, id, _subscriber, _merchant) = setup(&env, 100);

        // Charge one second late.
        env.ledger().set_timestamp(1_101);
        client.charge_subscription(&id);

        let sub = client.get_subscription(&id);
        assert_eq!(sub.last_charge_at, 1_100);

        // The next window should still be based on the original cadence.
        env.ledger().set_timestamp(1_200);
        client.charge_subscription(&id);
        let sub = client.get_subscription(&id);
        assert_eq!(sub.last_charge_at, 1_200);
    }

    #[test]
    fn charge_before_due_is_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(1_000);

        let (client, id, _subscriber, _merchant) = setup(&env, 100);

        env.ledger().set_timestamp(1_050);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            client.charge_subscription(&id);
        }));
        assert!(result.is_err());
    }

    #[test]
    fn paused_subscription_catch_up_uses_its_own_baseline() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(1_000);

        let (client, id, _subscriber, _merchant) = setup(&env, 100);

        client.pause_subscription(&id);
        env.ledger().set_timestamp(1_500);
        client.resume_subscription(&id);

        // After resume, the subscription is due based on its stored baseline.
        client.charge_subscription(&id);
        let sub = client.get_subscription(&id);
        assert_eq!(sub.last_charge_at, 1_100);
    pub fn set_settlement_operator(env: Env, operator: Address) {
        env.storage().instance().set(&Symbol::new(&env, "SETTLEMENT_OPERATOR"), &operator);
    }

    fn require_settlement_operator(env: &Env, operator: &Address) {
        let stored: Address = env
            .storage()
            .instance()
            .get(&Symbol::new(env, "SETTLEMENT_OPERATOR"))
            .expect("SETTLEMENT_OPERATOR not set");
        if &stored != operator {
            panic!("unauthorized: caller is not SETTLEMENT_OPERATOR");
        }
        operator.require_auth();
    }

    pub fn charge_subscription(
        env: Env,
        operator: Address,
        subscription_id: Symbol,
        subscriber: Address,
        charge_succeeded: bool,
    ) -> Result<(), SubscriptionError> {
        Self::require_settlement_operator(&env, &operator);
        Self::process_charge(&env, &subscription_id, &subscriber, charge_succeeded)
    }

    fn process_charge(
        env: &Env,
        subscription_id: &Symbol,
        subscriber: &Address,
        charge_succeeded: bool,
    ) -> Result<(), SubscriptionError> {
        let key = (Symbol::new(env, "SUB"), subscription_id.clone());
        let sub: Subscription = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(SubscriptionError::NotFound)?;
        if !sub.active {
            return Err(SubscriptionError::NotActive);
        }
        if sub.subscriber != *subscriber {
            return Err(SubscriptionError::Unauthorized);
        }
        if !charge_succeeded {
            return Err(SubscriptionError::ChargeFailed);
        }
        Ok(())
    }

    pub fn batch_charge_subscriptions(
        env: Env,
        operator: Address,
        subscriptions: Vec<(Symbol, Address, bool)>,
    ) -> Vec<(Symbol, SubscriptionError)> {
        Self::require_settlement_operator(&env, &operator);

        let mut errors: Vec<(Symbol, SubscriptionError)> = Vec::new(&env);
        let mut success_count: u32 = 0;
        let mut failure_count: u32 = 0;

        for (subscription_id, subscriber, charge_succeeded) in subscriptions.iter() {
            match Self::process_charge(&env, &subscription_id, &subscriber, charge_succeeded) {
                Ok(()) => success_count += 1,
                Err(err) => {
                    failure_count += 1;
                    errors.push_back((subscription_id, err));
                }
            }
        }

        env.events().publish(
            (Symbol::new(&env, "SUBSCRIPTION"), Symbol::new(&env, "BATCH_CHARGED")),
            (success_count, failure_count),
        );

        errors
    }
}
