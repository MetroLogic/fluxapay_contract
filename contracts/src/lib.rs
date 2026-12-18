//! # Handsoff Contracts
//!
//! Core Soroban contracts for the Handsoff platform.

#![no_std]

mod contract;
mod contractevent;
mod errors;
mod events;
mod storage;
mod types;

pub use contract::*;
pub use contractevent::*;
pub use errors::*;
pub use events::*;
pub use storage::*;
pub use types::*;

/// Stellar strkey representation of the zero/null contract address.
pub const ZERO_CONTRACT_STRKEY: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM";

#[cfg(test)]
mod subscription_lifecycle_test;

#[cfg(test)]
mod payment_link_expiry_test;
#[cfg(test)]
mod stream_vesting_test;
