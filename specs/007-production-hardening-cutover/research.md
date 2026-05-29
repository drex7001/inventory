# Research Notes: Production Hardening + Cutover

Status: Draft

---

## Resolution of M001 Open Questions

These questions were left open in M001's research.md. Each has a recommended
answer below. Items flagged **NEEDS HUMAN DECISION** require a product or
operations owner to confirm before the M007 configuration step.

### Q1: Canonical default tenant code for TES production

**Recommended answer:** `tes`

Rationale: The M001 spec, plan, contracts, and all curl examples use `tes` as
the `X-Tenant-Code` header. The InventorySeeder seeds a tenant with code `tes`.
Using any other code would require changing every integration, test fixture, and
runbook written since M001. Consistency beats originality here.

Legacy pain it fixes: The legacy CodeIgniter app has no tenant concept at all;
stock queries do not filter by a business unit key. This means there is no
"wrong" legacy code to align with — the canonical choice is purely ours to make,
and `tes` is already baked in.

Flag: **NEEDS HUMAN DECISION** if TES ever runs multi-tenant for distinct legal
entities beyond the primary `tes` tenant. In that case, the seeded tenant code
should match the production business identifier exactly.

### Q2: Canonical legacy SKU and warehouse/location identifiers

**Recommended answer (SKUs):** The legacy `stock_availability` table uses a
string `product_code` column that corresponds to our `sku_code`. The mapping
is direct: `stock_availability.product_code` maps to `skus.sku_code`. No
transformation is required provided the new system was seeded from the same
source. Any rows in `stock_availability` where `product_code` does not match an
`skus.sku_code` are classified `unmapped_reference` in parity drift reports.

**Recommended answer (locations):** The legacy table uses a `warehouse_code`
string. The mapping is `stock_availability.warehouse_code` to
`locations.location_code`. The legacy app also uses a numeric `warehouses_id`
column for joins; the live connector must resolve by `warehouse_code` string,
not by numeric id, to survive legacy schema changes.

Rejected alternative: Map by numeric `warehouses_id`. This creates a hidden
dependency on the legacy `warehouses` table's auto-increment primary keys, which
cannot be assumed stable across environments.

Legacy pain it fixes: The legacy `stock_availability` table joined `warehouses`
by integer id through multiple layers of `Stock_audit_lib.php`. Numeric id
mismatches between environments caused silent wrong-warehouse reads that were
never detected because the code did not validate the join result.

Flag: **NEEDS HUMAN DECISION** — a data owner must confirm that `product_code`
and `warehouse_code` are populated consistently with no NULL or empty-string
rows before the live connector is enabled in staging.

### Q3: Which legacy statuses feed opening balance snapshots

**Recommended answer:** Include rows from `stock_availability` where the row
represents physically present, saleable or reserved stock. Specifically:

- `status IN ('available', 'reserved', 'committed')` maps to `on_hand`.
- `status = 'damaged'` maps to the `damaged` bucket (does not count as
  available; see Q4).
- `status = 'in_transit'` is excluded from opening balances (see M003 for
  transfer handling; in-transit stock is tracked via transfer orders, not
  opening balance writes).
- `status IN ('lost', 'write_off', 'disposed')` is excluded from opening
  balances (zero-balance outcome).

Rejected alternative: Import all non-zero rows regardless of status. This would
inflate `on_hand` with stock that the business already wrote off, producing
immediate phantom drift on the first parity run.

Legacy pain it fixes: The legacy `stock_availability` table had ~15 manually-
maintained columns where status semantics were inconsistently applied. The
`status` column was a raw integer or free-text string compared in dozens of
`if/switch` blocks across `application/libraries/Stock_audit_lib.php`,
`application/models/Stock_model.php`, and controller logic. There was no
canonical list of "valid opening balance statuses"; each new feature added its
own comparison string. This migration decision creates the canonical list for
the first time.

Flag: **NEEDS HUMAN DECISION** — the exact set of legacy status codes must be
confirmed with the inventory lead before the first opening balance import. The
live connector can be tested with this list in staging.

### Q4: Damaged and lost quantities and their effect on on_hand

**Recommended answer:** Damaged and lost quantities are **classified inside
on_hand** rather than subtracted from it. They reduce `sellable` but do not
change `on_hand`.

Definition:
```
sellable = max(on_hand - reserved - committed - damaged - lost - safety_stock, 0)
```

