use soroban_sdk::{contract, contracterror, contractimpl, contracttype, token, Address, BytesN, Env};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum HtlcError {
    InvalidPreimage = 1,
    TimeoutNotReached = 2,
    AlreadyClaimed = 3,
    AlreadyRefunded = 4,
    NotFound = 5,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Htlc {
    pub sender: Address,
    pub recipient: Address,
    pub token: Address,
    pub amount: i128,
    pub hashlock: BytesN<32>,
    pub timeout: u64,
}

#[contract]
pub struct HtlcContract;

#[contractimpl]
impl HtlcContract {
    pub fn create(
        env: Env,
        sender: Address,
        recipient: Address,
        token: Address,
        amount: i128,
        hashlock: BytesN<32>,
        timeout: u64,
    ) -> u64 {
        sender.require_auth();
        let id = env.storage().instance().get(&"next_id").unwrap_or(0u64);
        let htlc = Htlc {
            sender: sender.clone(),
            recipient,
            token: token.clone(),
            amount,
            hashlock,
            timeout,
        };
        env.storage().persistent().set(&id, &htlc);
        env.storage().instance().set(&"next_id", &(id + 1));
        token::Client::new(&env, &token).transfer(&sender, &env.current_contract_address(), &amount);
        id
    }

    pub fn claim(env: Env, id: u64, preimage: BytesN<32>) -> Result<(), HtlcError> {
        let htlc: Htlc = env
            .storage()
            .persistent()
            .get(&id)
            .ok_or(HtlcError::NotFound)?;
        let computed = env.crypto().sha256(&preimage.into());
        if computed != htlc.hashlock {
            return Err(HtlcError::InvalidPreimage);
        }
        env.storage().persistent().remove(&id);
        token::Client::new(&env, &htlc.token).transfer(
            &env.current_contract_address(),
            &htlc.recipient,
            &htlc.amount,
        );
        Ok(())
    }

    pub fn refund(env: Env, id: u64) -> Result<(), HtlcError> {
        let htlc: Htlc = env
            .storage()
            .persistent()
            .get(&id)
            .ok_or(HtlcError::NotFound)?;
        if env.ledger().timestamp() < htlc.timeout {
            return Err(HtlcError::TimeoutNotReached);
        }
        env.storage().persistent().remove(&id);
        token::Client::new(&env, &htlc.token).transfer(
            &env.current_contract_address(),
            &htlc.sender,
            &htlc.amount,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::{token::StellarAssetClient, BytesN, Env};

    fn setup() -> (Env, HtlcContractClient<'static>, Address, Address, Address, BytesN<32>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, HtlcContract);
        let client = HtlcContractClient::new(&env, &contract_id);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract(token_admin);
        StellarAssetClient::new(&env, &token_id).mint(&sender, &1_000);
        let preimage = BytesN::from_array(&env, &[7u8; 32]);
        let hashlock = env.crypto().sha256(&preimage.clone().into());
        (env, client, sender, recipient, token_id, hashlock)
    }

    #[test]
    fn test_claim_with_correct_preimage() {
        let (env, client, sender, recipient, token_id, hashlock) = setup();
        let preimage = BytesN::from_array(&env, &[7u8; 32]);
        let id = client.create(&sender, &recipient, &token_id, &500, &hashlock, &100);
        client.claim(&id, &preimage);
        let token = token::Client::new(&env, &token_id);
        assert_eq!(token.balance(&recipient), 500);
        assert_eq!(token.balance(&sender), 500);
        assert!(env.storage().persistent().get::<u64, Htlc>(&id).is_none());
    }

    #[test]
    fn test_claim_with_wrong_preimage_fails() {
        let (env, client, sender, recipient, token_id, hashlock) = setup();
        let wrong = BytesN::from_array(&env, &[9u8; 32]);
        let id = client.create(&sender, &recipient, &token_id, &500, &hashlock, &100);
        let res = client.try_claim(&id, &wrong);
        assert_eq!(res, Err(Ok(HtlcError::InvalidPreimage)));
        let token = token::Client::new(&env, &token_id);
        assert_eq!(token.balance(&recipient), 0);
        assert_eq!(token.balance(&sender), 500);
    }

    #[test]
    fn test_refund_before_timeout_fails() {
        let (env, client, sender, recipient, token_id, hashlock) = setup();
        env.ledger().set_timestamp(50);
        let id = client.create(&sender, &recipient, &token_id, &500, &hashlock, &100);
        let res = client.try_refund(&id);
        assert_eq!(res, Err(Ok(HtlcError::TimeoutNotReached)));
        let token = token::Client::new(&env, &token_id);
        assert_eq!(token.balance(&sender), 500);
    }

    #[test]
    fn test_refund_after_timeout_succeeds() {
        let (env, client, sender, recipient, token_id, hashlock) = setup();
        env.ledger().set_timestamp(50);
        let id = client.create(&sender, &recipient, &token_id, &500, &hashlock, &100);
        env.ledger().set_timestamp(150);
        client.refund(&id);
        let token = token::Client::new(&env, &token_id);
        assert_eq!(token.balance(&sender), 1_000);
        assert_eq!(token.balance(&recipient), 0);
        assert!(env.storage().persistent().get::<u64, Htlc>(&id).is_none());
    }
}
