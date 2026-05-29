# API Contract: Reservations + Checkout Safety

Status: Draft
Base path: `/api/inventory`
Milestone: 002
Depends on: Milestone 001 API Contract

## Headers

Required for all M002 endpoints (same as M001):

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: <configured key>
```

Required for write endpoints:

```http
Idempotency-Key: <unique tenant-scoped key>
```

## Response Envelope

Success (unchanged from M001):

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
    "code": "inventory.insufficient_available",
    "message": "Reservation would make available quantity negative.",
    "details": {
      "requested": 5,
      "available": 3
    }
  }
}
```

## Error Codes

| Code                                    | HTTP status | Meaning                                                                              |
|-----------------------------------------|-------------|--------------------------------------------------------------------------------------|
| `inventory.insufficient_available`      | 409         | Reservation or sale would make `available` negative.                                 |
| `inventory.reservation_not_pending`     | 409         | Attempted commit on a reservation that is not in `pending` state.                    |
| `inventory.reservation_expired`         | 409         | Attempted commit on a reservation whose `expires_at` has passed.                     |
| `inventory.reservation_already_terminal`| 409         | Attempted release on a reservation already in `released` or `expired` state.         |
| `inventory.idempotency_conflict`        | 409         | Idempotency key reused with a different payload.                                     |
| `inventory.negative_on_hand`            | 409         | Movement would make `on_hand` negative (inherited from M001).                        |
| `inventory.reason_required`             | 422         | Movement requires a reason code but none was supplied (inherited from M001).         |

## Endpoints

### POST /api/inventory/reservations

Create a reservation. Acquires a `lockForUpdate` on the balance row. Idempotent.

Request:

```json
{
  "sku_code": "SKU-001",
  "location_code": "WH-A",
  "quantity": 3,
  "source_kind": "cart",
  "source_data": {
    "cart_id": "cart-abc-123"
  },
  "expires_at": "2026-05-29T12:15:00Z",
  "actor_ref": "system:cart-service",
  "correlation_id": "req-9912",
  "metadata": {}
}
```

Fields:

- `sku_code`: required string.
- `location_code`: required string.
- `quantity`: required positive integer.
- `source_kind`: required, one of `cart`, `pos`, `order_hold`, `transfer_hold`.
- `source_data`: required JSON object. Minimum `{}`.
- `expires_at`: optional ISO 8601 UTC timestamp. Null means no automatic expiry.
- `actor_ref`: required string.
- `correlation_id`: optional string.
- `metadata`: optional JSON object.

Response `201` (new reservation):

