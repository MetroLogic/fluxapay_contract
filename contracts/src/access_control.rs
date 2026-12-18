use soroban_sdk::{contracttype, Address, Env, String, Vec};

use crate::{Error, ZERO_CONTRACT_STRKEY};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Role {
    Admin,
    Merchant,
    Customer,
    Arbiter,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoleAssignment {
    pub account: Address,
    pub role: Role,
}

pub fn grant_role(env: &Env, account: &Address, role: Role) -> Result<(), Error> {
    if account.to_string() == String::from_str(env, ZERO_CONTRACT_STRKEY) {
        return Err(Error::InvalidAddress);
    }

    let mut assignments = get_assignments(env);
    let assignment = RoleAssignment {
        account: account.clone(),
        role,
    };

    if !assignments.contains(&assignment) {
        assignments.push_back(assignment);
        env.storage().instance().set(&DataKey::RoleAssignments, &assignments);
    }

    Ok(())
}

pub fn revoke_role(env: &Env, account: &Address, role: Role) -> Result<(), Error> {
    let mut assignments = get_assignments(env);
    let assignment = RoleAssignment {
        account: account.clone(),
        role,
    };

    if let Some(index) = assignments.iter().position(|a| a == assignment) {
        assignments.remove(index as u32);
        env.storage().instance().set(&DataKey::RoleAssignments, &assignments);
    }

    Ok(())
}

pub fn has_role(env: &Env, account: &Address, role: Role) -> bool {
    let assignments = get_assignments(env);
    let assignment = RoleAssignment {
        account: account.clone(),
        role,
    };
    assignments.contains(&assignment)
}

fn get_assignments(env: &Env) -> Vec<RoleAssignment> {
    env.storage()
        .instance()
        .get(&DataKey::RoleAssignments)
        .unwrap_or_else(|| Vec::new(env))
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    RoleAssignments,
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn grant_role_rejects_zero_address() {
        let env = Env::default();
        let zero = Address::from_string(&String::from_str(&env, ZERO_CONTRACT_STRKEY));

        let result = grant_role(&env, &zero, Role::Merchant);
        assert_eq!(result, Err(Error::InvalidAddress));
        assert!(!has_role(&env, &zero, Role::Merchant));
    }

    #[test]
    fn grant_role_succeeds_for_valid_address() {
        let env = Env::default();
        let account = Address::generate(&env);

        let result = grant_role(&env, &account, Role::Merchant);
        assert_eq!(result, Ok(()));
        assert!(has_role(&env, &account, Role::Merchant));
    }
}
