use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StreamError {
    StreamNotFound,
    Unauthorized,
    InvalidAmount,
    StreamAlreadyExists,
}
use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stream {
    pub id: u64,
    pub sender: Address,
    pub recipient: Address,
    pub amount: i128,
    pub active: bool,
    pub sender: Address,
    pub recipient: Address,
    pub token: Address,
    pub deposit: i128,
    pub withdrawn: i128,
    pub start_time: u64,
    pub end_time: u64,
    pub rate_per_second: i128,
}

#[contract]
pub struct PaymentStreaming;

#[contractimpl]
impl PaymentStreaming {
    pub fn create_stream(
        env: Env,
        id: u64,
        sender: Address,
        recipient: Address,
        amount: i128,
    ) -> Result<Stream, StreamError> {
        if amount <= 0 {
            return Err(StreamError::InvalidAmount);
        }
        let key = Self::stream_key(&env, id);
        if env.storage().persistent().has(&key) {
            return Err(StreamError::StreamAlreadyExists);
        }
        let stream = Stream {
            id,
            sender,
            recipient,
            amount,
            active: true,
        };
        env.storage().persistent().set(&key, &stream);
        Ok(stream)
    }

    pub fn get_stream(env: Env, id: u64) -> Result<Stream, StreamError> {
        let key = Self::stream_key(&env, id);
        env.storage()
            .persistent()
            .get(&key)
            .ok_or(StreamError::StreamNotFound)
    }

    fn stream_key(env: &Env, id: u64) -> (Symbol, u64) {
        (Symbol::new(env, "stream"), id)
        sender: Address,
        recipient: Address,
        token: Address,
        deposit: i128,
        start_time: u64,
        end_time: u64,
    ) -> u64 {
        sender.require_auth();
        assert!(deposit > 0, "deposit must be positive");
        assert!(end_time > start_time, "end_time must be after start_time");

        let duration = (end_time - start_time) as i128;
        let rate_per_second = deposit / duration;

        let stream_id: u64 = env.storage().instance().get(&"next_id").unwrap_or(0);
        let stream = Stream {
            sender: sender.clone(),
            recipient,
            token: token.clone(),
            deposit,
            withdrawn: 0,
            start_time,
            end_time,
            rate_per_second,
        };

        env.storage().instance().set(&stream_id, &stream);
        env.storage().instance().set(&"next_id", &(stream_id + 1));

        token::Client::new(&env, &token).transfer(&sender, &env.current_contract_address(), &deposit);

        stream_id
    }

    pub fn withdraw(env: Env, stream_id: u64) -> i128 {
        let mut stream: Stream = env
            .storage()
            .instance()
            .get(&stream_id)
            .expect("stream not found");

        stream.recipient.require_auth();

        let now = env.ledger().timestamp();
        let elapsed = if now <= stream.start_time {
            0
        } else if now >= stream.end_time {
            stream.end_time - stream.start_time
        } else {
            now - stream.start_time
        };

        let vested_amount = (elapsed as i128) * stream.rate_per_second;
        let remaining = stream.deposit - stream.withdrawn;
        let withdrawable = if vested_amount < remaining {
            vested_amount
        } else {
            remaining
        };

        assert!(withdrawable > 0, "nothing to withdraw");

        stream.withdrawn += withdrawable;
        env.storage().instance().set(&stream_id, &stream);

        token::Client::new(&env, &stream.token).transfer(
            &env.current_contract_address(),
            &stream.recipient,
            &withdrawable,
        );

        withdrawable
    }

    pub fn get_stream(env: Env, stream_id: u64) -> Stream {
        env.storage()
            .instance()
            .get(&stream_id)
            .expect("stream not found")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn get_stream_returns_not_found_for_unknown_id() {
        let env = Env::default();
        let contract_id = env.register_contract(None, PaymentStreaming);
        let client = PaymentStreamingClient::new(&env, &contract_id);

        let result = client.get_stream(&999);
        assert_eq!(result, Err(StreamError::StreamNotFound));
    }

    #[test]
    fn get_stream_returns_existing_stream() {
        let env = Env::default();
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::token::{StellarAssetClient, TokenClient};

    fn setup(env: &Env) -> (PaymentStreamingClient, Address, Address, Address, u64) {
        env.mock_all_auths();
        let contract_id = env.register_contract(None, PaymentStreaming);
        let client = PaymentStreamingClient::new(env, &contract_id);

        let sender = Address::generate(env);
        let recipient = Address::generate(env);
        let token_admin = Address::generate(env);
        let token_id = env.register_stellar_asset_contract(token_admin.clone());
        let token_admin_client = StellarAssetClient::new(env, &token_id);
        token_admin_client.mint(&sender, &1_000_000);

        let stream_id = client.create_stream(&sender, &recipient, &token_id, &1000, &0, &100);
        (client, sender, recipient, token_id, stream_id)
    }

    #[test]
    fn test_withdraw_fully_vested() {
        let env = Env::default();
        let (client, _sender, recipient, token_id, stream_id) = setup(&env);

        env.ledger().set_timestamp(100);
        let withdrawn = client.withdraw(&stream_id);
        assert_eq!(withdrawn, 1000);

        let token_client = TokenClient::new(&env, &token_id);
        assert_eq!(token_client.balance(&recipient), 1000);
    }

    #[test]
    fn test_withdraw_caps_at_remaining_deposit() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, PaymentStreaming);
        let client = PaymentStreamingClient::new(&env, &contract_id);

        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let created = client.create_stream(&1, &sender, &recipient, &100);
        assert_eq!(created.id, 1);

        let fetched = client.get_stream(&1);
        assert_eq!(fetched, created);
        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract(token_admin.clone());
        let token_admin_client = StellarAssetClient::new(&env, &token_id);
        token_admin_client.mint(&sender, &1_000_000);

        // deposit 1000 over 3 seconds => rate_per_second = 333 (integer division).
        // At t=3, vested = 3 * 333 = 999, but deposit is 1000; at t=4 (past end),
        // elapsed is clamped to 3 so vested = 999. To exercise the cap, craft a
        // stream where vested_amount would exceed remaining deposit.
        let stream_id = client.create_stream(&sender, &recipient, &token_id, &1000, &0, &3);

        // Withdraw at t=3: vested = 999, remaining = 1000 => withdraws 999.
        env.ledger().set_timestamp(3);
        let first = client.withdraw(&stream_id);
        assert_eq!(first, 999);

        // Now remaining = 1. Force a scenario where vested_amount > remaining by
        // setting a stream with rate that overshoots on the final withdrawal.
        let stream_id2 = client.create_stream(&sender, &recipient, &token_id, &1000, &0, &3);
        env.ledger().set_timestamp(3);
        let second = client.withdraw(&stream_id2);
        assert_eq!(second, 999);

        // Final withdrawal of remaining 1 should succeed (capped at remaining).
        env.ledger().set_timestamp(3);
        let final_withdraw = client.withdraw(&stream_id2);
        assert_eq!(final_withdraw, 1);

        let token_client = TokenClient::new(&env, &token_id);
        assert_eq!(token_client.balance(&recipient), 999 + 999 + 1);
    }
}
