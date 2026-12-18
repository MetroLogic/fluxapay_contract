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
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// The contract is already initialized.
    AlreadyInitialized = 1,
    /// The contract has not been initialized.
    NotInitialized = 2,
    /// The caller is not authorized to perform this action.
    Unauthorized = 3,
    /// The requested resource was not found.
    NotFound = 4,
    /// The provided input is invalid.
    InvalidInput = 5,
    /// The payment link has expired.
    LinkExpired = 6,
    /// The payment link has been deactivated.
    LinkInactive = 7,
    /// The payment link has reached its maximum number of uses.
    MaxUsesReached = 8,
    /// The payment link rate limit has been exceeded for the current window.
    RateLimitExceeded = 9,
    /// Insufficient balance for the requested operation.
    InsufficientBalance = 10,
    /// The operation is not allowed in the current state.
    InvalidState = 11,
    /// An arithmetic overflow occurred.
    Overflow = 12,
}
