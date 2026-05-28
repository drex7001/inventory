-- Outbox for outbound storefront sync. Every committed ledger entry that
-- affects a storefront-visible quantity emits one row here in the same
-- transaction. A worker drains it with FOR UPDATE SKIP LOCKED — canonical
-- Postgres job-queue pattern, no Kafka needed.
--
-- Replaces the legacy `stock_update_logs` table + `Queue::process_stock_update_logs`
-- polling loop in the CodeIgniter app.

CREATE TABLE inventory_outbox (
    id               BIGSERIAL PRIMARY KEY,
    tenant_id        UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    storefront_id    UUID NOT NULL REFERENCES storefronts(id),
    sku_id           UUID NOT NULL REFERENCES skus(id),
    delta            BIGINT,                          -- signed; null when absolute_qty is set
    absolute_qty     BIGINT,                          -- when non-null, use Set rather than Adjust
    request_id       UUID NOT NULL,                   -- channel-side idempotency
    available_after  TIMESTAMPTZ NOT NULL DEFAULT now(),
    attempts         INT NOT NULL DEFAULT 0,
    locked_by        TEXT,
    locked_until     TIMESTAMPTZ,
    status           outbox_status NOT NULL DEFAULT 'pending',
    last_error       TEXT,
    correlation_id   UUID NOT NULL,
    ledger_entry_id  BIGINT NOT NULL REFERENCES stock_ledger_entries(id),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT chk_outbox_payload CHECK (delta IS NOT NULL OR absolute_qty IS NOT NULL)
);

CREATE INDEX ix_outbox_claim
    ON inventory_outbox (storefront_id, available_after)
    WHERE status = 'pending';

CREATE INDEX ix_outbox_ledger
    ON inventory_outbox (ledger_entry_id);

CREATE TABLE outbox_responses (
    id               BIGSERIAL PRIMARY KEY,
    outbox_id        BIGINT NOT NULL REFERENCES inventory_outbox(id) ON DELETE CASCADE,
    received_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    channel_doc_id   TEXT,                            -- Shopify inventoryAdjustmentGroup.id, etc.
    http_status      INT,
    body             JSONB
);
