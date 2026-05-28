-- Tenants and authentication actors. tenant_id is the column on every domain
-- row; RLS policies (see 20260601007000_rls_policies.up.sql) gate every query
-- on this column.

CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS "pgcrypto";

CREATE TABLE tenants (
    id          UUID PRIMARY KEY,
    code        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- API keys (service-to-service auth). Hashed with argon2id; prefix lets the
-- admin UI display the last-4 chars without storing the secret.
CREATE TABLE api_keys (
    id              UUID PRIMARY KEY,
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    prefix          TEXT NOT NULL UNIQUE,
    hashed_secret   TEXT NOT NULL,
    scopes          TEXT[] NOT NULL DEFAULT '{}',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at      TIMESTAMPTZ
);

-- Postgres enums shared across the schema. The application-level enums in
-- `inventory-core` map to these via `inventory-db::sql_mapping`.

CREATE TYPE actor_kind AS ENUM ('user', 'service', 'system');

CREATE TYPE source_doc_type AS ENUM (
    'order', 'purchase_order', 'grn', 'transfer', 'adjustment',
    'return', 'reservation', 'pos_sale', 'migration'
);

CREATE TYPE stock_state AS ENUM (
    'on_hand', 'committed', 'reserved', 'picked', 'packaged',
    'in_transfer', 'quality_control', 'damaged', 'lost',
    'returned_pending_inspection', 'backordered', 'shipped',
    'returned_to_supplier'
);

CREATE TYPE movement_type AS ENUM (
    'receipt', 'supplier_return_receipt', 'customer_return_receipt',
    'transfer_receipt', 'opening_balance',
    'sale_shipment', 'pos_sale', 'supplier_return_shipment',
    'transfer_shipment', 'loss_write_off', 'damage_write_off',
    'reserve', 'release_reservation', 'commit_', 'release_commitment',
    'qc_pass', 'qc_fail',
    'mark_damaged', 'mark_undamaged', 'mark_lost', 'mark_found',
    'adjust_in', 'adjust_out', 'rack', 'unrack'
);

CREATE TYPE tracking_mode AS ENUM ('serial', 'batch', 'quantity');

-- Supplier facilities are deliberately NOT a location kind. The legacy
-- `supplierfacility` table conflated owned warehouses (suppliers_id = 274) with
-- supplier facilities via a magic id; constitution Article XI forbids that. A
-- separate `suppliers` master-data table is added later if needed.
CREATE TYPE location_kind AS ENUM ('warehouse', 'store', 'virtual', 'transit');

CREATE TYPE channel_kind AS ENUM ('shopify', 'daraz', 'woocommerce', 'manual', 'pos');

CREATE TYPE reservation_state AS ENUM ('pending', 'committed', 'released', 'expired');

CREATE TYPE outbox_status AS ENUM ('pending', 'in_flight', 'done', 'dead');

CREATE TYPE transfer_state AS ENUM ('pending', 'processing', 'in_transit', 'completed', 'cancelled');
