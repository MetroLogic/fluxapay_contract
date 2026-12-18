-- Migration 016: ensure webhook endpoint event-type allowlist exists (Issue #1362).
-- Empty array means "receive all events".
ALTER TABLE webhook_endpoints
  ADD COLUMN IF NOT EXISTS event_types TEXT[] NOT NULL DEFAULT '{}';
