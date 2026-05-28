-- Cached projection of the ledger. Rebuildable at any point from
-- `stock_ledger_entries`. Replaces legacy `stock_availability` with 15
-- always-drifting columns.
--
-- Non-negative CHECKs are the tripwire: `application/libraries/Stock_audit_lib.php`
-- showed the legacy system happily produces negative `sellable_qty`. Here a
-- bug in `apply_to_balance` raises the constraint and aborts the transaction.

CREATE TABLE inventory_balances (
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    sku_id              UUID NOT NULL REFERENCES skus(id),
    location_id         UUID NOT NULL REFERENCES locations(id),
    on_hand             BIGINT NOT NULL DEFAULT 0,
    available           BIGINT NOT NULL DEFAULT 0,
    committed           BIGINT NOT NULL DEFAULT 0,
    reserved            BIGINT NOT NULL DEFAULT 0,
    picked              BIGINT NOT NULL DEFAULT 0,
    packaged            BIGINT NOT NULL DEFAULT 0,
    in_transfer         BIGINT NOT NULL DEFAULT 0,
    damaged             BIGINT NOT NULL DEFAULT 0,
    quality_control     BIGINT NOT NULL DEFAULT 0,
    lost                BIGINT NOT NULL DEFAULT 0,
    returned_pending    BIGINT NOT NULL DEFAULT 0,
    backordered         BIGINT NOT NULL DEFAULT 0,
    safety_stock        BIGINT NOT NULL DEFAULT 0,
    incoming            BIGINT NOT NULL DEFAULT 0,
    last_entry_id       BIGINT REFERENCES stock_ledger_entries(id),
    last_movement_at    TIMESTAMPTZ,
    version             BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (tenant_id, sku_id, location_id),

    CONSTRAINT chk_balance_nonneg CHECK (
        on_hand >= 0
        AND available >= 0
        AND committed >= 0
        AND reserved >= 0
        AND picked >= 0
        AND packaged >= 0
        AND in_transfer >= 0
        AND damaged >= 0
        AND quality_control >= 0
        AND lost >= 0
        AND returned_pending >= 0
        AND backordered >= 0
        AND safety_stock >= 0
        AND incoming >= 0
    )
);

CREATE INDEX ix_balances_lookup ON inventory_balances (tenant_id, sku_id);
