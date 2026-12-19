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
export function useFeeEstimate(
  client: FluxapayClient | null | undefined,
  params: FeeEstimateParams | null | undefined,
  deps: React.DependencyList = [],
): UseFeeEstimateResult {
  const [estimate, setEstimate] = React.useState<FeeEstimate | null>(null);
  const [loading, setLoading] = React.useState<boolean>(!!client && !!params);
  const [error, setError] = React.useState<Error | null>(null);

  React.useEffect(() => {
    if (!client || !params) {
      setEstimate(null);
      setError(null);
      setLoading(false);
      return;
    }

    let cancelled = false;
    setLoading(true);
    setError(null);

    client
      .estimateFee(params)
      .then((result) => {
        if (cancelled) return;
        setEstimate(result);
        setLoading(false);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof Error ? err : new Error(String(err)));
        setEstimate(null);
        setLoading(false);
      });

    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client, params?.operation, params?.amount, params?.merchantId, ...deps]);

  return { estimate, loading, error };
}
