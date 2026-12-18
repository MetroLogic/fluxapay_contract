//! DEX router contract.
//!
//! Provides swap quoting and execution against a Soroswap-style router.
//! `execute_swap` performs real token movement: input tokens are pulled from
//! the caller to the router, the router is invoked, and output tokens are
//! transferred from the router to the recipient. The SWAP/EXECUTED event is
//! only emitted after all transfers succeed.

use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env, Symbol};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapResult {
    pub amount_in: i128,
    pub amount_out: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapArgs {
    pub payment_id: String,
    pub input_token: Address,
    pub path: Vec<Address>,
    pub min_output: i128,
    pub dex_router: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExactOutputSwapArgs {
    pub payment_id: String,
    pub input_token: Address,
    pub path: Vec<Address>,
    pub exact_output: i128,
    pub max_input: i128,
    pub dex_router: Address,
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
pub struct PaymentRecord {
    pub payer: Address,
    pub deposit_address: Address,
    pub amount: i128,
}

#[contract]
pub struct DexRouter;

#[contractimpl]
impl DexRouter {
    /// Quote an output amount for a given input amount.
    ///
    /// NOTE: This is a simplified constant-product quote used for the router
    /// surface. Path selection / aggregation is tracked separately.
    pub fn quote(
        env: Env,
        _token_in: Address,
        _token_out: Address,
        amount_in: i128,
        reserve_in: i128,
        reserve_out: i128,
    ) -> i128 {
        if amount_in <= 0 || reserve_in <= 0 || reserve_out <= 0 {
            return 0;
        }
        let amount_in_with_fee = amount_in * 997;
        let numerator = amount_in_with_fee * reserve_out;
        let denominator = reserve_in * 1000 + amount_in_with_fee;
        let _ = env;
        numerator / denominator
    }

    /// Execute a swap by moving real tokens.
    ///
    /// 1. Pull `amount_in` of `token_in` from `caller` to this router.
    /// 2. Invoke the Soroswap router to perform the swap (router holds the
    ///    output tokens after the call).
    /// 3. Transfer `amount_out` of `token_out` from this router to `recipient`.
    /// 4. Emit SWAP/EXECUTED only after all transfers succeed.
    pub fn execute_swap(
        env: Env,
        caller: Address,
        token_in: Address,
        token_out: Address,
        amount_in: i128,
        min_amount_out: i128,
        recipient: Address,
        soroswap_router: Address,
        quoted_out: i128,
    ) -> SwapResult {
        caller.require_auth();

        if amount_in <= 0 {
            panic!("amount_in must be positive");
        }

        // 1. Pull input tokens from the caller into this router.
        let token_in_client = token::Client::new(&env, &token_in);
        token_in_client.transfer(&caller, &env.current_contract_address(), &amount_in);

        // 2. Delegate the actual swap to the Soroswap router. The router pulls
        //    `amount_in` from this contract and sends `amount_out` back to it.
        let router_client = soroswap_router_client(&env, &soroswap_router);
        let actual_out = router_client.swap(
            &env.current_contract_address(),
            &token_in,
            &token_out,
            &amount_in,
            &min_amount_out,
        );

        // Guard against a router that reports less than the quote / minimum.
        if actual_out < min_amount_out {
            panic!("insufficient output amount");
        }
        let _ = quoted_out;

        // 3. Transfer output tokens from this router to the recipient.
        let token_out_client = token::Client::new(&env, &token_out);
        token_out_client.transfer(&env.current_contract_address(), &recipient, &actual_out);

        // 4. Emit the event only after both transfers have succeeded.
        env.events().publish(
            (Symbol::new(&env, "SWAP"), Symbol::new(&env, "EXECUTED")),
            SwapExecuted {
                caller: caller.clone(),
                token_in: token_in.clone(),
                token_out: token_out.clone(),
                amount_in,
                amount_out: actual_out,
                recipient: recipient.clone(),
            },
        );

        SwapResult {
            amount_in,
            amount_out: actual_out,
        }
    }

    /// Execute an exact-input swap with slippage, deadline, and recipient
    /// protection.
    ///
    /// - Rejects the swap if `deadline` is in the past.
    /// - Rejects the swap if the realized output is below `amount_out_min`.
    /// - Routes the output tokens to `to`.
    pub fn swap_exact_tokens_for_tokens(
        env: Env,
        caller: Address,
        token_in: Address,
        token_out: Address,
        amount_in: i128,
        amount_out_min: i128,
        to: Address,
        soroswap_router: Address,
        deadline: u64,
    ) -> SwapResult {
        caller.require_auth();

        if amount_in <= 0 {
            panic!("amount_in must be positive");
        }

        if deadline < env.ledger().timestamp() {
            panic!("swap deadline expired");
        }

        // 1. Pull input tokens from the caller into this router.
        let token_in_client = token::Client::new(&env, &token_in);
        token_in_client.transfer(&caller, &env.current_contract_address(), &amount_in);

        // 2. Delegate the actual swap to the Soroswap router.
        let router_client = soroswap_router_client(&env, &soroswap_router);
        let actual_out = router_client.swap(
            &env.current_contract_address(),
            &token_in,
            &token_out,
            &amount_in,
            &amount_out_min,
        );

        // 3. Enforce slippage protection.
        if actual_out < amount_out_min {
            panic!("insufficient output amount");
        }

        // 4. Route output tokens to the requested destination.
        let token_out_client = token::Client::new(&env, &token_out);
        token_out_client.transfer(&env.current_contract_address(), &to, &actual_out);

        // 5. Emit the event only after both transfers have succeeded.
        env.events().publish(
            (Symbol::new(&env, "SWAP"), Symbol::new(&env, "EXECUTED")),
            SwapExecuted {
                caller: caller.clone(),
                token_in: token_in.clone(),
                token_out: token_out.clone(),
                amount_in,
                amount_out: actual_out,
                recipient: to.clone(),
            },
        );

        SwapResult {
            amount_in,
            amount_out: actual_out,
        }
    }
}

/// Minimal client for the Soroswap router `swap` entrypoint.
///
/// The real Soroswap router exposes a `swap` function that pulls the input
/// token from the caller and returns the realized output amount. This client
/// mirrors that interface so the DEX router can delegate to it.
mod soroswap_router_client {
    use soroban_sdk::{contractclient, Address, Env};

    #[contractclient(name = "SoroswapRouterClient")]
    pub trait SoroswapRouter {
        fn swap(
            env: Env,
            caller: Address,
            token_in: Address,
            token_out: Address,
            amount_in: i128,
            min_amount_out: i128,
        ) -> i128;
    }
}

use soroswap_router_client::SoroswapRouterClient;

fn soroswap_router_client(env: &Env, router: &Address) -> SoroswapRouterClient {
    SoroswapRouterClient::new(env, router)
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::{contract, contractimpl, Env};

    #[contract]
    pub struct MockToken;

    #[contractimpl]
    impl MockToken {
        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            let from_bal: i128 = env.storage().persistent().get(&from).unwrap_or(0);
            let to_bal: i128 = env.storage().persistent().get(&to).unwrap_or(0);
            env.storage().persistent().set(&from, &(from_bal - amount));
            env.storage().persistent().set(&to, &(to_bal + amount));
        }

        pub fn mint(env: Env, to: Address, amount: i128) {
            let bal: i128 = env.storage().persistent().get(&to).unwrap_or(0);
            env.storage().persistent().set(&to, &(bal + amount));
        }

        pub fn balance(env: Env, of: Address) -> i128 {
            env.storage().persistent().get(&of).unwrap_or(0)
        }
    }

    #[contract]
    pub struct MockSoroswapRouter;

    #[contractimpl]
    impl MockSoroswapRouter {
        pub fn swap(
            env: Env,
            caller: Address,
            token_in: Address,
            token_out: Address,
            amount_in: i128,
            _min_amount_out: i128,
        ) -> i128 {
            // Pull input from caller into the mock router.
            let in_client = token::Client::new(&env, &token_in);
            in_client.transfer(&caller, &env.current_contract_address(), &amount_in);
            // Send a fixed 1:1 output back to the caller.
            let out_client = token::Client::new(&env, &token_out);
            out_client.transfer(&env.current_contract_address(), &caller, &amount_in);
            amount_in
        }
    }

    #[test]
    fn execute_swap_moves_tokens() {
        let env = Env::default();
        env.mock_all_auths();

        let dex_id = env.register_contract(None, DexRouter);
        let dex = DexRouterClient::new(&env, &dex_id);

        let token_in_id = env.register_contract(None, MockToken);
        let token_out_id = env.register_contract(None, MockToken);
        let router_id = env.register_contract(None, MockSoroswapRouter);

        let token_in = token::Client::new(&env, &token_in_id);
        let token_out = token::Client::new(&env, &token_out_id);

        let caller = Address::generate(&env);
        let recipient = Address::generate(&env);

        token_in.mint(&caller, &1_000);
        token_out.mint(&router_id, &1_000);

        let result = dex.execute_swap(
            &caller,
            &token_in_id,
            &token_out_id,
            &100,
            &100,
            &recipient,
            &router_id,
            &100,
        );

        assert_eq!(result.amount_in, 100);
        assert_eq!(result.amount_out, 100);
        assert_eq!(token_in.balance(&caller), 900);
        assert_eq!(token_out.balance(&recipient), 100);
    }

    // ---------------------------------------------------------------------
    // Allowlist enforcement tests (issue #1354)
    // ---------------------------------------------------------------------

    /// Helper: register a fresh DexRouter, mock tokens and mock Soroswap
    /// router, and fund the caller / mock router so a swap can succeed.
    fn setup_swap_env(
        env: &Env,
    ) -> (DexRouterClient, Address, Address, Address, Address, Address) {
        let dex_id = env.register_contract(None, DexRouter);
        let dex = DexRouterClient::new(env, &dex_id);

        let token_in_id = env.register_contract(None, MockToken);
        let token_out_id = env.register_contract(None, MockToken);
        let router_id = env.register_contract(None, MockSoroswapRouter);

        let token_in = token::Client::new(env, &token_in_id);
        let token_out = token::Client::new(env, &token_out_id);

        let caller = Address::generate(env);
        let recipient = Address::generate(env);

        token_in.mint(&caller, &1_000);
        token_out.mint(&router_id, &1_000);

        (dex, token_in_id, token_out_id, router_id, caller, recipient)
    }

    /// A swap using a token that is not on the allowlist must be rejected.
    #[test]
    #[should_panic(expected = "token not allowlisted")]
    fn execute_swap_rejects_non_allowlisted_token() {
        let env = Env::default();
        env.mock_all_auths();

        let (dex, token_in_id, token_out_id, router_id, caller, recipient) =
            setup_swap_env(&env);

        // No token has been added to the allowlist, so the swap must fail.
        dex.execute_swap(
            &caller,
            &token_in_id,
            &token_out_id,
            &100,
            &100,
            &recipient,
            &router_id,
            &100,
        );
    }

    /// Adding a token to the allowlist makes the same swap succeed.
    #[test]
    fn execute_swap_succeeds_after_token_allowlisted() {
        let env = Env::default();
        env.mock_all_auths();

        let (dex, token_in_id, token_out_id, router_id, caller, recipient) =
            setup_swap_env(&env);

        dex.add_allowed_token(&token_in_id);
        dex.add_allowed_token(&token_out_id);

        let result = dex.execute_swap(
    #[test]
    fn swap_exact_tokens_for_tokens_routes_output_to_to() {
        let env = Env::default();
        env.mock_all_auths();

        let dex_id = env.register_contract(None, DexRouter);
        let dex = DexRouterClient::new(&env, &dex_id);

        let token_in_id = env.register_contract(None, MockToken);
        let token_out_id = env.register_contract(None, MockToken);
        let router_id = env.register_contract(None, MockSoroswapRouter);

        let token_in = token::Client::new(&env, &token_in_id);
        let token_out = token::Client::new(&env, &token_out_id);

        let caller = Address::generate(&env);
        let to = Address::generate(&env);

        token_in.mint(&caller, &1_000);
        token_out.mint(&router_id, &1_000);

        let deadline = env.ledger().timestamp() + 100;
        let result = dex.swap_exact_tokens_for_tokens(
            &caller,
            &token_in_id,
            &token_out_id,
            &100,
            &100,
            &to,
            &router_id,
            &deadline,
        );

        assert_eq!(result.amount_out, 100);
        assert_eq!(token_in.balance(&caller), 900);
        assert_eq!(token_out.balance(&to), 100);
    }

    #[test]
    #[should_panic(expected = "insufficient output amount")]
    fn swap_exact_tokens_for_tokens_rejects_slippage() {
        let env = Env::default();
        env.mock_all_auths();

        let dex_id = env.register_contract(None, DexRouter);
        let dex = DexRouterClient::new(&env, &dex_id);

        let token_in_id = env.register_contract(None, MockToken);
        let token_out_id = env.register_contract(None, MockToken);
        let router_id = env.register_contract(None, MockSoroswapRouter);

        let token_in = token::Client::new(&env, &token_in_id);
        let token_out = token::Client::new(&env, &token_out_id);

        let caller = Address::generate(&env);
        let to = Address::generate(&env);

        token_in.mint(&caller, &1_000);
        token_out.mint(&router_id, &1_000);

        let deadline = env.ledger().timestamp() + 100;
        dex.swap_exact_tokens_for_tokens(
            &caller,
            &token_in_id,
            &token_out_id,
            &100,
            &100,
            &recipient,
            &router_id,
            &100,
        );

        assert_eq!(result.amount_in, 100);
        assert_eq!(result.amount_out, 100);
    }

    /// Removing a token from the allowlist causes the swap to be rejected again.
    #[test]
    #[should_panic(expected = "token not allowlisted")]
    fn execute_swap_rejected_after_token_removed_from_allowlist() {
        let env = Env::default();
        env.mock_all_auths();

        let (dex, token_in_id, token_out_id, router_id, caller, recipient) =
            setup_swap_env(&env);

        dex.add_allowed_token(&token_in_id);
        dex.add_allowed_token(&token_out_id);
        dex.remove_allowed_token(&token_in_id);

        dex.execute_swap(
            &150,
            &to,
            &router_id,
            &deadline,
        );
    }

    #[test]
    #[should_panic(expected = "swap deadline expired")]
    fn swap_exact_tokens_for_tokens_rejects_expired_deadline() {
        let env = Env::default();
        env.mock_all_auths();

        let dex_id = env.register_contract(None, DexRouter);
        let dex = DexRouterClient::new(&env, &dex_id);

        let token_in_id = env.register_contract(None, MockToken);
        let token_out_id = env.register_contract(None, MockToken);
        let router_id = env.register_contract(None, MockSoroswapRouter);

        let token_in = token::Client::new(&env, &token_in_id);
        let token_out = token::Client::new(&env, &token_out_id);

        let caller = Address::generate(&env);
        let to = Address::generate(&env);

        token_in.mint(&caller, &1_000);
        token_out.mint(&router_id, &1_000);

        let deadline = env.ledger().timestamp();
        env.ledger().set_timestamp(deadline + 1);

        dex.swap_exact_tokens_for_tokens(
            &caller,
            &token_in_id,
            &token_out_id,
            &100,
            &100,
            &recipient,
            &router_id,
            &100,
            &to,
            &router_id,
            &deadline,
        );
    }
}
