-- Soft holds with expiry. Reservations move stock from `available` to
-- `reserved` without touching `on_hand`. The reaper worker (see
-- `inventory-worker::reaper`) releases expired ones every 30s.

CREATE TABLE reservations (
    id              UUID PRIMARY KEY,
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    sku_id          UUID NOT NULL REFERENCES skus(id),
    location_id     UUID NOT NULL REFERENCES locations(id),
    qty             BIGINT NOT NULL CHECK (qty > 0),
    state           reservation_state NOT NULL DEFAULT 'pending',
    source_kind     TEXT NOT NULL,         -- 'cart' | 'pos' | 'order_hold' | 'transfer_hold'
    source_data     JSONB NOT NULL,        -- variant-specific fields (cart_id, order_id, …)
    expires_at      TIMESTAMPTZ,
    idempotency_key TEXT NOT NULL,
    created_by      TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, idempotency_key)
);

-- Reaper scan index: cheap because most reservations are not pending+expired.
CREATE INDEX ix_reservations_reaper
    ON reservations (expires_at)
    WHERE state = 'pending' AND expires_at IS NOT NULL;

CREATE INDEX ix_reservations_by_sku_loc
    ON reservations (tenant_id, sku_id, location_id, state);
