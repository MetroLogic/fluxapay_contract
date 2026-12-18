Fluxapay is a payment gateway on the Stellar blockchain that enables merchants to accept crypto payments and get settled in their local fiat currency.

FluxaPay bridges the gap between crypto payments and real-world commerce—making stablecoin payments as easy to integrate as Stripe.

## Getting Started

New to FluxaPay? Follow the **[Merchant Quickstart Guide](docs/quickstart.md)** to go from SDK install to your first confirmed USDC payment in minutes.

## Interactive API Reference

Browse the full, interactive API reference (with runnable request/response examples for checkout and payment links) at **`/api-docs`** once the backend is running locally:

```
http://localhost:3000/api-docs
```

The reference is served offline from the bundled OpenAPI spec (`docs/openapi.yaml`) — no CDN or network access required.

## TypeScript SDK

[![npm version](https://img.shields.io/npm/v/@fluxapay/sdk.svg)](https://www.npmjs.com/package/@fluxapay/sdk)

Install the official SDK from npm:

```bash
npm install @fluxapay/sdk
```

See [sdk/README.md](sdk/README.md) for usage examples, [docs/integration-test-guide.md](docs/integration-test-guide.md) for testnet integration testing, and [sdk/CHANGELOG.md](sdk/CHANGELOG.md) for release notes.

## CI/CD

[![CI](https://github.com/MetroLogic/fluxapay_contract/actions/workflows/ci.yml/badge.svg)](https://github.com/MetroLogic/fluxapay_contract/actions/workflows/ci.yml)
[![CD](https://github.com/MetroLogic/fluxapay_contract/actions/workflows/cd.yml/badge.svg)](https://github.com/MetroLogic/fluxapay_contract/actions/workflows/cd.yml)
Automated testing and deployment pipeline using GitHub Actions:

- **CI:** Runs tests, linting, and builds on every push/PR to main
- **CD:** Auto-deploys to development and staging on merge to main; production requires manual approval
- All tests must pass before deployment

### Security and Dependency Checks

Automated in CI workflow (`ci.yml`) and runnable locally:

- `cargo audit --deny warnings`
- `cargo deny check bans licenses advisories`

### Bounded Property Tests (Local)

- `PROPTEST_CASES=64 cargo test -p fluxapay proptests:: --all-features -- --test-threads=1`

---

## Feature Status

A quick reference for integrators: what's production-ready today versus
still in progress, verified directly against the current contract code
(not just this README's prose). Every "Implemented" row below ships behind
its own Soroban feature flag or lives in the primary `PaymentProcessor`
contract — see [docs/feature-flags.md](docs/feature-flags.md) for which.

This table is checked for drift in code review whenever `fluxapay/src/*.rs`
changes; see [CONTRIBUTING.md](CONTRIBUTING.md) for the review checklist
item that keeps it in sync.

| Feature | Status | Code / Guide |
|---|---|---|
| Core payments (create / verify / settle) | Implemented | [docs/architecture.md](docs/architecture.md) |
| Merchant REST API & webhooks | Implemented | [OpenAPI reference](docs/openapi.yaml), [docs/webhooks.md](docs/webhooks.md) |
| Merchant dashboard | Implemented | [dashboard/README.md](dashboard/README.md) |
| TypeScript SDK | Implemented | [sdk/README.md](sdk/README.md) |
| Refunds (full & partial) | Implemented | [Refunds](#refunds) below, `fluxapay/src/refund_manager.rs` |
| Payment links (fixed USDC amount) | Implemented | `fluxapay/src/payment_link.rs` |
| Payment links — multi-currency / fiat (FX oracle conversion) | Implemented | `fluxapay/src/fx_oracle.rs`, `fluxapay/src/payment_link.rs` (property-tested: `fluxapay/src/proptests.rs`) |
| Invoices | Implemented | `fluxapay/src/payment_link.rs`, `fluxapay/src/invoice_test.rs` |
| Subscriptions / recurring billing | Implemented | [docs/subscription-guide.md](docs/subscription-guide.md) |
| Dispute resolution | Implemented | [docs/disputes.md](docs/disputes.md), [docs/dispute-resolution-guide.md](docs/dispute-resolution-guide.md) |
| Payment streams (payroll / milestones) | Implemented | [docs/payment-streams-guide.md](docs/payment-streams-guide.md) |
| Merkle batch payments (bulk payroll / airdrops) | Implemented | [docs/merkle-batch-payments.md](docs/merkle-batch-payments.md) |
| HTLC escrow (cross-chain atomic swaps) | Implemented | [docs/htlc-guide.md](docs/htlc-guide.md) — feature-gated (`contract-htlc`), see note there |
| DEX router / token swaps | **Partial (simulated)** | [docs/ADR-0005: DEX Simulation-to-Real Migration](docs/ADR-0005-dex-simulation-to-real-migration.md) — quotes and settlement are simulated locally, not yet routed through a real on-chain DEX |
| Account abstraction — session keys & spending policies | Implemented | [docs/account-abstraction.md](docs/account-abstraction.md) |
| Merchant → sub-account delegation | Implemented | [docs/account-abstraction.md](docs/account-abstraction.md) (see "Merchant → sub-account delegation") |
| Sponsored meta-transactions | Implemented | [docs/sponsored-meta-transactions.md](docs/sponsored-meta-transactions.md) |
| Offline signing (air-gapped transactions) | Implemented | [docs/account-abstraction.md](docs/account-abstraction.md#offline-signing-air-gapped-transactions) |
| Merchant registry / KYC tiers | Implemented | [docs/merchant-registry-api-reference.md](docs/merchant-registry-api-reference.md) |
| Webhooks | Implemented | [docs/webhooks.md](docs/webhooks.md) |
| SEP-10 authentication | Implemented | [docs/quickstart.md](docs/quickstart.md#1-authenticate-with-sep-10-issue-675) |
| SEP-6 / SEP-24 anchor settlement (fiat off-ramp) | Implemented | [docs/sep6-sep24-anchor-integration.md](docs/sep6-sep24-anchor-integration.md), `indexer/src/settlement.ts` |
| Treasury governance / multisig admin | Implemented | [ADR-0004: Multi-Sig Admin Governance](docs/ADR-0004-multisig-admin-governance.md), [docs/treasury-governance.md](docs/treasury-governance.md) |

Anything not listed above (including items under "Tech Stack (Planned)" and
"Roadmap" below) should be treated as **planned** — not yet started on-chain.

---

## What Problem does Fluxapay solve?

Despite growing crypto adoption, everyday commerce remains largely fiat-based.

A major pain point is that crypto-native customers are forced to offramp every time they want to pay a merchant. This introduces:

•⁠ ⁠Extra fees from offramping and FX conversions  
•⁠ ⁠Payment delays and failed transactions  
•⁠ ⁠Poor checkout experience for crypto users  
•⁠ ⁠Lost sales for merchants

At the same time, merchants want to accept crypto without holding volatile assets, managing wallets, or dealing with on-chain complexity.

Fluxapay solves this by enabling _USDC-in → fiat-out_ payments with a merchant-friendly experience.

## How FluxaPay Works

1.⁠ ⁠*Merchant Creates a Charge*  
 Merchant creates a payment request via API or Payment Link.

2.⁠ ⁠*Customer Pays in USDC (Stellar)*  
 Customer pays from any supported Stellar wallet.

3.⁠ ⁠*Instant Verification*  
 FluxaPay verifies the payment on-chain and updates the payment status in real-time.

4.⁠ ⁠*Settlement to Merchant (Local Fiat)*  
 FluxaPay converts and settles the value to the merchant’s preferred local currency via bank transfer or supported payout channels.

## Key Features

### Developer Platform (Stripe-like)

•⁠ ⁠*Merchant API for Seamless Integration*

- Create payments/charges (with optional `allow_partial: true` for installment funding)
- Fetch payment status
- Issue refunds (where supported)
- Manage customers & metadata
  - **Metadata limits:** ≤20 keys; each key ≤64 chars; each value ≤256 chars
  - Violations return `MetadataTooLarge` / `MetadataValueTooLong`
- **Partial payment accumulation:** Allow customers to fund payments in multiple transactions. Emits `PAYMENT/PARTIAL_RECEIVED` events and automatically refunds partial funds on expiry.
  •⁠ ⁠*Webhooks*
- ⁠ payment.created ⁠, ⁠ payment.pending ⁠, ⁠ payment.confirmed ⁠, ⁠ payment.failed ⁠, ⁠ payment.settled ⁠
- Also: `refund.*` and `dispute.*` lifecycle events
- Full merchant guide (payloads, HMAC verification, retries, idempotency, examples): **[docs/webhooks.md](docs/webhooks.md)**

### No-Code / Low-Code

•⁠ ⁠*Payment Links*

- Shareable links for quick checkout (social commerce, WhatsApp, Instagram, etc.)
- Optional `base_url` builds `{base_url}/pay/{link_id}` as `shareable_url` (QR-ready)
  •⁠ ⁠*Invoices*
- Generate invoices with payment links and track payment status
- Perfect for freelancers, agencies, and B2B billing

### Merchant Tools

•⁠ ⁠Merchant Dashboard & Analytics
•⁠ ⁠Reconciliation Reports
•⁠ ⁠Built for Emerging Markets

## Typical Integrations

### 1) Checkout on your website/app

•⁠ ⁠Merchant calls FluxaPay API to create a payment
•⁠ ⁠Customer completes payment via hosted checkout or embedded flow
•⁠ ⁠Fluxapay sends webhook when confirmed
•⁠ ⁠Merchant fulfills the order

### 2) Payment links for invoices & social commerce

•⁠ ⁠Merchant generates a payment link (amount, currency, description)
•⁠ ⁠Customer pays using Stellar USDC
•⁠ ⁠Merchant is notified via dashboard + webhook/email (optional)

### 3) Recurring billing with subscriptions

•⁠ ⁠Merchant creates a subscription plan with a fixed amount and billing interval
•⁠ ⁠Customer subscribes and is charged automatically on each cycle
•⁠ ⁠Daemon retries failed charges through the grace-period workflow
•⁠ ⁠Merchant monitors subscription lifecycle events via webhooks or dashboard alerts

See the full guide: [docs/subscription-guide.md](docs/subscription-guide.md)

### 4) Dispute handling and resolution

•⁠ ⁠Customer raises a dispute against a confirmed payment; the merchant co-authorizes creation and both parties post a bond
•⁠ ⁠Operator reviews the case and resolves or rejects it
•⁠ ⁠Time-based escalation and arbitrator voting protect the process from stalls
•⁠ ⁠Bond return / forfeiture and merchant score impacts are enforced on-chain

Merchant lifecycle and response steps: [docs/disputes.md](docs/disputes.md). For operator details, see the [full dispute resolution guide](docs/dispute-resolution-guide.md).

### 5) Streaming payroll and milestone payouts

•⁠ ⁠Sender funds a deposit and the contract releases tokens over time at a fixed rate
•⁠ ⁠Receiver can withdraw accrued funds, pause or resume flow, or top up the deposit
•⁠ ⁠Milestone approvals and destination-based withdrawals support governance-heavy payouts
•⁠ ⁠Rate changes refund surplus deposit when the stream is slowed down

See the full guide: [docs/payment-streams-guide.md](docs/payment-streams-guide.md)

### 6) Merkle batch payments (payroll / airdrops)

•⁠ ⁠Payer commits one 32-byte Merkle root over `(index, recipient, amount)` allocations and funds the total in a single transaction
•⁠ ⁠Each recipient claims their own allocation with an O(log N) inclusion proof — no per-recipient transaction from the payer
•⁠ ⁠Claims are tracked with a per-distribution bitmap to reject double-claims
•⁠ ⁠After expiry, the creator reclaims any unclaimed balance

See the full guide: [docs/merkle-batch-payments.md](docs/merkle-batch-payments.md)

## Tech Stack (Planned)

•⁠ ⁠*Blockchain:* Stellar  
•⁠ ⁠*Stablecoin Rail:* USDC on Stellar  
•⁠ ⁠*Backend:* Node.js (TBD)  
•⁠ ⁠*Smart Contracts:* Stellar Soroban
•⁠ ⁠*Database:* PostgreSQL  
•⁠ ⁠*APIs:* REST + Webhooks  
•⁠ ⁠*Frontend:* Next.js (Merchant Dashboard)  
•⁠ ⁠*FX & Settlement:* On-chain liquidity + payout partners

## Use Cases

•⁠ ⁠E-commerce stores and marketplaces
•⁠ ⁠SaaS and subscription businesses
•⁠ ⁠Freelancers & agencies (invoices + payment links)
•⁠ ⁠Cross-border payments for global customers
•⁠ ⁠Merchants in emerging markets accepting stablecoin payments

## Vision

Make stablecoin payments simple, practical, and accessible so merchants can sell globally while customers pay directly with USDC, without offramping friction.

## Roadmap

This list reflects the [Feature Status](#feature-status) table above. Roadmap items are grouped so shipped functionality is not confused with active or future work.

### Shipped

- [x] Core payment gateway (USDC on Stellar) — [architecture and status](docs/architecture.md)
- [x] Merchant REST API and webhooks — [OpenAPI reference](docs/openapi.yaml), [webhooks guide](docs/webhooks.md)
- [x] Merchant dashboard — [dashboard implementation and setup](dashboard/README.md)
- [x] Payment links, including fixed-USDC and multi-currency fiat configurations — `fluxapay/src/payment_link.rs`, `fluxapay/src/fx_oracle.rs`
- [x] Invoicing — [invoice implementation](fluxapay/src/invoice_test.rs)
- [x] TypeScript SDK — [SDK guide](sdk/README.md)
- [x] Full and partial refunds, and dispute tooling — [refunds](#refunds), [disputes guide](docs/disputes.md)
- [x] SEP-6 / SEP-24 anchor settlement integration — [integration guide](docs/sep6-sep24-anchor-integration.md)

### In Progress

- [ ] Real DEX routing and token swaps — the current router is simulated locally: quotes and settlement do not execute real on-chain swaps. See [DEX router status](docs/dex-router-status.md) and [ADR-0005](docs/ADR-0005-dex-simulation-to-real-migration.md).

### Planned

- [ ] Expanded stablecoin rail support beyond the current USDC payment flow — no additional stablecoin implementation is listed in [Feature Status](#feature-status)
- [ ] Broader production fiat payout partner integrations and operational coverage — track current anchor settlement support in [SEP-6 / SEP-24 integration documentation](docs/sep6-sep24-anchor-integration.md)

## Contributing

Contributions are welcome!  
Open an issue or submit a PR to help build Fluxapay.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full guide: local setup, build and test commands, branch naming, commit format, and PR requirements.

**Before making breaking changes**, please review our [Breaking Change Policy](docs/BREAKING_CHANGES.md) to understand deprecation timelines, versioning strategy, and communication requirements.

### Local Development Setup

1. **Environment Variables**: Copy `.env.example` to `.env` and populate with your testnet credentials (do not commit `.env`):
   ```bash
   cp .env.example .env
   # Edit .env with your credentials
   ```

2. **Install dependencies**:
   ```bash
   npm install
   ```

3. **Run the backend**:
   ```bash
   npm run dev
   ```

4. **Explore the API**: Open `http://localhost:3000/api-docs` for the interactive API reference.
## Security

Please refer to our [Security Policy](SECURITY.md) for information on reporting vulnerabilities and our current audit status.

## Refunds

FluxaPay supports both full and partial refunds on confirmed USDC payments via the `RefundManager` contract.

### How Refunds Work

1. A merchant (or authorized requester) calls `create_refund` with the `payment_id`, the refund amount, and a reason.
2. The refund is created in `Pending` status and added to the payment's refund list.
3. A settlement operator calls `process_refund` to execute the on-chain USDC transfer back to the requester (minus a 1% processing fee).
4. The refund status transitions to `Completed`.

**Constraints:**
- The sum of all non-rejected refunds for a payment cannot exceed the original payment amount (`RefundExceedsPayment` error #16).
- Multiple partial refunds are supported — each is tracked independently in the `PaymentRefunds` list.
- Only `Confirmed` payments can be refunded.
- Rejected refunds do not count toward the total, allowing replacement refunds.

### Creating a Refund (Soroban CLI)

```bash
stellar contract invoke \
  --id <REFUND_MANAGER_CONTRACT_ID> \
  --source <REQUESTER_SECRET_KEY> \
  --network testnet \
  -- create_refund \
  --payment_id "payment_abc123" \
  --refund_amount 500000000 \
  --reason "Customer requested return" \
  --requester <REQUESTER_ADDRESS>
```

### Processing a Refund (Soroban CLI — settlement operator)

```bash
stellar contract invoke \
  --id <REFUND_MANAGER_CONTRACT_ID> \
  --source <OPERATOR_SECRET_KEY> \
  --network testnet \
  -- process_refund \
  --operator <OPERATOR_ADDRESS> \
  --refund_id "refund_1"
```

### Partial Refund Example (Rust SDK)

```rust
// Register the payment first (done automatically when a payment is confirmed)
client.register_payment(&payment_id, &merchant_id, &1_000_000_000i128, &usdc_symbol);

// Issue three partial refunds totalling the full payment amount
let r1 = client.create_refund(&payment_id, &300_000_000i128, &reason, &requester);
let r2 = client.create_refund(&payment_id, &400_000_000i128, &reason, &requester);
let r3 = client.create_refund(&payment_id, &300_000_000i128, &reason, &requester);

// Process each refund (operator role required)
client.process_refund(&operator, &r1);
client.process_refund(&operator, &r2);
client.process_refund(&operator, &r3);
```

### Querying Refunds

```bash
# Get a single refund by ID
stellar contract invoke --id <CONTRACT_ID> --network testnet \
  -- get_refund --refund_id "refund_1"

# Get all refunds for a payment
stellar contract invoke --id <CONTRACT_ID> --network testnet \
  -- get_payment_refunds --payment_id "payment_abc123"
```

### Refund Webhooks

FluxaPay emits the following on-chain events for refund lifecycle tracking:

| Event | Trigger |
|---|---|
| `REFUND/CREATED` | A new refund request is submitted |
| `REFUND/COMPLETED` | Refund is processed and USDC transferred |
| `REFUND/REJECTED` | Operator rejects the refund request |
| `REFUND/CANCELLED` | Requester or admin cancels a pending refund |

## Architecture

For a detailed understanding of the contract structure, cross-contract interactions, role model, payment lifecycle, and the storage ownership map, see [docs/architecture.md](docs/architecture.md).

## Architecture Decision Records

- [ADR-0001: Access Control Split](docs/ADR-0001-access-control-split.md)
- [ADR-0002: Payment Stream Design](docs/ADR-0002-payment-stream-design.md)
- [ADR-0003: KYC Tier System](docs/ADR-0003-kyc-tier-system.md)
- [ADR-0004: Multi-Sig Admin Governance](docs/ADR-0004-multisig-admin-governance.md)
- [ADR-0005: DEX Simulation-to-Real (Soroswap) Migration](docs/ADR-0005-dex-simulation-to-real-migration.md)
- [ADR-0006: Module Boundaries for `lib.rs`](docs/ADR-0006-module-boundaries-lib-rs.md)

## Event Topics

The on-chain event topic naming convention and indexer-compatible migration plan are documented in [docs/events.md](docs/events.md).

## Error Codes

For a unified reference of every contract error code (`PaymentProcessor`, `RefundManager`, `AccessControl`, `Stream`, `FXOracle`, `MerchantRegistry`, `MerchantAuth`, `DexRouter`, `AccountAbstraction`) with common causes and remediation steps, see [docs/error-codes.md](docs/error-codes.md).

## FAQ

Common questions from merchants and developers: [docs/faq.md](docs/faq.md)

## Scripts

Operational scripts for deployment, SDK generation, and CI: [scripts/README.md](scripts/README.md)

## Telegram link

<https://t.me/+m23gN14007w0ZmQ0>

## Handsoff notes

<!-- handsoff-issue-830 -->
- #830: feat: add payment overpayment policy — configurable accept / reject / partial-accept for overpaid amounts
<!-- handsoff-issue-824 -->
- #824: docs: document the full payment lifecycle state diagram with Mermaid chart in architecture.md
<!-- handsoff-issue-794 -->
- #794: feat: add get_payment_summary view — single call returning payment + all refunds + stream info
<!-- handsoff-issue-791 -->
- #791: feat: on-chain merchant score decay — reduce score over time if no new payments are confirmed
<!-- handsoff-issue-805 -->
- #805: bug: merchant_registry_test.rs tests share a single Soroban test environment, causing test order dependency
<!-- handsoff-issue-826 -->
- #826: bug: refund_manager.rs process_refund deducts 1% fee from the refund amount but does not update the treasury balance atomically

<!-- handsoff-issue-989 -->
- #989: test: add Playwright end-to-end tests for payment link checkout flow
<!-- handsoff-issue-996 -->
- #996: feat: add dashboard 'Copy Payment Link' button directly to payments table row
<!-- handsoff-issue-973 -->
- #973: feat: implement Soroban smart contract event listener for on-chain escrow releases in streams
<!-- handsoff-issue-980 -->
- #980: feat: add input validation for payment amount field on checkout page
<!-- handsoff-issue-969 -->
- #969: feat: add date range and currency filters to dashboard transactions table

<!-- handsoff-issue-1140 -->
- #1140: tech-debt: migrate env.events().publish calls to #[contractevent] structs

<!-- handsoff-issue-1141 -->
- #1141: refactor: remove shadowed refund helper duplicates and #[allow(dead_code)]
<!-- handsoff-issue-1131 -->
- #1131: test: wire htlc_test.rs into the test build or delete it

<!-- handsoff-issue-1134 -->
- #1134: test: wire treasury_multisig_test.rs into the test build

<!-- handsoff-issue-1353 -->
- #1353: test: add meta_transaction nonce reuse rejection test
<!-- handsoff-issue-1347 -->
- #1347: feat: add get_dispute_summary view — single call returning dispute, payment, and refund info
<!-- handsoff-issue-1317 -->
- #1317: fix: auth_test.rs, integration_test.rs, and merchant_registry_test.rs pass 5 args to register_merchant which now takes 6

<!-- handsoff-issue-1318 -->
- #1318: fix: payment_link_test.rs passes 8 args to create_link which now takes 9

<!-- handsoff-issue-1319 -->
- #1319: fix: test.rs calls create_stream/get_stream/batch_withdraw_to with outdated signatures
<!-- handsoff-issue-1350 -->
- #1350: test: add FX oracle rate deviation boundary tests — limit enforcement and warning event emission
<!-- handsoff-issue-1339 -->
- #1339: bug: settlement_test.rs uses hardcoded absolute timestamps — tests are fragile to env initialization changes
<!-- handsoff-issue-1326 -->
- #1326: security: settle_dispute_collaboratively does not validate buyer/merchant pubkeys against stored identities
<!-- handsoff-issue-1334 -->
- #1334: bug: payment_state_machine allows backward state transition Confirmed → Pending — double-settlement risk
<!-- handsoff-issue-1321 -->
- #1321: fix: test.rs defines test_create_payment_idempotency_retry_returns_same_payment twice
<!-- handsoff-issue-1312 -->
- #1312: [Bug Bounty][High] settle_dispute_collaboratively accepts any caller-supplied Ed25519 keys — merchant consent bypass, forced refund
<!-- handsoff-issue-1314 -->
- #1314: fix: subscription.rs uses Ok() instead of Ok(()) in multiple return sites

<!-- handsoff-issue-1315 -->
- #1315: fix: subscription.rs uses undefined symbol GRACE_CANCHL in event publish

<!-- handsoff-issue-1316 -->
- #1316: fix: subscription.rs MIN_DUNNING_BACKOFF_SECS uses a comma as a thousands separator instead of underscore
