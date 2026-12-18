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
    pub active: bool,
}

#[contract]
pub struct SubscriptionContract;

#[contractimpl]
impl SubscriptionContract {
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
