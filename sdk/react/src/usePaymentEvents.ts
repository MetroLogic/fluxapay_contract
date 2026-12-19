import * as React from "react";

export interface PaymentEvent {
  event_type: string;
  merchant_id: string;
  payment_id?: string;
  timestamp: number;
  data?: any;
}

export type ConnectionStatus = "connecting" | "connected" | "disconnected" | "error";

export interface UsePaymentEventsOptions {
  baseUrl?: string;
  merchantId?: string;
  eventTypes?: string[];
  token?: string;
  onEvent?: (event: PaymentEvent) => void;
  enabled?: boolean;
  /** Maximum consecutive reconnection attempts before giving up. Defaults to 5. */
  maxRetries?: number;
}

export interface UsePaymentEventsResult {
  events: PaymentEvent[];
  latestEvent: PaymentEvent | null;
  status: ConnectionStatus;
  error: Error | null;
  close: () => void;
}

export const PAYMENT_EVENTS_INITIAL_RETRY_DELAY_MS = 1000;
export const PAYMENT_EVENTS_MAX_RETRY_DELAY_MS = 30000;
export const PAYMENT_EVENTS_DEFAULT_MAX_RETRIES = 5;

export function getPaymentEventReconnectDelayMs(
  attempt: number,
  initialDelayMs = PAYMENT_EVENTS_INITIAL_RETRY_DELAY_MS,
  maxDelayMs = PAYMENT_EVENTS_MAX_RETRY_DELAY_MS,
): number {
  const exponent = Math.max(0, attempt - 1);
  return Math.min(maxDelayMs, initialDelayMs * 2 ** exponent);
}

/**
 * React hook to subscribe to the real-time Server-Sent Events (SSE) payment stream.
 *
 * Supports automatic connection management, keepalive handling, and event filtering.
 * On connection drops it reconnects with exponential backoff.
 */
export function usePaymentEvents(options: UsePaymentEventsOptions = {}): UsePaymentEventsResult {
  const {
    baseUrl = "http://localhost:3000",
    merchantId,
    eventTypes,
    token,
    onEvent,
    enabled = true,
    maxRetries = PAYMENT_EVENTS_DEFAULT_MAX_RETRIES,
  } = options;

  const [events, setEvents] = React.useState<PaymentEvent[]>([]);
  const [latestEvent, setLatestEvent] = React.useState<PaymentEvent | null>(null);
  const [status, setStatus] = React.useState<ConnectionStatus>("disconnected");
  const [error, setError] = React.useState<Error | null>(null);

  const eventSourceRef = React.useRef<EventSource | null>(null);
  const reconnectTimerRef = React.useRef<ReturnType<typeof setTimeout> | null>(null);
  const retryCountRef = React.useRef(0);
  const manuallyClosedRef = React.useRef(false);
  const onEventRef = React.useRef(onEvent);
  onEventRef.current = onEvent;

  const clearReconnectTimer = React.useCallback(() => {
    if (reconnectTimerRef.current !== null) {
      clearTimeout(reconnectTimerRef.current);
      reconnectTimerRef.current = null;
    }
  }, []);

  const close = React.useCallback(() => {
    manuallyClosedRef.current = true;
    clearReconnectTimer();
    if (eventSourceRef.current) {
      eventSourceRef.current.close();
      eventSourceRef.current = null;
    }
    setStatus("disconnected");
  }, [clearReconnectTimer]);

  React.useEffect(() => {
    manuallyClosedRef.current = false;
    retryCountRef.current = 0;

    if (!enabled || typeof window === "undefined" || !("EventSource" in window)) {
      return;
    }

    const queryParams = new URLSearchParams();
    if (merchantId) queryParams.set("merchant_id", merchantId);
    if (eventTypes && eventTypes.length > 0) queryParams.set("event_types", eventTypes.join(","));
    if (token) queryParams.set("token", token);

    const qs = queryParams.toString();
    const url = `${baseUrl.replace(/\/+$/, "")}/v1/events/stream${qs ? `?${qs}` : ""}`;

    const connect = () => {
      if (manuallyClosedRef.current) return;

      setStatus("connecting");
      setError(null);

      const es = new EventSource(url);
      eventSourceRef.current = es;

      es.onopen = () => {
        if (manuallyClosedRef.current) return;
        retryCountRef.current = 0;
        setStatus("connected");
        setError(null);
      };

      es.onerror = () => {
        if (manuallyClosedRef.current) return;

        // Close the broken source; we manage retries ourselves.
        es.close();
        if (eventSourceRef.current === es) {
          eventSourceRef.current = null;
        }

        setStatus("error");
        setError(new Error("SSE connection error"));

        if (retryCountRef.current >= maxRetries) {
          return;
        }

        const nextAttempt = retryCountRef.current + 1;
        retryCountRef.current = nextAttempt;
        const delayMs = getPaymentEventReconnectDelayMs(nextAttempt);

        clearReconnectTimer();
        reconnectTimerRef.current = setTimeout(() => {
          reconnectTimerRef.current = null;
          if (manuallyClosedRef.current) return;
          connect();
        }, delayMs);
      };

      const handleMessage = (e: MessageEvent) => {
        try {
          const parsed: PaymentEvent = JSON.parse(e.data);
          setLatestEvent(parsed);
          setEvents((prev) => [...prev, parsed]);
          if (onEventRef.current) {
            onEventRef.current(parsed);
          }
        } catch {
          // Ping or non-JSON event ignored
        }
      };

      es.onmessage = handleMessage;

      if (eventTypes && eventTypes.length > 0) {
        for (const evtType of eventTypes) {
          es.addEventListener(evtType, ((e: Event) => handleMessage(e as MessageEvent)) as EventListener);
        }
      }
    };

    connect();

    return () => {
      manuallyClosedRef.current = true;
      clearReconnectTimer();
      const es = eventSourceRef.current;
      if (es) {
        es.close();
        eventSourceRef.current = null;
      }
      setStatus("disconnected");
    };
  }, [baseUrl, merchantId, JSON.stringify(eventTypes), token, enabled, maxRetries, clearReconnectTimer]);

  return { events, latestEvent, status, error, close };
}
