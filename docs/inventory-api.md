# Inventory API

M001 exposes an internal inventory API under `/api/inventory`.

Required headers:

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: local-inventory-key
```

Stock write endpoints also require:

```http
Idempotency-Key: unique-tenant-scoped-key
```

## Opening Balance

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
    "source_id": "row-123"
  }'
```

## Receipt

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/receipts \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: receipt-SKU-001-WH-A-1' \
  -d '{
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "quantity": 10,
    "actor_ref": "user:12",
    "source_type": "purchase_order",
    "source_id": "PO-9001"
  }'
```

## Adjustment

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/adjustments \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: adjustment-SKU-001-WH-A-1' \
  -d '{
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "direction": "out",
    "quantity": 2,
    "reason_code": "cycle_count",
    "actor_ref": "user:12"
  }'
```

## Reads And Verification

```bash
curl 'http://127.0.0.1:8000/api/inventory/balances?sku_code=SKU-001&location_code=WH-A' \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'

curl 'http://127.0.0.1:8000/api/inventory/ledger?movement_type=receipt' \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'

php artisan inventory:replay-verify --tenant=tes
```

Legacy snapshot parity:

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
      {"sku_code": "SKU-001", "location_code": "WH-A", "quantity": 33}
    ]
  }'

curl -X POST http://127.0.0.1:8000/api/inventory/legacy-snapshots/1/verify \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```
