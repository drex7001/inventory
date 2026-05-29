# Quickstart: Core Truth + Shadow Parity

Status: Draft

## Local Setup

From the repository root:

```bash
composer install
npm install
cp .env.example .env
php artisan key:generate
```

Configure:

```dotenv
INVENTORY_API_KEY=local-inventory-key
```

Run migrations after implementation:

```bash
php artisan migrate:fresh --seed
```

## Smoke Flow

Create an opening balance:

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/opening-balances \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: opening-SKU-001-WH-A' \
  -d '{
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "quantity": 25,
    "actor_ref": "migration:legacy",
    "source_type": "legacy_stock_availability",
    "source_id": "row-123",
    "occurred_at": "2026-05-29T00:00:00Z"
  }'
```

Read balances:

```bash
curl http://127.0.0.1:8000/api/inventory/balances?sku_code=SKU-001 \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Import a legacy snapshot:

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/legacy-snapshots \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "source_name": "legacy-mysql",
    "source_table": "stock_availability",
    "source_document": "snapshot-2026-05-29",
    "rows": [
      {
        "sku_code": "SKU-001",
        "location_code": "WH-A",
        "quantity": 25
      }
    ]
  }'
```

Verify parity:

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/legacy-snapshots/1/verify \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

## Verification

After implementation, run:

```bash
vendor/bin/pint
php artisan test
npm run build
```

## Expected M1 Result

- Opening balance and receipt writes create ledger entries.
- Balance reads show projected quantities.
- Snapshot imports do not change balances.
- Parity reports identify drift.
- Replay verification can prove balances are rebuildable.
