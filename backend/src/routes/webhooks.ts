import { Router, Request, Response } from 'express';
import { z } from 'zod';
import { prisma } from '../lib/prisma';
import { requireAuth } from '../middleware/auth';
import { logger } from '../lib/logger';

const router = Router();

const REDELIVER_LIMIT = 10;
const REDELIVER_WINDOW_MS = 60 * 60 * 1000;

// Resumable SSE stream configuration.
const SSE_RETAINED_EVENTS = 500;
const SSE_HEARTBEAT_MS = 15_000;

const listDeliveriesQuery = z.object({
  limit: z.coerce.number().int().min(1).max(100).default(50),
  page: z.coerce.number().int().min(1).default(1),
});

const streamQuery = z.object({
  eventType: z.string().min(1).optional(),
  // Query fallback for clients that cannot set the Last-Event-ID header.
  lastEventId: z.string().min(1).optional(),
});

interface StreamEvent {
  id: string;
  merchantId: string;
  eventType: string;
  data: unknown;
  createdAt: Date;
}

/**
 * In-memory ring buffer of recent events per merchant, used to replay missed
 * events on reconnect. Events are assigned monotonically increasing IDs so a
 * cursor can be compared deterministically.
 */
const eventBuffer: StreamEvent[] = [];
let eventSequence = 0;

function nextEventId(): string {
  eventSequence += 1;
  return `evt_${eventSequence}`;
}

function parseCursor(cursor: string): number | null {
  const match = /^evt_(\d+)$/.exec(cursor);
  if (!match) return null;
  return Number(match[1]);
}

function recordEvent(merchantId: string, eventType: string, data: unknown): StreamEvent {
  const event: StreamEvent = {
    id: nextEventId(),
    merchantId,
    eventType,
    data,
    createdAt: new Date(),
  };
  eventBuffer.push(event);
  if (eventBuffer.length > SSE_RETAINED_EVENTS) {
    eventBuffer.splice(0, eventBuffer.length - SSE_RETAINED_EVENTS);
  }
  return event;
}

function writeSseEvent(res: Response, event: StreamEvent): void {
  res.write(`id: ${event.id}\n`);
  res.write(`event: ${event.eventType}\n`);
  res.write(`data: ${JSON.stringify(event.data)}\n\n`);
}

/**
 * GET /v1/webhooks/deliveries
 * Lists the authenticated merchant's recent webhook delivery attempts.
 */
router.get('/deliveries', requireAuth, async (req: Request, res: Response) => {
  const parsed = listDeliveriesQuery.safeParse(req.query);
  if (!parsed.success) {
    return res.status(400).json({ error: 'invalid_query', details: parsed.error.flatten() });
  }

  const { limit, page } = parsed.data;
  const merchantId = req.merchant!.id;

  try {
    const [deliveries, total] = await Promise.all([
      prisma.webhookDeliveryLog.findMany({
        where: { merchantId },
        orderBy: { createdAt: 'desc' },
        skip: (page - 1) * limit,
        take: limit,
        select: {
          id: true,
          eventType: true,
          endpointUrl: true,
          statusCode: true,
          attemptCount: true,
          deliveredAt: true,
          payload: true,
          createdAt: true,
        },
      }),
      prisma.webhookDeliveryLog.count({ where: { merchantId } }),
    ]);

    return res.json({
      data: deliveries,
      pagination: {
        page,
        limit,
        total,
        totalPages: Math.ceil(total / limit),
      },
    });
  } catch (err) {
    logger.error({ err, merchantId }, 'failed to list webhook deliveries');
    return res.status(500).json({ error: 'internal_error' });
  }
});

/**
 * GET /v1/webhooks/stream
 * Resumable SSE stream of the authenticated merchant's webhook events.
 *
 * Reconnect cursor is read from the `Last-Event-ID` header, with a
 * `?lastEventId=` query fallback for clients that cannot set headers.
 * Events after the cursor are replayed (scoped to the merchant and optional
 * `eventType` filter) before switching to live broadcasts.
 */
