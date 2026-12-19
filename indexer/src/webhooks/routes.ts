import { randomBytes } from "node:crypto";
import type { Express, NextFunction, Request, Response } from "express";
import {
  buildEnvelope,
  buildTestPayload,
  deliverOnce,
  type FetchLike,
} from "./delivery";
import {
  DELIVERY_LOG_RETENTION_DAYS,
  MAX_DELIVERY_PAGE_SIZE,
  TEST_DELIVERY_LIMIT_PER_HOUR,
  WebhookStore,
} from "./store";
import { isWebhookEventType, WEBHOOK_EVENT_TYPES } from "./types";
import { getPlatformEd25519PublicKey } from "./signing";

/**
 * Webhook HTTP surface (Issues #775, #808, #810).
 *
 * `GET  /webhooks/public-key`                  — Ed25519 active public key (#775)
 * `POST /v1/webhooks/test`                      — synthetic delivery (#808)
 * `GET  /v1/webhooks/:endpointId/deliveries`    — delivery history  (#810)
 */

export interface WebhookRouteDeps {
  store: WebhookStore;
  /** Injectable so tests do not make real network calls. */
  fetch?: FetchLike;
  /** Resolve the merchant the request is authenticated as. */
  merchantIdFromRequest: (req: Request) => string | null;
}

function error(res: Response, status: number, code: string, message: string) {
  return res.status(status).json({ error: { code, message } });
}

