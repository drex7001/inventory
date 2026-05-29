# Quickstart: Transfers + In-Transit Stock

Status: Draft

## Prerequisites

Milestones 001 and 002 must be implemented and passing before starting M003 work. The ledger writer, balance projector, and idempotency services must be stable.

## Local Setup

No additional dependencies beyond M001/M002. From the repository root:

```bash
composer install
npm install
cp .env.example .env
php artisan key:generate
```

Run migrations after M003 implementation:

```bash
php artisan migrate:fresh --seed
```

## Smoke Flow

### 1. Create a transfer

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/transfers \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: xfer-2026-05-29-001' \
  -d '{
    "from_location_code": "WH-A",
    "to_location_code": "WH-B",
    "actor_ref": "user:12",
    "description": "Weekly replenishment from main warehouse"
  }'
```

Response `201`:

```json
{
  "data": {
    "transfer_id": "01J...",
    "state": "pending",
    "from_location_code": "WH-A",
    "to_location_code": "WH-B",
    "correlation_id": "corr-..."
  },
  "meta": { "idempotent_replay": false }
}
```

### 2. Add items

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/transfers/01J.../items \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "actor_ref": "user:12",
    "items": [
      { "sku_code": "SKU-001", "qty": 10 },
      { "sku_code": "SKU-002", "qty": 5 }
    ]
  }'
```

Response `200`:

```json
{
  "data": {
    "transfer_id": "01J...",
    "state": "processing",
    "items": [
      { "sku_code": "SKU-001", "qty": 10, "serial_number": null },
      { "sku_code": "SKU-002", "qty": 5, "serial_number": null }
    ]
  },
  "meta": {}
}
```

### 3. Ship the transfer

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/transfers/01J.../ship \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "idempotency_key": "xfer-2026-05-29-001-ship",
    "actor_ref": "user:12"
  }'
```

Response `200`:

```json
{
  "data": {
    "transfer_id": "01J...",
    "state": "in_transit",
    "shipment_entry_id": 4201
  },
  "meta": { "idempotent_replay": false }
}
```

Check origin balance (WH-A): `on_hand` decreases, `in_transfer` increases.

### 4. Receive the transfer

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/transfers/01J.../receive \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "idempotency_key": "xfer-2026-05-29-001-receive",
    "actor_ref": "user:34",
    "lines": [
      { "sku_code": "SKU-001", "received_qty": 10 },
      { "sku_code": "SKU-002", "received_qty": 4 }
    ]
  }'
```

Response `200`:

```json
{
  "data": {
    "transfer_id": "01J...",
    "state": "completed",
    "receipt_entry_id": 4202,
    "discrepancies": [
      {
        "sku_code": "SKU-002",
        "expected_qty": 5,
        "received_qty": 4,
        "adjust_entry_id": 4203
      }
    ]
  },
  "meta": { "idempotent_replay": false }
}
```

SKU-002 discrepancy: `transfer_receipt` for qty 4 plus `AdjustOut` with `TRANSFER_DISCREPANCY` for qty 1.

### 5. Cancel a transfer (from InTransit)

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/transfers/01J.../cancel \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "idempotency_key": "xfer-2026-05-29-002-cancel",
    "actor_ref": "user:12",
    "reason": "Supplier recalled shipment"
  }'
```

Response `200`:

```json
{
  "data": {
    "transfer_id": "01J...",
    "state": "cancelled",
    "reversal_entry_id": 4301
  },
  "meta": { "idempotent_replay": false }
}
```

### 6. Read a transfer

```bash
curl http://127.0.0.1:8000/api/inventory/transfers/01J... \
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

## Expected M3 Result

- Transfer creation, item addition, ship, receive, and cancel all create the expected ledger entries.
- `on_hand` at origin decreases on ship; `in_transfer` at origin increases on ship.
- `on_hand` at destination increases on receive; `incoming` at destination decreases on receive.
- Discrepancies produce named `AdjustOut` entries with `TRANSFER_DISCREPANCY`.
- Cancelling a shipped transfer writes a compensating receipt at origin.
- Illegal transitions return `inventory.transfer_invalid_transition` with HTTP 409.
- Insufficient origin on_hand returns `inventory.insufficient_on_hand_at_origin` with HTTP 422.
