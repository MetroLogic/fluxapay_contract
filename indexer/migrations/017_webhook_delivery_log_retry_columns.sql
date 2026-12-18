-- Migration 017: persist pending webhook retries on delivery log (Issue #1363).
-- The database is the source of truth; in-memory timers are only schedulers.
ALTER TABLE webhook_delivery_log
  ADD COLUMN IF NOT EXISTS next_retry_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS payload JSONB,
  ADD COLUMN IF NOT EXISTS retry_count INT NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS last_error TEXT,
  ADD COLUMN IF NOT EXISTS pending BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX IF NOT EXISTS idx_webhook_delivery_log_pending_retry
  ON webhook_delivery_log (next_retry_at)
  WHERE pending = TRUE;
