use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeeConfig {
    pub fee_bps: u32,
    pub fee_recipient: Address,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaybeFeeConfig {
    None,
    Some(FeeConfig),
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentRecord {
    pub payer: Address,
    pub merchant: Address,
    pub amount: i128,
    pub fee: i128,
}

#[contract]
pub struct PaymentProcessor;

#[contractimpl]
impl PaymentProcessor {
    pub fn initialize(env: Env, admin: Address, global_fee: FeeConfig) {
        admin.require_auth();
        env.storage().instance().set(&Symbol::new(&env, "admin"), &admin);
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "global_fee"), &global_fee);
    }

    pub fn set_global_fee(env: Env, admin: Address, fee_config: FeeConfig) {
        Self::require_admin(&env, &admin);
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "global_fee"), &fee_config);
    }

    pub fn set_merchant_fee_override(
        env: Env,
        admin: Address,
        merchant: Address,
        fee_config: MaybeFeeConfig,
    ) {
        Self::require_admin(&env, &admin);
        let key = Self::merchant_fee_key(&env, &merchant);
        match fee_config {
            MaybeFeeConfig::Some(config) => {
                env.storage().persistent().set(&key, &config);
            }
            MaybeFeeConfig::None => {
                env.storage().persistent().remove(&key);
            }
        }
    }

    pub fn clear_merchant_fee_override(env: Env, admin: Address, merchant: Address) {
        Self::require_admin(&env, &admin);
        let key = Self::merchant_fee_key(&env, &merchant);
        env.storage().persistent().remove(&key);
    }

    pub fn get_effective_fee(env: Env, merchant: Address) -> FeeConfig {
        let key = Self::merchant_fee_key(&env, &merchant);
        if let Some(config) = env.storage().persistent().get::<_, FeeConfig>(&key) {
            return config;
        }
        env.storage()
            .instance()
            .get(&Symbol::new(&env, "global_fee"))
            .expect("global fee not configured")
    }

    pub fn settle_payment(
        env: Env,
        payer: Address,
        merchant: Address,
        amount: i128,
    ) -> PaymentRecord {
        payer.require_auth();
        let fee_config = Self::get_effective_fee(env.clone(), merchant.clone());
        let fee = amount * (fee_config.fee_bps as i128) / 10_000;
        let record = PaymentRecord {
            payer,
            merchant,
            amount,
            fee,
        };
        env.storage()
            .persistent()
            .set(&Symbol::new(&env, "last_payment"), &record);
        record
    }

    fn require_admin(env: &Env, admin: &Address) {
        admin.require_auth();
        let stored: Address = env
            .storage()
            .instance()
            .get(&Symbol::new(env, "admin"))
            .expect("admin not configured");
        assert_eq!(stored, *admin, "caller is not admin");
    }

    fn merchant_fee_key(env: &Env, merchant: &Address) -> (Symbol, Address) {
        (Symbol::new(env, "merchant_fee"), merchant.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    fn setup(env: &Env) -> (Address, Address, FeeConfig) {
        let admin = Address::generate(env);
        let merchant = Address::generate(env);
        let global = FeeConfig {
            fee_bps: 250,
            fee_recipient: admin.clone(),
        };
        PaymentProcessor::initialize(env.clone(), admin.clone(), global.clone());
        (admin, merchant, global)
    }

    #[test]
    fn global_fee_applies_when_no_override() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, merchant, global) = setup(&env);
        let effective = PaymentProcessor::get_effective_fee(env.clone(), merchant.clone());
        assert_eq!(effective, global);

        let payer = Address::generate(&env);
        let record = PaymentProcessor::settle_payment(env.clone(), payer, merchant, 10_000);
        assert_eq!(record.fee, 250);
    }

    #[test]
    fn merchant_override_takes_precedence_over_global_fee() {
        let env = Env::default();
        env.mock_all_auths();
        let (admin, merchant, _global) = setup(&env);
        let override_config = FeeConfig {
            fee_bps: 0,
            fee_recipient: admin.clone(),
        };
        PaymentProcessor::set_merchant_fee_override(
            env.clone(),
            admin.clone(),
            merchant.clone(),
            MaybeFeeConfig::Some(override_config.clone()),
        );
        let effective = PaymentProcessor::get_effective_fee(env.clone(), merchant.clone());
        assert_eq!(effective, override_config);

        let payer = Address::generate(&env);
        let record = PaymentProcessor::settle_payment(env.clone(), payer, merchant.clone(), 10_000);
        assert_eq!(record.fee, 0);

        PaymentProcessor::clear_merchant_fee_override(env.clone(), admin, merchant.clone());
        let effective_after = PaymentProcessor::get_effective_fee(env.clone(), merchant);
        assert_eq!(effective_after.fee_bps, 250);
    }
}
