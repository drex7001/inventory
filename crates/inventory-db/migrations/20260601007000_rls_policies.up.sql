-- Row-level security as defense in depth. Every domain table is gated by
-- tenant. The Axum middleware issues `SET LOCAL app.tenant_id = '...'` at
-- the start of every transaction; any query missing a `WHERE tenant_id =`
-- still returns zero rows because RLS filters them out.

ALTER TABLE skus                       ENABLE ROW LEVEL SECURITY;
ALTER TABLE locations                  ENABLE ROW LEVEL SECURITY;
ALTER TABLE pools                      ENABLE ROW LEVEL SECURITY;
ALTER TABLE batches                    ENABLE ROW LEVEL SECURITY;
ALTER TABLE inventory_units            ENABLE ROW LEVEL SECURITY;
ALTER TABLE stock_ledger_entries       ENABLE ROW LEVEL SECURITY;
ALTER TABLE inventory_balances         ENABLE ROW LEVEL SECURITY;
ALTER TABLE reservations               ENABLE ROW LEVEL SECURITY;
ALTER TABLE storefronts                ENABLE ROW LEVEL SECURITY;
ALTER TABLE channel_inventory_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE safety_stocks              ENABLE ROW LEVEL SECURITY;
ALTER TABLE inventory_outbox           ENABLE ROW LEVEL SECURITY;
ALTER TABLE api_keys                   ENABLE ROW LEVEL SECURITY;

-- Generic tenant policy applied to every table. The setting `app.tenant_id`
-- is set at txn start; if absent, no rows are visible.
DO $$
DECLARE
    t text;
BEGIN
    FOR t IN
        SELECT unnest(ARRAY[
            'skus', 'locations', 'pools', 'batches', 'inventory_units',
            'stock_ledger_entries', 'inventory_balances', 'reservations',
            'storefronts', 'channel_inventory_policies', 'safety_stocks',
            'inventory_outbox', 'api_keys'
        ])
    LOOP
        EXECUTE format(
            $f$ CREATE POLICY tenant_iso ON %I
                USING (tenant_id = current_setting('app.tenant_id', true)::uuid) $f$,
            t
        );
    END LOOP;
END $$;
