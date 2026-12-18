import { afterEach, beforeEach, describe, expect, it, jest } from "@jest/globals";
import * as React from "react";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { usePaymentEvents } from "./usePaymentEvents.js";

class FakeEventSource {
  static instances: FakeEventSource[] = [];
  static CONNECTING = 0;
  static OPEN = 1;
  static CLOSED = 2;

  url: string;
  readyState = 0;
  onopen: ((ev: Event) => void) | null = null;
  onerror: ((ev: Event) => void) | null = null;
  onmessage: ((ev: MessageEvent) => void) | null = null;
  private listeners = new Map<string, Array<(ev: Event) => void>>();

  constructor(url: string) {
    this.url = url;
    FakeEventSource.instances.push(this);
  }

  addEventListener(type: string, listener: (ev: Event) => void) {
    const arr = this.listeners.get(type) ?? [];
    arr.push(listener);
    this.listeners.set(type, arr);
  }

  close() {
    this.readyState = 2;
  }

  emitOpen() {
    this.readyState = 1;
    this.onopen?.(new Event("open"));
  }

  emitError() {
    this.onerror?.(new Event("error"));
  }
}

function renderHook<T>(render: () => T) {
  const container = document.createElement("div");
  const root = createRoot(container);
  let value!: T;

  function Probe() {
    value = render();
    return null;
  }

  act(() => {
    root.render(React.createElement(Probe));
  });

  return {
    get current() {
      return value;
    },
    unmount() {
      act(() => root.unmount());
    },
  };
}

describe("usePaymentEvents reconnect", () => {
  const originalEventSource = (globalThis as any).EventSource;
  const originalWindow = (globalThis as any).window;

  beforeEach(() => {
    jest.useFakeTimers();
    FakeEventSource.instances = [];
    (globalThis as any).EventSource = FakeEventSource;
    (globalThis as any).window = globalThis;
  });

  afterEach(() => {
    jest.useRealTimers();
    (globalThis as any).EventSource = originalEventSource;
    (globalThis as any).window = originalWindow;
  });

  it("reconnects with exponential backoff and respects maxRetries", async () => {
    const hook = renderHook(() => usePaymentEvents({ baseUrl: "http://localhost:3000", maxRetries: 5 }));

    // Initial connect attempt.
    expect(FakeEventSource.instances).toHaveLength(1);
    expect(hook.current.status).toBe("connecting");

    // First connection opens.
    act(() => {
      FakeEventSource.instances[0].emitOpen();
    });
    expect(hook.current.status).toBe("connected");

    // Drop connection.
    act(() => {
      FakeEventSource.instances[0].emitError();
    });
    expect(hook.current.status).toBe("error");

    // Retry 1 after 1000ms.
    await act(async () => {
      jest.advanceTimersByTime(999);
    });
    expect(FakeEventSource.instances).toHaveLength(1);
    await act(async () => {
      jest.advanceTimersByTime(1);
    });
    expect(FakeEventSource.instances).toHaveLength(2);
    expect(hook.current.status).toBe("connecting");

    // Fail again -> retry 2 after 2000ms.
    act(() => {
      FakeEventSource.instances[1].emitError();
    });
    await act(async () => {
      jest.advanceTimersByTime(1999);
    });
    expect(FakeEventSource.instances).toHaveLength(2);
    await act(async () => {
      jest.advanceTimersByTime(1);
    });
    expect(FakeEventSource.instances).toHaveLength(3);

    // Fail again -> retry 3 after 4000ms.
    act(() => {
      FakeEventSource.instances[2].emitError();
    });
    await act(async () => {
      jest.advanceTimersByTime(4000);
    });
    expect(FakeEventSource.instances).toHaveLength(4);

    // Fail again -> retry 4 after 8000ms.
    act(() => {
      FakeEventSource.instances[3].emitError();
    });
    await act(async () => {
      jest.advanceTimersByTime(8000);
    });
    expect(FakeEventSource.instances).toHaveLength(5);

    // Fail again -> retry 5 after 16000ms.
    act(() => {
      FakeEventSource.instances[4].emitError();
    });
    await act(async () => {
      jest.advanceTimersByTime(16000);
    });
    expect(FakeEventSource.instances).toHaveLength(6);

    // 6th failure exhausts maxRetries=5 (5 retries already scheduled).
    act(() => {
      FakeEventSource.instances[5].emitError();
    });
    expect(hook.current.status).toBe("error");
    await act(async () => {
      jest.advanceTimersByTime(30000);
    });
    expect(FakeEventSource.instances).toHaveLength(6);

    hook.unmount();
  });
});
