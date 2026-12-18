use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentStream {
    pub sender: Address,
    pub recipient: Address,
    pub token: Address,
    pub total_amount: i128,
    pub withdrawn_amount: i128,
    pub start_time: u64,
    pub end_time: u64,
    pub cliff_time: Option<u64>,
    pub cancelled: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StreamError {
    StreamNotFound,
    CliffNotReached,
    StreamEnded,
    StreamCancelled,
    InvalidTimeRange,
    InvalidCliffTime,
    NothingToWithdraw,
}

#[contract]
pub struct PaymentStreamContract;

#[contractimpl]
impl PaymentStreamContract {
    pub fn create_stream(
        env: Env,
        sender: Address,
        recipient: Address,
        token: Address,
        total_amount: i128,
        start_time: u64,
        end_time: u64,
        cliff_time: Option<u64>,
    ) -> Result<u64, StreamError> {
        sender.require_auth();

        if end_time <= start_time {
            return Err(StreamError::InvalidTimeRange);
        }

        if let Some(cliff) = cliff_time {
            if cliff < start_time || cliff > end_time {
                return Err(StreamError::InvalidCliffTime);
            }
        }

        let stream_id = env.storage().instance().get(&"next_stream_id").unwrap_or(0u64);
        let stream = PaymentStream {
            sender,
            recipient,
            token,
            total_amount,
            withdrawn_amount: 0,
            start_time,
            end_time,
            cliff_time,
            cancelled: false,
        };

        env.storage().persistent().set(&stream_id, &stream);
        env.storage().instance().set(&"next_stream_id", &(stream_id + 1));

        Ok(stream_id)
    }

    pub fn withdraw(env: Env, stream_id: u64) -> Result<i128, StreamError> {
        let mut stream: PaymentStream = env
            .storage()
            .persistent()
            .get(&stream_id)
            .ok_or(StreamError::StreamNotFound)?;

        stream.recipient.require_auth();

        if stream.cancelled {
            return Err(StreamError::StreamCancelled);
        }

        let now = env.ledger().timestamp();

        if let Some(cliff) = stream.cliff_time {
            if now < cliff {
                return Err(StreamError::CliffNotReached);
            }
        }

        let vested = Self::vested_amount(&stream, now);
        let withdrawable = vested - stream.withdrawn_amount;

        if withdrawable <= 0 {
            return Err(StreamError::NothingToWithdraw);
        }

        stream.withdrawn_amount += withdrawable;
        env.storage().persistent().set(&stream_id, &stream);

        let token_client = token::Client::new(&env, &stream.token);
        token_client.transfer(&env.current_contract_address(), &stream.recipient, &withdrawable);

        Ok(withdrawable)
    }

    fn vested_amount(stream: &PaymentStream, now: u64) -> i128 {
        if now <= stream.start_time {
            return 0;
        }

        if now >= stream.end_time {
            return stream.total_amount;
        }

        let elapsed = (now - stream.start_time) as i128;
        let duration = (stream.end_time - stream.start_time) as i128;

        stream.total_amount * elapsed / duration
    }
}
