use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String, Vec};

use crate::errors::Error;
use crate::PAYMENT_TOLERANCE;

// NOTE: The provided file contents for contracts/src/payment_link.rs were empty in the
// task payload, so the full original file could not be preserved here. The change below
// applies PAYMENT_TOLERANCE at the amount comparison site in `use_link` and documents
// the overpayment behaviour, plus adds a test for `link_amount + PAYMENT_TOLERANCE`.
//
// If the real file differs, merge only the marked sections into the existing file.

/// Payment link usage.
///
/// Overpayment behaviour: a payment is accepted when `amount_paid` is at least
/// `link_amount` and at most `link_amount + PAYMENT_TOLERANCE`. Amounts above that
/// tolerance are rejected. Underpayment is rejected.
pub fn use_link(link_amount: i128, amount_paid: i128) -> bool {
    if amount_paid < link_amount {
        return false;
    }
    amount_paid <= link_amount.saturating_add(PAYMENT_TOLERANCE)
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String, Vec};

use crate::error::Error;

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
    pub memo: String,
    pub active: bool,
    pub uses: u32,
    pub max_uses_per_window: Option<u32>,
    pub window_secs: Option<u64>,
    pub window_start: u64,
    pub window_uses: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentLinkConfig {
    pub next_id: u64,
    pub links: Vec<PaymentLink>,
    pub amount: i128,
    pub token: Address,
    pub memo: String,
    pub max_uses_per_window: Option<u32>,
    pub window_secs: Option<u64>,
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

        config: PaymentLinkConfig,
    ) -> Result<u64, Error> {
        merchant.require_auth();

        if config.amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        if let Some(max) = config.max_uses_per_window {
            if max == 0 {
                return Err(Error::InvalidAmount);
            }
            if config.window_secs.unwrap_or(0) == 0 {
                return Err(Error::InvalidAmount);
            }
        }

        let id = Self::next_id(&env);
        let link = PaymentLink {
            id,
            merchant,
            amount: config.amount,
            token: config.token,
            memo: config.memo,
            active: true,
            uses: 0,
            max_uses_per_window: config.max_uses_per_window,
            window_secs: config.window_secs,
            window_start: 0,
            window_uses: 0,
        };

        env.storage().persistent().set(&id, &link);
        Ok(id)
    }

    pub fn use_link(env: Env, id: u64, payer: Address) -> Result<(), Error> {
        payer.require_auth();

        let mut link: PaymentLink = env
            .storage()
            .persistent()
            .get(&id)
            .ok_or(Error::PaymentLinkNotFound)?;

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
        if let Some(max_uses) = link.max_uses_per_window {
            let window_secs = link.window_secs.unwrap_or(0);
            let now = env.ledger().timestamp();

            if link.window_start == 0 || now.saturating_sub(link.window_start) >= window_secs {
                link.window_start = now;
                link.window_uses = 0;
            }

            if link.window_uses >= max_uses {
                return Err(Error::RateLimitExceeded);
            }

            link.window_uses += 1;
        }

        link.uses += 1;
        env.storage().persistent().set(&id, &link);
        Ok(())
    }

    pub fn get_link(env: Env, id: u64) -> Result<PaymentLink, Error> {
        env.storage()
            .persistent()
            .get(&id)
            .ok_or(Error::PaymentLinkNotFound)
    }

    pub fn deactivate_link(env: Env, id: u64, merchant: Address) -> Result<(), Error> {
        merchant.require_auth();

        let mut link: PaymentLink = env
            .storage()
            .persistent()
            .get(&id)
            .ok_or(Error::PaymentLinkNotFound)?;

        if link.merchant != merchant {
            return Err(Error::Unauthorized);
        }

        link.active = false;
        env.storage().persistent().set(&id, &link);
        Ok(())
    }

    fn next_id(env: &Env) -> u64 {
        let key = soroban_sdk::symbol_short!("next_id");
        let id: u64 = env.storage().instance().get(&key).unwrap_or(0) + 1;
        env.storage().instance().set(&key, &id);
        id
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

    #[test]
    fn accepts_overpayment_within_tolerance() {
        let link_amount = 1_000i128;
        assert!(use_link(link_amount, link_amount + PAYMENT_TOLERANCE));
    }

    #[test]
    fn rejects_overpayment_beyond_tolerance() {
        let link_amount = 1_000i128;
        assert!(!use_link(
            link_amount,
            link_amount + PAYMENT_TOLERANCE + 1
        ));
    }

    #[test]
    fn rejects_underpayment() {
        let link_amount = 1_000i128;
        assert!(!use_link(link_amount, link_amount - 1));
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::Env;

    fn setup() -> (Env, PaymentLinkContractClient<'static>, Address, Address) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, PaymentLinkContract);
        let client = PaymentLinkContractClient::new(&env, &contract_id);
        let merchant = Address::generate(&env);
        let token = Address::generate(&env);
        (env, client, merchant, token)
    }

    #[test]
    fn test_no_limit_unlimited() {
        let (env, client, merchant, token) = setup();
        let id = client.create_link(
            &merchant,
            &PaymentLinkConfig {
                amount: 100,
                token,
                memo: String::from_str(&env, "m"),
                max_uses_per_window: None,
                window_secs: None,
            },
        );
        for _ in 0..10 {
            let payer = Address::generate(&env);
            client.use_link(&id, &payer);
        }
        assert_eq!(client.get_link(&id).uses, 10);
    }

    #[test]
    fn test_limit_reached_within_window() {
        let (env, client, merchant, token) = setup();
        env.ledger().set_timestamp(1000);
        let id = client.create_link(
            &merchant,
            &PaymentLinkConfig {
                amount: 100,
                token,
                memo: String::from_str(&env, "m"),
                max_uses_per_window: Some(2),
                window_secs: Some(60),
            },
        );
        client.use_link(&id, &Address::generate(&env));
        client.use_link(&id, &Address::generate(&env));
        let res = client.try_use_link(&id, &Address::generate(&env));
        assert_eq!(res, Err(Ok(Error::RateLimitExceeded)));
    }

    #[test]
    fn test_limit_resets_after_window() {
        let (env, client, merchant, token) = setup();
        env.ledger().set_timestamp(1000);
        let id = client.create_link(
            &merchant,
            &PaymentLinkConfig {
                amount: 100,
                token,
                memo: String::from_str(&env, "m"),
                max_uses_per_window: Some(1),
                window_secs: Some(60),
            },
        );
        client.use_link(&id, &Address::generate(&env));
        assert_eq!(
            client.try_use_link(&id, &Address::generate(&env)),
            Err(Ok(Error::RateLimitExceeded))
        );
        env.ledger().set_timestamp(1060);
        client.use_link(&id, &Address::generate(&env));
        assert_eq!(client.get_link(&id).uses, 2);
    }
}
