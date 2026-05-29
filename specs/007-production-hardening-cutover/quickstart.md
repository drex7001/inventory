# Quickstart: Production Hardening + Cutover

Status: Draft

## Prerequisites

M001–M006 must be implemented and their tests passing before starting M007.

```bash
php artisan test --exclude-group postgres
# All tests must pass before M007 begins.
```

## Local Setup

All M001 setup applies. Add the following to `.env`:

```dotenv
# Postgres-specific (required for @group postgres tests and staging)
DB_CONNECTION=pgsql
DB_HOST=127.0.0.1
DB_PORT=5432
DB_DATABASE=inventory
DB_USERNAME=inventory_app
DB_PASSWORD=secret

# Legacy MySQL connector (read-only; set for staging; may be empty locally)
LEGACY_MYSQL_DSN=mysql:host=legacy-db;dbname=legacy_inventory
LEGACY_MYSQL_USERNAME=inventory_readonly
LEGACY_MYSQL_PASSWORD=readonly_secret

# M007 auth
INVENTORY_API_KEY_GRACE_PERIOD_ENDS=2026-09-01
```

Run migrations:

```bash
php artisan migrate:fresh --seed
```

On SQLite (default local), the Postgres-only migrations (RLS, advisory locks)
are silently skipped. Everything else runs normally.

## Smoke Flow

### Create a per-tenant API key

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/api-keys \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "name": "POS Integration",
    "scopes": ["inventory.read", "inventory.write"]
  }'
```

Save the `raw_key` from the response — it is shown only once.

### Check health

```bash
curl http://127.0.0.1:8000/api/inventory/health/live
curl http://127.0.0.1:8000/api/inventory/health/ready
```

No `X-Inventory-Api-Key` header required.

### Check cutover status

```bash
curl http://127.0.0.1:8000/api/inventory/cutover/status \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: <your-per-tenant-key>'
```

Expected while shadow gate is not yet passed:

```json
{
  "data": {
    "phase": "shadow",
    "gate_status": {
      "passed": false,
      "consecutive_clean_days": 0,
      "required_days": 7
    }
  }
}
```

### Attempt advance (gate not passed)

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/cutover/advance \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: <your-per-tenant-key>'
```

Expected response `422`:

```json
{
  "error": {
    "code": "inventory.cutover.gate_not_passed",
    "message": "Shadow gate requires 7 consecutive clean business days. Current: 0."
  }
}
```

### Trigger a manual parity run

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/legacy-connector/run \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: <your-per-tenant-key>'
```

Expected response `202` (accepted; poll the run for completion):

```json
{
  "data": {
    "run_id": 1,
    "status": "running",
    "started_at": "2026-07-01T10:00:00Z"
  }
}
```

### Check metrics

```bash
curl http://127.0.0.1:8000/api/inventory/metrics \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: <your-per-tenant-key>'
```

## Running the Postgres CI Lane

Set up a Postgres database and run:

```bash
DB_CONNECTION=pgsql \
DB_HOST=127.0.0.1 \
DB_PORT=5432 \
DB_DATABASE=inventory_test \
DB_USERNAME=inventory_test \
DB_PASSWORD=test \
php artisan test --group postgres
```

Or run all tests on Postgres:

```bash
DB_CONNECTION=pgsql ... php artisan test
```

The RLS and advisory lock tests in `tests/Feature/Inventory/RlsTest.php` and
`AdvisoryLockTest.php` require Postgres and are skipped on SQLite.

## Verification

After implementation, run:

```bash
vendor/bin/pint
php artisan test --exclude-group postgres    # SQLite suite
php artisan test --group postgres            # Postgres-specific suite
npm run build
```

## Expected M007 Result

- Per-tenant API keys are issued and the shared key is accepted during grace
  period, rejected after.
- Health and readiness endpoints respond correctly.
- Cutover status shows `shadow` with gate progress.
- A manual parity run records a `legacy_connector_runs` row and a drift report.
- After seven consecutive clean parity runs across business days, advance to
  `dual_write` is permitted.
- After seven more consecutive clean days in `dual_write`, advance to `primary`
  is permitted.
- Rolling back from `dual_write` reverts to `shadow` with a recorded event.
- On Postgres: RLS blocks cross-tenant reads; advisory locks serialize hot-row
  balance writes.
