/**
 * Issue #1379: POST /payments proxies create_payment to the contract.
 *
 * Run with: npx ts-node --transpile-only test/payments-contract.test.ts
 */
import assert from "assert";
import { createHmac } from "crypto";
import express from "express";

async function loadModules() {
  process.env.SEP10_JWT_SECRET = process.env.SEP10_JWT_SECRET || "test-secret";
  const { requireJsonContentType } = await import("../src/middleware/requireJsonContentType");
  const { createPaymentsContractRouter } = await import("../src/routes/paymentsContract");
  return { requireJsonContentType, createPaymentsContractRouter };
}

function makeJwt(secret: string, payload: Record<string, unknown>): string {
  const header = Buffer.from(JSON.stringify({ alg: "HS256", typ: "JWT" })).toString("base64url");
  const body = Buffer.from(JSON.stringify(payload)).toString("base64url");
  const sig = createHmac("sha256", secret).update(`${header}.${body}`).digest("base64url");
  return `${header}.${body}.${sig}`;
}

async function request(
  app: express.Express,
  opts: { token?: string; body?: unknown; contentType?: string },
): Promise<{ status: number; body: any }> {
  const server = app.listen(0);
  const addr = server.address();
  if (!addr || typeof addr === "string") {
    server.close();
    throw new Error("failed to bind test server");
  }
  try {
    const headers: Record<string, string> = {};
    if (opts.contentType) headers["Content-Type"] = opts.contentType;
    if (opts.token) headers["Authorization"] = `Bearer ${opts.token}`;
    const res = await fetch("http://127.0.0.1:" + addr.port + "/payments", {
      method: "POST",
      headers,
      body: opts.body !== undefined ? JSON.stringify(opts.body) : undefined,
    });
    const body = await res.json().catch(() => ({}));
    return { status: res.status, body };
  } finally {
    server.close();
  }
}

async function main() {
  const { requireJsonContentType, createPaymentsContractRouter } = await loadModules();

  const secret = process.env.SEP10_JWT_SECRET as string;
  const token = makeJwt(secret, {
    sub: "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN",
    merchant_id: "merchant-1",
    exp: Math.floor(Date.now() / 1000) + 3600,
  });

  const calls: any[] = [];
  const app = express();
  app.use(express.json());
  app.use(requireJsonContentType);
  app.use(
    createPaymentsContractRouter({
      createPaymentOnContract: async (input) => {
        calls.push(input);
        return {
          paymentId: input.paymentId,
          depositAddress: "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN",
          expiresAt: "2026-12-19T00:00:00.000Z",
        };
      },
    }),
  );

  const ok = await request(app, {
    token,
    contentType: "application/json",
    body: {
      merchantId: "merchant-1",
      amount: 1000,
      currency: "USDC",
      paymentId: "pay_123",
      metadata: { order: "A1" },
    },
  });
  assert.strictEqual(ok.status, 201, "valid request should create payment");
  assert.deepStrictEqual(ok.body, {
    paymentId: "pay_123",
    depositAddress: "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN",
    expiresAt: "2026-12-19T00:00:00.000Z",
  });
  assert.strictEqual(calls.length, 1);
  assert.strictEqual(calls[0].merchantId, "merchant-1");
  assert.strictEqual(calls[0].amount, 1000);
  assert.strictEqual(calls[0].currency, "USDC");
  assert.deepStrictEqual(calls[0].metadata, { order: "A1" });

  const bad = await request(app, {
    token,
    contentType: "application/json",
    body: { amount: 1000, currency: "USDC" },
  });
  assert.strictEqual(bad.status, 400, "invalid body should return 400");
  assert.strictEqual(bad.body.error, "validation_error");

  const noAuth = await request(app, {
    contentType: "application/json",
    body: {
      merchantId: "merchant-1",
      amount: 1000,
      currency: "USDC",
      paymentId: "pay_123",
    },
  });
  assert.strictEqual(noAuth.status, 401, "missing JWT should return 401");

  console.log("payments-contract integration tests passed");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
