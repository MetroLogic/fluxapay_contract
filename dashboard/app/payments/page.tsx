"use client";

/**
 * Issue #1382: payments list page.
 *
 * Fetches the merchant's payment history from GET /payments with the stored
 * SEP-10 JWT, renders it in a responsive table, and supports status filters
 * (All / Pending / Confirmed / Settled / Expired) via the ?status= query
 * parameter. Loading, error, and empty states are all handled.
 *
 * Issue #1385: data fetching goes through authorizedFetch(), which silently
 * refreshes the JWT before expiry and redirects to
 * "/?reason=session_expired" when the session can no longer be saved.
 */

import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { authorizedFetch, getApiBaseUrl } from "@/lib/jwt-refresh";

// ------------------------------------------------------------------ types

interface PaymentRow {
  payment_id: string;
  id?: string;
  amount_usdc?: string;
  amount?: string;
  currency?: string | null;
  status: string;
  created_at: string | null;
}

type StatusFilter = "all" | "pending" | "confirmed" | "settled" | "expired";

const STATUS_FILTERS: Array<{ label: string; value: StatusFilter }> = [
  { label: "All", value: "all" },
  { label: "Pending", value: "pending" },
  { label: "Confirmed", value: "confirmed" },
  { label: "Settled", value: "settled" },
  { label: "Expired", value: "expired" },
];

const STATUS_STYLES: Record<string, string> = {
  pending: "bg-yellow-100 text-yellow-800 dark:bg-yellow-900/40 dark:text-yellow-200",
  confirmed: "bg-green-100 text-green-800 dark:bg-green-900/40 dark:text-green-200",
  settled: "bg-sky-100 text-sky-800 dark:bg-sky-900/40 dark:text-sky-200",
  expired: "bg-gray-100 text-gray-500 dark:bg-gray-800 dark:text-gray-400",
};

// ------------------------------------------------------------------ helpers

function formatAmount(row: PaymentRow): string {
  const raw = row.amount_usdc ?? row.amount;
  if (!raw) return "—";
  try {
    // Amounts may arrive in the smallest unit (7 decimals for USDC).
    return /^\d+$/.test(raw) && raw.length > 9
      ? (Number(BigInt(raw)) / 1e7).toLocaleString("en-US", {
          minimumFractionDigits: 2,
          maximumFractionDigits: 2,
        })
      : Number(raw).toLocaleString("en-US", { maximumFractionDigits: 2 });
  } catch {
    return raw;
  }
}

function formatDate(iso: string | null): string {
  if (!iso) return "—";
  try {
    return new Date(iso).toLocaleDateString("en-US", {
      year: "numeric",
      month: "short",
      day: "numeric",
    });
  } catch {
    return iso;
  }
}

function badgeClass(status: string): string {
  const key = status.toLowerCase();
  return (
    STATUS_STYLES[key] ??
    "bg-gray-100 text-gray-600 dark:bg-gray-800 dark:text-gray-300"
  );
}

// ------------------------------------------------------------------ page

