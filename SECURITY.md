# Security Policy

FluxaPay takes the security of our Soroban smart contracts and user funds (USDC) extremely seriously. This document is the authoritative reference for our vulnerability disclosure policy, CVE assignment process, bug bounty scope, audit status, and contact details.

> [!IMPORTANT]
> This project is in **active development** and has not yet completed an external security audit. Do not deploy to mainnet until the external audit is complete. See [Audit Status](#-audit-status) below.

## Threat Model

See the [FluxaPay threat model](docs/threat-model.md) for assets at risk, attack
surfaces, implemented mitigations, and residual risks. This document is not an
independent audit and should be reviewed alongside the current contract source.

---

## 📬 Reporting a Vulnerability

**Do not open a public GitHub issue for security vulnerabilities.**

Report security issues privately via GitHub's **Private Vulnerability Reporting** flow:

| Channel | Details |
| ------- | ------- |
| **GitHub Private Advisory** | [Submit via GitHub Security Advisories](../../security/advisories/new) (preferred when enabled) |
| **Email** | security@fluxapay.com |

If neither private channel is available (for example, email delivery fails or private advisories are disabled), open a public issue with **no technical details** requesting a private disclosure contact, and a maintainer will provide an alternative channel.
| **GitHub Private Vulnerability Reporting (preferred)** | Open the repository **Security** tab → **Report a vulnerability**, or use [Submit via GitHub Security Advisories](../../security/advisories/new) |

> [!NOTE]
> The previous `security@fluxapay.com` email address is **no longer valid** — the domain has a null MX record and does not accept mail. Please do not send reports to that address. GitHub Private Vulnerability Reporting is the only supported private disclosure channel.

If the "Report a vulnerability" button is not visible on the Security tab, private vulnerability reporting has not yet been enabled for the repository; in that case, please open a public issue **without any vulnerability details** asking maintainers to enable it, and submit the full report privately once the channel is available.
| **GitHub Private Vulnerability Reporting** | [Report a vulnerability privately](../../security/advisories/new) — preferred channel |
| **GitHub Security Advisories** | [Submit via GitHub Security Advisories](../../security/advisories/new) |

> [!NOTE]
> GitHub Private Vulnerability Reporting must be enabled for this repository (Settings → Code security → Private vulnerability reporting). If the link above is unavailable, please open a minimal, non-sensitive issue asking maintainers to enable it — do **not** include vulnerability details in that issue.

To help us triage quickly, please include:

- A clear description of the vulnerability and its impact.
- The affected contract(s) and function(s) (see [In-Scope](#-in-scope) below).
- Step-by-step reproduction instructions or a proof-of-concept.
- Your assessment of severity (Critical / High / Medium / Low).
- Any suggested mitigations or patches you have already identified.

We do **not** require a PGP-encrypted submission; GitHub Security Advisories provide a private, encrypted channel for your report.
We do **not** require a PGP-encrypted submission. If you prefer to encrypt your report, please indicate this in your private GitHub advisory and we will coordinate a key exchange through that private channel.

---

## ⏱️ Disclosure Timeline

We follow a structured, time-boxed process from receipt to public disclosure.

| Stage | SLA | Description |
| ----- | --- | ----------- |
| **Acknowledgment** | 24 hours | We confirm receipt of your report and assign a triage owner. |
| **Triage** | 72 hours | We reproduce and classify severity (Critical / High / Medium / Low). |
| **Fix commitment — Critical / High** | 7 days | We commit to a patch or mitigation plan with an estimated release date. |
| **Fix commitment — Medium / Low** | 30 days | We commit to a patch schedule. |
| **Patch release** | Varies | Critical: target ≤ 7 days from triage. High: ≤ 14 days. Medium/Low: next scheduled release. |
| **Full public disclosure** | 30 days after patch | We publish a post-mortem or advisory. May be accelerated by mutual agreement with the reporter. |

If we need more time than the above (e.g. coordinated third-party disclosure), we will communicate an updated timeline with the reporter before the deadline lapses. We will never unilaterally delay disclosure beyond **90 days** from initial receipt without the reporter's explicit agreement.

---

## 🆔 CVE Assignment Process

We work with CVE Numbering Authorities (CNAs) and MITRE to assign CVE IDs for publicly disclosed vulnerabilities that meet the bar for a CVE.

1. Once a patch is ready and tested, we request a CVE ID from [MITRE](https://cveform.mitre.org/) or via GitHub's CNA program.
2. The CVE is kept **reserved/private** until the patch is released.
3. On public disclosure day (≤ 30 days post-patch), we publish the full advisory including the CVE ID, affected versions, patched versions, CVSS score, and mitigation steps.
4. We reference the CVE from the GitHub Security Advisory and from the relevant entry in `CHANGELOG.md`.

Reporters who wish to be credited in the CVE advisory should indicate this in their report. Credit is given by name or handle at the reporter's preference.

---

## 🎯 Bug Bounty Program

A formal public bug bounty program is **planned for launch after the external audit completes** (see issue #381). Until then, we offer **discretionary rewards** for high-impact, responsibly disclosed vulnerabilities.

### Reward Tiers (Pre-Launch Discretionary)

| Severity | Criteria | Indicative Reward |
| -------- | -------- | ----------------- |
| **Critical** | Funds at risk (direct loss of USDC, unauthorized minting/burning, privilege escalation to admin) | Up to $10,000 USDC |
| **High** | Significant disruption (DoS of core payment flows, unauthorized role grant, oracle manipulation) | Up to $2,500 USDC |
| **Medium** | Limited impact, partial bypass of controls | Up to $500 USDC |
| **Low / Info** | Best-effort, no guarantee | N/A |

Rewards are at our sole discretion until the formal program launches. Duplicate reports, reports of known issues, and out-of-scope reports are ineligible.

---

## ✅ In-Scope

The following Soroban contracts and shared modules are fully in scope for security research:

### Deployable Contracts

| Contract | Source File | Key Responsibilities |
| -------- | ----------- | -------------------- |
| **PaymentProcessor** | `fluxapay/src/lib.rs` | Payment creation & settlement, fee splits, dispute lifecycle, subscriptions, streaming payments, cross-contract orchestration |
| **RefundManager** | `fluxapay/src/lib.rs` | Refund lifecycle, cooldown enforcement, collaborative settlement, DEX-routed refunds |
| **FXOracle** | `fluxapay/src/fx_oracle.rs` | Exchange rate storage, staleness checks, oracle role management |
| **MerchantRegistry** | `fluxapay/src/merchant_registry.rs` | Merchant registration, KYC tiers, volume caps, tier auto-upgrades |
| **PaymentLinkManager** | `fluxapay/src/payment_link.rs` | Payment link creation, usage tracking, multi-currency fiat config |
| **GasEstimator** | `fluxapay/src/gas_estimator.rs` | On-chain operation cost estimation |

### Shared Modules (compiled into the above)

| Module | Source File |
| ------ | ----------- |
| **AccessControl** | `fluxapay/src/access_control.rs` |
| **MerchantAuth** | `fluxapay/src/merchant_auth.rs` |
| **DexRouter** | `fluxapay/src/dex_router.rs` |
| **AccountAbstraction** | `fluxapay/src/account_abstraction.rs` |
| **PaymentStreaming** | `fluxapay/src/stream.rs` |
| **Utils** | `fluxapay/src/utils.rs` |

### High-Priority Attack Surfaces

- Unauthorized fund transfers (USDC theft, over-refund, fee bypass)
- Privilege escalation (unauthorized admin / role grant)
- Reentrancy or cross-contract call ordering bugs
- Oracle price manipulation or staleness bypass
- Idempotency key collision / duplicate payment
- Rate limit bypass or DoS of core payment flows
- Multi-sig proposal threshold bypass
- KYC tier cap bypass enabling volume over-limit

## Governance and Admin Controls

FluxaPay includes an on-chain multisig governance flow to require multiple approvals before high-risk administrative actions are executed. The design and rationale are documented in [docs/ADR-0004-multisig-admin-governance.md](docs/ADR-0004-multisig-admin-governance.md).

The policy is intentionally scoped to the `AdminAction` proposal set in the `AccessControl` module: fee-rate changes, treasury-related risk configuration, dispute bond and tier-cap adjustments, and protected role-management actions all require the configured signer threshold to be met before execution. The same document also explains the nonce-based replay protection and the 48-hour expiry window for unexecuted proposals.

---

## ❌ Out of Scope

The following are **not eligible** for rewards or coordinated disclosure:

- Stellar / Soroban platform vulnerabilities (report to Stellar Devel

/* … truncated 674 chars — edit only what you need near the top … */
- Stellar / Soroban platform vulnerabilities (report to Stellar Development Foundation)
- Front-end web applications, dashboards, or off-chain APIs
- TypeScript SDK (`sdk/`) — unless the issue causes an on-chain security impact
- Off-chain indexer (`indexer/`)
- Third-party DEX protocol internals (only the DexRouter interface to them is in scope)
- Infrastructure, CI/CD scripts, and deployment automation (except where they affect on-chain security assumptions)
- Economic / game-theoretic analysis of fee parameters (unless directly exploitable on-chain)
- Issues already listed in a public GitHub issue or known limitation in documentation
- Vulnerabilities requiring physical access to a developer's machine
- Social engineering attacks



/* … truncated 5308 chars — edit only what you need near the top … */
