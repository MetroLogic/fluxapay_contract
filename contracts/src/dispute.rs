use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String, Vec};

use crate::data_keys::DataKey;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DisputeKey {
    AbsoluteMinBond,
    MinBondBps,
}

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
    pub reason: String,
    pub status: DisputeStatus,
    pub bond: i128,
}

#[contract]
pub struct DisputeContract;

#[contractimpl]
impl DisputeContract {
    pub fn set_absolute_min_bond(env: Env, amount: i128) {
        env.storage()
            .persistent()
            .set(&DisputeKey::AbsoluteMinBond, &amount);
    }

    pub fn set_min_bond_bps(env: Env, bps: u32) {
        env.storage()
            .persistent()
            .set(&DisputeKey::MinBondBps, &bps);
    }

    pub fn open_dispute(
        env: Env,
        order_id: u64,
        initiator: Address,
        respondent: Address,
        reason: String,
        bond: i128,
    ) -> u64 {
        initiator.require_auth();

        let index: u64 = env
            .storage()
            .persistent()
            .get(&DataKey::DisputeIndex)
            .unwrap_or(0);
        let dispute_id = index + 1;

        let dispute = Dispute {
            id: dispute_id,
            order_id,
            initiator,
            respondent,
            reason,
            status: DisputeStatus::Open,
            bond,
        };

        env.storage()
            .persistent()
            .set(&DataKey::Dispute(dispute_id), &dispute);
        env.storage()
            .persistent()
            .set(&DataKey::DisputeIndex, &dispute_id);

        dispute_id
    }

    pub fn get_dispute(env: Env, dispute_id: u64) -> Option<Dispute> {
        env.storage()
            .persistent()
            .get(&DataKey::Dispute(dispute_id))
    }

    pub fn get_dispute_index(env: Env) -> u64 {
        env.storage()
            .persistent()
            .get(&DataKey::DisputeIndex)
            .unwrap_or(0)
    }
}
