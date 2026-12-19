//! Data keys for persistent storage in FluxaPay.

use crate::merchant_registry::KycTier;
use crate::types::PauseScope;
use soroban_sdk::{contracttype, Address, Bytes, BytesN, Env, String, Symbol};

/// Converts a payment ID String into a 32-byte hash key for storage.
/// Reduces storage rent and improves lookups.
pub fn payment_id_to_key(env: &Env, payment_id: &String) -> BytesN<32> {
    env.crypto().sha256(&payment_id.to_bytes()).to_bytes()
}

/// Converts a payment ID string slice into a 32-byte hash key for storage.
pub fn payment_id_str_to_key(env: &Env, payment_id: &str) -> BytesN<32> {
    env.crypto()
        .sha256(&Bytes::from_slice(env, payment_id.as_bytes()))
        .to_bytes()
}

// ---------------------------------------------------------------------------
// Issue #1210: hash additional high-volume DataKey variants to BytesN<32>.
//
// Cardinality audit (variable-length `String`-keyed `DataKey` variants, ranked
// by expected record count at scale):
//   - `IdempotencyKey(String)`  — one entry per `client_token` ever submitted
//     to `create_payment`/batch creation; grows 1:1 with payment volume and is
//     retained for the full payment-expiry TTL. High volume. Hashed below.
//   - `Subscription(String)`    — one entry per subscription; long-lived
//     (recurring billing), grows with active + historical subscription count.
//     High volume. Hashed below.
//   - `Dispute(String)`         — one entry per filed dispute, holding the
//     full `Dispute` record (reason/evidence strings already dominate this
//     entry's size, but the variable-length String key itself still adds
//     unbounded overhead on every read/write/has call). High volume relative
//     to disputes filed. Hashed below.
//   - `SubscriptionPlan(String)` — one entry per merchant-defined plan.
//     Cardinality is bounded by (merchants × plans-per-merchant), typically
//     orders of magnitude smaller than the subscriptions created against those
//     plans. Left as `String` for this pass.
//   - `Refund(String)` / `PaymentRefunds(String)` / `FeeWaiverCode(String)` /
//     `Invoice(String)` / dispute-vote/stake/note variants keyed by
//     `(String, Address)` — reviewed, but each of these either has lower
//     expected cardinality than the three above, or (for the `(String,
//     Address)` composite keys) the `Address` component already dominates
//     storage key size, so the marginal rent savings from hashing the String
//     half is smaller. Deferred to a follow-up to keep this change reviewable.
//
// Migration note: this is a forward-only change to the storage key shape.
// Existing persistent entries written under the old `DataKey::IdempotencyKey
// (String)` / `DataKey::Subscription(String)` / `DataKey::Dispute(String)`
// discriminants are keyed differently than entries written after this change
// (a String payload serializes differently than a BytesN<32> payload), so any
// already-deployed contract instance would need a one-off re-key pass (read
// every live id under the old key shape, write it back under
// `*_id_to_key(..)`) before upgrading. For a fresh deployment (no prior
// production data under the old key shape) no migration step is required.

/// Converts an idempotency `client_token` String into a 32-byte hash key for
/// storage (Issue #1210). Mirrors `payment_id_to_key`.
pub fn idempotency_key_to_key(env: &Env, token: &String) -> BytesN<32> {
    env.crypto().sha256(&token.to_bytes()).to_bytes()
}

/// Converts a subscription ID String into a 32-byte hash key for storage
/// (Issue #1210). Mirrors `payment_id_to_key`.
pub fn subscription_id_to_key(env: &Env, subscription_id: &String) -> BytesN<32> {
    env.crypto().sha256(&subscription_id.to_bytes()).to_bytes()
}

/// Converts a dispute ID String into a 32-byte hash key for storage
/// (Issue #1210). Mirrors `payment_id_to_key`.
pub fn dispute_id_to_key(env: &Env, dispute_id: &String) -> BytesN<32> {
    env.crypto().sha256(&dispute_id.to_bytes()).to_bytes()
}

