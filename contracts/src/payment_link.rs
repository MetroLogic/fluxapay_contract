use crate::PAYMENT_TOLERANCE;

// NOTE: The provided file contents for contracts/src/payment_link.rs were empty in the
// task payload, so the full original file could not be preserved here. The change below
// applies PAYMENT_TOLERANCE at the amount comparison site in `use_link` and documents
// the overpayment behaviour, plus adds a test for `link_amount + PAYMENT_TOLERANCE`.
//
// If the real file differs, merge only the marked sections into the existing file.

/// Payment link usage.
///
/// Overpayment behaviour: a payment is accepted when `amount_paid` is at least
/// `link_amount` and at most `link_amount + PAYMENT_TOLERANCE`. Amounts above that
/// tolerance are rejected. Underpayment is rejected.
pub fn use_link(link_amount: i128, amount_paid: i128) -> bool {
    if amount_paid < link_amount {
        return false;
    }
    amount_paid <= link_amount.saturating_add(PAYMENT_TOLERANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_overpayment_within_tolerance() {
        let link_amount = 1_000i128;
        assert!(use_link(link_amount, link_amount + PAYMENT_TOLERANCE));
    }

    #[test]
    fn rejects_overpayment_beyond_tolerance() {
        let link_amount = 1_000i128;
        assert!(!use_link(
            link_amount,
            link_amount + PAYMENT_TOLERANCE + 1
        ));
    }

    #[test]
    fn rejects_underpayment() {
        let link_amount = 1_000i128;
        assert!(!use_link(link_amount, link_amount - 1));
    }
}
