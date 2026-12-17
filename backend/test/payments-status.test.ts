/**
 * Issue #1380: GET /v1/payments/:id status endpoint tests.
 *
 * Verifies HTTP 200 (found) and HTTP 404 (not found) code paths.
 * Run with: npx ts-node --transpile-only test/payments-status.test.ts
 * (from the backend/ directory)
 */
import assert from "assert";
import express from "express";
import { createHmac } from "crypto";
import { requireAuth } from "../src/middleware/auth";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/** Minimal in-memory payment record matching the PaymentRecord shape. */
interface PaymentRecord {
  paymentId: string;
  status: "pending" | "confirmed" | "failed" | "expired";
  amount: string;
  currency: string;
  confirmedAt?: string;
  txHash?: string;
  expiresAt?: string;
}

function makeJwt(secret: string, merchantId: string): string {
  const header = Buffer.from(JSON.stringify({ alg: "HS256", typ: "JWT" })).toString("base64url");
  const payload = Buffer.from(
    JSON.stringify({
      sub: merchantId,
      merchant_id: merchantId,
      iat: Math.floor(Date.now() / 1000),
      exp: Math.floor(Date.now() / 1000) + 3600,
    }),
  ).toString("base64url");
  const sig = createHmac("sha256", secret)
    .update(`${header}.${payload}`)
    .digest("base64url");
  return `${header}.${payload}.${sig}`;
}

/** Build a minimal express app that replicates the GET /v1/payments/:id route. */
function createTestApp(
  store: Map<string, PaymentRecord>,
  jwtSecret: string,
) {
  // Temporarily override the JWT secret env var for requireAuth.
  process.env.SEP10_JWT_SECRET = jwtSecret;

  const app = express();
  app.use(express.json());

  app.get("/v1/payments/:id", requireAuth, (req, res) => {
    const record = store.get(req.params.id);
    if (!record) {
      return res.status(404).json({ error: `payment ${req.params.id} not found` });
    }
    const response: Record<string, unknown> = {
      paymentId: record.paymentId,
      status: record.status,
      amount: record.amount,
      currency: record.currency,
    };
    if (record.confirmedAt !== undefined) response.confirmedAt = record.confirmedAt;
    if (record.txHash !== undefined) response.txHash = record.txHash;
    if (record.expiresAt !== undefined) response.expiresAt = record.expiresAt;
    return res.status(200).json(response);
  });

  return app;
}

async function request(
  app: express.Express,
  method: string,
  path: string,
  opts: { auth?: string } = {},
): Promise<{ status: number; body: Record<string, unknown> }> {
  const server = app.listen(0);
  const addr = server.address();
  if (!addr || typeof addr === "string") {
    server.close();
    throw new Error("failed to bind test server");
  }
  try {
    const headers: Record<string, string> = {};
    if (opts.auth) headers["Authorization"] = `Bearer ${opts.auth}`;
    const res = await fetch(`http://127.0.0.1:${addr.port}${path}`, {
      method,
      headers,
    });
    const body = (await res.json().catch(() => ({}))) as Record<string, unknown>;
    return { status: res.status, body };
  } finally {
    server.close();
  }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

async function main() {
  const JWT_SECRET = "test-payments-secret";
  const store = new Map<string, PaymentRecord>();

  store.set("pay_test_001", {
    paymentId: "pay_test_001",
    status: "confirmed",
    amount: "10000000",
    currency: "USDC",
    confirmedAt: "2026-12-17T10:00:00.000Z",
    txHash: "aabbcc1122334455aabbcc1122334455aabbcc1122334455aabbcc1122334455",
    expiresAt: "2026-12-18T10:00:00.000Z",
  });

  store.set("pay_pending_001", {
    paymentId: "pay_pending_001",
    status: "pending",
    amount: "5000000",
    currency: "USDC",
    expiresAt: "2026-12-18T10:00:00.000Z",
  });

  const app = createTestApp(store, JWT_SECRET);
  const token = makeJwt(JWT_SECRET, "GMERCHANT_TEST");

  // ---- HTTP 200: payment found ----
  {
    const res = await request(app, "GET", "/v1/payments/pay_test_001", { auth: token });
    assert.strictEqual(res.status, 200, "should return 200 for existing payment");
    assert.strictEqual(res.body.paymentId, "pay_test_001", "paymentId matches");
    assert.strictEqual(res.body.status, "confirmed", "status is confirmed");
    assert.strictEqual(res.body.amount, "10000000", "amount matches");
    assert.strictEqual(res.body.currency, "USDC", "currency matches");
    assert.strictEqual(
      res.body.txHash,
      "aabbcc1122334455aabbcc1122334455aabbcc1122334455aabbcc1122334455",
      "txHash present",
    );
    assert.ok(res.body.confirmedAt, "confirmedAt present");
    assert.ok(res.body.expiresAt, "expiresAt present");
  }

  // ---- HTTP 200: pending payment (no txHash / confirmedAt) ----
  {
    const res = await request(app, "GET", "/v1/payments/pay_pending_001", { auth: token });
    assert.strictEqual(res.status, 200, "should return 200 for pending payment");
    assert.strictEqual(res.body.status, "pending");
    assert.strictEqual(res.body.txHash, undefined, "txHash absent for pending");
    assert.strictEqual(res.body.confirmedAt, undefined, "confirmedAt absent for pending");
  }

  // ---- HTTP 404: payment not found ----
  {
    const res = await request(app, "GET", "/v1/payments/pay_does_not_exist", { auth: token });
    assert.strictEqual(res.status, 404, "should return 404 for missing payment");
    assert.ok(
      typeof res.body.error === "string" && res.body.error.includes("not found"),
      "error message describes missing payment",
    );
  }

  // ---- HTTP 401: missing auth ----
  {
    const res = await request(app, "GET", "/v1/payments/pay_test_001");
    assert.strictEqual(res.status, 401, "unauthenticated request should return 401");
  }

  console.log("payments status endpoint tests passed");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
