# API Contract: Core Truth + Shadow Parity

Status: Draft
Base path: `/api/inventory`

## Headers

Required for all M1 endpoints:

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: <configured key>
```

Required for stock movement write endpoints:

```http
Idempotency-Key: <unique tenant-scoped key>
```

## Response Envelope

Success:

```json
{
  "data": {},
  "meta": {}
}
```

Validation or domain error:

```json
{
  "error": {
    "code": "inventory.negative_on_hand",
    "message": "Movement would make on-hand quantity negative.",
    "details": {}
  }
}
```

## Endpoints

### POST /api/inventory/opening-balances

Create one opening balance movement.

Request:

```json
{
  "sku_code": "SKU-001",
  "location_code": "WH-A",
  "quantity": 25,
  "actor_ref": "migration:legacy",
  "source_type": "legacy_stock_availability",
  "source_id": "row-123",
  "occurred_at": "2026-05-29T00:00:00Z",
  "metadata": {
    "legacy_table": "stock_availability"
  }
}
```

Response `201`:

```json
{
  "data": {
    "ledger_entry_id": 1001,
    "movement_type": "opening_balance",
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "quantity_delta": 25,
    "resulting_on_hand": 25
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

### POST /api/inventory/receipts

Record received stock.

Request:

```json
{
  "sku_code": "SKU-001",
  "location_code": "WH-A",
  "quantity": 10,
  "actor_ref": "user:12",
  "source_type": "purchase_order",
  "source_id": "PO-9001",
  "occurred_at": "2026-05-29T08:30:00Z",
  "metadata": {}
}
```

### POST /api/inventory/adjustments

Record a manual adjustment.

Request:

```json
{
  "sku_code": "SKU-001",
  "location_code": "WH-A",
  "direction": "out",
  "quantity": 2,
  "reason_code": "cycle_count",
  "actor_ref": "user:12",
  "source_type": "cycle_count",
  "source_id": "CC-2026-05-29",
  "occurred_at": "2026-05-29T09:00:00Z",
  "metadata": {}
}
```

Domain errors:

- `inventory.reason_required`
- `inventory.negative_on_hand`
- `inventory.idempotency_conflict`

### GET /api/inventory/balances

Read current balances.

Query parameters:

- `sku_code`
- `location_code`
- `active`
- `page`
- `per_page`

Response:

```json
{
  "data": [
    {
      "sku_code": "SKU-001",
      "location_code": "WH-A",
      "on_hand": 33,
      "reserved": 0,
      "committed": 0,
      "damaged": 0,
      "lost": 0,
      "safety_stock": 0,
      "sellable": 33,
      "last_ledger_entry_id": 1003
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

### GET /api/inventory/ledger

Read movement history.

Query parameters:

- `sku_code`
- `location_code`
- `movement_type`
- `source_type`
- `source_id`
- `actor_ref`
- `from`
- `to`
- `page`
- `per_page`

### POST /api/inventory/legacy-snapshots

Import legacy snapshot rows for parity comparison. This endpoint does not mutate current balances.

Request:

```json
{
  "source_name": "legacy-mysql",
  "source_table": "stock_availability",
  "source_document": "snapshot-2026-05-29",
  "rows": [
    {
      "sku_code": "SKU-001",
      "location_code": "WH-A",
      "quantity": 33
    }
  ]
}
```

Response:

```json
{
  "data": {
    "snapshot_id": 501,
    "status": "imported",
    "row_count": 1,
    "failed_count": 0
  },
  "meta": {}
}
```

### POST /api/inventory/legacy-snapshots/{snapshot}/verify

Create a parity report for a legacy snapshot.

Response:

```json
{
  "data": {
    "report_id": 701,
    "status": "passed",
    "checked_count": 1,
    "drift_count": 0
  },
  "meta": {}
}
```

### GET /api/inventory/drift-reports/{report}

Read drift report details.

### POST /api/inventory/replay/verify

Rebuild balances from ledger entries in memory or a temporary structure and compare with stored balances.

Request:

```json
{
  "sku_code": "SKU-001",
  "location_code": "WH-A"
}
```

Response:

```json
{
  "data": {
    "status": "passed",
    "checked_count": 1,
    "mismatch_count": 0,
    "mismatches": []
  },
  "meta": {}
}
```

## HTTP Status Codes

- `200`: successful read or idempotent replay.
- `201`: successful write.
- `400`: malformed request.
- `401`: missing or invalid API key.
- `404`: referenced tenant, SKU, location, snapshot, or report not found.
- `409`: idempotency conflict or domain conflict.
- `422`: validation failure.

## Pagination

Use Laravel paginator metadata or the response envelope above. `per_page` must be capped, with a default of 50 and maximum of 200.
