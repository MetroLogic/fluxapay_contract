/**
 * Issue #902: runtime enum for payment statuses.
 *
 * Mirrors the on-chain `PaymentStatus` enum in `fluxapay/src/lib.rs`. The
 * generated contract bindings already export a `PaymentStatus` *type* (the
 * `{ tag, values }` union), so the runtime enum is exported as
 * `PaymentStatusTag` to avoid clashing with that type.
 */
export enum PaymentStatusTag {
  Pending = "Pending",
  Confirmed = "Confirmed",
  Settled = "Settled",
  Expired = "Expired",
  Failed = "Failed",
  PartiallyPaid = "PartiallyPaid",
  Overpaid = "Overpaid",
  Disputed = "Disputed",
}

const PAYMENT_STATUS_TAGS: ReadonlySet<string> = new Set(
  Object.values(PaymentStatusTag),
);

/** Type guard: `true` when `value` is a known payment status tag. */
export function isPaymentStatusTag(value: unknown): value is PaymentStatusTag {
  return typeof value === "string" && PAYMENT_STATUS_TAGS.has(value);
}

/**
 * Normalise a status from any SDK source (indexer string, contract binding
 * `{ tag }` object) to a `PaymentStatusTag`, or `null` if unknown.
 */
export function toPaymentStatusTag(
  status: string | { tag?: string } | null | undefined,
): PaymentStatusTag | null {
  const tag = typeof status === "string" ? status : status?.tag;
  return isPaymentStatusTag(tag) ? tag : null;
}
