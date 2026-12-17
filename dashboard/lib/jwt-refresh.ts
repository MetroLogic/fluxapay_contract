"use client";

/**
 * Issues #1382–#1385: SEP-10 JWT expiry handling shared by the dashboard.
 *
 * The dashboard stores the SEP-10 JWT in localStorage. Before it expires we
 * attempt a silent background refresh so API calls never fail with a
 * surprise 401. When the refresh fails (or the token already expired) the
 * user is sent back to "/" with ?reason=session_expired.
 */

const JWT_STORAGE_KEY = "fluxapay_jwt";
const REFRESH_THRESHOLD_MS = 5 * 60 * 1000; // refresh 5 minutes before expiry
const CHECK_INTERVAL_MS = 60 * 1000;

export function getApiBaseUrl(): string {
  return (
    process.env.NEXT_PUBLIC_INDEXER_URL ??
    process.env.NEXT_PUBLIC_API_URL ??
    process.env.NEXT_PUBLIC_FLUXAPAY_API_URL ??
    "http://localhost:3001"
  );
}

/** Decode the `exp` claim (seconds since epoch) from the stored JWT. */
export function getJwtExpiryMs(): number | null {
  if (typeof window === "undefined") return null;
  let token: string | null = null;
  try {
    token = window.localStorage.getItem(JWT_STORAGE_KEY);
  } catch {
    return null;
  }
  if (!token) return null;
  try {
    const payload = JSON.parse(atob(token.split(".")[1])) as { exp?: number };
    return typeof payload.exp === "number" ? payload.exp * 1000 : null;
  } catch {
    return null;
  }
}

/** True only when the token carries an `exp` claim that is in the past. */
export function isJwtExpired(): boolean {
  const expiry = getJwtExpiryMs();
  // Tokens without a parsable exp claim (e.g. the placeholder issued during
  // the wallet-connect flow) are left alone rather than treated as expired.
  return expiry !== null && expiry <= Date.now();
}

export function redirectToSessionExpired(): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.removeItem(JWT_STORAGE_KEY);
  } catch {
    /* storage unavailable */
  }
  window.location.href = "/?reason=session_expired";
}

/**
 * Silent background refresh. Returns the refreshed token on success; on any
 * failure the session is cleared and the user is redirected to "/" with
 * ?reason=session_expired so the home page can explain what happened.
 */
export async function refreshJwtIfNeeded(): Promise<string | null> {
  if (typeof window === "undefined") return null;
  let token: string | null = null;
  try {
    token = window.localStorage.getItem(JWT_STORAGE_KEY);
  } catch {
    return null;
  }
  if (!token) return null;

  const expiry = getJwtExpiryMs();
  // Token without a parsable exp claim, or far from expiry: nothing to do.
  if (expiry === null) return token;
  if (expiry - Date.now() > REFRESH_THRESHOLD_MS) return token;

  try {
    const resp = await fetch(`${getApiBaseUrl()}/v1/auth/refresh`, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
    });
    if (!resp.ok) throw new Error(`refresh failed (${resp.status})`);
    const body = (await resp.json()) as { token?: string };
    if (!body.token) throw new Error("refresh response missing token");
    try {
      window.localStorage.setItem(JWT_STORAGE_KEY, body.token);
    } catch {
      /* storage unavailable */
    }
    return body.token;
  } catch {
    redirectToSessionExpired();
    return null;
  }
}

/**
 * Fetch wrapper used by authenticated dashboard pages: refreshes the JWT if
 * it is about to expire, attaches the Authorization header, and redirects to
 * the session-expired landing flow on 401 instead of failing silently.
 */
export async function authorizedFetch(
  input: string,
  init?: RequestInit,
): Promise<Response> {
  const token = await refreshJwtIfNeeded();
  if (!token) throw new Error("Session expired. Please reconnect your wallet.");
  const headers = new Headers(init?.headers);
  headers.set("Authorization", `Bearer ${token}`);
  headers.set("Accept", "application/json");
  const resp = await fetch(input, { ...init, headers });
  if (resp.status === 401) {
    redirectToSessionExpired();
  }
  return resp;
}

/** Poll for upcoming expiry while the dashboard is open. */
export function startExpiryWatcher(): () => void {
  const timer = setInterval(() => {
    if (isJwtExpired()) {
      redirectToSessionExpired();
      return;
    }
    void refreshJwtIfNeeded();
  }, CHECK_INTERVAL_MS);
  return () => clearInterval(timer);
}