```json
{
  "data": {
    "reservation_id": 2001,
    "state": "pending",
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "quantity": 3,
    "source_kind": "cart",
    "expires_at": "2026-05-29T12:15:00Z",
    "created_at": "2026-05-29T12:00:00Z"
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Response `200` (idempotent replay):

```json
{
  "data": {
    "reservation_id": 2001,
    "state": "pending",
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "quantity": 3,
    "source_kind": "cart",
    "expires_at": "2026-05-29T12:15:00Z",
    "created_at": "2026-05-29T12:00:00Z"
  },
  "meta": {
    "idempotent_replay": true
  }
}
```

Domain errors:

- `inventory.insufficient_available`
- `inventory.idempotency_conflict`

### POST /api/inventory/reservations/{reservation}/commit

Commit a pending reservation. Moves qty from `reserved` to `committed`.

No request body required (actor resolved from authenticated context or optional `actor_ref` field).

Optional request body:

```json
{
  "actor_ref": "system:order-service"
}
```

Response `200`:

```json
{
  "data": {
    "reservation_id": 2001,
    "state": "committed",
    "committed_at": "2026-05-29T12:05:00Z",
    "ledger_entry_id": 3042
  },
  "meta": {}
}
```

Domain errors:

- `inventory.reservation_not_pending`
- `inventory.reservation_expired`

### POST /api/inventory/reservations/{reservation}/release

Release a pending or committed reservation. Writes `ReleaseReservation` or `ReleaseCommitment` depending on current state.

Optional request body:

```json
{
  "actor_ref": "system:cart-service",
  "reason_code": "cart_abandoned"
}
```

Response `200`:

```json
{
  "data": {
    "reservation_id": 2001,
    "state": "released",
    "released_at": "2026-05-29T12:10:00Z",
    "ledger_entry_id": 3043
  },
  "meta": {}
}
```

Domain errors:

- `inventory.reservation_already_terminal`

### GET /api/inventory/reservations

List reservations. Read-only.

Query parameters:

- `sku_code`
- `location_code`
- `state` — one of `pending`, `committed`, `released`, `expired`
- `source_kind` — one of `cart`, `pos`, `order_hold`, `transfer_hold`
- `page`
- `per_page`

Response `200`:

```json
{
  "data": [
    {
      "reservation_id": 2001,
      "state": "pending",
      "sku_code": "SKU-001",
      "location_code": "WH-A",
      "quantity": 3,
      "source_kind": "cart",
      "source_data": { "cart_id": "cart-abc-123" },
      "expires_at": "2026-05-29T12:15:00Z",
      "created_at": "2026-05-29T12:00:00Z"
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

### GET /api/inventory/balances (extended from M001)

Balance responses now include computed `available` as a non-zero value when reservations or commitments are active.

Response `200`:

```json
{
  "data": [
    {
      "sku_code": "SKU-001",
      "location_code": "WH-A",
      "on_hand": 25,
      "reserved": 3,
      "committed": 2,
      "damaged": 0,
      "lost": 0,
      "safety_stock": 0,
      "available": 20,
      "last_ledger_entry_id": 3042
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

Note: `available = on_hand - committed - reserved - safety_stock - damaged - quality_control`. The `sellable` alias from M001 is superseded by `available` for clarity; both names may be present during the transition period.

### POST /api/inventory/pos/scan

Look up current stock by barcode. No ledger write.

Request:

```json
{
  "barcode": "9312345678901",
  "location_code": "STORE-01"
}
```

Fields:

- `barcode`: required string.
- `location_code`: optional string. If omitted, the tenant default location is used.

Response `200`:

```json
{
  "data": {
    "sku_code": "SKU-001",
    "location_code": "STORE-01",
    "on_hand": 25,
    "available": 20,
    "reserved": 3
  },
  "meta": {}
}
```

Response `404` if barcode does not map to a known SKU.

### POST /api/inventory/pos/sales

Record a POS quick sale (no prior reservation). Acquires `lockForUpdate` on the balance row. Idempotent.

Request:

```json
{
  "sku_code": "SKU-001",
  "location_code": "STORE-01",
  "quantity": 1,
  "actor_ref": "user:cashier-7",
  "station_id": "till-3",
  "source_type": "pos_terminal",
  "source_id": "SALE-20260529-001",
  "occurred_at": "2026-05-29T09:30:00Z",
  "metadata": {}
}
```

Response `201`:

```json
{
  "data": {
    "ledger_entry_id": 3044,
    "movement_type": "pos_sale",
    "sku_code": "SKU-001",
    "location_code": "STORE-01",
    "quantity_delta": -1,
    "resulting_on_hand": 24
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Domain errors:

- `inventory.insufficient_available`
- `inventory.idempotency_conflict`

### POST /api/inventory/pos/cart-commit

Complete a multi-line POS checkout, optionally fulfilling pre-existing reservations. Atomic across all lines.

Request:

```json
{
  "actor_ref": "user:cashier-7",
  "station_id": "till-3",
  "occurred_at": "2026-05-29T09:35:00Z",
  "lines": [
    {
      "sku_code": "SKU-001",
      "location_code": "STORE-01",
      "quantity": 2,
      "reservation_id": 2001
    },
    {
      "sku_code": "SKU-002",
      "location_code": "STORE-01",
      "quantity": 1
    }
  ]
}
```

Fields:

- `lines[].reservation_id`: optional. When present, the line is fulfilled via Commit + PosSale. When absent, the line is a quick sale.

Response `201`:

```json
{
  "data": {
    "ledger_entry_ids": [3045, 3046, 3047],
    "lines": [
      {
        "sku_code": "SKU-001",
        "reservation_id": 2001,
        "movement_types": ["commit", "pos_sale"]
      },
      {
        "sku_code": "SKU-002",
        "reservation_id": null,
        "movement_types": ["pos_sale"]
      }
    ]
  },
  "meta": {
    "idempotent_replay": false
  }
}
```

Domain errors:

- `inventory.insufficient_available`
- `inventory.reservation_expired`
- `inventory.reservation_not_pending`
- `inventory.idempotency_conflict`

## HTTP Status Codes

Inherited from M001, with additions:

- `200`: successful read, idempotent replay, or reservation state transition.
- `201`: new reservation or POS sale created.
- `400`: malformed request.
- `401`: missing or invalid API key.
- `404`: referenced tenant, SKU, location, barcode, or reservation not found.
- `409`: domain conflict (insufficient available, idempotency conflict, state machine violation).
- `422`: validation failure (missing required field, wrong type).

## Pagination

Same as M001. `per_page` default 50, maximum 200.

## Idempotency

Reservation creation (`POST /api/inventory/reservations`) and POS sales (`POST /api/inventory/pos/sales`, `POST /api/inventory/pos/cart-commit`) are idempotent. The `Idempotency-Key` header is required for write endpoints. Read endpoints and state-transition endpoints (`commit`, `release`) are not idempotency-key endpoints; they are naturally idempotent by state machine.
