"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const {
  compareRoutes,
  extractRoutes,
  normalizePath,
  parseOpenApiRoutes,
} = require("../scripts/check-openapi-routes");

test("normalizes Express and OpenAPI parameter syntax consistently", () => {
  assert.equal(normalizePath("/v1/items/:item_id/"), "/v1/items/{}");
  assert.equal(normalizePath("/v1/items/{id}"), "/v1/items/{}");
});

test("extracts route aliases, webhook routes, and SSE registrations", () => {
  const routes = extractRoutes([
    {
      fileName: "server.ts",
      content: `
        app.get("/v1/events/stream", handler);
        app.get("/events/stream", handler);
        registerWebhookRoutes(app);
      `,
    },
    {
      fileName: "webhooks/routes.ts",
      content: `app.post("/v1/webhooks", handler); app.get("/v1/webhooks/:id", handler);`,
    },
  ]);
  assert.deepEqual([...routes].sort(), [
    "GET /events/stream",
    "GET /v1/events/stream",
    "GET /v1/webhooks/{}",
    "POST /v1/webhooks",
  ]);
});

test("parses documented path methods and reports both parity failure directions", () => {
  const documented = parseOpenApiRoutes(`
paths:
  /v1/items/{id}:
    get:
      responses: {}
  /removed:
    post:
      responses: {}
  /external:
    get:
      x-indexer: false
      responses: {}
`);
  const result = compareRoutes(new Set(["GET /v1/items/{}", "POST /added"]), documented);
  assert.deepEqual(result, {
    missingFromSpec: ["POST /added"],
    noLongerRegistered: ["POST /removed"],
  });
});
