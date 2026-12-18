use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env, Symbol};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapResult {
    pub amount_in: i128,
    pub amount_out: i128,
    pub recipient: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapExecuted {
    pub caller: Address,
    pub token_in: Address,
    pub token_out: Address,
    pub amount_in: i128,
    pub amount_out: i128,
    pub recipient: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RouterError {
    TokenNotAllowlisted,
}

#[contract]
pub struct DexRouter;

#[contractimpl]
impl DexRouter {
    /// Add a token to the router allowlist.
    pub fn add_allowed_token(env: Env, token: Address) {
        env.storage()
            .persistent()
            .set(&(Symbol::new(&env, "allowlist"), token.clone()), &true);
    }

    /// Remove a token from the router allowlist.
    pub fn remove_allowed_token(env: Env, token: Address) {
        env.storage()
            .persistent()
            .remove(&(Symbol::new(&env, "allowlist"), token));
    }

    /// Returns true if `token` is on the router allowlist.
    pub fn is_allowed_token(env: Env, token: Address) -> bool {
        env.storage()
            .persistent()
            .get(&(Symbol::new(&env, "allowlist"), token))
            .unwrap_or(false)
    }

    /// Execute a swap: pull `amount_in` of `token_in` from `caller` into the
    /// router/pool, then push `amount_out` of `token_out` to `recipient`.
    ///
    /// Token movement happens before any SWAP/EXECUTED event is emitted so
    /// that a failed transfer aborts the whole invocation without emitting a
    /// misleading success event.
    pub fn execute_swap(
        env: Env,
        caller: Address,
        token_in: Address,
        token_out: Address,
        amount_in: i128,
        quoted_out: i128,
        recipient: Address,
    ) -> SwapResult {
        caller.require_auth();

        if !Self::is_allowed_token(env.clone(), token_in.clone())
            || !Self::is_allowed_token(env.clone(), token_out.clone())
        {
            panic!("token not allowlisted");
        }

        if amount_in <= 0 {
            panic!("amount_in must be positive");
        }
        if quoted_out <= 0 {
            panic!("quoted_out must be positive");
        }

        let actual_out = quoted_out;

        // 1. Pull input tokens from the caller into the router/pool.
        let token_in_client = token::Client::new(&env, &token_in);
        token_in_client.transfer(&caller, &env.current_contract_address(), &amount_in);

        // 2. Push output tokens from the router/pool to the recipient.
        let token_out_client = token::Client::new(&env, &token_out);
        token_out_client.transfer(&env.current_contract_address(), &recipient, &actual_out);

        // 3. Only after both transfers succeed do we emit the event.
        env.events().publish(
            (Symbol::new(&env, "SWAP"), Symbol::new(&env, "EXECUTED")),
            SwapExecuted {
                caller: caller.clone(),
                token_in,
                token_out,
                amount_in,
                amount_out: actual_out,
                recipient: recipient.clone(),
            },
        );

        SwapResult {
            amount_in,
            amount_out: actual_out,
            recipient,
        }
    }

    /// Swap an exact amount of `token_in` for `token_out`, enforcing slippage
    /// (`amount_out_min`), deadline, and output routing (`to`).
    pub fn swap_exact_tokens_for_tokens(
        env: Env,
        caller: Address,
        token_in: Address,
        token_out: Address,
        amount_in: i128,
        amount_out_min: i128,
        to: Address,
        deadline: u64,
    ) -> SwapResult {
        caller.require_auth();

        if deadline < env.ledger().timestamp() {
            panic!("swap deadline expired");
        }
        if amount_in <= 0 {
            panic!("amount_in must be positive");
        }
        if amount_out_min < 0 {
            panic!("amount_out_min must be non-negative");
        }

        // 1. Pull input tokens from the caller into the router/pool.
        let token_in_client = token::Client::new(&env, &token_in);
        token_in_client.transfer(&caller, &env.current_contract_address(), &amount_in);

        // 2. Determine the output amount and enforce slippage protection.
        let token_out_client = token::Client::new(&env, &token_out);
        let actual_out = token_out_client.balance(&env.current_contract_address());
        if actual_out < amount_out_min {
            panic!("amount_out below amount_out_min");
        }

        // 3. Push output tokens from the router/pool to the `to` address.
        token_out_client.transfer(&env.current_contract_address(), &to, &actual_out);

        // 4. Only after both transfers succeed do we emit the event.
        env.events().publish(
            (Symbol::new(&env, "SWAP"), Symbol::new(&env, "EXECUTED")),
            SwapExecuted {
                caller: caller.clone(),
                token_in,
                token_out,
                amount_in,
                amount_out: actual_out,
                recipient: to.clone(),
            },
        );

        SwapResult {
            amount_in,
            amount_out: actual_out,
            recipient: to,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::token::{StellarAssetClient, TokenClient};
    use soroban_sdk::Env;

    fn setup_token(env: &Env, admin: &Address) -> Address {
        let token_id = env.register_stellar_asset_contract_v2(admin.clone()).address();
        token_id
    }

    fn setup_router(env: &Env) -> DexRouterClient<'_> {
        let router_id = env.register(DexRouter, ());
        DexRouterClient::new(env, &router_id)
    }

    #[test]
    fn swap_with_non_allowlisted_token_is_rejected() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let caller = Address::generate(&env);
        let recipient = Address::generate(&env);

        let token_in = setup_token(&env, &admin);
        let token_out = setup_token(&env, &admin);

        let router = setup_router(&env);

        // Fund caller and router so transfers would otherwise succeed.
        StellarAssetClient::new(&env, &token_in).mint(&caller, &1_000);
        StellarAssetClient::new(&env, &token_out).mint(&router.address, &1_000);

        // Neither token is allowlisted yet.
        let result = router.try_execute_swap(
            &caller,
            &token_in,
            &token_out,
            &100,
            &50,
            &recipient,
        );
        assert!(result.is_err());
    }

    #[test]
    fn swap_succeeds_after_token_is_allowlisted() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let caller = Address::generate(&env);
        let recipient = Address::generate(&env);

        let token_in = setup_token(&env, &admin);
        let token_out = setup_token(&env, &admin);

        let router = setup_router(&env);

        StellarAssetClient::new(&env, &token_in).mint(&caller, &1_000);
        StellarAssetClient::new(&env, &token_out).mint(&router.address, &1_000);

        router.add_allowed_token(&token_in);
        router.add_allowed_token(&token_out);

        let result = router.execute_swap(
            &caller,
            &token_in,
            &token_out,
            &100,
            &50,
            &recipient,
        );
        assert_eq!(result.amount_in, 100);
        assert_eq!(result.amount_out, 50);
        assert_eq!(result.recipient, recipient);

        assert_eq!(TokenClient::new(&env, &token_in).balance(&caller), 900);
        assert_eq!(TokenClient::new(&env, &token_out).balance(&recipient), 50);
    }

    #[test]
    fn swap_is_rejected_after_token_is_removed_from_allowlist() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let caller = Address::generate(&env);
        let recipient = Address::generate(&env);

        let token_in = setup_token(&env, &admin);
        let token_out = setup_token(&env, &admin);

        let router = setup_router(&env);

        StellarAssetClient::new(&env, &token_in).mint(&caller, &1_000);
        StellarAssetClient::new(&env, &token_out).mint(&router.address, &1_000);

        router.add_allowed_token(&token_in);
        router.add_allowed_token(&token_out);

        // First swap succeeds while both tokens are allowlisted.
        router.execute_swap(&caller, &token_in, &token_out, &100, &50, &recipient);

        // Remove one token and verify the swap is rejected again.
        router.remove_allowed_token(&token_out);

        let result = router.try_execute_swap(
            &caller,
            &token_in,
            &token_out,
            &100,
            &50,
            &recipient,
        );
        assert!(result.is_err());
    }
}