export function registerWebhookRoutes(app: Express, deps: WebhookRouteDeps): void {
  const { store, merchantIdFromRequest } = deps;
  const doFetch = deps.fetch ?? (globalThis.fetch as unknown as FetchLike);

  function publicEndpoint(endpoint: Awaited<ReturnType<WebhookStore["getEndpoint"]>>) {
    if (!endpoint) return null;
    return {
      id: endpoint.id,
      merchant_id: endpoint.merchantId,
      url: endpoint.url,
      event_types: endpoint.eventTypes,
      enabled: endpoint.enabled,
      signing_algorithm: endpoint.signingAlgorithm ?? "hmac_sha256",
      max_retries: endpoint.maxRetries ?? 3,
      initial_delay_ms: endpoint.initialDelayMs ?? 1000,
      backoff_multiplier: endpoint.backoffMultiplier ?? 2.0,
      max_delay_ms: endpoint.maxDelayMs ?? 300000,
    };
  }

  function validateEndpointUrl(value: unknown): value is string {
    if (typeof value !== "string") return false;
    try {
      const url = new URL(value);
      if (url.protocol !== "https:" && url.protocol !== "http:") return false;
      if (!url.hostname || url.username || url.password) return false;
      return true;
    } catch {
      return false;
    }
  }

  function validateEventTypes(value: unknown): value is string[] {
    return Array.isArray(value)
      && value.length <= 100
      && new Set(value).size === value.length
      && value.every((item) => typeof item === "string" && isWebhookEventType(item));
  }

  function validateRetryPolicy(body: Record<string, unknown>): string | null {
    if (body.max_retries !== undefined
      && (!Number.isInteger(body.max_retries) || Number(body.max_retries) < 1 || Number(body.max_retries) > 20)) {
      return "max_retries must be an integer from 1 to 20.";
    }
    if (body.initial_delay_ms !== undefined
      && (!Number.isInteger(body.initial_delay_ms) || Number(body.initial_delay_ms) < 500 || Number(body.initial_delay_ms) > 60000)) {
      return "initial_delay_ms must be an integer from 500 to 60000.";
    }
    if (body.backoff_multiplier !== undefined
      && (typeof body.backoff_multiplier !== "number" || !Number.isFinite(body.backoff_multiplier)
        || body.backoff_multiplier < 1.0 || body.backoff_multiplier > 3.0)) {
      return "backoff_multiplier must be a number from 1.0 to 3.0.";
    }
    if (body.max_delay_ms !== undefined
      && (!Number.isInteger(body.max_delay_ms) || Number(body.max_delay_ms) < 1)) {
      return "max_delay_ms must be a positive integer.";
    }
    return null;
  }

  function getMerchant(req: Request, res: Response): string | null {
    const merchantId = merchantIdFromRequest(req);
    if (!merchantId) {
      error(res, 401, "Unauthenticated", "A merchant API key is required.");
      return null;
    }
    return merchantId;
  }

  // ── GET /webhooks/public-key (Issue #775) ───────────────────────────────
  const getPublicKeyHandler = (_req: Request, res: Response) => {
    const publicKey = getPlatformEd25519PublicKey();
    return res.status(200).json({
      algorithm: "ed25519",
      public_key: publicKey,
      publicKey: publicKey,
    });
  };

  app.get("/webhooks/public-key", getPublicKeyHandler);
  app.get("/v1/webhooks/public-key", getPublicKeyHandler);

  // ── Merchant-scoped endpoint management ─────────────────────────────────
  app.post(
    "/v1/webhooks",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const merchantId = getMerchant(req, res);
        if (!merchantId) return;

        const { url, event_types: eventTypes, signing_algorithm: signingAlgorithm,
          max_retries: maxRetries, initial_delay_ms: initialDelayMs,
          backoff_multiplier: backoffMultiplier, max_delay_ms: maxDelayMs } = req.body ?? {};
        if (!validateEndpointUrl(url)) {
          return error(res, 400, "InvalidEndpointUrl", "url must be a valid HTTP or HTTPS URL.");
        }
        if (eventTypes !== undefined && !validateEventTypes(eventTypes)) {
          return error(
            res,
            400,
            "InvalidEventTypes",
            `event_types must contain unique supported values: ${WEBHOOK_EVENT_TYPES.join(", ")}`,
          );
        }
        if (signingAlgorithm !== undefined
          && signingAlgorithm !== "hmac_sha256"
          && signingAlgorithm !== "ed25519") {
          return error(res, 400, "InvalidSigningAlgorithm", "signing_algorithm must be hmac_sha256 or ed25519.");
        }
        const retryPolicyError = validateRetryPolicy(req.body ?? {});
        if (retryPolicyError) {
          return error(res, 400, "InvalidRetryPolicy", retryPolicyError);
        }
  const createEndpointHandler = async (req: Request, res: Response, next: NextFunction) => {
    try {
      const merchantId = getMerchant(req, res);
      if (!merchantId) return;

      const { url, event_types: eventTypes, signing_algorithm: signingAlgorithm } = req.body ?? {};
      if (!validateEndpointUrl(url)) {
        return error(res, 400, "InvalidEndpointUrl", "url must be a valid HTTP or HTTPS URL.");
      }
      if (eventTypes !== undefined && !validateEventTypes(eventTypes)) {
        return error(
          res,
          400,
          "InvalidEventTypes",
          `event_types must contain unique supported values: ${WEBHOOK_EVENT_TYPES.join(", ")}`,
        );
      }
      if (signingAlgorithm !== undefined
        && signingAlgorithm !== "hmac_sha256"
        && signingAlgorithm !== "ed25519") {
        return error(res, 400, "InvalidSigningAlgorithm", "signing_algorithm must be hmac_sha256 or ed25519.");
      }

        const endpoint = await store.createEndpoint({
          merchantId,
          url,
          eventTypes: eventTypes ?? [],
          signingSecret,
          signingAlgorithm,
          maxRetries,
          initialDelayMs,
          backoffMultiplier,
          maxDelayMs,
        });
        return res.status(201).json({
          ...publicEndpoint(endpoint),
          signing_secret: signingSecret,
        });
      } catch (err) {
        return next(err);
      const signingSecret = typeof req.body?.signing_secret === "string" && req.body.signing_secret
        ? req.body.signing_secret
        : randomBytes(32).toString("base64url");
      if (signingSecret.length < 16) {
        return error(res, 400, "InvalidSigningSecret", "signing_secret must be at least 16 characters.");
      }

      const endpoint = await store.createEndpoint({
        merchantId,
        url,
        eventTypes: eventTypes ?? [],
        signingSecret,
        signingAlgorithm,
      });
      return res.status(201).json({
        ...publicEndpoint(endpoint),
        signing_secret: signingSecret,
      });
    } catch (err) {
      return next(err);
    }
  };

  app.post("/v1/webhooks", createEndpointHandler);
  app.post("/v1/webhooks/endpoints", createEndpointHandler);

  app.get(
    "/v1/webhooks",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const merchantId = getMerchant(req, res);
        if (!merchantId) return;
        const endpoints = await store.listEndpoints(merchantId);
        return res.status(200).json({
          data: endpoints.map((endpoint) => publicEndpoint(endpoint)),
        });
      } catch (err) {
        return next(err);
      }
    },
  );

  app.get(
    "/v1/webhooks/:endpointId",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const merchantId = getMerchant(req, res);
        if (!merchantId) return;
        const endpoint = await store.getEndpointForMerchant(req.params.endpointId, merchantId);
        if (!endpoint) {
          return error(res, 404, "EndpointNotFound", `No webhook endpoint ${req.params.endpointId}.`);
        }
        return res.status(200).json(publicEndpoint(endpoint));
      } catch (err) {
        return next(err);
      }
    },
  );

  const updateEndpointHandler = async (req: Request, res: Response, next: NextFunction) => {
    try {
      const merchantId = getMerchant(req, res);
      if (!merchantId) return;

      const body = req.body ?? {};
      if (body.url !== undefined && !validateEndpointUrl(body.url)) {
        return error(res, 400, "InvalidEndpointUrl", "url must be a valid HTTP or HTTPS URL.");
      }
      if (body.event_types !== undefined && !validateEventTypes(body.event_types)) {
        return error(
          res,
          400,
          "InvalidEventTypes",
          `event_types must contain unique supported values: ${WEBHOOK_EVENT_TYPES.join(", ")}`,
        );
      }
      if (body.enabled !== undefined && typeof body.enabled !== "boolean") {
        return error(res, 400, "InvalidRequest", "enabled must be a boolean.");
      }
      if (body.signing_algorithm !== undefined
        && body.signing_algorithm !== "hmac_sha256"
        && body.signing_algorithm !== "ed25519") {
        return error(res, 400, "InvalidSigningAlgorithm", "signing_algorithm must be hmac_sha256 or ed25519.");
      }
      const retryPolicyError = validateRetryPolicy(body);
      if (retryPolicyError) {
        return error(res, 400, "InvalidRetryPolicy", retryPolicyError);
      }

      let signingSecret: string | undefined;
      if (body.rotate_signing_secret === true) {
        signingSecret = randomBytes(32).toString("base64url");
      } else if (typeof body.signing_secret === "string" && body.signing_secret) {
        if (body.signing_secret.length < 16) {
          return error(res, 400, "InvalidSigningSecret", "signing_secret must be at least 16 characters.");
        }
        signingSecret = body.signing_secret;
      }

      const endpoint = await store.updateEndpoint(req.params.endpointId, merchantId, {
        url: body.url,
        eventTypes: body.event_types,
        enabled: body.enabled,
        signingAlgorithm: body.signing_algorithm,
        signingSecret,
        maxRetries: body.max_retries,
        initialDelayMs: body.initial_delay_ms,
        backoffMultiplier: body.backoff_multiplier,
        maxDelayMs: body.max_delay_ms,
      });
      if (!endpoint) {
        return error(res, 404, "EndpointNotFound", `No webhook endpoint ${req.params.endpointId}.`);
      }

      const response: Record<string, unknown> = publicEndpoint(endpoint) ?? {};
      // Only a newly generated or caller-supplied replacement is ever returned.
      if (signingSecret) response.signing_secret = signingSecret;
      return res.status(200).json(response);
    } catch (err) {
      return next(err);
    }
  };

  app.patch("/v1/webhooks/:endpointId", updateEndpointHandler);
  app.patch("/v1/webhooks/endpoints/:endpointId", updateEndpointHandler);
  app.put("/v1/webhooks/:endpointId", updateEndpointHandler);
  app.put("/v1/webhooks/endpoints/:endpointId", updateEndpointHandler);

  const disableEndpointHandler = async (req: Request, res: Response, next: NextFunction) => {
    try {
      const merchantId = getMerchant(req, res);
      if (!merchantId) return;
      const endpoint = await store.updateEndpoint(req.params.endpointId, merchantId, { enabled: false });
      if (!endpoint) {
        return error(res, 404, "EndpointNotFound", `No webhook endpoint ${req.params.endpointId}.`);
      }
      return res.status(200).json(publicEndpoint(endpoint));
    } catch (err) {
      return next(err);
    }
  };

  app.post("/v1/webhooks/:endpointId/disable", disableEndpointHandler);
  app.patch("/v1/webhooks/:endpointId/disable", disableEndpointHandler);

  app.post(
    "/v1/webhooks/:endpointId/rotate-secret",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const merchantId = getMerchant(req, res);
        if (!merchantId) return;
        const rotated = await store.rotateSigningSecret(req.params.endpointId, merchantId);
        if (!rotated) {
          return error(res, 404, "EndpointNotFound", `No webhook endpoint ${req.params.endpointId}.`);
        }
        return res.status(200).json({
          ...publicEndpoint(rotated.endpoint),
          signing_secret: rotated.signingSecret,
        });
      } catch (err) {
        return next(err);
      }
    },
  );
  app.post(
    "/v1/webhooks/:endpointId/rotate",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const merchantId = getMerchant(req, res);
        if (!merchantId) return;
        const rotated = await store.rotateSigningSecret(req.params.endpointId, merchantId);
        if (!rotated) {
          return error(res, 404, "EndpointNotFound", `No webhook endpoint ${req.params.endpointId}.`);
        }
        return res.status(200).json({
          ...publicEndpoint(rotated.endpoint),
          signing_secret: rotated.signingSecret,
        });
      } catch (err) {
        return next(err);
      }
    },
  );

  app.delete(
    "/v1/webhooks/:endpointId",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const merchantId = getMerchant(req, res);
        if (!merchantId) return;
        const deleted = await store.deleteEndpoint(req.params.endpointId, merchantId);
        if (!deleted) {
          return error(res, 404, "EndpointNotFound", `No webhook endpoint ${req.params.endpointId}.`);
        }
        return res.status(204).send();
      } catch (err) {
        return next(err);
      }
    },
  );

  /**
   * Resolve an endpoint and confirm the caller owns it.
   *
   * A missing endpoint and an endpoint belonging to another merchant both
   * return 404. Distinguishing them would let any authenticated merchant
   * enumerate which endpoint ids exist.
   */
  async function resolveOwnedEndpoint(req: Request, res: Response, endpointId: string) {
    const merchantId = merchantIdFromRequest(req);
    if (!merchantId) {
      error(res, 401, "Unauthenticated", "A merchant API key is required.");
      return null;
    }

    const endpoint = await store.getEndpoint(endpointId);
    if (!endpoint || endpoint.merchantId !== merchantId) {
      error(res, 404, "EndpointNotFound", `No webhook endpoint ${endpointId}.`);
      return null;
    }

    return endpoint;
  }

  // ── POST /v1/webhooks/test (Issue #808) ──────────────────────────────────
  app.post(
    "/v1/webhooks/test",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const { endpoint_id: endpointId, event_type: eventType } = req.body ?? {};

        if (typeof endpointId !== "string" || !endpointId) {
          return error(res, 400, "InvalidRequest", "endpoint_id is required.");
        }
        if (typeof eventType !== "string" || !eventType) {
          return error(res, 400, "InvalidRequest", "event_type is required.");
        }
        if (!isWebhookEventType(eventType)) {
          // Signing a typo and letting the merchant wonder why nothing
          // arrived is the failure this endpoint exists to prevent.
          return error(
            res,
            400,
            "UnsupportedEventType",
            `event_type must be one of: ${WEBHOOK_EVENT_TYPES.join(", ")}`,
          );
        }

        const endpoint = await resolveOwnedEndpoint(req, res, endpointId);
        if (!endpoint) return;

        if (!endpoint.enabled) {
          return error(
            res,
            409,
            "EndpointDisabled",
            "This endpoint is disabled. Re-enable it before sending a test.",
          );
        }

        const recentTests = await store.countRecentTestDeliveries(endpoint.id);
        if (recentTests >= TEST_DELIVERY_LIMIT_PER_HOUR) {
          res.setHeader("Retry-After", "3600");
          return error(
            res,
            429,
            "RateLimited",
            `At most ${TEST_DELIVERY_LIMIT_PER_HOUR} test deliveries per endpoint per hour.`,
          );
        }

        // livemode: false, and the payload carries `test_` identifiers, so a
        // handler that ignores the flag still cannot mistake this for real.
        const envelope = buildEnvelope(eventType, buildTestPayload(eventType), false);
        const { attempt } = await deliverOnce(endpoint, envelope, 1, { fetch: doFetch });
        const deliveryId = await store.recordAttempt(attempt);

        // 200 even when the merchant's endpoint rejected it: the test itself
        // succeeded, and its outcome is the answer the caller asked for.
        return res.status(200).json({
          delivery_id: deliveryId,
          event_type: envelope.type,
          livemode: false,
          delivered: attempt.success,
          http_status: attempt.httpStatus,
          duration_ms: attempt.durationMs,
          response_body: attempt.responseBody,
        });
      } catch (err) {
        return next(err);
      }
    },
  );

  // ── GET /v1/webhooks/:endpointId/deliveries (Issue #810) ─────────────────
  app.get(
    "/v1/webhooks/:endpointId/deliveries",
    async (req: Request, res: Response, next: NextFunction) => {
      try {
        const endpoint = await resolveOwnedEndpoint(req, res, req.params.endpointId);
        if (!endpoint) return;

        const rawLimit = req.query.limit;
        let limit: number | undefined;
        if (rawLimit !== undefined) {
          const parsed = Number(rawLimit);
          if (!Number.isInteger(parsed) || parsed < 1 || parsed > MAX_DELIVERY_PAGE_SIZE) {
            return error(
              res,
              400,
              "InvalidRequest",
              `limit must be an integer between 1 and ${MAX_DELIVERY_PAGE_SIZE}.`,
            );
          }
          limit = parsed;
        }

        const rows = await store.listDeliveries({
          endpointId: endpoint.id,
          paymentId:
            typeof req.query.payment_id === "string" ? req.query.payment_id : undefined,
          limit,
          before: typeof req.query.before === "string" ? req.query.before : undefined,
        });

        return res.status(200).json({
          data: rows,
          // Cursor for the next page, absent on the last one. Keyset rather
          // than offset so new deliveries arriving mid-listing cannot make a
          // row the merchant is hunting for slip past unseen.
          next_before: rows.length > 0 ? rows[rows.length - 1].delivered_at : null,
          retention_days: DELIVERY_LOG_RETENTION_DAYS,
        });
      } catch (err) {
        return next(err);
      }
    },
  );
}
