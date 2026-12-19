use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    UsdcToken,
    TreasuryBalance,
    TokenTreasuryBalance(Address),
}

#[contract]
pub struct RefundManager;

#[contractimpl]
impl RefundManager {
    pub fn initialize(env: Env, usdc_token: Address) {
        env.storage().instance().set(&DataKey::UsdcToken, &usdc_token);
        env.storage().instance().set(&DataKey::TreasuryBalance, &0i128);
    }

    pub fn usdc_token(env: Env) -> Address {
        env.storage().instance().get(&DataKey::UsdcToken).unwrap()
    }

    /// Records a fee collected in the given settlement token.
    pub fn record_fee(env: Env, token: Address, amount: i128) {
        let key = DataKey::TokenTreasuryBalance(token.clone());
        let current: i128 = env.storage().instance().get(&key).unwrap_or(0);
        env.storage().instance().set(&key, &(current + amount));

        let usdc = Self::usdc_token(env.clone());
        if token == usdc {
            let global: i128 = env
                .storage()
                .instance()
                .get(&DataKey::TreasuryBalance)
                .unwrap_or(0);
            env.storage()
                .instance()
                .set(&DataKey::TreasuryBalance, &(global + amount));
        }
    }

    /// Returns the treasury balance for a specific settlement token.
    pub fn get_treasury_balance_for_token(env: Env, token: Address) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TokenTreasuryBalance(token))
            .unwrap_or(0)
    }

    /// Returns only the USDC treasury balance. Use `get_treasury_balance_for_token`
    /// to query balances held in other settlement tokens (e.g. EURC).
    pub fn get_treasury_balance(env: Env) -> i128 {
        let usdc = Self::usdc_token(env.clone());
        let per_token: i128 = env
            .storage()
            .instance()
            .get(&DataKey::TokenTreasuryBalance(usdc))
            .unwrap_or(0);
        if per_token != 0 {
            return per_token;
        }
        env.storage()
            .instance()
            .get(&DataKey::TreasuryBalance)
            .unwrap_or(0)
    }

    /// Withdraws `amount` of the specified `token` from the treasury to `to`.
    pub fn withdraw_treasury(env: Env, token: Address, to: Address, amount: i128) {
        let key = DataKey::TokenTreasuryBalance(token.clone());
        let current: i128 = env.storage().instance().get(&key).unwrap_or(0);
        assert!(current >= amount, "insufficient treasury balance for token");
        env.storage().instance().set(&key, &(current - amount));

        let usdc = Self::usdc_token(env.clone());
        if token == usdc {
            let global: i128 = env
                .storage()
                .instance()
                .get(&DataKey::TreasuryBalance)
                .unwrap_or(0);
            env.storage()
                .instance()
                .set(&DataKey::TreasuryBalance, &(global - amount));
        }

        token::Client::new(&env, &token).transfer(&env.current_contract_address(), &to, &amount);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn eurc_fees_are_retrievable_and_independent_of_usdc() {
        let env = Env::default();
        let usdc = Address::generate(&env);
        let eurc = Address::generate(&env);

        RefundManager::initialize(env.clone(), usdc.clone());
        RefundManager::record_fee(env.clone(), usdc.clone(), 1_000);
        RefundManager::record_fee(env.clone(), eurc.clone(), 500);

        assert_eq!(RefundManager::get_treasury_balance(env.clone()), 1_000);
        assert_eq!(
            RefundManager::get_treasury_balance_for_token(env.clone(), usdc.clone()),
            1_000
        );
        assert_eq!(
            RefundManager::get_treasury_balance_for_token(env.clone(), eurc.clone()),
            500
        );
    }

    #[test]
    fn token_balances_are_independent() {
        let env = Env::default();
        let usdc = Address::generate(&env);
        let eurc = Address::generate(&env);

        RefundManager::initialize(env.clone(), usdc.clone());
        RefundManager::record_fee(env.clone(), eurc.clone(), 250);

        assert_eq!(RefundManager::get_treasury_balance(env.clone()), 0);
        assert_eq!(
            RefundManager::get_treasury_balance_for_token(env.clone(), eurc),
            250
        );
    }
}
