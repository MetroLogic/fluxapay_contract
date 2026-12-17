use proptest::prelude::*;

use crate::types::{ContractError, PaymentRequest};
use crate::{create_payment, KYC_TIER_CAPS};

proptest! {
    #[test]
    fn prop_create_payment_amount_boundaries(
        amount in any::<i128>(),
        tier in 0usize..KYC_TIER_CAPS.len(),
    ) {
        let cap = KYC_TIER_CAPS[tier];
        let request = PaymentRequest {
            amount,
            kyc_tier: tier as u32,
            ..Default::default()
        };

        let result = create_payment(request);

        if amount <= 0 {
            prop_assert_eq!(result, Err(ContractError::InvalidAmount));
        } else if amount > cap {
            prop_assert_eq!(result, Err(ContractError::VolumeLimitExceeded));
        } else {
            prop_assert!(result.is_ok());
        }
    }

    #[test]
    fn prop_create_payment_zero_and_negative(amount in i128::MIN..=0) {
        let request = PaymentRequest {
            amount,
            kyc_tier: 0,
            ..Default::default()
        };

        prop_assert_eq!(create_payment(request), Err(ContractError::InvalidAmount));
    }

    #[test]
    fn prop_create_payment_i128_max(kyc_tier in 0u32..KYC_TIER_CAPS.len() as u32) {
        let request = PaymentRequest {
            amount: i128::MAX,
            kyc_tier,
            ..Default::default()
        };

        prop_assert_eq!(
            create_payment(request),
            Err(ContractError::VolumeLimitExceeded)
        );
    }
}
