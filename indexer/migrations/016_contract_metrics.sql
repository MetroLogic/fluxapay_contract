-- Migration 016: per-contract event count metrics (Issue #1366).

CREATE TABLE IF NOT EXISTS contract_metrics (
  contract_id VARCHAR(255) NOT NULL,
  event_type VARCHAR(100) NOT NULL,
  count BIGINT NOT NULL DEFAULT 0,
  last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  PRIMARY KEY (contract_id, event_type)
);

CREATE INDEX IF NOT EXISTS idx_contract_metrics_contract_id ON contract_metrics (contract_id);

-- down
DROP INDEX IF EXISTS idx_contract_metrics_contract_id;
DROP TABLE IF EXISTS contract_metrics;
