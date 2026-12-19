ALTER TABLE webhook_endpoints
  ADD COLUMN IF NOT EXISTS max_retries INTEGER NOT NULL DEFAULT 3,
  ADD COLUMN IF NOT EXISTS initial_delay_ms INTEGER NOT NULL DEFAULT 1000,
  ADD COLUMN IF NOT EXISTS backoff_multiplier DOUBLE PRECISION NOT NULL DEFAULT 2.0,
  ADD COLUMN IF NOT EXISTS max_delay_ms INTEGER NOT NULL DEFAULT 300000;

ALTER TABLE webhook_endpoints
  DROP CONSTRAINT IF EXISTS webhook_endpoints_max_retries_check,
  ADD CONSTRAINT webhook_endpoints_max_retries_check
    CHECK (max_retries BETWEEN 1 AND 20);

ALTER TABLE webhook_endpoints
  DROP CONSTRAINT IF EXISTS webhook_endpoints_initial_delay_ms_check,
  ADD CONSTRAINT webhook_endpoints_initial_delay_ms_check
    CHECK (initial_delay_ms BETWEEN 500 AND 60000);

ALTER TABLE webhook_endpoints
  DROP CONSTRAINT IF EXISTS webhook_endpoints_backoff_multiplier_check,
  ADD CONSTRAINT webhook_endpoints_backoff_multiplier_check
    CHECK (backoff_multiplier BETWEEN 1.0 AND 3.0);

ALTER TABLE webhook_endpoints
  DROP CONSTRAINT IF EXISTS webhook_endpoints_max_delay_ms_check,
  ADD CONSTRAINT webhook_endpoints_max_delay_ms_check
    CHECK (max_delay_ms >= 1);
