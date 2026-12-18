use soroban_sdk::{contracttype, Address, BytesN, Env, Symbol};

/// TTL policy for meta-transaction nonce entries.
///
/// Nonce entries are stored in persistent storage to prevent replay attacks.
/// They are extended to `LONG_LIVE_TTL` after each write so that the replay
/// protection window is bounded: once the TTL elapses, the entry is eligible
/// for garbage collection and the nonce may be reused. This prevents permanent
/// ledger bloat from high meta-transaction volume.
pub const LONG_LIVE_TTL: u32 = 100_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MetaTransaction {
    pub from: Address,
    pub to: Address,
    pub nonce: u64,
    pub data: BytesN<32>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MetaTransactionError {
    NonceAlreadyUsed,
    InvalidSignature,
}

fn nonce_key(env: &Env, from: &Address, nonce: u64) -> (Symbol, Address, u64) {
    (Symbol::new(env, "nonce"), from.clone(), nonce)
}

/// Returns true if the nonce has already been used and is still within its TTL.
pub fn is_nonce_used(env: &Env, from: &Address, nonce: u64) -> bool {
    let key = nonce_key(env, from, nonce);
    env.storage().persistent().has(&key)
}

/// Marks a nonce as used and extends its TTL to the meta-transaction expiry window.
///
/// TTL policy: nonce entries are persistent and extended to `LONG_LIVE_TTL`
/// after write so they are garbage-collected once the replay-protection window
/// elapses, bounding ledger bloat.
pub fn mark_nonce_used(env: &Env, from: &Address, nonce: u64) {
    let key = nonce_key(env, from, nonce);
    env.storage().persistent().set(&key, &true);
    env.storage().persistent().extend_ttl(&key, LONG_LIVE_TTL, LONG_LIVE_TTL);
}

/// Validates and consumes a meta-transaction nonce.
pub fn consume_nonce(env: &Env, from: &Address, nonce: u64) -> Result<(), MetaTransactionError> {
    if is_nonce_used(env, from, nonce) {
        return Err(MetaTransactionError::NonceAlreadyUsed);
    }
    mark_nonce_used(env, from, nonce);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::Env;

    #[test]
    fn replayed_nonce_rejected_within_ttl() {
        let env = Env::default();
        let from = Address::generate(&env);

        consume_nonce(&env, &from, 1).unwrap();

        // Advance ledger within the TTL window.
        env.ledger().with_mut(|l| {
            l.sequence_number += 10;
        });

        let result = consume_nonce(&env, &from, 1);
        assert_eq!(result, Err(MetaTransactionError::NonceAlreadyUsed));
    }

    #[test]
    fn expired_nonce_can_be_reused() {
        let env = Env::default();
        let from = Address::generate(&env);

        consume_nonce(&env, &from, 1).unwrap();

        // Advance ledger past the TTL window so the entry is expired.
        env.ledger().with_mut(|l| {
            l.sequence_number += LONG_LIVE_TTL + 1;
        });

        // The expired nonce entry is no longer present and may be reused.
        assert!(!is_nonce_used(&env, &from, 1));
        consume_nonce(&env, &from, 1).unwrap();
    }
}
