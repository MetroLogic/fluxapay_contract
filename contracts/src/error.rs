use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    Unauthorized = 3,
    InvalidAmount = 4,
    MerchantNotFound = 5,
    MerchantSuspended = 6,
    PayerBlacklisted = 7,
    PaymentNotFound = 8,
    InvalidState = 9,
    InsufficientFunds = 10,
}
