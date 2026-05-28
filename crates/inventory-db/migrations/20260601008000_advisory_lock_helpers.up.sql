-- Advisory-lock helper used by the reservation/commit hot path. Hashes
-- (tenant, sku, location) into a 64-bit key for `pg_advisory_xact_lock`.
-- Holding it serialises updates to a single (sku, location) hot row without
-- blocking the rest of the table.

CREATE OR REPLACE FUNCTION inv_lock_key(
    p_tenant     UUID,
    p_sku        UUID,
    p_location   UUID
) RETURNS BIGINT
LANGUAGE sql IMMUTABLE AS $$
    SELECT hashtextextended(
        p_tenant::text || ':' || p_sku::text || ':' || p_location::text,
        0
    )
$$;

-- Convenience: takes the lock for the rest of the transaction.
CREATE OR REPLACE FUNCTION inv_lock_balance(
    p_tenant     UUID,
    p_sku        UUID,
    p_location   UUID
) RETURNS VOID
LANGUAGE sql AS $$
    SELECT pg_advisory_xact_lock(inv_lock_key(p_tenant, p_sku, p_location))
$$;
