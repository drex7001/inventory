# API Contract: Serial and Batch Tracking

Status: Draft
Base path: `/api/inventory`
Milestone: 006

## Headers

Same as M001 for all endpoints:

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: <configured key>
```

Required for all stock movement write endpoints:

```http
Idempotency-Key: <unique tenant-scoped key>
```

## Response Envelope

Same pattern as M001:

Success:

```json
{
  "data": {},
  "meta": {}
}
```

Error:

```json
{
  "error": {
    "code": "inventory.duplicate_serial",
    "message": "A unit with this serial number already exists for this SKU.",
    "details": {
      "serial_number": "SN-0001",
      "sku_code": "SKU-SN-001"
    }
  }
}
```

## Extended Endpoints

### POST /api/inventory/receipts (extended)

Extended from M001 to support serial and batch payloads. The `tracking_type` of the SKU determines which fields are required.

For serial SKUs, add:

```json
{
  "sku_code": "SKU-SN-001",
  "location_code": "WH-A",
  "actor_ref": "user:5",
  "source_type": "purchase_order",
  "source_id": "PO-5001",
  "occurred_at": "2026-05-29T08:00:00Z",
  "serial_numbers": ["SN-0001", "SN-0002"],
  "purchasing_price": "1250.00"
}
```

Response `201` (one entry per serial number):

```json
{
  "data": {
    "units_received": 2,
    "ledger_entries": [
      {
        "ledger_entry_id": 2001,
        "unit_id": "01HZM1...",
        "serial_number": "SN-0001",
        "state": "quality_control",
        "movement_type": "receipt"
      },
      {
        "ledger_entry_id": 2002,
        "unit_id": "01HZM2...",
        "serial_number": "SN-0002",
        "state": "quality_control",
        "movement_type": "receipt"
      }
    ]
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

For batch SKUs, add:

```json
{
  "sku_code": "SKU-BATCH-001",
  "location_code": "WH-A",
  "quantity": 50,
  "actor_ref": "user:5",
  "source_type": "purchase_order",
  "source_id": "PO-5002",
  "occurred_at": "2026-05-29T08:00:00Z",
  "batch_code": "LOT-2026-A",
  "expiry_date": "2027-03-01",
  "manufacture_date": "2026-01-15"
}
```

Response `201`:

```json
{
  "data": {
    "ledger_entry_id": 2010,
    "batch_id": "01HZM5...",
    "batch_code": "LOT-2026-A",
    "expiry_date": "2027-03-01",
    "quantity_delta": 50,
    "resulting_on_hand": 50
  },
  "meta": {
    "idempotent_replay": false,
    "batch_created": true
  }
}
```

Domain errors:

- `inventory.serial_required` — serial SKU receipt without `serial_numbers`.
- `inventory.batch_required` — batch SKU receipt without `batch_code`.
- `inventory.duplicate_serial` — serial number already exists for this tenant/SKU.
- `inventory.tracking_mode_locked` — attempt to change tracking after the first ledger entry.

### GET /api/inventory/balances (extended)

Response extended to include all active balance fields:

```json
{
  "data": [
    {
      "sku_code": "SKU-SN-001",
      "location_code": "WH-A",
      "on_hand": 2,
      "reserved": 0,
      "committed": 0,
      "picked": 0,
      "packaged": 0,
      "in_transfer": 0,
      "quality_control": 1,
      "damaged": 0,
      "lost": 0,
      "returned_pending": 0,
      "backordered": 0,
      "safety_stock": 0,
      "sellable": 1,
      "last_ledger_entry_id": 2002
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

## New Endpoints

### PATCH /api/inventory/skus/{id}/tracking

Configure tracking mode for a SKU. Rejected if the SKU has any accepted ledger entries.

Request:

```json
{
  "tracking_type": "serial",
  "qc_routing": true
}
```

Response `200`:

```json
{
  "data": {
    "sku_id": 1,
    "sku_code": "SKU-SN-001",
    "tracking_type": "serial",
    "qc_routing": true
  },
  "meta": {}
}
```

Domain errors:

- `inventory.tracking_mode_locked` — SKU has ledger history; mode cannot change.

### GET /api/inventory/units

List inventory units with filtering.

Query parameters:

- `sku_code`
- `location_code`
- `state` — one of the 13 `StockState` values
- `serial_number` — exact match
- `page`
- `per_page`

Response `200`:

```json
{
  "data": [
    {
      "unit_id": "01HZM1...",
      "sku_code": "SKU-SN-001",
      "location_code": "WH-A",
      "state": "on_hand",
      "serial_number": "SN-0001",
      "batch_code": null,
      "expiry": null,
      "shelf_code": "B12",
      "purchasing_price": "1250.00",
      "received_at": "2026-05-29T08:00:00Z"
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

### GET /api/inventory/units/{id}

Read a single unit by its primary key.

Response `200`: same shape as the list item above.

Domain errors:

- `inventory.unit_not_found` — unit id not found for this tenant.

### GET /api/inventory/units/scan?serial={serial}

Scan a unit by serial number. Returns the unit and an `available` flag.

Query parameters:

- `serial` — required, exact match within the tenant.

Response `200`:

```json
{
  "data": {
    "unit_id": "01HZM1...",
    "sku_code": "SKU-SN-001",
    "location_code": "WH-A",
    "state": "quality_control",
    "serial_number": "SN-0001",
    "batch_code": null,
    "expiry": null,
    "shelf_code": null,
    "available": false,
    "available_reason": "unit_in_quality_control"
  },
  "meta": {}
}
```

Domain errors:

- `inventory.unit_not_found` — serial not found for this tenant (returns 404; does not confirm or deny presence in other tenants).

### POST /api/inventory/units/{id}/movements

Apply a state-changing movement to a specific unit.

Request:

```json
{
  "movement_type": "qc_pass",
  "actor_ref": "user:5",
  "reason_code": null,
  "occurred_at": "2026-05-29T09:00:00Z",
  "metadata": {}
}
```

For `mark_damaged` and `mark_lost`, `reason_code` is required:

```json
{
  "movement_type": "mark_damaged",
  "actor_ref": "user:5",
  "reason_code": "drop_damage",
  "occurred_at": "2026-05-29T10:00:00Z"
}
```

For `rack` and `unrack`, include `shelf_code`:

```json
{
  "movement_type": "rack",
  "actor_ref": "user:5",
  "shelf_code": "B12",
  "occurred_at": "2026-05-29T10:30:00Z"
}
```

Response `200` (idempotent; unit already in requested state) or `201`:

```json
{
  "data": {
    "ledger_entry_id": 2050,
    "unit_id": "01HZM1...",
    "previous_state": "quality_control",
    "new_state": "on_hand",
    "movement_type": "qc_pass"
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Domain errors:

- `inventory.invalid_state_transition` — movement not permitted from current state; includes `current_state` and `attempted_movement` in details.
- `inventory.unit_terminal_state` — unit is `Shipped` or `ReturnedToSupplier`.
- `inventory.reason_required` — `mark_damaged` or `mark_lost` without `reason_code`.
- `inventory.unit_not_found` — unit id not found for this tenant.

### GET /api/inventory/batches

List batches with filtering.

Query parameters:

- `sku_code`
- `expiry_before` — ISO date; return batches expiring before this date
- `expiry_after` — ISO date; return batches expiring after this date
- `active` — boolean; filter batches with `remaining_qty > 0`
- `page`
- `per_page`

Response `200`:

```json
{
  "data": [
    {
      "batch_id": "01HZM5...",
      "sku_code": "SKU-BATCH-001",
      "batch_code": "LOT-2026-B",
      "manufacture_date": null,
      "expiry_date": "2026-09-01",
      "received_qty": 30,
      "remaining_qty": 30,
      "created_at": "2026-05-29T08:30:00Z"
    },
    {
      "batch_id": "01HZM4...",
      "sku_code": "SKU-BATCH-001",
      "batch_code": "LOT-2026-A",
      "manufacture_date": "2026-01-15",
      "expiry_date": "2027-03-01",
      "received_qty": 50,
      "remaining_qty": 50,
      "created_at": "2026-05-29T08:00:00Z"
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

Note: default sort is FEFO (earliest expiry first, nulls last).

### GET /api/inventory/batches/{id}

Read a single batch by its primary key.

Response `200`: same shape as the list item above.

Domain errors:

- `inventory.batch_not_found` — batch id not found for this tenant.

### POST /api/inventory/batches

Create a batch record ahead of receipt (optional; receipt will auto-create if the batch does not exist).

Request:

```json
{
  "sku_code": "SKU-BATCH-001",
  "batch_code": "LOT-2026-C",
  "expiry_date": "2027-06-01",
  "manufacture_date": "2026-02-01"
}
```

Response `201`:

```json
{
  "data": {
    "batch_id": "01HZM9...",
    "sku_code": "SKU-BATCH-001",
    "batch_code": "LOT-2026-C",
    "expiry_date": "2027-06-01",
    "received_qty": 0,
    "remaining_qty": 0
  },
  "meta": {}
}
```

Domain errors:

- `inventory.duplicate_batch_code` — batch code already exists for this tenant/SKU.

## Error Codes (M006)

All new codes use the `inventory.` prefix. Existing M001–M005 codes are unchanged.

| Code | HTTP status | Meaning |
|---|---|---|
| `inventory.serial_required` | 422 | Receipt for a serial-tracked SKU was submitted without `serial_numbers`. |
| `inventory.batch_required` | 422 | Receipt for a batch-tracked SKU was submitted without `batch_code`. |
| `inventory.duplicate_serial` | 409 | A unit with the same `serial_number` already exists for this tenant/SKU. |
| `inventory.duplicate_batch_code` | 409 | A batch with the same `batch_code` already exists for this tenant/SKU. |
| `inventory.tracking_mode_locked` | 409 | The SKU has accepted ledger entries; its tracking mode cannot be changed. |
| `inventory.batch_expired` | 422 | The selected batch's `expiry_date` is in the past; pick or sale is rejected. |
| `inventory.invalid_state_transition` | 422 | The requested movement is not a valid transition from the unit's current state. Details include `current_state` and `attempted_movement`. |
| `inventory.unit_terminal_state` | 422 | The unit is in a terminal state (`Shipped` or `ReturnedToSupplier`) and cannot be transitioned further. |
| `inventory.unit_wrong_state` | 422 | The unit's state is not valid for the requested operation (e.g., transferring a Damaged unit). |
| `inventory.unit_wrong_location` | 422 | The unit's `location_id` does not match the expected location for the operation (e.g., transfer from a different warehouse). |
| `inventory.unit_not_found` | 404 | No unit matching the given `unit_id` or `serial_number` exists for this tenant. |
| `inventory.batch_not_found` | 404 | No batch matching the given `batch_id` exists for this tenant. |

## HTTP Status Codes

Unchanged from M001. Additions for M006:

- `409` is also used for `inventory.tracking_mode_locked`, `inventory.duplicate_serial`, and `inventory.duplicate_batch_code`.
- `422` covers all new validation failures and invalid state transitions.

## Pagination

Unchanged from M001. Default 50 per page; maximum 200.
