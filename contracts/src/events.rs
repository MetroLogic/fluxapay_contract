use soroban_sdk::{contracttype, symbol_short, Address, Env, String, Symbol};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PaymentEvent {
    Created,
    Expired,
    BulkExpired,
    Cancelled,
    Completed,
}

pub fn emit_payment_event(env: &Env, event: PaymentEvent, payment_id: &String) {
    let topics = (symbol_short!("PAYMENT"), event);
    env.events().publish(topics, payment_id.clone());
}

pub fn emit_bulk_expired(env: &Env, expired: u32, skipped: u32) {
    let topics = (symbol_short!("PAYMENT"), PaymentEvent::BulkExpired);
    env.events().publish(topics, (expired, skipped));
}

pub fn emit_subscription_event(env: &Env, topic: Symbol, subscription_id: &String) {
    env.events().publish((symbol_short!("SUBSCRIPTION"), topic), subscription_id.clone());
}

pub fn emit_settlement_event(env: &Env, topic: Symbol, operator: &Address, amount: i128) {
    env.events().publish((symbol_short!("SETTLEMENT"), topic), (operator.clone(), amount));
}