router.get('/stream', requireAuth, (req: Request, res: Response) => {
  const parsed = streamQuery.safeParse(req.query);
  if (!parsed.success) {
    return res.status(400).json({ error: 'invalid_query', details: parsed.error.flatten() });
  }

  const merchantId = req.merchant!.id;
  const { eventType } = parsed.data;
  const cursor = (req.header('last-event-id') ?? parsed.data.lastEventId) || undefined;

  res.setHeader('Content-Type', 'text/event-stream');
  res.setHeader('Cache-Control', 'no-cache, no-transform');
  res.setHeader('Connection', 'keep-alive');
  res.flushHeaders?.();

  const matches = (event: StreamEvent): boolean =>
    event.merchantId === merchantId && (!eventType || event.eventType === eventType);

  if (cursor) {
    const cursorSeq = parseCursor(cursor);
    const oldestRetained = eventBuffer.length > 0 ? parseCursor(eventBuffer[0].id) : null;

    if (cursorSeq === null) {
      res.write(`event: error\n`);
      res.write(
        `data: ${JSON.stringify({ error: 'invalid_cursor', message: 'Unrecognized Last-Event-ID cursor.' })}\n\n`,
      );
      res.end();
      return;
    }

    // Cursor older than retained history: signal the client to resync.
    if (oldestRetained !== null && cursorSeq < oldestRetained - 1) {
      res.write(`event: cursor_expired\n`);
      res.write(
        `data: ${JSON.stringify({
          error: 'cursor_expired',
          message: 'Cursor is older than retained event history; full resync required.',
          oldestRetainedEventId: eventBuffer[0].id,
        })}\n\n`,
      );
      res.end();
      return;
    }

    // Replay events strictly after the cursor, without gaps or duplicates.
    for (const event of eventBuffer) {
      const seq = parseCursor(event.id);
      if (seq === null || seq <= cursorSeq) continue;
      if (!matches(event)) continue;
      writeSseEvent(res, event);
    }
  }

  // Live broadcast: emit new events for this merchant/filter as they arrive.
  const onEvent = (event: StreamEvent): void => {
    if (!matches(event)) return;
    writeSseEvent(res, event);
  };
  liveSubscribers.add(onEvent);

  const heartbeat = setInterval(() => {
    res.write(`: heartbeat\n\n`);
  }, SSE_HEARTBEAT_MS);

  req.on('close', () => {
    clearInterval(heartbeat);
    liveSubscribers.delete(onEvent);
  });
});

const liveSubscribers = new Set<(event: StreamEvent) => void>();

/**
 * Publishes an event to the resumable stream buffer and live subscribers.
 * Exposed for internal callers that emit merchant webhook events.
 */
export function publishWebhookEvent(merchantId: string, eventType: string, data: unknown): StreamEvent {
  const event = recordEvent(merchantId, eventType, data);
  for (const subscriber of liveSubscribers) {
    subscriber(event);
  }
  return event;
}

/**
 * POST /v1/webhooks/deliveries/:id/redeliver
 * Triggers a one-time redelivery of a failed webhook.
 * Rate-limited to 10 redeliveries per hour per merchant.
 */
router.post('/deliveries/:id/redeliver', requireAuth, async (req: Request, res: Response) => {
  const merchantId = req.merchant!.id;
  const { id } = req.params;

  try {
    const delivery = await prisma.webhookDeliveryLog.findFirst({
      where: { id, merchantId },
    });

    if (!delivery) {
      return res.status(404).json({ error: 'delivery_not_found' });
    }

    const windowStart = new Date(Date.now() - REDELIVER_WINDOW_MS);
    const recentRedeliveries = await prisma.webhookDeliveryLog.count({
      where: {
        merchantId,
        redeliveredAt: { gte: windowStart },
      },
    });

    if (recentRedeliveries >= REDELIVER_LIMIT) {
      return res.status(429).json({
        error: 'rate_limited',
        message: `Redelivery is limited to ${REDELIVER_LIMIT} per hour per merchant.`,
      });
    }

    const updated = await prisma.webhookDeliveryLog.update({
      where: { id: delivery.id },
      data: {
        redeliveredAt: new Date(),
        attemptCount: { increment: 1 },
      },
    });

    // Enqueue the redelivery job for the worker to process.
    await prisma.webhookDeliveryJob.create({
      data: {
        deliveryLogId: delivery.id,
        merchantId,
        endpointUrl: delivery.endpointUrl,
        eventType: delivery.eventType,
        payload: delivery.payload,
        status: 'pending',
      },
    });

    return res.status(202).json({
      data: {
        id: updated.id,
        status: 'queued',
        attemptCount: updated.attemptCount,
        redeliveredAt: updated.redeliveredAt,
      },
    });
  } catch (err) {
    logger.error({ err, merchantId, deliveryId: id }, 'failed to redeliver webhook');
    return res.status(500).json({ error: 'internal_error' });
  }
});

export default router;
