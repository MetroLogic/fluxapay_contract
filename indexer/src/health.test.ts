import { createServer } from "./server";

describe("GET /health (Issue #1361)", () => {
  const originalFetch = global.fetch;
  const originalEnv = process.env;

  beforeEach(() => {
    process.env = { ...originalEnv, SOROBAN_RPC_URL: "http://rpc.test", HEALTH_MAX_LEDGER_LAG: "100" };
  });

  afterEach(() => {
    global.fetch = originalFetch;
    process.env = originalEnv;
  });

  function makeDb(opts: { healthy: boolean; maxLedger?: number | null }) {
    return {
      checkHealth: jest.fn().mockResolvedValue(
        opts.healthy
          ? { healthy: true, database: "connected" }
          : { healthy: false, database: "disconnected", details: "db down" },
      ),
      getMaxIndexedLedger: jest.fn().mockResolvedValue(opts.maxLedger ?? null),
      getPool: jest.fn().mockReturnValue({}),
    } as any;
  }

  async function listen(app: any) {
    const server = app.listen(0);
    await new Promise<void>((resolve) => server.once("listening", () => resolve()));
    const { port } = server.address() as any;
    return { server, baseUrl: `http://127.0.0.1:${port}` };
  }

  it("returns 200 with status ok when db connected and lag within threshold", async () => {
    global.fetch = jest.fn().mockResolvedValue({
      ok: true,
      json: async () => ({ result: { sequence: 150 } }),
    } as any) as any;

    const db = makeDb({ healthy: true, maxLedger: 100 });
    const app = createServer(db, undefined, { adminAccounts: new Set(), jwtSecret: "test" } as any);
    const { server, baseUrl } = await listen(app);
    try {
      const res = await fetch(`${baseUrl}/health`);
      const body = await res.json();
      expect(res.status).toBe(200);
      expect(body).toEqual({ status: "ok", db: "connected", ledger_lag: 50 });
    } finally {
      server.close();
    }
  });

  it("returns 503 when db is unreachable", async () => {
    global.fetch = jest.fn() as any;
    const db = makeDb({ healthy: false });
    const app = createServer(db, undefined, { adminAccounts: new Set(), jwtSecret: "test" } as any);
    const { server, baseUrl } = await listen(app);
    try {
      const res = await fetch(`${baseUrl}/health`);
      const body = await res.json();
      expect(res.status).toBe(503);
      expect(body.status).toBe("unhealthy");
      expect(body.db).toBe("disconnected");
    } finally {
      server.close();
    }
  });

  it("returns 503 when ledger lag exceeds threshold", async () => {
    global.fetch = jest.fn().mockResolvedValue({
      ok: true,
      json: async () => ({ result: { sequence: 500 } }),
    } as any) as any;

    const db = makeDb({ healthy: true, maxLedger: 100 });
    const app = createServer(db, undefined, { adminAccounts: new Set(), jwtSecret: "test" } as any);
    const { server, baseUrl } = await listen(app);
    try {
      const res = await fetch(`${baseUrl}/health`);
      const body = await res.json();
      expect(res.status).toBe(503);
      expect(body.status).toBe("unhealthy");
      expect(body.db).toBe("connected");
      expect(body.ledger_lag).toBe(400);
      expect(body.max_ledger_lag).toBe(100);
    } finally {
      server.close();
    }
  });
});
