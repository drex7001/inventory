# API Contract: Channel Policies and Availability

Status: Draft
Base path: `/api/inventory`
Milestone: 004

## Headers

Required for all M004 endpoints (same as M001):

```http
Accept: application/json
Content-Type: application/json
X-Tenant-Code: tes
X-Inventory-Api-Key: <configured key>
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
    "code": "inventory.no_eligible_location",
    "message": "No eligible location could be resolved for this storefront.",
    "details": {}
  }
}
```

## Error Codes

| Code | HTTP | Meaning |
|---|---|---|
| `inventory.storefront_code_taken` | 409 | A storefront with that code already exists for this tenant. |
| `inventory.storefront_not_found` | 404 | The storefront code was not found. |
| `inventory.cannot_detach_primary` | 409 | Cannot detach a location while it is the primary. Change primary first. |
| `inventory.no_eligible_location` | 422 | Location resolution failed: no valid location could be determined. |
| `inventory.location_not_in_pool` | 422 | The named location is not in this storefront's eligible location set. |
| `inventory.policy_not_found` | 404 | The policy id was not found for this storefront. |
| `inventory.policy_overlap` | 409 | An active policy with the same priority and specificity already exists for this storefront and SKU. |
| `inventory.invalid_active_window` | 422 | `active_to` must be strictly after `active_from`. |
| `inventory.safety_stock_negative` | 422 | Safety stock quantity must be >= 0. |

---

## Storefront Endpoints

### POST /api/inventory/storefronts

Create a storefront.

Request:

```json
{
  "code": "SH-MAIN",
  "name": "Shopify Main Store",
  "kind": "shopify",
  "manage_stocks": true,
  "default_location_id": 1,
  "credentials": {
    "shop_domain": "tes.myshopify.com",
    "access_token": "shpat_xxx"
  }
}
```

Response `201`:

```json
{
  "data": {
    "id": 1,
    "code": "SH-MAIN",
    "name": "Shopify Main Store",
    "kind": "shopify",
    "manage_stocks": true,
    "default_location_id": 1,
    "credentials": { "shop_domain": "tes.myshopify.com", "access_token": "shpat_xxx" }
  },
  "meta": {}
}
```

Domain errors:

- `inventory.storefront_code_taken`

### GET /api/inventory/storefronts

List storefronts for the tenant.

Query parameters:

- `kind` (optional filter)
- `manage_stocks` (optional boolean filter)
- `page`, `per_page`

Response `200`:

```json
{
  "data": [
    {
      "id": 1,
      "code": "SH-MAIN",
      "name": "Shopify Main Store",
      "kind": "shopify",
      "manage_stocks": true
    }
  ],
  "meta": {
    "page": 1,
    "per_page": 50
  }
}
```

### GET /api/inventory/storefronts/{code}

Show one storefront including its eligible locations.

Response `200`:

```json
{
  "data": {
    "id": 1,
    "code": "SH-MAIN",
    "name": "Shopify Main Store",
    "kind": "shopify",
    "manage_stocks": true,
    "default_location_id": 1,
    "locations": [
      { "location_id": 1, "location_code": "WH-A", "is_primary": true },
      { "location_id": 2, "location_code": "WH-B", "is_primary": false }
    ]
  },
  "meta": {}
}
```

### PUT /api/inventory/storefronts/{code}

Update name, manage_stocks, or default_location_id. Code and kind are immutable after creation.

### DELETE /api/inventory/storefronts/{code}

Delete storefront. Cascades policy and location rows.

---

## Storefront Location Endpoints

### POST /api/inventory/storefronts/{code}/locations

Attach an eligible location to the storefront.

Request:

```json
{
  "location_code": "WH-B"
}
```

Response `201`:

```json
{
  "data": {
    "storefront_code": "SH-MAIN",
    "location_code": "WH-B",
    "is_primary": false
  },
  "meta": {}
}
```

Notes:

- If no primary location exists yet, the first attached location is automatically set as primary.

### DELETE /api/inventory/storefronts/{code}/locations/{location_code}

Detach a location from the storefront.

Domain errors:

- `inventory.cannot_detach_primary`

### POST /api/inventory/storefronts/{code}/locations/{location_code}/set-primary

Set the named location as the primary location. Removes the current primary flag atomically.

Response `200`:

```json
{
  "data": {
    "storefront_code": "SH-MAIN",
    "primary_location_code": "WH-B"
  },
  "meta": {}
}
```

---

## Policy Endpoints

### POST /api/inventory/storefronts/{code}/policies

Create a channel inventory policy.

Request (SKU-specific Adjusted mode example):

