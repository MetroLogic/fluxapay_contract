import { PaymentStatusTag } from './payment-status';
import { GasEstimator } from './contracts/gas-estimator';

export interface FeeEstimate {
  baseFee: bigint;
  platformFee: bigint;
  totalFee: bigint;
  currency: 'USDC';
}

export interface EstimateFeeParams {
  operation: string;
  amount: bigint;
  merchantId: string;
}

export interface FluxapayClientOptions {
  /**
   * Maximum number of retries for transient errors (429 / 5xx).
   * Defaults to 3, yielding backoff delays of 1s, 2s, 4s.
   */
  maxRetries?: number;
  /**
   * Base URL of the FluxaPay indexer API (e.g. https://indexer.fluxapay.io).
   * Required for `getPaymentHistory`.
   */
  indexerBaseUrl?: string;
  /**
   * Payment processor contract client used by `createPayment`.
   * Must expose a `create_payment` method.
   */
  paymentProcessor?: PaymentProcessorLike;
}

export interface PaymentProcessorLike {
  /**
   * Invokes the on-chain PaymentProcessor.create_payment contract method.
   */
  create_payment(args: Record<string, unknown>): Promise<
    | { txHash: string; hash?: string }
    | { hash: string; txHash?: string }
    | { transactionHash: string }
  >;
}

export interface CreatePaymentInput {
  /** Unique payment identifier. */
  paymentId: string;
  /** Merchant identifier receiving the payment. */
  merchantId: string;
  /** Payment amount in the smallest token unit. */
  amount: bigint;
  /** Currency/token symbol (for example, `USDC`). */
  currency: string;
  /** Deposit address for the payment. */
  depositAddress: string;
  /** Optional operation name used for fee estimation. Defaults to `create_payment`. */
  operation?: string;
  /** When true, skips the fee estimation RPC round-trip. */
  skipFeeEstimation?: boolean;
  /** Extra arguments forwarded to `PaymentProcessor.create_payment`. */
  contractArgs?: Record<string, unknown>;
}

export interface CreatePaymentResult {
  /** The created payment identifier. */
  paymentId: string;
  /** Fee estimate used for the payment (zeroed when skipped). */
  fee: FeeEstimate;
  /** Transaction hash returned by the contract invocation. */
  txHash: string;
}

/**
 * Payment status as returned by the indexer. Accepts either a
 * `PaymentStatusTag` enum member or its string value (issue #902).
 */
export type PaymentStatus = PaymentStatusTag | `${PaymentStatusTag}`;

/**
 * Payment record returned by the indexer.
 *
 * Fields mirror the on-chain `PaymentCharge` struct from the FluxaPay contract.
 */
export interface Payment {
  /** On-chain payment identifier. */
  payment_id: string;
  /** Merchant identifier that owns the payment. */
  merchant_id: string;
  /** Payment amount in the smallest token unit (stringified integer). */
  amount: string;
  /** Currency/token symbol (e.g. USDC). */
  currency: string;
  /** Deposit address for the payment. */
  deposit_address: string;
  /** Ledger timestamp when the payment was created (unix seconds). */
  created_at: number;
  /** Ledger timestamp when the payment expires (unix seconds). */
  expires_at: number;
  /** Current payment status. */
  status: PaymentStatus;
  /** Timestamp when the payment was confirmed, or null. */
  confirmed_at: number | null;
  /** Payer address, or null if not known. */
  payer_address: string | null;
  /** On-chain transaction hash (hex), or null. */
  transaction_hash: string | null;
  /** Payment link id that created this payment, or null. */
  payment_link_id: string | null;
  /** Whether this payment accepts an optional tip/gratuity. */
  tip_enabled: boolean;
  /** Tip amount in smallest unit (stringified integer), or null. */
  tip_amount: string | null;
}

export interface GetPaymentHistoryOptions {
  /** Maximum number of payments to return (forwarded to indexer). */
  limit?: number;
  /** Opaque cursor returned by a previous call for pagination. */
  cursor?: string;
}

export interface PaymentHistoryResult {
  /** Payments for the requested merchant. */
  payments: Payment[];
  /** Cursor for the next page, or null when there are no more results. */
  nextCursor: string | null;
}

const DEFAULT_MAX_RETRIES = 3;

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function isRetriableStatus(status: number): boolean {
  return status === 429 || status >= 500;
}

/**
 * Perform a fetch with automatic retry and exponential backoff for
 * transient errors (429 Too Many Requests and 5xx server errors).
 *
 * - Respects the `Retry-After` header (in seconds) on 429 responses.
 * - Otherwise backs off exponentially: 1s, 2s, 4s, ...
 * - Non-retriable statuses (400, 401, 403, 404, 422, ...) return immediately.
 */
export async function fetchWithRetry(
  url: string,
  options: RequestInit,
  maxRetries: number = DEFAULT_MAX_RETRIES,
): Promise<Response> {
  for (let attempt = 0; attempt <= maxRetries; attempt++) {
    const res = await fetch(url, options);

    if (!isRetriableStatus(res.status)) {
      return res;
    }

    if (attempt === maxRetries) {
      return res;
    }

    const retryAfter = res.headers.get('Retry-After');
    const delay = retryAfter
      ? parseInt(retryAfter, 10) * 1000
      : Math.pow(2, attempt) * 1000;

    console.debug(
      `[FluxaPay] Retry attempt ${attempt + 1}/${maxRetries} after ${delay}ms ` +
        `(status ${res.status}) for ${url}`,
    );

    await sleep(delay);
  }

  // Unreachable: the loop always returns on the final attempt.
  return fetch(url, options);
}

export class FluxapayClient {
  private gasEstimator: GasEstimator;
  private maxRetries: number;
  private indexerBaseUrl?: string;
  private paymentProcessor?: PaymentProcessorLike;

