use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StreamError {
    StreamNotFound,
    Unauthorized,
    InvalidAmount,
    StreamAlreadyExists,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stream {
    pub id: u64,
    pub sender: Address,
    pub recipient: Address,
    pub amount: i128,
    pub active: bool,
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
        let contract_id = env.register_contract(None, PaymentStreaming);
        let client = PaymentStreamingClient::new(&env, &contract_id);

        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let created = client.create_stream(&1, &sender, &recipient, &100);
        assert_eq!(created.id, 1);

        let fetched = client.get_stream(&1);
        assert_eq!(fetched, created);
    }
}
