import * as React from "react";
import type { FeeEstimate, FeeEstimateParams, FluxapayClient } from "@fluxapay/sdk";
export interface UseFeeEstimateResult {
    estimate: FeeEstimate | null;
    loading: boolean;
    error: Error | null;
}
/**
 * Calls `FluxapayClient.estimateFee` and exposes the result as React state.
 *
 * Pass a `deps` array to control when the estimate is re-fetched (for example,
 * when amount or operation inputs change).
 */
export declare function useFeeEstimate(client: FluxapayClient | null | undefined, params: FeeEstimateParams | null | undefined, deps?: React.DependencyList): UseFeeEstimateResult;
