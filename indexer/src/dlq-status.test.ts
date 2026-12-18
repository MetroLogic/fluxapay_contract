import { describe, expect, it, jest } from "@jest/globals";
import { Database } from "./database";

describe("Database.getDlqStatus (issue #1365)", () => {
  it("groups DLQ rows by event type with counts and last error", async () => {
    const fakeDb = {
      execute: jest.fn(async () => ({
        rows: [
          {
            event_type: "payment.confirmed",
            count: 2,
            last_error: "timeout",
            last_failed_at: "2026-01-02T00:00:00.000Z",
          },
          {
            event_type: "dispute.opened",
            count: 1,
            last_error: "schema mismatch",
            last_failed_at: "2026-01-03T00:00:00.000Z",
          },
        ],
      })),
    };

    const db = Object.create(Database.prototype) as any;
    db.db = fakeDb;

    const status = await db.getDlqStatus();

    expect(status.total).toBe(3);
    expect(status.byType["payment.confirmed"]).toEqual({
      count: 2,
      lastError: "timeout",
      lastFailedAt: "2026-01-02T00:00:00.000Z",
    });
    expect(status.byType["dispute.opened"]).toEqual({
      count: 1,
      lastError: "schema mismatch",
      lastFailedAt: "2026-01-03T00:00:00.000Z",
    });
  });
});