#[contracttype]
pub enum DataKey {
    Payment(BytesN<32>),
    PaymentStatusHistory(String),
    MerchantPayments(Address),
    MerchantRateLimit(Address),
    Refund(String),
    PaymentRefunds(String),
    RefundCounter,
    /// Issue #1210: hashed to BytesN<32> (was `String`) to cut storage rent;
    /// see `dispute_id_to_key`.
    Dispute(BytesN<32>),
    PaymentDisputes(String),
    DisputeCounter,
    /// Global append-only index of all dispute IDs, for paginated cross-merchant
    /// enumeration via `get_all_disputes`.
    DisputeIndex,
    Stream(String),
    TreasuryBalance,
    TreasuryBalanceByToken(Address),
    UsdcToken,
    Paused,
    CreationPaused,
    MerchantRegistryAddress,
    AllowedToken(Address),
    Blacklisted(Address),
    MerchantAmountLimits(Address),
    GlobalAmountLimits,
    /// Issue #1210: hashed to BytesN<32> (was `String`) to cut storage rent;
    /// see `idempotency_key_to_key`.
    IdempotencyKey(BytesN<32>),
    SubscriptionPlan(String),
    /// Issue #1210: hashed to BytesN<32> (was `String`) to cut storage rent;
    /// see `subscription_id_to_key`.
    Subscription(BytesN<32>),
    PayerSubscriptions(Address),
    SubscriptionCounter,
    StreamCounter,
    /// Stores operator notes keyed by dispute_id for on-chain transparency.
    DisputeOperatorNote(String),
    /// Stores all arbitrators who have voted on a dispute.
    DisputeArbitratorVotes(String),
    /// Locked stake for a dispute arbitrator: (dispute_id, arbitrator) → amount
    DisputeStake(String, Address),
    /// Vote cast by an arbitrator: (dispute_id, arbitrator) → StakeWeightedVote
    DisputeVote(String, Address),
    /// Tally of votes for a dispute
    DisputeVoteTally(String),
    /// Issue #843: Admin-configurable weighted quorum in basis noints.
    WeightedQuorumBps,
    /// Issue #846: Pending time-locked WASM upgrade proposal.
    PendingWasmUpgrade,
    /// Cross-contract address of the configured FX oracle (Issue #304).
    FxOracleAddress,
    /// Whether `process_refund` requires a `receipt_hash` on refunds (Issue #176).
    RequireReceiptHash,
    /// Cross-contract address of the configured DEX router (Issue #173).
    DexRouterAddress,
    /// Configurable refund expiry window in seconds (Issue #170).
    RefundExpirySecs,
    /// Vote cast by an arbitrator under the simple ARBITRATOR-role voting
    /// flow: (dispute_id, arbitrator) → ArbitratorVoteChoice.
    ArbitratorVote(String, Address),
    /// Tally of ARBITRATOR-role votes for a dispute.
    ArbitratorVoteTally(String),
    /// Issue #168: Fee split configuration (treasury_bps, developer_bps, treasury_addr, developer_addr)
    FeeSplitConfig,
    /// Monthly volume tracker: (merchant_id, month_epoch) → i128 cumulative amount
    MerchantMonthlyVolume(Address, u32),
    /// Cumulative all-time payment volume per merchant for KYC tier auto-upgrades (issue #207).
    MerchantCumulativeVolume(Address),
    FeeProposal,
    CurrentFee,
    GlobalRateLimit,
    MerchantSpecificRateLimit(Address),
    PayerRateLimit(Address),
    /// Issue #184: Total disputes filed against a merchant (keyed by merchant address).
    MerchantDisputeCount(Address),
    /// Issue #184: Total confirmed payments registered for a merchant (keyed by merchant address).
    MerchantPaymentCount(Address),
    /// Issue #185: Collaborative settlement record for a dispute.
    CollaborativeSettlement(String),
    /// Issue #664: Append-only log of `UsageMetrics` records for a
    /// subscription, keyed by subscription_id.
    UsageMetricsLog(String),
    /// Issue #301: List of supported token addresses for enumeration.
    SupportedTokens,
    /// Issue #303: KYC tier limits configuration.
    KycTierLimitsConfig,
    /// Issue #302: List of active subscription IDs for process_due_subscriptions.
    ActiveSubscriptions,
    /// Issue #304: FX Oracle contract address for rate staleness checks.
    FXOracleAddress,
    /// Issue #302: Counter for subscription tick payment IDs.
    SubscriptionTickCounter,
    /// Issue #313: Reentrancy lock for process_refund_internal and settle_payment.
    ReentrancyLock,
    /// Per-refund reentrancy flag set for the duration of `process_refund_internal`.
    RefundLock(String),
    /// Admin-configurable dispute rate limits (`DisputeRateLimitConfig`).
    DisputeRateLimits,
    /// Number of open/under-review disputes for a disputer address.
    PayerOpenDisputeCount(Address),
    /// Fixed-window global dispute creation counter (`DisputeCreationRateState`).
    GlobalDisputeCreationRate,
    /// When true, non-empty dispute evidence must be a valid IPFS CID.
    RequireEvidenceCid,
    /// Contract version string, updated on each successful upgrade.
    ContractVersion,
    /// Configurable settlement fee rate in basis noints (issue: settle_payment fee).
    SettlementFeeRate,
    /// Configurable dispute bond amount in stablecoin stroops (overrides DISPUTE_BOND_AMOUNT const).
    DisputeBondAmount,
    /// Admin-configurable amount threshold for 3-day versus 7-day dispute deadlines.
    DisputeDeadlineThresholdAmount,
    /// Configurable monthly volume cap per KYC tier in stablecoin stroops (overrides TIER_CAP_* const).
    TierVolumeCap(KycTier),
    /// Configurable refund fee in basis noints (overrides REFUND_FEE_BPS const).
    RefundFeeBps,
    /// Issue #471: Whether overpaid payments automatically create a pending refund.
    AutoRefundOverpayment,
    /// Configurable refund cooldown period in seconds (overrides REFUND_COOLDOWN_SECS const).
    RefundCooldownSecs,
    /// Admin-managed reusable fee-waiver code registry for per-payment promotions.
    /// Keyed by the code string itself.
    FeeWaiverCode(String),
    /// When true, `cancel_subscription` may create a prorated pending refund.
    AllowProratedRefunds,
    /// Paginated log of treasury withdrawals (newest-first, capped at 100).
    TreasuryWithdrawalHistory,
    /// Treasury multisig configuration for withdrawal governance (M-of-N + timelock).
    TreasuryMultisigConfig,
    /// Counter for treasury withdrawal proposal IDs.
    TreasuryProposalCounter,
    /// Treasury withdrawal proposals keyed by proposal ID.
    TreasuryWithdrawalProposal(String),
    /// Per-token treasury balance for multi-token support.
    TokenTreasuryBalance(Address),
    /// Per-token treasury balance keyed by token address (issue: RefundManager.TreasuryBalance).
    /// Issue #485: Marks a payment as created from a direct_transfer payment link.
    /// Prevents future disputes from being created for this payment.
    DirectTransferPayment(String),
    /// Issue #483: Maps token address to its currency symbol (e.g., USDC, EURC, BRLT).
    TokenCurrency(Address),
    Invoice(String),
    MerchantInvoices(Address),
    InvoiceCounter,
    /// Issue #482: Payment retry chain tracking - maps original_id to list of retry payment IDs
    PaymentRetries(String),
    /// Issue #478: FX oracle max rate deviation per currency pair in basis noints
    MaxRateDeviation(Symbol),
    /// Issue #481: Admin-configurable dispute threshold for auto-suspension
    DisputeThreshold,
    /// Minimum payment duration in seconds (default: CREATE_PAYMENT_WINDOW_SECS = 60).
    MinPaymentDurationSecs,
    /// Maximum payment duration in seconds (default: 30 days).
    MaxPaymentDurationSecs,
    /// Issue #489: Reverse index from metadata_hash to payment_id for order reconciliation.
    MetadataHashPayment(BytesN<32>),
    /// Issue #492: Customer profile keyed by (merchant_id, customer_id) for CRM features.
    CustomerProfile(Address, Address),
    /// Issue #437: Allowlisted DEX router address
    AllowedRouter(Address),
    /// Issue #437: List of allowlisted DEX router addresses
    AllowedRoutersList,
    /// Issue #434: Wrapped XLM (WXLM) token contract address
    WrappedXlmContract,
    /// Issue #504: Payment IDs grouped by approximate expiry ledger bucket.
    PaymentsByExpiry(u32),
    /// Issue #504: Sorted set of expiry buckets that currently contain payment IDs.
    PaymentExpiryBuckets,
    /// Issue #678: Daily-bucketed payment ID index for O(days) analytics queries.
    /// Key: (merchant_id, day_bucket = created_at / 86_400) → Vec<payment_id>.
    DailyPaymentIndex(Address, u64),
    /// Issue #666: Paginated log of platform-fee collection events (newest-first,
    /// capped at `FEE_COLLECTION_HISTORY_CAP`), consumed by `get_platform_fee_report`.
    FeeCollectionHistory,
    /// Address of the configured PaymentLinkManager contract for invoice cross-calls.
    PaymentLinkManagerAddress,
    /// Configurable invoice overdue grace period in seconds (Issue #607).
    InvoiceGracePeriodSecs,
    /// Issue #667: Arbitrary on-chain contract metadata keyed by an admin-chosen symbol.
    ContractMetadata(Symbol),
    /// Issue #628: Cumulative gross payment volume per merchant.
    MerchantGrossVolume(Address),
    /// Issue #628: Merchants that have had at least one payment created.
    TrackedMerchants,
    /// Issue #638: Refund idempotency key to `RefundIdempotencyRecord`.
    RefundIdempotencyKey(String),
    /// Issue #633: Subscription IDs for a plan. Appended to preserve earlier discriminants.
    PlanSubscribers(String),
    /// Issue #624: Timelock delay in seconds for critical admin operations.
    TimelockDelaySecs,
    /// Issue #624: Pending timelocked action keyed by action ID.
    PendingTimelockAction(String),
    /// Issue #624: Counter for pending action IDs.
    TimelockActionCounter,
    /// Append-only index of dispute IDs for paginated dispute enumeration.
    DisputeIndex,
    /// Issue #761: Payment idempotency key to payment id.
    PaymentIdempotencyKey(String),
    /// Queued auto-refund created when a partially funded payment expires.
    /// Appended so earlier discriminants stay stable.
    AutoRefundQueue,
    /// Global append-only index of all refund IDs for paginated enumeration.
    RefundIndex,
    /// Pause state keyed by operation scope. Appended to preserve existing storage keys.
    PauseScope(PauseScope),
    /// Issue #1033: Admin-configurable override (in seconds) for
    /// `MAX_ORACLE_STALENESS_SECS`, enforced in `confirm_payment` independently
    /// of the FX oracle's own internal staleness threshold.
    OracleStalenessThreshold,
    /// Issue #1032: Maps a `deposit_address` to the `payment_id` currently
    /// holding it while that payment is `Pending`, so a new `create_payment`
    /// can detect and reject concurrent reuse of the same address.
    DepositAddressPending(Address),
    /// Issues #1026 / #1027: Counter for Merkle batch distribution IDs.
    MerkleDistributionCounter,
    /// Issues #1026 / #1027: Merkle batch distribution record keyed by distribution_id.
    MerkleDistribution(u64),
    /// Issue #1013: Configurable amount below which `withdraw_treasury` may be
    /// executed by a single admin without going through multisig governance.
    TreasurySingleAdminThreshold,
    /// Issue #1202: Append-only index of dispute IDs filed against a merchant,
    /// used by the paginated `get_merchant_disputes` dashboard view.
    MerchantDisputes(Address),
    /// Issue #941: Ledger timestamp of the merchant's most recent recorded payment.
    MerchantLastActivity(Address),
    /// Issue #941: Admin-configured score decay rate (bps retained per day).
    ScoreDecayBpsPerDay,
}
