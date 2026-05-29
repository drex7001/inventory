# Quickstart: Reservations + Checkout Safety

Status: Draft
Milestone: 002
Depends on: Milestone 001 Quickstart

## Prerequisites

Milestone 001 must be implemented and passing before starting M002 work. The M001 quickstart covers `composer install`, `.env` setup, and `php artisan migrate:fresh --seed`.

No new environment variables are required for M002 beyond M001's `INVENTORY_API_KEY`. An optional reservation TTL config can be added:

```dotenv
INVENTORY_RESERVATION_TTL_SECONDS=900
```

After implementing M002, run migrations:

```bash
php artisan migrate
```

## Smoke Flow

### 1. Check stock before reserving

```bash
curl http://127.0.0.1:8000/api/inventory/balances?sku_code=SKU-001 \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Verify `available` is positive before attempting a reservation.

### 2. Create a cart reservation

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/reservations \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: cart-abc-123-SKU-001' \
  -d '{
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "quantity": 3,
    "source_kind": "cart",
    "source_data": { "cart_id": "cart-abc-123" },
    "expires_at": "2026-05-29T12:15:00Z",
    "actor_ref": "system:cart-service"
  }'
```

Expected: `201` with `state: pending` and `reservation_id`.

### 3. Check balance shows `reserved` has increased

```bash
curl http://127.0.0.1:8000/api/inventory/balances?sku_code=SKU-001 \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Expected: `reserved` = 3, `available` reduced by 3.

### 4. Commit the reservation (customer pays)

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/reservations/2001/commit \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{ "actor_ref": "system:order-service" }'
```

Expected: `200` with `state: committed`.

### 5. Release a reservation (cart abandoned)

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/reservations/2001/release \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{ "actor_ref": "system:cart-service", "reason_code": "cart_abandoned" }'
```

Expected: `200` with `state: released`.

### 6. POS barcode scan

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/pos/scan \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "barcode": "9312345678901",
    "location_code": "STORE-01"
  }'
```

Expected: `200` with `on_hand`, `available`, `reserved`.

### 7. POS quick sale

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/pos/sales \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -H 'Idempotency-Key: sale-till3-2026-05-29-001' \
  -d '{
    "sku_code": "SKU-001",
    "location_code": "STORE-01",
    "quantity": 1,
    "actor_ref": "user:cashier-7",
    "station_id": "till-3",
    "source_type": "pos_terminal",
    "source_id": "SALE-20260529-001",
    "occurred_at": "2026-05-29T09:30:00Z"
  }'
```

Expected: `201` with `movement_type: pos_sale` and `resulting_on_hand`.

### 8. Run the reaper manually

```bash
php artisan inventory:reap-reservations
```

Expected: output like `Reaped 0 expired reservations.` (or a count if any are expired).

### 9. Attempt to over-reserve

With `available = 0`, attempt a reservation for quantity 1:

Expected: `409` with `error.code: inventory.insufficient_available`.

## Verification

After implementing M002:

```bash
vendor/bin/pint
php artisan test
npm run build
```

Confirm the replay verification still passes:

```bash
php artisan inventory:replay-verify
```

Expected: `status: passed`, `mismatch_count: 0`.

## Expected M2 Result

- Reservation creation, commit, and release flows work end-to-end.
- Balance reads show live `reserved`, `committed`, and `available` values.
- Expired reservation rejection works without the reaper having run.
- Reaper command finds and releases expired pending reservations.
- POS scan returns current stock without writing ledger entries.
- POS quick sale deducts stock atomically.
- M001 replay verification passes alongside M002 movements in the ledger.
