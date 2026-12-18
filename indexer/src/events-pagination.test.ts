import { createServer } from "./server";

describe("GET /v1/events pagination (Issue #1360)", () => {
  const originalEnv = process.env;
  beforeEach(() => {
    process.env = { ...originalEnv, API_KEY: "test-api-key" };
  });
  afterEach(() => {
    process.env = originalEnv;
  });
  function makeEvents(start: number, count: number) {
    return Array.from({ length: count }, (_, i) => {
      const id = start - i;
      return {
        id,
        event_id: `evt-${id}`,
        event_type: "PAYMENT/CONFIRMED",
        ledger: 1000 + id,
        tx_hash: `tx-${id}`,
        timestamp: new Date("2026-01-01T00:00:00Z").toISOString(),
        data: { payment_id: `p-${id}` },
        contract_id: "C123",
        created_at: new Date("2026-01-01T00:00:00Z").toISOString(),
      };
    });
  }

  function makeDb() {
    // Dataset of 150 events with ids 150..1 (desc)
    const all = makeEvents(150, 150);
    return {
      checkHealth: jest.fn().mockResolvedValue({ healthy: true, database: "connected" }),
      getMaxIndexedLedger: jest.fn().mockResolvedValue(150),
      getPool: jest.fn().mockReturnValue({}),
      getEventsFiltered: jest.fn(async (_type?: string, _from?: number, _to?: number, options?: { limit?: number; cursorId?: number }) => {
        const limit = Math.min(Math.max(options?.limit ?? 50, 1), 200);
        const cursorId = options?.cursorId;
        const filtered = cursorId ? all.filter((e: any) => e.id < cursorId) : all;
        const page = filtered.slice(0, limit + 1);
        const hasMore = page.length > limit;
        const events = hasMore ? page.slice(0, limit) : page;
        const last: any = events[events.length - 1];
        return { events, next_cursor: hasMore && last ? String(last.id) : null };
      }),
    } as any;
  }

  async function listen(app: any) {
    const server = app.listen(0);
    await new Promise<void>((resolve) => server.once("listening", () => resolve()));
    const { port } = server.address() as any;
    return { server, baseUrl: `http://127.0.0.1:${port}` };
  }

  it("paginates 150 events into 3 pages of 50 with next_cursor", async () => {
    const db = makeDb();
    const app = createServer(db, undefined, { adminAccounts: new Set(), jwtSecret: "test" } as any);
    const { server, baseUrl } = await listen(app);
    try {
      const res1 = await fetch(`${baseUrl}/v1/events?limit=50`, { headers: { "x-api-key": "test" } });
      expect(res1.status).toBe(200);
      const body1: any = await res1.json();
      expect(body1.events).toHaveLength(50);
      expect(body1.events[0].id).toBe(150);
      expect(body1.events[49].id).toBe(101);
      expect(body1.next_cursor).toBe("101");

      const res2 = await fetch(`${baseUrl}/v1/events?limit=50&cursor=${body1.next_cursor}`, { headers: { "x-api-key": "test" } });
      const body2: any = await res2.json();
      expect(body2.events).toHaveLength(50);
      expect(body2.events[0].id).toBe(100);
      expect(body2.events[49].id).toBe(51);
      expect(body2.next_cursor).toBe("51");

      const res3 = await fetch(`${baseUrl}/v1/events?limit=50&cursor=${body2.next_cursor}`, { headers: { "x-api-key": "test" } });
      const body3: any = await res3.json();
      expect(body3.events).toHaveLength(50);
      expect(body3.events[0].id).toBe(50);
      expect(body3.events[49].id).toBe(1);
      expect(body3.next_cursor).toBeNull();

      // DB was called with cursor/limit (not in-memory slice at route layer)
      expect(db.getEventsFiltered).toHaveBeenNthCalledWith(1, undefined, undefined, undefined, { limit: 50, cursorId: undefined });
      expect(db.getEventsFiltered).toHaveBeenNthCalledWith(2, undefined, undefined, undefined, { limit: 50, cursorId: 101 });
      expect(db.getEventsFiltered).toHaveBeenNthCalledWith(3, undefined, undefined, undefined, { limit: 50, cursorId: 51 });
    } finally {
      server.close();
    }
  });
});
