use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String, Vec};

use crate::errors::Error;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentLink {
    pub id: u64,
    pub merchant: Address,
    pub amount: i128,
    pub token: Address,
    pub description: String,
    pub expires_at: u64,
    pub active: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentLinkConfig {
    pub next_id: u64,
    pub links: Vec<PaymentLink>,
}

#[contract]
pub struct PaymentLinkContract;

#[contractimpl]
impl PaymentLinkContract {
    pub fn create_link(
        env: Env,
        merchant: Address,
        amount: i128,
        token: Address,
        description: String,
        expires_at: u64,
    ) -> Result<u64, Error> {
        merchant.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        let mut config: PaymentLinkConfig = env
            .storage()
            .instance()
            .get(&"config")
            .unwrap_or(PaymentLinkConfig {
                next_id: 1,
                links: Vec::new(&env),
            });

        let id = config.next_id;
        config.next_id += 1;

        let link = PaymentLink {
            id,
            merchant,
            amount,
            token,
            description,
            expires_at,
            active: true,
        };

        config.links.push_back(link);
        env.storage().instance().set(&"config", &config);

        Ok(id)
    }

    pub fn use_link(env: Env, link_id: u64, payer: Address) -> Result<(), Error> {
        payer.require_auth();

        let mut config: PaymentLinkConfig = env
            .storage()
            .instance()
            .get(&"config")
            .ok_or(Error::PaymentLinkNotFound)?;

        let mut link: Option<PaymentLink> = None;
        for i in 0..config.links.len() {
            if let Some(candidate) = config.links.get(i) {
                if candidate.id == link_id {
                    link = Some(candidate);
                    break;
                }
            }
        }

        let mut link = link.ok_or(Error::PaymentLinkNotFound)?;

        if !link.active {
            return Err(Error::PaymentLinkInactive);
        }

        if link.expires_at != 0 && env.ledger().timestamp() > link.expires_at {
            return Err(Error::PaymentLinkExpired);
        }

        link.active = false;

        for i in 0..config.links.len() {
            if let Some(candidate) = config.links.get(i) {
                if candidate.id == link_id {
                    config.links.set(i, link);
                    break;
                }
            }
        }

        env.storage().instance().set(&"config", &config);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Ledger;
    use soroban_sdk::{Address, Env, String};

    #[test]
    fn test_use_link_fails_when_expired() {
        let env = Env::default();
        env.mock_all_auths();

        let merchant = Address::generate(&env);
        let payer = Address::generate(&env);
        let token = Address::generate(&env);

        let now = env.ledger().timestamp();
        let link_id = PaymentLinkContract::create_link(
            env.clone(),
            merchant,
            1000,
            token,
            String::from_str(&env, "expired link"),
            now + 60,
        )
        .unwrap();

        env.ledger().set_timestamp(now + 120);

        let result = PaymentLinkContract::use_link(env.clone(), link_id, payer);
        assert_eq!(result, Err(Error::PaymentLinkExpired));
    }

    #[test]
    fn test_use_link_succeeds_before_expiry() {
        let env = Env::default();
        env.mock_all_auths();

        let merchant = Address::generate(&env);
        let payer = Address::generate(&env);
        let token = Address::generate(&env);

        let now = env.ledger().timestamp();
        let link_id = PaymentLinkContract::create_link(
            env.clone(),
            merchant,
            1000,
            token,
            String::from_str(&env, "valid link"),
            now + 60,
        )
        .unwrap();

        env.ledger().set_timestamp(now + 30);

        let result = PaymentLinkContract::use_link(env.clone(), link_id, payer);
        assert_eq!(result, Ok(()));
    }
}
