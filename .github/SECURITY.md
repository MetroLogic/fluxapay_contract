# Security Policy

## Supported Versions

FluxaPay is in active pre-mainnet development. All contract code on the `main` branch is considered the current supported version. There are no legacy versions in production at this time.

| Version / Branch | Supported |
| ---------------- | --------- |
| `main` (latest)  | ✅ Yes    |
| Older tags / branches | ❌ No — please test against `main` |

## Reporting a Vulnerability

**Please do not open a public GitHub issue for security vulnerabilities.**

Use the following private reporting channel:

- **GitHub Private Vulnerability Reporting:** If the **"Report a vulnerability"** button is available on the [Security tab](../../security/advisories/new) of this repository, use it to open a private GitHub Security Advisory visible only to you and the maintainers. If the button is not shown, private vulnerability reporting has not yet been enabled by the maintainers — in that case, please contact the maintainers directly (e.g. via a private message to a maintainer listed on the repository) to request a private channel before sharing any details.

> **Note:** The previously listed email address `security@fluxapay.com` is **no longer valid** (the domain does not accept mail). Please do not use it.
Use GitHub Private Vulnerability Reporting as the primary private channel:

- **GitHub Private Vulnerability Reporting:** Click **"Report a vulnerability"** on the [Security tab](../../security/advisories/new) of this repository. This opens a private GitHub Security Advisory visible only to you and the maintainers.

> Note: The previous `security@fluxapay.com` email address is no longer a working reporting channel. Please use GitHub Private Vulnerability Reporting instead.

Include in your report:
- Affected contract(s) and function(s)
- Steps to reproduce / proof-of-concept
- Your severity assessment (Critical / High / Medium / Low)
- Any suggested fix

## Response Timeline

| Stage | SLA |
| ----- | --- |
| Acknowledgment | **24 hours** |
| Triage & severity classification | **72 hours** |
| Fix commitment (Critical / High) | **7 days** |
| Fix commitment (Medium / Low) | **30 days** |
| Public disclosure | **≤ 30 days after patch** |

## Full Policy

For the complete disclosure policy, bug bounty details, CVE process, in-scope / out-of-scope contracts, and audit status, see [SECURITY.md](../SECURITY.md) in the repository root.
