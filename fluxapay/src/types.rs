use soroban_sdk::{contracttype, Address, String, Symbol, Vec};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapSplit {
    pub router: Address,
    pub amount: i128,
    pub path: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapAndPayArgsV2 {
    pub payer: Address,
    pub payment_id: String,
    pub merchant_id: Address,
    pub currency: Symbol,
    pub deposit_address: Address,
    pub token_in: Address,
    pub expires_at: Option<u64>,
    pub fx_oracle: Option<Address>,
    pub oracle_pair: Option<Symbol>,
    pub max_deviation_bps: u32,
    pub splits: Vec<SwapSplit>,
    pub min_output: i128,
}

pub const MAX_SWAP_SPLITS: u32 = 3;

/// Issue #939: How `verify_payment` treats a payment whose `amount_received`
/// exceeds the requested `amount` (beyond the configured tolerance).
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverpaymentPolicy {
    /// Keep the full amount and mark the payment `Overpaid` (legacy default).
    Accept,
    /// Reject verification with `Error::Overpaid` so the payer can retry.
    Reject,
    /// Accept exactly the requested amount, auto-refund the excess and mark
    /// the payment `Confirmed`.
    PartialAccept,
/// Issue #940: single read-only snapshot of a payment — its charge record,
/// every non-cancelled refund, and the stream linked to it (if any).
///
/// `total_refunded` sums only `Completed` refunds; `net_amount` is
/// `charge.amount - total_refunded`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentFullSummary {
    pub charge: crate::PaymentCharge,
    pub refunds: Vec<crate::Refund>,
    pub stream: Option<crate::stream::PaymentStream>,
    pub total_refunded: i128,
    pub net_amount: i128,
}
