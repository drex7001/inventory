# API Contract: Transfers + In-Transit Stock

Status: Draft
Base path: `/api/inventory`
Milestone: 003

## Headers

Required for all M3 endpoints:

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: <configured key>
```

Required for all mutating transfer endpoints:

```http
Idempotency-Key: <unique tenant-scoped key>
```

Note: create-transfer uses the `Idempotency-Key` header (consistent with M001/M002). Ship, receive, and cancel carry `idempotency_key` in the request body because each transition is a distinct operation on the same resource.

## Response Envelope

Success (write):

```json
{
  "data": {},
  "meta": {
    "idempotent_replay": false
  }
}
```

Success (read):

```json
{
  "data": {},
  "meta": {}
}
```

Domain or validation error:

```json
{
  "error": {
    "code": "inventory.transfer_invalid_transition",
    "message": "Cannot transition transfer from in_transit to processing.",
    "details": {
      "from_state": "in_transit",
      "to_state": "processing"
    }
  }
}
```

## Endpoints

### POST /api/inventory/transfers

Create a new transfer in Pending state.

Request:

```json
{
  "from_location_code": "WH-A",
  "to_location_code": "WH-B",
  "actor_ref": "user:12",
  "description": "Weekly replenishment from main warehouse"
}
```

Response `201`:

```json
{
  "data": {
    "transfer_id": "01JXYZ...",
    "state": "pending",
    "from_location_code": "WH-A",
    "to_location_code": "WH-B",
    "correlation_id": "corr-01JXYZ...",
    "description": "Weekly replenishment from main warehouse",
    "created_at": "2026-05-29T08:00:00Z"
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Response `200` (idempotent replay, same payload):

Same body, `"idempotent_replay": true`.

Domain errors:

- `inventory.idempotency_conflict` (409) — same key, different payload.
- `inventory.location_not_found` (404) — unknown location code.
- `inventory.cross_tenant_location` (422) — location belongs to a different tenant.
- `inventory.same_location_transfer` (422) — `from_location_code == to_location_code`.

---

### POST /api/inventory/transfers/{transfer}/items

Add line items to a transfer. The transfer must be in Pending or Processing state. Transitions Pending → Processing automatically.

Request:

```json
{
  "actor_ref": "user:12",
  "items": [
    {
      "sku_code": "SKU-001",
      "qty": 10,
      "serial_number": null
    },
    {
      "sku_code": "SKU-002",
      "qty": 5
    }
  ]
}
```

Response `200`:

```json
{
  "data": {
    "transfer_id": "01JXYZ...",
    "state": "processing",
    "items": [
      {
        "sku_code": "SKU-001",
        "qty": 10,
        "serial_number": null,
        "added_at": "2026-05-29T08:05:00Z"
      },
      {
        "sku_code": "SKU-002",
        "qty": 5,
        "serial_number": null,
        "added_at": "2026-05-29T08:05:00Z"
      }
    ]
  },
  "meta": {}
}
```

Domain errors:

- `inventory.transfer_invalid_transition` (409) — transfer is not in Pending or Processing.
- `inventory.sku_not_found` (404) — unknown SKU code.
- `inventory.cross_tenant_sku` (422) — SKU belongs to a different tenant.
- `inventory.zero_quantity` (422) — `qty` is zero or negative.
- `inventory.transfer_not_found` (404) — transfer id not found or wrong tenant.

---

### POST /api/inventory/transfers/{transfer}/ship

Ship the transfer. Writes `transfer_shipment` ledger entries at the origin location. Transitions Processing → InTransit.

Request:

```json
{
  "idempotency_key": "xfer-2026-05-29-001-ship",
  "actor_ref": "user:12"
}
```

Response `200`:

```json
{
  "data": {
    "transfer_id": "01JXYZ...",
    "state": "in_transit",
    "shipment_entry_id": 4201,
    "shipped_at": "2026-05-29T09:00:00Z"
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Response `200` (idempotent replay):

Same body, `"idempotent_replay": true`.

Domain errors:

- `inventory.transfer_invalid_transition` (409) — transfer is not in Processing state.
- `inventory.insufficient_on_hand_at_origin` (422) — not enough on_hand at origin for one or more item lines. Details include the first failing SKU.
- `inventory.transfer_has_no_items` (422) — no items have been added to the transfer.
- `inventory.idempotency_conflict` (409) — same idempotency key, different payload.
- `inventory.transfer_not_found` (404).

`inventory.insufficient_on_hand_at_origin` detail shape:

```json
{
  "error": {
    "code": "inventory.insufficient_on_hand_at_origin",
    "message": "Insufficient on_hand at origin for SKU-001: requested 10, available 3.",
    "details": {
      "sku_code": "SKU-001",
      "location_code": "WH-A",
      "requested": 10,
      "available": 3
    }
  }
}
```

---

### POST /api/inventory/transfers/{transfer}/receive

Receive the transfer. Writes `transfer_receipt` ledger entries at the destination. Writes `AdjustOut` with `TRANSFER_DISCREPANCY` for under-received lines. Transitions InTransit → Completed.

Request:

```json
{
  "idempotency_key": "xfer-2026-05-29-001-receive",
  "actor_ref": "user:34",
  "lines": [
    {
      "sku_code": "SKU-001",
      "received_qty": 10
    },
    {
      "sku_code": "SKU-002",
      "received_qty": 4
    }
  ]
}
```

Response `200`:

```json
{
  "data": {
    "transfer_id": "01JXYZ...",
    "state": "completed",
    "receipt_entry_id": 4202,
    "received_at": "2026-05-29T14:00:00Z",
    "discrepancies": [
      {
        "sku_code": "SKU-002",
        "expected_qty": 5,
        "received_qty": 4,
        "missing_qty": 1,
        "adjust_entry_id": 4203
      }
    ]
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

`discrepancies` is empty when all quantities match. `adjust_entry_id` references the `AdjustOut` ledger entry written for the discrepant line.

Domain errors:

- `inventory.transfer_invalid_transition` (409) — transfer is not in InTransit state.
- `inventory.over_receipt` (422) — `received_qty` exceeds the planned qty for a line.
- `inventory.unknown_line_sku` (422) — `sku_code` in a receive line does not match any item line on the transfer.
- `inventory.idempotency_conflict` (409).
- `inventory.transfer_not_found` (404).

`inventory.over_receipt` detail shape:

```json
{
  "error": {
    "code": "inventory.over_receipt",
    "message": "Received quantity 12 exceeds expected quantity 10 for SKU-001.",
    "details": {
      "sku_code": "SKU-001",
      "expected_qty": 10,
      "received_qty": 12
    }
  }
}
```

---

### POST /api/inventory/transfers/{transfer}/cancel

Cancel the transfer. If InTransit, writes a compensating `transfer_receipt` at the origin.

Request:

```json
{
  "idempotency_key": "xfer-2026-05-29-002-cancel",
  "actor_ref": "user:12",
  "reason": "Supplier recalled shipment"
}
```

Response `200` (cancelled from Pending or Processing, no ledger effect):

```json
{
  "data": {
    "transfer_id": "01JXYZ...",
    "state": "cancelled",
    "reversal_entry_id": null,
    "cancelled_at": "2026-05-29T10:00:00Z"
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Response `200` (cancelled from InTransit, reversal written):

```json
{
  "data": {
    "transfer_id": "01JXYZ...",
    "state": "cancelled",
    "reversal_entry_id": 4301,
    "cancelled_at": "2026-05-29T10:00:00Z"
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Domain errors:

- `inventory.transfer_invalid_transition` (409) — transfer is in Completed or Cancelled state.
- `inventory.idempotency_conflict` (409).
- `inventory.transfer_not_found` (404).

---

### GET /api/inventory/transfers/{transfer}

Read a transfer and its item lines.

Response `200`:

```json
{
  "data": {
    "transfer_id": "01JXYZ...",
    "state": "completed",
    "from_location_code": "WH-A",
    "to_location_code": "WH-B",
    "correlation_id": "corr-01JXYZ...",
    "description": "Weekly replenishment from main warehouse",
    "shipment_entry_id": 4201,
    "receipt_entry_id": 4202,
    "shipped_at": "2026-05-29T09:00:00Z",
    "received_at": "2026-05-29T14:00:00Z",
    "cancelled_at": null,
    "created_at": "2026-05-29T08:00:00Z",
    "updated_at": "2026-05-29T14:00:00Z",
    "items": [
      {
        "sku_code": "SKU-001",
        "qty": 10,
        "serial_number": null,
        "added_at": "2026-05-29T08:05:00Z"
      },
      {
        "sku_code": "SKU-002",
        "qty": 5,
        "serial_number": null,
        "added_at": "2026-05-29T08:05:00Z"
      }
    ]
  },
  "meta": {}
}
```

Domain errors:

- `inventory.transfer_not_found` (404) — id not found or belongs to a different tenant.

---

## Balance Response Changes

The existing `GET /api/inventory/balances` response gains two new fields per balance row:

```json
{
  "data": [
    {
      "sku_code": "SKU-001",
      "location_code": "WH-A",
      "on_hand": 15,
      "reserved": 0,
      "committed": 0,
      "in_transfer": 10,
      "incoming": 0,
      "damaged": 0,
      "lost": 0,
      "safety_stock": 0,
      "sellable": 15,
      "last_ledger_entry_id": 4201
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

`in_transfer`: units shipped from this location that have not yet arrived at their destination or been reversed by cancellation.
`incoming`: units on open inbound transfers in InTransit state targeting this location.

## HTTP Status Codes

- `200`: successful read, successful transition, or idempotent replay.
- `201`: successful resource creation (transfer created for first time).
- `400`: malformed request body.
- `401`: missing or invalid API key.
- `404`: referenced tenant, transfer, SKU, or location not found.
- `409`: illegal state transition, idempotency conflict, or domain conflict.
- `422`: validation failure (insufficient on_hand, over-receipt, same-location, zero quantity).

## Error Code Reference

| Code                                        | HTTP | Description                                              |
|---------------------------------------------|------|----------------------------------------------------------|
| `inventory.transfer_invalid_transition`     | 409  | Requested state transition is not in the legal matrix.   |
| `inventory.insufficient_on_hand_at_origin`  | 422  | Not enough on_hand at origin for one or more items.      |
| `inventory.over_receipt`                    | 422  | received_qty exceeds planned qty for a line.             |
| `inventory.transfer_has_no_items`           | 422  | Ship attempted with zero item lines.                     |
| `inventory.same_location_transfer`          | 422  | from_location and to_location are identical.             |
| `inventory.cross_tenant_location`           | 422  | Location does not belong to the request tenant.          |
| `inventory.cross_tenant_sku`                | 422  | SKU does not belong to the request tenant.               |
| `inventory.unknown_line_sku`                | 422  | Receive line references a SKU not on the transfer.       |
| `inventory.transfer_not_found`              | 404  | Transfer id not found or wrong tenant.                   |
| `inventory.location_not_found`              | 404  | Location code not found.                                 |
| `inventory.sku_not_found`                   | 404  | SKU code not found.                                      |
| `inventory.idempotency_conflict`            | 409  | Same idempotency key, different payload (from M001).     |

## Pagination

Item lines on the `GET /api/inventory/transfers/{transfer}` response are not paginated in M3 (assumed bounded for typical transfer sizes). If line count exceeds practical limits, a future milestone can introduce line-level pagination.

Balance reads retain the M001/M002 pagination: `per_page` default 50, maximum 200.
