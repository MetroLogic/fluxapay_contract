/**
 * Issue #1381: structured JSON logging with request IDs — x-request-id tests.
 *
 * Asserts that:
 *   - Every response carries an x-request-id header.
 *   - When the client sends x-request-id, the same value is echoed back.
 *   - When the client omits x-request-id, a UUID v4 is generated and returned.
 *   - The request ID is included in the structured log entry (requestId field).
 *   - req.id is set on the request object so downstream handlers can read it.
 *
 * Run with: npx ts-node --transpile-only test/request-id.test.ts
 * (from the backend/ directory)
 */
import assert from "assert";
import express, { Request, Response } from "express";
import { requestLogger, RequestLogEntry } from "../src/middleware/requestLogger";

// UUID v4 pattern
const UUID_V4_RE =
  /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

function createTestApp(lines: string[]) {
  const app = express();
  app.use(express.json());
  app.use(requestLogger({ write: (l) => lines.push(l) }));

  // Echo req.id so we can verify it's set.
  app.get("/ok", (req: Request, res: Response) => {
    res.status(200).json({ ok: true, reqId: req.id });
  });

  return app;
}

async function request(
  app: express.Express,
  path: string,
  opts: { requestId?: string } = {},
): Promise<{ status: number; headers: Record<string, string>; body: Record<string, unknown> }> {
  const server = app.listen(0);
  const addr = server.address();
  if (!addr || typeof addr === "string") {
    server.close();
    throw new Error("failed to bind test server");
  }
  try {
    const headers: Record<string, string> = {};
    if (opts.requestId) headers["x-request-id"] = opts.requestId;

    const res = await fetch(`http://127.0.0.1:${addr.port}${path}`, { headers });
    const body = (await res.json().catch(() => ({}))) as Record<string, unknown>;
    const responseHeaders: Record<string, string> = {};
    res.headers.forEach((v, k) => {
      responseHeaders[k.toLowerCase()] = v;
    });
    return { status: res.status, headers: responseHeaders, body };
  } finally {
    server.close();
  }
}

async function main() {
  // ---- x-request-id header always present in response ----
  {
    const lines: string[] = [];
    const app = createTestApp(lines);
    const res = await request(app, "/ok");
    assert.ok(
      typeof res.headers["x-request-id"] === "string" && res.headers["x-request-id"].length > 0,
      "x-request-id header must be present in every response",
    );
  }

  // ---- Auto-generated ID is a valid UUID v4 ----
  {
    const lines: string[] = [];
    const app = createTestApp(lines);
    const res = await request(app, "/ok");
    const id = res.headers["x-request-id"];
    assert.ok(UUID_V4_RE.test(id), `auto-generated request ID "${id}" is not a valid UUID v4`);
  }

  // ---- Client-supplied x-request-id is echoed back unchanged ----
  {
    const lines: string[] = [];
    const app = createTestApp(lines);
    const clientId = "my-custom-request-id-12345";
    const res = await request(app, "/ok", { requestId: clientId });
    assert.strictEqual(
      res.headers["x-request-id"],
      clientId,
      "client-supplied x-request-id must be echoed back",
    );
  }

  // ---- request ID appears in structured log entry ----
  {
    const lines: string[] = [];
    const app = createTestApp(lines);
    const clientId = "log-correlation-abc";
    await request(app, "/ok", { requestId: clientId });
    assert.strictEqual(lines.length, 1, "one log line emitted");
    const entry: RequestLogEntry = JSON.parse(lines[0]);
    assert.strictEqual(entry.request_id, clientId, "request_id in log entry matches");
    assert.strictEqual(entry.requestId, clientId, "requestId (camelCase) in log entry matches");
  }

  // ---- req.id is set by the middleware ----
  {
    const lines: string[] = [];
    const app = createTestApp(lines);
    const clientId = "req-id-downstream-test";
    const res = await request(app, "/ok", { requestId: clientId });
    assert.strictEqual(
      res.body.reqId,
      clientId,
      "req.id set on request object for downstream handlers",
    );
  }

  // ---- Two concurrent requests get distinct auto-generated IDs ----
  {
    const linesA: string[] = [];
    const linesB: string[] = [];
    const appA = createTestApp(linesA);
    const appB = createTestApp(linesB);
    const [resA, resB] = await Promise.all([request(appA, "/ok"), request(appB, "/ok")]);
    assert.notStrictEqual(
      resA.headers["x-request-id"],
      resB.headers["x-request-id"],
      "concurrent requests must receive distinct IDs",
    );
  }

  console.log("request-id tests passed");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
