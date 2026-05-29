# Quickstart: Storefront Sync Outbox

Status: Draft

## Prerequisites

M001 through M004 must be implemented and all tests must pass before starting M005.

## Local Setup

From the repository root (assuming M001–M004 are already installed):

```bash
composer install
cp .env.example .env
php artisan key:generate
```

Add M005 configuration to `.env`:

```dotenv
OUTBOX_MAX_ATTEMPTS=5
OUTBOX_BASE_BACKOFF_SECONDS=30
OUTBOX_CLAIM_BATCH_SIZE=50
RECONCILIATION_INTERVAL_MINUTES=60
```

Run all migrations:

```bash
php artisan migrate:fresh --seed
```

## Smoke Flow

### 1. Record a stock receipt (triggers outbox emit)

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/receipts \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: receipt-SKU-001-WH-A-001' \
  -d '{
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "quantity": 10,
    "actor_ref": "user:1",
    "source_type": "purchase_order",
    "source_id": "PO-9001",
    "occurred_at": "2026-05-29T08:30:00Z"
  }'
```

Expected: outbox rows created for each qualifying storefront (visible in the outbox list endpoint).

### 2. List pending outbox rows

```bash
curl 'http://127.0.0.1:8000/api/inventory/outbox?status=pending' \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

### 3. Read a specific outbox row with its response history

```bash
curl http://127.0.0.1:8000/api/inventory/outbox/1 \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

### 4. Run the drain worker manually

```bash
php artisan inventory:outbox-drain
```

Expected: pending rows are claimed, dispatched (adapter returns `NotConfigured` for skeleton adapters in local dev — rows go to `dead` immediately), and response rows are written.

### 5. Retry a dead-lettered row

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/outbox/1/retry \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Expected: row status resets to `pending`.

### 6. Trigger reconciliation for a storefront

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/storefronts/SH-001/reconcile \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Expected: a `reconciliation_runs` row is created and diverged SKUs get `absolute_qty` outbox rows.

## Running the Drain Worker as a Scheduler

Add to `routes/console.php` or `app/Console/Kernel.php`:

```php
Schedule::command('inventory:outbox-drain')->everyMinute();
Schedule::command('inventory:outbox-reconcile')->hourly();
```

Start the scheduler:

```bash
php artisan schedule:run
```

Or run the drain worker continuously in development:

```bash
php artisan inventory:outbox-drain --loop
```

## Verification

After implementation, run:

```bash
vendor/bin/pint
php artisan test
npm run build
```

## Expected M005 Result

- Qualifying ledger writes produce outbox rows visible via the API.
- The drain worker processes rows with the `FakeChannelAdapter` in tests without errors.
- Dead-lettered rows can be retried via the API.
- Reconciliation detects and emits repairs for diverged quantities.
- No test makes a real HTTP call to any channel.
- SQLite test suite passes without `FOR UPDATE SKIP LOCKED`.