export default function PaymentsPage() {
  const router = useRouter();
  const apiUrl = getApiBaseUrl();
  const [filter, setFilter] = useState<StatusFilter>("all");
  const [payments, setPayments] = useState<PaymentRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Keep the status filter in the query param so it survives refresh and
  // deep links (?status=pending etc.).
  useEffect(() => {
    if (typeof window === "undefined") return;
    const params = new URLSearchParams(window.location.search);
    const fromQuery = params.get("status");
    const match = STATUS_FILTERS.find((f) => f.value === fromQuery);
    if (match) setFilter(match.value);
  }, []);

  const applyFilter = (next: StatusFilter) => {
    setFilter(next);
    const url = new URL(window.location.href);
    if (next === "all") url.searchParams.delete("status");
    else url.searchParams.set("status", next);
    window.history.replaceState(null, "", url.toString());
  };

  const fetchPayments = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const params = new URLSearchParams();
      if (filter !== "all") params.set("status", filter);
      const query = params.toString() ? `?${params.toString()}` : "";
      const resp = await authorizedFetch(`${apiUrl}/v1/payments${query}`);
      if (!resp.ok) {
        throw new Error(
          `Failed to fetch payments: ${resp.status} ${resp.statusText}`,
        );
      }
      const body = (await resp.json()) as {
        data?: PaymentRow[];
        payments?: PaymentRow[];
      };
      setPayments(body.data ?? body.payments ?? []);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, [apiUrl, filter]);

  useEffect(() => {
    void fetchPayments();
  }, [fetchPayments]);

  const openDetail = (id: string) => {
    router.push(`/payments/${encodeURIComponent(id)}`);
  };

  return (
    <main className="min-h-screen bg-gray-50 p-6 dark:bg-gray-900">
      <div className="mx-auto max-w-6xl">
        <header className="mb-6 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-bold text-gray-900 dark:text-gray-100">
              Payments
            </h1>
            <p className="mt-1 text-sm text-gray-600 dark:text-gray-400">
              Your incoming payment history and statuses.
            </p>
          </div>
          <button
            type="button"
            onClick={() => void fetchPayments()}
            disabled={loading}
            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-700 disabled:opacity-50 dark:bg-indigo-500 dark:hover:bg-indigo-400"
          >
            {loading ? "Loading…" : "Refresh"}
          </button>
        </header>

        {/* Status filter tabs (query-param backed) */}
        <div className="mb-4 flex flex-wrap gap-2" role="tablist" aria-label="Filter by status">
          {STATUS_FILTERS.map((option) => (
            <button
              key={option.value}
              role="tab"
              aria-selected={filter === option.value}
              onClick={() => applyFilter(option.value)}
              className={`rounded-full px-3 py-1 text-sm font-medium transition-colors ${
                filter === option.value
                  ? "bg-indigo-600 text-white dark:bg-indigo-500"
                  : "border border-gray-300 bg-white text-gray-600 hover:bg-gray-100 dark:border-gray-600 dark:bg-gray-800 dark:text-gray-300 dark:hover:bg-gray-700"
              }`}
            >
              {option.label}
            </button>
          ))}
        </div>

        {error && (
          <div
            role="alert"
            className="mb-4 rounded-md border border-red-300 bg-red-50 p-3 text-sm text-red-700 dark:border-red-700 dark:bg-red-900/40 dark:text-red-200"
          >
            {error}
          </div>
        )}

        {/* Payments table — horizontally scrollable on small screens */}
        <div className="overflow-x-auto rounded-lg border border-gray-200 bg-white shadow-sm dark:border-gray-700 dark:bg-gray-800">
          <table className="min-w-full divide-y divide-gray-200 text-sm dark:divide-gray-700">
            <thead className="bg-gray-50 dark:bg-gray-900">
              <tr>
                {["ID", "Amount", "Currency", "Status", "Created"].map((col) => (
                  <th
                    key={col}
                    scope="col"
                    className="px-4 py-3 text-left text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400"
                  >
                    {col}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-gray-100 dark:divide-gray-700">
              {loading && payments.length === 0 ? (
                <tr>
                  <td colSpan={5} className="py-8 text-center text-gray-400 dark:text-gray-500">
                    Loading…
                  </td>
                </tr>
              ) : !error && payments.length === 0 ? (
                <tr>
                  <td colSpan={5} className="py-8 text-center text-gray-400 dark:text-gray-500">
                    No payments found{filter === "all" ? " yet." : ` with status "${filter}".`}
                  </td>
                </tr>
              ) : (
                payments.map((payment) => {
                  const id = payment.payment_id ?? payment.id ?? "";
                  return (
                    <tr
                      key={id}
                      onClick={() => openDetail(id)}
                      className="cursor-pointer hover:bg-gray-50 dark:hover:bg-gray-700/50"
                    >
                      <td className="px-4 py-3 font-mono text-xs text-gray-700 dark:text-gray-300">
                        {id}
                      </td>
                      <td className="px-4 py-3 tabular-nums text-gray-900 dark:text-gray-100">
                        {formatAmount(payment)}
                      </td>
                      <td className="px-4 py-3 text-gray-600 dark:text-gray-400">
                        {payment.currency ?? "USDC"}
                      </td>
                      <td className="px-4 py-3">
                        <span
                          className={`inline-block rounded-full px-2 py-0.5 text-xs font-semibold ${badgeClass(payment.status)}`}
                        >
                          {payment.status}
                        </span>
                      </td>
                      <td className="px-4 py-3 text-gray-600 dark:text-gray-400">
                        {formatDate(payment.created_at)}
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    </main>
  );
}
