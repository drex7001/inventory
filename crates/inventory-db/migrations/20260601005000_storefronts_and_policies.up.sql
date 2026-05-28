-- Storefronts (channels) and the policies that decide how much of our stock
-- they get to display. Resolution order is: highest priority wins, ties
-- broken by specificity (sku+pool > sku > pool > tenant default).

CREATE TABLE storefronts (
    id                   UUID PRIMARY KEY,
    tenant_id            UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    code                 TEXT NOT NULL,
    name                 TEXT NOT NULL,
    kind                 channel_kind NOT NULL,
    pool_id              UUID REFERENCES pools(id),
    manage_stocks        BOOLEAN NOT NULL DEFAULT TRUE,
    default_location_id  UUID NOT NULL REFERENCES locations(id),
    credentials          JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, code)
);

-- M2M of storefronts ↔ locations the storefront can source from. The
-- `storefronts.default_location_id` column holds the primary fulfilment
-- choice; this table holds the full eligible set.
--
-- Location resolution order (see docs/warehouses.md):
--   1. Request names a location → use it (validated against this M2M).
--   2. Storefront's default_location_id → use it.
--   3. Otherwise → error. No silent fallback (constitution Article XI).
--
-- `is_primary` marks the row that corresponds to default_location_id; it's
-- denormalized for admin UI convenience and kept in sync by the storefront
-- repo on every default-location change.
CREATE TABLE storefront_locations (
    storefront_id  UUID NOT NULL REFERENCES storefronts(id) ON DELETE CASCADE,
    location_id    UUID NOT NULL REFERENCES locations(id),
    is_primary     BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (storefront_id, location_id)
);

CREATE UNIQUE INDEX uq_storefront_one_primary
    ON storefront_locations (storefront_id) WHERE is_primary;

CREATE TABLE channel_inventory_policies (
    id                  UUID PRIMARY KEY,
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    storefront_id       UUID NOT NULL REFERENCES storefronts(id) ON DELETE CASCADE,
    sku_id              UUID REFERENCES skus(id),         -- NULL = applies to all SKUs
    location_group_id   UUID REFERENCES pools(id),
    mode                JSONB NOT NULL,                    -- ChannelExposureMode discriminator
    priority            SMALLINT NOT NULL DEFAULT 100,
    active_from         TIMESTAMPTZ,
    active_to           TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX ix_policies_resolve
    ON channel_inventory_policies (tenant_id, storefront_id, sku_id, priority DESC);

-- Tenant-level safety stock default (per sku-location). Set by admins; never
-- changed by movements.
CREATE TABLE safety_stocks (
    tenant_id    UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    sku_id       UUID NOT NULL REFERENCES skus(id),
    location_id  UUID NOT NULL REFERENCES locations(id),
    qty          BIGINT NOT NULL DEFAULT 0 CHECK (qty >= 0),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, sku_id, location_id)
);
