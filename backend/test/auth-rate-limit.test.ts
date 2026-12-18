/**
 * Issue #1377: auth route rate limiting.
 *
 * Verifies that rate-limited responses return HTTP 429 with a Retry-After header.
 *
 * Run with: npx ts-node --transpile-only test/auth-rate-limit.test.ts
 * (from the backend/ directory)
 */
import assert from "assert";
import express from "express";
import { createAuthRateLimiter } from "../src/routes/auth";

async function main() {
  const app = express();
  app.use(express.json());
  // Tiny limit to make the test deterministic.
  const limiter = createAuthRateLimiter(2, 60_000);
  app.post("/auth/verify", limiter, (_req, res) => {
    res.status(200).json({ ok: true });
  });

  const server = app.listen(0);
  const addr = server.address();
  if (!addr || typeof addr === "string") {
    server.close();
    throw new Error("failed to bind test server");
  }

  try {
    const url = `http://127.0.0.1:${addr.port}/auth/verify`;
    const post = () =>
      fetch(url, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({}),
      });

    const r1 = await post();
    assert.strictEqual(r1.status, 200, "first request should pass");
    const r2 = await post();
    assert.strictEqual(r2.status, 200, "second request should pass");

    const r3 = await post();
    assert.strictEqual(r3.status, 429, "third request should be rate limited");
    const retryAfter = r3.headers.get("retry-after");
    assert.ok(retryAfter, "429 response must include Retry-After header");
    assert.ok(Number(retryAfter) >= 1, "Retry-After must be >= 1 second");

    console.log("auth-rate-limit.test.ts: ok");
  } finally {
    server.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
