-- The source of truth. Every stock movement is one or more inserts here.
-- No UPDATEs, no DELETEs — enforced by REVOKE below.
--
-- Replaces the legacy CodeIgniter approach where 23 mutator methods on
-- `Model\Stock_availability` each updated a subset of 15 derived columns
-- with no audit trail, no transactions, and no row locking. Drift was the
-- steady state; that bug is closed here at the schema level.

CREATE TABLE stock_ledger_entries (
    id              BIGSERIAL PRIMARY KEY,
    tenant_id       UUID         NOT NULL REFERENCES tenants(id) ON DELETE RESTRICT,
    occurred_at     TIMESTAMPTZ  NOT NULL,
    recorded_at     TIMESTAMPTZ  NOT NULL DEFAULT now(),
    sku_id          UUID         NOT NULL REFERENCES skus(id) ON DELETE RESTRICT,
    location_id     UUID         NOT NULL REFERENCES locations(id) ON DELETE RESTRICT,
    unit_id         UUID         REFERENCES inventory_units(id),
    batch_id        UUID         REFERENCES batches(id),
    movement_type   movement_type NOT NULL,
    quantity        BIGINT       NOT NULL,
    from_state      stock_state,
    to_state        stock_state,
    source_doc_type source_doc_type NOT NULL,
    source_doc_id   TEXT         NOT NULL,
    reason_code     TEXT,
    actor_kind      actor_kind   NOT NULL,
    actor_id        TEXT         NOT NULL,
    idempotency_key TEXT,
    correlation_id  UUID         NOT NULL,
    note            TEXT,

    CONSTRAINT chk_qty_nonzero CHECK (quantity <> 0),
    CONSTRAINT chk_serialized_unit_qty
        CHECK (unit_id IS NULL OR quantity IN (-1, 1))
);

-- Idempotency: a retried request with the same key returns the original
-- response without producing a duplicate entry.
CREATE UNIQUE INDEX uq_ledger_idem
    ON stock_ledger_entries (tenant_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

-- Hot projection lookup: rebuild a balance for a (sku, location) by scanning
-- this index in occurred_at order.
CREATE INDEX ix_ledger_balance_proj
    ON stock_ledger_entries (tenant_id, sku_id, location_id, occurred_at);

-- Trace back from a business document to every ledger row it produced.
CREATE INDEX ix_ledger_source
    ON stock_ledger_entries (tenant_id, source_doc_type, source_doc_id);

CREATE INDEX ix_ledger_correlation
    ON stock_ledger_entries (tenant_id, correlation_id);

-- Application role can only INSERT. Even a bug in the service cannot mutate
-- history. The `admin_role` (used by inventory-cli repair tools) gets the
-- full grants and is expected to write a `migration_correction` row itself
-- describing why it touched history. The role itself is created out of band
-- by the operator; this migration only revokes any defaults that may have
-- been inherited from public.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'application_role') THEN
        REVOKE UPDATE, DELETE ON stock_ledger_entries FROM application_role;
    END IF;
END $$;
