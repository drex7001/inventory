-- Inter-warehouse stock transfers. The ledger holds the truth (the
-- `TransferShipment` + `TransferReceipt` rows); this table holds the workflow
-- state and the back-references to those ledger rows.
--
-- Lifecycle:
--   pending  → processing  → in_transit  → completed
--      └──────────┴────────────┘
--                 └──────────── cancelled
--
-- The legacy `stock_transfers` table used raw integers (10/50/80/120)
-- compared all over the codebase — see Article XIII of the constitution.
-- Here the state is a typed enum and the legal transitions are enforced
-- by the Rust domain layer (`inventory_core::TransferState::transition`).

CREATE TABLE transfers (
    id                  UUID PRIMARY KEY,
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    from_location_id    UUID NOT NULL REFERENCES locations(id),
    to_location_id      UUID NOT NULL REFERENCES locations(id),
    state               transfer_state NOT NULL DEFAULT 'pending',
    description         TEXT,
    created_by          TEXT NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Ledger entry written at processing → in_transit. NULL until that
    -- transition occurs.
    shipment_entry_id   BIGINT REFERENCES stock_ledger_entries(id),
    -- Ledger entry written at in_transit → completed.
    receipt_entry_id    BIGINT REFERENCES stock_ledger_entries(id),

    CONSTRAINT chk_distinct_endpoints CHECK (from_location_id <> to_location_id),
    CONSTRAINT chk_in_transit_has_shipment CHECK (
        state IN ('pending', 'processing', 'cancelled') OR shipment_entry_id IS NOT NULL
    ),
    CONSTRAINT chk_completed_has_receipt CHECK (
        state <> 'completed' OR receipt_entry_id IS NOT NULL
    )
);

CREATE INDEX ix_transfers_open
    ON transfers (tenant_id, state)
    WHERE state IN ('pending', 'processing', 'in_transit');

CREATE INDEX ix_transfers_endpoints
    ON transfers (tenant_id, from_location_id, to_location_id);

-- Line items planned for the transfer. Adding an item before shipment is a
-- workflow concern, not a stock movement — the ledger sees nothing until the
-- shipment is recorded. `qty` is what's planned; reconciliation happens at
-- receipt time.
CREATE TABLE transfer_items (
    transfer_id  UUID NOT NULL REFERENCES transfers(id) ON DELETE CASCADE,
    sku_id       UUID NOT NULL REFERENCES skus(id),
    -- For serialized SKUs, the specific unit (1 row per unit). For non-
    -- serialized, NULL and `qty` carries the amount.
    unit_id      UUID REFERENCES inventory_units(id),
    qty          BIGINT NOT NULL CHECK (qty > 0),
    added_at     TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT chk_serialized_unit_qty_one CHECK (unit_id IS NULL OR qty = 1)
);

CREATE INDEX ix_transfer_items_transfer ON transfer_items (transfer_id);
CREATE INDEX ix_transfer_items_unit ON transfer_items (unit_id) WHERE unit_id IS NOT NULL;

ALTER TABLE transfers ENABLE ROW LEVEL SECURITY;
ALTER TABLE transfer_items ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_iso ON transfers
    USING (tenant_id = current_setting('app.tenant_id', true)::uuid);

-- transfer_items inherits its tenancy via the transfer it references; the
-- policy traverses to enforce.
CREATE POLICY tenant_iso ON transfer_items
    USING (
        EXISTS (
            SELECT 1 FROM transfers t
            WHERE t.id = transfer_items.transfer_id
              AND t.tenant_id = current_setting('app.tenant_id', true)::uuid
        )
    );
