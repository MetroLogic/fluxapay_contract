use soroban_sdk::{testutils::Ledger, Address, Env};

use crate::{EscrowContract, EscrowContractClient};

fn setup(env: &Env) -> (EscrowContractClient, Address, Address, Address) {
    let contract_id = env.register_contract(None, EscrowContract);
    let client = EscrowContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    let buyer = Address::generate(env);
    let seller = Address::generate(env);
    client.initialize(&admin);
    (client, admin, buyer, seller)
}

#[test]
fn test_dispute_at_exact_deadline_does_not_escalate() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, buyer, seller) = setup(&env);

    let deadline_secs: u64 = 100;
    let created_at = env.ledger().timestamp();
    let dispute_id = client.create_dispute(&buyer, &seller, &deadline_secs);

    // Advance ledger time to exactly deadline_secs from creation.
    env.ledger().with_mut(|l| {
        l.timestamp = created_at + deadline_secs;
    });

    // At exactly the deadline, check_dispute_deadline must not escalate.
    client.check_dispute_deadline(&dispute_id);

    let dispute = client.get_dispute(&dispute_id);
    assert!(!dispute.escalated);
}

#[test]
fn test_dispute_one_second_past_deadline_escalates() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, buyer, seller) = setup(&env);

    let deadline_secs: u64 = 100;
    let created_at = env.ledger().timestamp();
    let dispute_id = client.create_dispute(&buyer, &seller, &deadline_secs);

    // Advance ledger time to deadline_secs + 1 from creation.
    env.ledger().with_mut(|l| {
        l.timestamp = created_at + deadline_secs + 1;
    });

    // One second past the deadline, the dispute must escalate to an arbitrator.
    client.check_dispute_deadline(&dispute_id);

    let dispute = client.get_dispute(&dispute_id);
    assert!(dispute.escalated);
    assert!(dispute.arbitrator.is_some());
}