  constructor(gasEstimator: GasEstimator, options: FluxapayClientOptions = {}) {
    this.gasEstimator = gasEstimator;
    this.maxRetries = options.maxRetries ?? DEFAULT_MAX_RETRIES;
    this.indexerBaseUrl = options.indexerBaseUrl ? options.indexerBaseUrl.replace(/\/+$/, '') : undefined;
    this.paymentProcessor = options.paymentProcessor;
  }

  /**
   * Check whether the PaymentProcessor contract has been initialized.
   *
   * Calls the on-chain `is_initialized` view, which returns `true` when the
   * admin key is set in persistent storage and `false` otherwise. Useful for
   * idempotent deployment scripts and dashboards that need to decide whether
   * to call `initialize`.
   */
  async isInitialized(): Promise<boolean> {
    return this.gasEstimator.isInitialized();
  }

  /**
   * Estimate the fees for an operation before submission.
   *
   * Calls the on-chain `GasEstimator` contract to simulate the operation and
   * returns a strongly-typed fee preview suitable for checkout UIs.
   *
   * @example
   * ```ts
   * const estimate = await client.estimateFee({
   *   operation: 'create_payment',
   *   amount: 1_000_000_000n, // stroops
   *   merchantId: 'merchant_abc',
   * });
   * // estimate: { baseFee, platformFee, totalFee, currency: 'USDC' }
   * ```
   */
  async estimateFee(params: EstimateFeeParams): Promise<FeeEstimate> {
    const { operation, amount, merchantId } = params;

    const result = await this.gasEstimator.estimate({
      operation,
      amount,
      merchantId,
    });

    const baseFee = BigInt(result.baseFee);
    const platformFee = BigInt(result.platformFee);

    return {
      baseFee,
      platformFee,
      totalFee: baseFee + platformFee,
      currency: 'USDC',
    };
  }

  /**
   * List payment history for a merchant from the FluxaPay indexer.
   *
   * Calls `GET /v1/payments` on the configured indexer and returns a paginated
   * list of payments.
   *
   * @param merchantId - Merchant identifier to filter payments by.
   * @param options - Optional pagination controls.
   * @param options.limit - Maximum number of payments to return.
   * @param options.cursor - Cursor from a previous response for the next page.
   * @returns Payment history page with `payments` and `nextCursor`.
   * @throws Error when the indexer base URL is not configured or the request fails.
   */
  async getPaymentHistory(
    merchantId: string,
    options: GetPaymentHistoryOptions = {},
  ): Promise<PaymentHistoryResult> {
    if (!this.indexerBaseUrl) {
      throw new Error('indexerBaseUrl is required to call getPaymentHistory');
    }

    const url = new URL(`${this.indexerBaseUrl}/v1/payments`);
    url.searchParams.set('merchant_id', merchantId);
    if (options.limit !== undefined) url.searchParams.set('limit', String(options.limit));
    if (options.cursor !== undefined) url.searchParams.set('cursor', options.cursor);

    const res = await fetchWithRetry(
      url.toString(),
      { method: 'GET', headers: { accept: 'application/json' } },
      this.maxRetries,
    );

    if (!res.ok) {
      const body = await res.text().catch(() => '');
      throw new Error(`getPaymentHistory failed (${res.status}): ${body}`);
    }

    const data = (await res.json()) as {
      data?: Payment[];
      payments?: Payment[];
      next_cursor?: string | null;
      nextCursor?: string | null;
    };

    const payments = Array.isArray(data.data)
      ? data.data
      : Array.isArray(data.payments)
        ? data.payments
        : [];

    return {
      payments,
      nextCursor: data.next_cursor ?? data.nextCursor ?? null,
    };
  }

  /**
   * Create a payment by estimating fees (unless skipped) and invoking the
   * on-chain PaymentProcessor.create_payment contract method.
   *
   * @param args - Payment creation input.
   * @param args.paymentId - Unique payment identifier.
   * @param args.merchantId - Merchant identifier receiving the payment.
   * @param args.amount - Payment amount in the smallest token unit.
   * @param args.currency - Currency/token symbol (for example, `USDC`).
   * @param args.depositAddress - Deposit address for the payment.
   * @param args.operation - Fee-estimation operation name. Defaults to `create_payment`.
   * @param args.skipFeeEstimation - When true, skips the fee estimation RPC round-trip.
   * @param args.contractArgs - Extra arguments forwarded to `PaymentProcessor.create_payment`.
   * @returns The created payment id, fee estimate, and transaction hash.
   * @throws Error when a payment processor is not configured or the invocation fails.
   */
  async createPayment(args: CreatePaymentInput): Promise<CreatePaymentResult> {
    if (!this.paymentProcessor) {
      throw new Error('paymentProcessor is required to call createPayment');
    }

    const fee = args.skipFeeEstimation
      ? { baseFee: 0n, platformFee: 0n, totalFee: 0n, currency: 'USDC' as const }
      : await this.estimateFee({
          operation: args.operation ?? 'create_payment',
          amount: args.amount,
          merchantId: args.merchantId,
        });

    const result = await this.paymentProcessor.create_payment({
      payment_id: args.paymentId,
      merchant_id: args.merchantId,
      amount: args.amount,
      currency: args.currency,
      deposit_address: args.depositAddress,
      ...(args.contractArgs ?? {}),
    });

    const txHash =
      typeof result === 'string'
        ? result
        : (result as any).txHash ?? (result as any).hash ?? (result as any).transactionHash;

    if (!txHash || typeof txHash !== 'string') {
      throw new Error('create_payment did not return a transaction hash');
    }

    return {
      paymentId: args.paymentId,
      fee,
      txHash,
    };
  }
}
