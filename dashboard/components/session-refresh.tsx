"use client";

import { useEffect } from "react";
import {
  refreshJwtIfNeeded,
  redirectToSessionExpired,
  isJwtExpired,
  startExpiryWatcher,
} from "@/lib/jwt-refresh";

/**
 * Issues #1382–#1385: mounted once from the root layout. Checks JWT expiry
 * on mount, silently refreshes when the token is within the refresh window,
 * and keeps watching while the dashboard is open. A failed refresh sends the
 * user to "/?reason=session_expired" without any visible flicker on success.
 */
export function SessionRefresh() {
  useEffect(() => {
    let cancelled = false;

    async function check() {
      if (isJwtExpired()) {
        const refreshed = await refreshJwtIfNeeded();
        if (!refreshed && !cancelled) redirectToSessionExpired();
      } else {
        void refreshJwtIfNeeded();
      }
    }

    void check();
    const stop = startExpiryWatcher();
    return () => {
      cancelled = true;
      stop();
    };
  }, []);

  return null;
}
