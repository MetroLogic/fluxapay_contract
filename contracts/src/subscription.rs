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
        interval_secs: u64,
    ) -> u64 {
        subscriber.require_auth();
        let id = env.storage().instance().get(&"next_id").unwrap_or(0u64) + 1;
        let sub = Subscription {
            subscriber,
            merchant,
            amount,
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
