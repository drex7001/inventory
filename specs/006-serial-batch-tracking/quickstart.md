# Quickstart: Serial and Batch Tracking

Status: Draft

## Prerequisites

Milestones 001 through 005 must be implemented and passing. M006 adds to the existing schema; it does not replace it.

## Local Setup

No new packages are required. From the repository root after implementing M006:

```bash
php artisan migrate:fresh --seed
```

Configure (no new env vars needed beyond M001):

```dotenv
INVENTORY_API_KEY=local-inventory-key
```

## Smoke Flow: Serialized SKU

Configure a SKU for serial tracking:

```bash
curl -X PATCH http://127.0.0.1:8000/api/inventory/skus/1/tracking \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{"tracking_type": "serial", "qc_routing": true}'
```

Receive two serialized units:

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/receipts \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: receipt-serial-001' \
  -d '{
    "sku_code": "SKU-SN-001",
    "location_code": "WH-A",
    "actor_ref": "user:5",
    "source_type": "purchase_order",
    "source_id": "PO-5001",
    "occurred_at": "2026-05-29T08:00:00Z",
    "serial_numbers": ["SN-0001", "SN-0002"]
  }'
```

Scan a unit:

```bash
curl 'http://127.0.0.1:8000/api/inventory/units/scan?serial=SN-0001' \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Expected response shows `state: quality_control` and `available: false` because `qc_routing` is true.

Pass QC for a unit (replace `{unit_id}` with the returned id):

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/units/{unit_id}/movements \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: qcpass-SN-0001' \
  -d '{
    "movement_type": "qc_pass",
    "actor_ref": "user:5",
    "occurred_at": "2026-05-29T09:00:00Z"
  }'
```

Scan again — unit is now `on_hand` and `available: true`.

## Smoke Flow: Batch SKU

Configure a SKU for batch tracking:

```bash
curl -X PATCH http://127.0.0.1:8000/api/inventory/skus/2/tracking \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{"tracking_type": "batch"}'
```

Receive two batches — note different expiry dates:

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/receipts \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: receipt-batch-001' \
  -d '{
    "sku_code": "SKU-BATCH-001",
    "location_code": "WH-A",
    "quantity": 50,
    "actor_ref": "user:5",
    "source_type": "purchase_order",
    "source_id": "PO-5002",
    "occurred_at": "2026-05-29T08:00:00Z",
    "batch_code": "LOT-2026-A",
    "expiry_date": "2027-03-01"
  }'
```

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/receipts \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: receipt-batch-002' \
  -d '{
    "sku_code": "SKU-BATCH-001",
    "location_code": "WH-A",
    "quantity": 30,
    "actor_ref": "user:5",
    "source_type": "purchase_order",
    "source_id": "PO-5003",
    "occurred_at": "2026-05-29T08:30:00Z",
    "batch_code": "LOT-2026-B",
    "expiry_date": "2026-09-01"
  }'
```

Read batches — FEFO order should list `LOT-2026-B` (expiry Sep 2026) before `LOT-2026-A` (expiry Mar 2027):

```bash
curl 'http://127.0.0.1:8000/api/inventory/batches?sku_code=SKU-BATCH-001' \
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

## Expected M006 Result

- Serial receipt creates per-unit rows; duplicate serial is rejected.
- QC routing holds units in `quality_control` state until `qc_pass` or `qc_fail`.
- Batch receipt creates batch rows with expiry; FEFO allocates earliest-expiry batch first.
- All 13 balance fields are populated by their corresponding movements.
- Replay verification covers all 13 fields and reports zero mismatches.
- Serialized transfer validates unit location and state before shipment proceeds.
