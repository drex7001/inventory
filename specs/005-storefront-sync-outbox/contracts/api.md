# API Contract: Storefront Sync Outbox

Status: Draft
Base path: `/api/inventory`
Milestone: 005

## Headers

Required for all M005 endpoints (same as M001):

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: <configured key>
```

## Response Envelope

Success (list):

```json
{
  "data": [],
  "meta": {
    "page": 1,
    "per_page": 50,
    "total": 0
  }
}
```

Success (single resource):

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
    "code": "inventory.outbox_not_dead",
    "message": "Only dead-lettered rows can be manually retried.",
    "details": {
      "current_status": "sent"
    }
  }
}
```

---

## Endpoints

### GET /api/inventory/outbox

List outbox rows for the tenant.

Query parameters:

- `storefront_code` — filter by storefront code.
- `sku_code` — filter by SKU code.
- `status` — one of `pending`, `in_flight`, `sent`, `failed`, `dead`, `superseded`.
- `from` — ISO 8601 datetime, filter by `created_at >=`.
- `to` — ISO 8601 datetime, filter by `created_at <=`.
- `page` — default 1.
- `per_page` — default 50, max 200.

Response `200`:

```json
{
  "data": [
    {
      "id": 4001,
      "storefront_code": "SH-001",
      "sku_code": "SKU-001",
      "delta": -2,
      "absolute_qty": null,
      "request_id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
      "status": "pending",
      "attempts": 0,
      "available_after": "2026-05-29T08:30:00Z",
      "last_error": null,
      "correlation_id": "b2c3d4e5-f6a7-8901-bcde-f12345678901",
      "ledger_entry_id": 1003,
      "created_at": "2026-05-29T08:30:00Z"
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50,
    "total": 1
  }
}
```

---

### GET /api/inventory/outbox/{id}

Read a single outbox row including all response records.

Response `200`:

```json
{
  "data": {
    "id": 4001,
    "storefront_code": "SH-001",
    "sku_code": "SKU-001",
    "delta": -2,
    "absolute_qty": null,
    "request_id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
    "status": "dead",
    "attempts": 5,
    "available_after": "2026-05-29T10:30:00Z",
    "last_error": "channel returned 5xx: Internal Server Error",
    "correlation_id": "b2c3d4e5-f6a7-8901-bcde-f12345678901",
    "ledger_entry_id": 1003,
    "created_at": "2026-05-29T08:30:00Z",
    "responses": [
      {
        "id": 201,
        "received_at": "2026-05-29T08:30:05Z",
        "channel_doc_id": null,
        "http_status": 500,
        "body": {
          "errors": [
            {
              "message": "Internal Server Error"
            }
          ]
        }
      }
    ]
  },
  "meta": {}
}
```

Response `404` if the outbox row does not belong to the requesting tenant:

```json
{
  "error": {
    "code": "inventory.not_found",
    "message": "Outbox row not found.",
    "details": {}
  }
}
```

---

### POST /api/inventory/outbox/{id}/retry

Manually reset a dead-lettered outbox row to pending so the drain worker picks it up again.

No request body required.

Response `200` (reset to pending):

```json
{
  "data": {
    "id": 4001,
    "status": "pending",
    "attempts": 0,
    "available_after": "2026-05-29T11:00:00Z"
  },
  "meta": {}
}
```

Response `409` if the row status is not `dead`:

```json
{
  "error": {
    "code": "inventory.outbox_not_dead",
    "message": "Only dead-lettered rows can be manually retried.",
    "details": {
      "current_status": "sent"
    }
  }
}
```

Response `404` if the row does not belong to the requesting tenant.

**Idempotency.** Retrying an already-pending row returns `409`. Retrying a `sent` row returns `409`. Only `dead` → `pending` is allowed.

---

### POST /api/inventory/storefronts/{code}/reconcile

Trigger an on-demand reconciliation run for the named storefront.

No request body required.

Response `202` (run accepted, processing asynchronously):

```json
{
  "data": {
    "reconciliation_run_id": 701,
    "storefront_code": "SH-001",
    "status": "running"
  },
  "meta": {}
}
```

Response `404` if the storefront code does not exist for the tenant.

Response `422` if the storefront has `manage_stocks = false`:

```json
{
  "error": {
    "code": "inventory.storefront_read_only",
    "message": "Reconciliation is not available for storefronts with manage_stocks disabled.",
    "details": {
      "storefront_code": "POS-01"
    }
  }
}
```

---

## HTTP Status Codes

- `200`: successful read or successful action (retry reset).
- `202`: action accepted and processing asynchronously (reconciliation trigger).
- `400`: malformed request.
- `401`: missing or invalid API key.
- `404`: referenced tenant, storefront, SKU, or outbox row not found.
- `409`: domain conflict (row not dead, retry not applicable).
- `422`: validation failure (manage_stocks=false for reconcile).

---

## Worker Idempotency Contract

The drain worker passes `request_id` to the channel adapter on every attempt, including retries. Channel adapters MUST pass this value as the channel-side idempotency key (Shopify `clientMutationId` / `inventoryAdjustmentGroupId`; Daraz and WooCommerce equivalents as per their API). If the channel accepts the `request_id` for deduplication, a retry after a network timeout will return the original result rather than double-applying the adjustment.

The `request_id` for a given outbox row is generated at emit time and is stable across all retry attempts for that row. A manual retry reset (via the API) does NOT regenerate `request_id` — the same `request_id` is reused so the channel can still deduplicate.

---

## Pagination

Same rules as M001: `per_page` defaults to 50, maximum 200. Use the `meta` block in the response envelope for pagination context.

---

## Error Codes

| Code | Meaning |
|---|---|
| `inventory.not_found` | Referenced resource does not exist for this tenant. |
| `inventory.outbox_not_dead` | Retry requested on a row that is not dead-lettered. |
| `inventory.storefront_read_only` | Reconciliation attempted on a `manage_stocks = false` storefront. |
| `inventory.validation_error` | Request payload failed validation. |
| `inventory.unauthorized` | Missing or invalid API key. |
