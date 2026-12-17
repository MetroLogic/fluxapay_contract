use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Symbol, Vec};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DisputeStatus {
    Open,
    Resolved,
    Cancelled,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dispute {
    pub id: u64,
    pub order_id: u64,
    pub initiator: Address,
    pub respondent: Address,
    pub amount: i128,
    pub status: DisputeStatus,
}

#[contract]
pub struct DisputeContract;

#[contractimpl]
impl DisputeContract {
    pub fn open_dispute(
        env: Env,
        order_id: u64,
        initiator: Address,
        respondent: Address,
        bond_amount: i128,
    ) -> u64 {
        initiator.require_auth();

        let count_key = Symbol::new(&env, "dispute_count");
        let id: u64 = env.storage().instance().get(&count_key).unwrap_or(0) + 1;

        let dispute = Dispute {
            id,
            order_id,
            initiator,
            respondent,
            amount: bond_amount,
            status: DisputeStatus::Open,
        };

        env.storage().instance().set(&id, &dispute);
        env.storage().instance().set(&count_key, &id);

        id
    }

    pub fn get_dispute(env: Env, id: u64) -> Option<Dispute> {
        env.storage().instance().get(&id)
    }

    pub fn get_dispute_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&Symbol::new(&env, "dispute_count"))
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::Env;

    #[test]
    fn test_open_dispute_increments_id() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, DisputeContract);
        let client = DisputeContractClient::new(&env, &contract_id);

        let initiator = Address::generate(&env);
        let respondent = Address::generate(&env);

        let id1 = client.open_dispute(&1, &initiator, &respondent, &100);
        let id2 = client.open_dispute(&2, &initiator, &respondent, &200);
        let id3 = client.open_dispute(&3, &initiator, &respondent, &300);

        assert_eq!(id1, 1);
        assert_eq!(id2, 2);
        assert_eq!(id3, 3);
        assert_eq!(client.get_dispute_count(), 3);
    }
}