`on_hand` represents physical custody. If stock is physically at the warehouse
but classified as damaged, it is still in custody; `on_hand` should reflect
that. Removing it from `on_hand` would make the total physical stock count
reconcile incorrectly against a warehouse count sheet.

Rejected alternative: Subtract damaged and lost from `on_hand` at the time the
classification is made. This was the implicit behavior in parts of the legacy
`Stock_audit_lib.php` and produced negative `sellable_qty` values that the
legacy code silently clamped to zero. The M001 balance migration (from the Rust
spec) explicitly adds CHECK constraints ensuring `damaged >= 0` and `on_hand >=
0` as separate columns; that design supports the "classified inside" model.

Legacy pain it fixes: The legacy `stock_availability` table had `damaged_qty`
and `sellable_qty` as independently editable columns with no constraint tying
them together. Manual edits to `damaged_qty` routinely failed to update
`sellable_qty`, producing permanent phantom sellable stock. The formula above
makes `sellable` a derived value, removing the column-update problem entirely.

### Q5: Actors to seed for migration, system jobs, and integrations

**Recommended answer:** Seed the following actors:

| `type`      | `external_ref`          | `name`                         | Purpose                                        |
|-------------|-------------------------|--------------------------------|------------------------------------------------|
| `migration` | `migration:legacy`      | Legacy Opening Balance Import  | Opening balance imports from `stock_availability` |
| `system`    | `system:projector`      | Balance Projector Worker       | Automated balance projection updates           |
| `system`    | `system:reaper`         | Reservation Reaper Worker      | Expired reservation cleanup                    |
| `system`    | `system:parity`         | Parity Verifier                | Scheduled and manual parity runs               |
| `system`    | `system:legacy-connector`| Live Legacy Connector         | Continuous drift report generation             |
| `integration`| `integration:pos`      | POS Integration                | POS terminal stock writes                      |
| `integration`| `integration:shopify`  | Shopify Sync                   | Storefront sync outbox actor                   |
| `integration`| `integration:daraz`    | Daraz Sync                     | Daraz sync outbox actor                        |

Rationale: The ledger requires an `actor_id` on every entry. Without seeded
actors for system jobs and integrations, the seeder and test helpers must create
actors inline, which produces inconsistent `external_ref` values across
environments. Seeding canonical actors means the actor lookup is deterministic.

Rejected alternative: Create actors on demand. This was implicitly allowed in
M001 but leads to duplicate actor rows (two integration deployments both create
`integration:pos`) and makes audit logs ambiguous.

Legacy pain it fixes: The legacy `stock_availability` update logs had no concept
of actor attribution. The `created_by` field in the transfers table was a free-
text string with no foreign key. Incident investigation regularly could not
determine whether a change was made by a human, a job, or a sync script.

Flag: **NEEDS HUMAN DECISION** — confirm the exact `external_ref` strings with
the integrations team so that POS and storefront clients use matching values.

---

## Decision: Postgres-Specific Migrations Guarded by Driver Check

**Rationale:**

M001–M006 kept every migration SQLite-portable. That was the right call: the
test suite ran fast, required no infrastructure, and proved domain rules in
isolation. The cost was deferring three features that only Postgres can provide:
Row-Level Security, advisory lock functions, and `FOR UPDATE SKIP LOCKED`.

In M007, these features are no longer optional — they are blocking production
readiness. But the M001–M006 SQLite test surface is still valuable for fast
feedback on domain rules. The resolution is to guard the Postgres-only migrations
behind an environment/driver check.

Implementation strategy:

1. Name Postgres-specific migrations with a `_pg` suffix (e.g.,
   `2026_07_01_000001_enable_rls_pg.php`).