```json
{
  "sku_id": 42,
  "location_group_id": null,
  "mode": {
    "mode": "adjusted",
    "buffer": 5,
    "safety_stock": 3
  },
  "priority": 200,
  "active_from": "2026-06-01T00:00:00Z",
  "active_to": null
}
```

Request (tenant-default Sellable fallback):

```json
{
  "sku_id": null,
  "location_group_id": null,
  "mode": { "mode": "sellable" },
  "priority": 100,
  "active_from": null,
  "active_to": null
}
```

Response `201`:

```json
{
  "data": {
    "id": 7,
    "storefront_code": "SH-MAIN",
    "sku_id": 42,
    "location_group_id": null,
    "mode": { "mode": "adjusted", "buffer": 5, "safety_stock": 3 },
    "priority": 200,
    "active_from": "2026-06-01T00:00:00Z",
    "active_to": null,
    "specificity": 2
  },
  "meta": {}
}
```

Domain errors:

- `inventory.invalid_active_window`
- `inventory.policy_overlap`

### GET /api/inventory/storefronts/{code}/policies

List all policies for the storefront.

Query parameters:

- `sku_id` (optional)
- `active_at` (optional ISO timestamp; returns only policies active at that time)
- `page`, `per_page`

### GET /api/inventory/storefronts/{code}/policies/{id}

Show one policy.

### PUT /api/inventory/storefronts/{code}/policies/{id}

Update policy mode, priority, or active window.

Domain errors:

- `inventory.invalid_active_window`
- `inventory.policy_overlap`

### DELETE /api/inventory/storefronts/{code}/policies/{id}

Delete policy.

---

## Safety Stock Endpoint

### PUT /api/inventory/storefronts/{code}/safety-stocks/{sku_code}/{location_code}

Upsert the safety stock for a SKU at a location. This endpoint does not create a ledger entry.

Request:

```json
{
  "qty": 5,
  "actor_ref": "user:12"
}
```

Response `200`:

```json
{
  "data": {
    "sku_code": "SKU-001",
    "location_code": "WH-A",
    "qty": 5,
    "updated_at": "2026-05-29T10:00:00Z"
  },
  "meta": {}
}
```

Domain errors:

- `inventory.safety_stock_negative`

---

## Display-Quantities Endpoint

### GET /api/inventory/storefronts/{code}/display-quantities

Preview exactly what this storefront would expose if the sync worker ran now. This endpoint is read-only and makes no writes.

Query parameters:

- `location` (optional): restrict to a single location code. Must be in the storefront's eligible set.
- `sku_code` (optional): filter to a single SKU.
- `page`, `per_page`

Response `200` (multi-SKU example):

```json
{
  "data": [
    {
      "sku_code": "SKU-001",
      "qty": 34,
      "mode_used": "adjusted",
      "policy_applied": 7,
      "reason": "adjusted: max(0, available 42 - buffer 5 - safety 3) = 34"
    },
    {
      "sku_code": "SKU-002",
      "qty": null,
      "mode_used": "hidden",
      "policy_applied": 9,
      "reason": "hidden: skip sync"
    },
    {
      "sku_code": "SKU-003",
      "qty": 10,
      "mode_used": "sellable",
      "policy_applied": null,
      "reason": "sellable sum = 10"
    }
  ],
  "meta": {
    "storefront_code": "SH-MAIN",
    "manage_stocks": true,
    "resolved_at": "2026-05-29T10:00:00Z",
    "page": 1,
    "per_page": 50
  }
}
```

Response `200` for `manage_stocks = false` storefront — data is identical; `meta.manage_stocks` is `false`:

```json
{
  "data": [ ... ],
  "meta": {
    "storefront_code": "SH-POS",
    "manage_stocks": false,
    "resolved_at": "2026-05-29T10:00:00Z",
    "page": 1,
    "per_page": 50
  }
}
```

Domain errors:

- `inventory.no_eligible_location` (422): returned when the `location` param names a code not in the M2M, or when no location can be resolved at all.
- `inventory.storefront_not_found` (404): storefront code not found.

Notes:

- `qty = null` means Hidden mode; the sync worker must not push this row.
- `policy_applied = null` means no policy matched; tenant-default Sellable was used.
- The `reason` field is never null or empty.
- The `resolved_at` timestamp in meta shows the exact instant used for active-window evaluation.

---

## HTTP Status Codes

- `200`: successful read.
- `201`: successful write.
- `400`: malformed request.
- `401`: missing or invalid API key.
- `404`: referenced tenant, storefront, location, SKU, or policy not found.
- `409`: domain conflict (code taken, cannot detach primary, policy overlap).
- `422`: validation failure (invalid window, negative safety stock, location not in pool).

## Pagination

Same conventions as M001: `per_page` default 50, maximum 200.
