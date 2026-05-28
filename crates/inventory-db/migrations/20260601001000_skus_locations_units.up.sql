-- Master data: SKUs, locations, and (for serialized goods) individual units.

CREATE TABLE skus (
    id               UUID PRIMARY KEY,
    tenant_id        UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    code             TEXT NOT NULL,
    supplier_sku     TEXT,
    name             TEXT NOT NULL,
    tracking         tracking_mode NOT NULL,
    has_expiry       BOOLEAN NOT NULL DEFAULT FALSE,
    warranty_months  SMALLINT,
    weight_grams     INTEGER,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, code)
);

CREATE INDEX ix_skus_supplier ON skus (tenant_id, supplier_sku) WHERE supplier_sku IS NOT NULL;

CREATE TABLE pools (
    id          UUID PRIMARY KEY,
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    code        TEXT NOT NULL,
    name        TEXT NOT NULL,
    UNIQUE (tenant_id, code)
);

CREATE TABLE locations (
    id                UUID PRIMARY KEY,
    tenant_id         UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    code              TEXT NOT NULL,
    name              TEXT NOT NULL,
    pool_id           UUID REFERENCES pools(id),
    sellable          BOOLEAN NOT NULL DEFAULT TRUE,
    kind              location_kind NOT NULL,
    -- Address & contact: optional because Virtual / Transit don't have them.
    street_address    TEXT,
    city              TEXT,
    province          TEXT,
    postal_code       TEXT,
    region            TEXT,
    telephone_1       TEXT,
    telephone_2       TEXT,
    -- Cities this location may fulfil orders to. Empty array = no restriction.
    -- Drives shipment routing (mirrors legacy `supplierfacility.fulfilable_cities`).
    fulfilable_cities TEXT[] NOT NULL DEFAULT '{}',
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, code)
);

CREATE INDEX ix_locations_pool ON locations (tenant_id, pool_id) WHERE pool_id IS NOT NULL;
CREATE INDEX ix_locations_fulfilable_cities ON locations USING GIN (fulfilable_cities);

CREATE TABLE batches (
    id          UUID PRIMARY KEY,
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    sku_id      UUID NOT NULL REFERENCES skus(id),
    code        TEXT NOT NULL,
    expiry      DATE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, sku_id, code)
);

CREATE TABLE inventory_units (
    id                UUID PRIMARY KEY,
    tenant_id         UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    sku_id            UUID NOT NULL REFERENCES skus(id),
    location_id       UUID NOT NULL REFERENCES locations(id),
    state             stock_state NOT NULL,
    batch_id          UUID REFERENCES batches(id),
    serial_number     TEXT,
    expiry            DATE,
    purchasing_price  NUMERIC(18, 4),
    received_at       TIMESTAMPTZ NOT NULL,
    shelf_code        TEXT,
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, sku_id, serial_number) DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX ix_units_state ON inventory_units (tenant_id, sku_id, location_id, state);
CREATE INDEX ix_units_serial ON inventory_units (tenant_id, serial_number) WHERE serial_number IS NOT NULL;