2. At the top of each such migration's `up()` method, check `DB::getDriverName()
   === 'pgsql'`; if false, skip the body entirely and return. The migration is
   recorded as run but is a no-op on SQLite.
3. The reverse `down()` method applies the same guard.
4. Add a Pest `@group postgres` annotation to tests that exercise RLS or advisory
   lock behavior. These tests are skipped when `DB_CONNECTION=sqlite`.
5. A second CI lane (`DB_CONNECTION=pgsql`) runs the full suite including
   `@group postgres` tests. This lane uses a Postgres 15 service container.

Rejected alternative: Require Postgres for all tests from M007 onward. This
would break the fast feedback cycle for developers without a local Postgres
installation and inflate CI time. The `@group` annotation strategy costs a few
test conditionals but preserves the two-minute SQLite run for all domain logic.

Legacy pain it fixes: The legacy CodeIgniter stack ran exclusively on MySQL with
no test isolation mechanism. A database change in any environment affected every
developer. The dual-lane test strategy is the first time TES inventory has had
an isolated environment for testing database-specific production features.

---

## Decision: Row-Level Security Before Cutover

**Rationale:**

The question is: why defer RLS until M007 instead of enabling it in M001?

In M001, the schema was not stable. Tables were being added in each milestone
(reservations in M002, transfers in M003, storefronts in M004, outbox in M005,
inventory units in M006). Enabling RLS on a table requires knowing its final
shape and its tenant isolation pattern. Adding RLS incrementally across six
milestones would have created migration dependencies and broken the portability
decisions already in place.

More practically: in shadow mode, a cross-tenant data leak has no production
consequence. The risk does not materialize until the system handles production
writes. M007 is the exactly correct time to introduce RLS — after the schema is
stable and before production writes begin.

Rejected alternative: Enable RLS on each table as it was introduced in M001–M006.
This would have required a Postgres test environment from the start, and would
have created six milestone-specific RLS enablement migrations spread across the
codebase. Batching in M007 is simpler and does not create a gap, because the gap
only matters when production writes are live.

Legacy pain it fixes: The legacy MySQL `stock_availability` table had no row-
level access control. Any connected user could SELECT or UPDATE any tenant's
rows. The only boundary was application code. In a shared-server deployment,
this meant a bug in one tenant's code path could corrupt another tenant's
stock. RLS is the database-enforced boundary that makes multi-tenancy safe at
the persistence layer.

---

## Decision: Advisory Locks Replace M002 Row Locks

**Rationale:**

M002 used a portable row-level lock to prevent the balance check/update race on
the reservation hot path. The implementation was `FOR UPDATE` on the
`inventory_balances` row. This works correctly but has a subtle cost under
contention: if the locked row has any correlated index entries that are shared
with adjacent rows (e.g., a partial index on `(tenant_id, sku_id, state)`), the
lock can escalate beyond the single target row in some query plans.

`pg_advisory_xact_lock(bigint)` is a transaction-scoped lock on a hash key
derived from (tenant, SKU, location). It is guaranteed to be scoped to exactly
that combination and nothing else. It does not take any table lock. Two
concurrent writes for different (tenant, SKU, location) combinations run fully
in parallel; only writes for the same combination serialize. The M002 `FOR
UPDATE` cannot make this guarantee because it depends on the query planner.

The hash function `inv_lock_key` uses `hashtextextended`, which produces a 64-
bit key from the concatenated UUID strings. The probability of a collision
across all (tenant, SKU, location) triples in a single production deployment is
negligible; the same hash function was used in the Rust design.

Rejected alternative: Keep the M002 `FOR UPDATE` pattern and tune query plans to
minimize collateral locking. This is fragile: the locking behavior changes when
indexes are added or Postgres planner costs change. Advisory locks have
deterministic scope by design.

Legacy pain it fixes: The legacy `Stock_model.php` had no locking on the
`stock_availability` table. Under concurrent POS sales, the legacy system could
accept two sales of the same item from different terminals, both reading the
pre-decrement `available_qty`, producing a double-sale. This was discovered
periodically by physical stock counts that showed negative available quantities
in the database (which the legacy code clamped to zero on read). Advisory locks
make the double-sale structurally impossible.

---

## Decision: Continuous Live Connector (Read-Only)

**Rationale:**

M001 used imported snapshot files for parity. That was appropriate during the
development phase: it decoupled the test suite from live infrastructure and
allowed any developer to create a parity run without database credentials.

For the cutover exit gate, snapshot imports are insufficient. The seven-
consecutive-business-day zero-drift criterion must be measured against live
production data, not stale snapshots. A snapshot taken at 09:00 will show
phantom drift by 09:30 because the legacy system continues writing. Continuous
live reads close the window from hours to minutes.

The connector is read-only for two reasons: (1) Writing to the legacy MySQL
database from the new service would couple the two systems in a way that makes
rollback dangerous — a rollback would need to undo writes to both systems. (2)
The legacy MySQL connection may have limited write permissions; read-only
enforces this at the driver level, not just application code.

Rejected alternative: Continue with manual snapshot uploads during the cutover
window. This places an operational burden on the team (uploading snapshots every
15 minutes around the clock during the shadow window) and introduces human error
into the gate measurement.

Legacy pain it fixes: The legacy CodeIgniter system's parity checking was a
cron-based `Queue::process_stock_update_logs` loop that compared counts of
`stock_update_logs` rows against expected quantities. It was frequently behind
by hours during peak periods and had no concept of "drift" — it only checked
counts, not values. The live connector produces per-row, per-field drift
classification that tells the team exactly which SKUs are drifting and by how
much.

---

## Decision: Dual-Write Strategy (New Service First)

**Rationale:**

During `dual_write` phase, stock writes hit the new service first. If the new
service accepts the write, the write is also applied to the legacy MySQL path.
If the legacy write fails, the new service's write is retained as authoritative
and the failure is logged.

The alternative (legacy first, new service second) would keep the legacy system
authoritative and make the new service a follower. This defeats the purpose of
dual-write: the goal is to prove the new service produces correct results, not
to keep the legacy system healthy. If the new service is authoritative during
dual-write, failures surface as parity drift, which is precisely the signal we
need to observe.

The consequence is that a legacy write failure during `dual_write` creates
drift. That drift appears in the continuous parity run within 15 minutes and
resets the gate clock. This is the correct behavior: it surfaces infrastructure
or schema incompatibilities between the two systems before the primary phase
removes the fallback.

Rejected alternative: Synchronous two-phase commit across MySQL and Postgres.
This would require an XA transaction coordinator, which neither the legacy
CodeIgniter app nor Laravel's default database layer supports without substantial
custom infrastructure. The async drift-detection approach is far simpler and is
sufficient given the 15-minute parity cycle.

Legacy pain it fixes: The legacy system had no dual-write capability. Each system
that consumed inventory was effectively its own system of record, with
reconciliation happening through nightly batch jobs. The dual-write phase is the
first time TES inventory has had a formally managed transition between two
systems rather than a flag-day cutover.

---

## Decision: Per-Tenant/Per-SKU Phased Rollout

**Rationale:**

Flipping all tenants (and all SKUs within a tenant) simultaneously is the
highest-risk cutover strategy. If a bug surfaces post-cutover, the blast radius
is the entire inventory. Per-tenant and per-SKU phasing allows the team to start
with low-velocity SKUs or a test tenant, validate the behavior, and expand.

The `cutover_phases` table holds a row per (tenant, phase). A separate
`cutover_sku_overrides` table (optional) allows individual SKUs within a tenant
to be in a different phase than the tenant default. The write path resolves phase
at the SKU level: if a SKU override exists, it takes precedence; otherwise, the
tenant phase applies.

Rejected alternative: Per-tenant only, no per-SKU. This is simpler but forces a
tenant-wide cutover even for tenants with hundreds of SKUs and heterogeneous
risk profiles (seasonal SKUs, high-velocity SKUs, serialized units).

Legacy pain it fixes: The legacy system had a single feature flag for enabling
the new stock model globally (a `$config['use_new_inventory']` key). This
flag-day approach was the reason the legacy system was never successfully cut
over in previous attempts — there was no safe intermediate state between
"completely off" and "completely on".

---

## Open Question: Dual-Write Adapter Location

**Status: NEEDS HUMAN DECISION before M007 implementation.**

The dual-write adapter can live in two places:

Option A: In the Laravel inventory service. The service writes to its own
Postgres database, then calls the legacy MySQL `stock_availability` table via a
second database connection. This keeps the adapter code in one place but gives
the new service write access to the legacy MySQL database.

Option B: In the CodeIgniter application. The legacy app is modified to call the
new service's API for writes during `dual_write` phase, and falls back to its
own MySQL path if the new service is unavailable. This requires changes to the
legacy codebase but avoids giving the new service MySQL write access.

Recommended: Option A for engineering simplicity, provided the MySQL write
permission is tightly scoped to the `stock_availability` table only and is
revoked when `primary` phase begins.

---

## Open Question: Connection Pool Permissions for SET LOCAL

**Status: NEEDS HUMAN DECISION before Postgres deployment.**

`SET LOCAL app.tenant_id` requires that the connection pool user has permission
to set configuration parameters. On managed Postgres (RDS, Cloud SQL, Supabase),
this permission is typically granted by default but must be confirmed. If the
pool uses a restricted role, a `GRANT SET ON PARAMETER app.tenant_id TO
<app_role>` statement must be added to the initialization migration.
