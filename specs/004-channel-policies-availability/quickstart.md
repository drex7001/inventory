# Quickstart: Channel Policies and Availability

Status: Draft

## Prerequisites

Milestones 001 and 002 must be implemented and migrations run. Milestone 003 is optional but improves Backorder mode accuracy.

## Local Setup

From the repository root (same as M001):

```bash
composer install
npm install
cp .env.example .env
php artisan key:generate
```

Configure:

```dotenv
INVENTORY_API_KEY=local-inventory-key
```

Run all migrations including M004:

```bash
php artisan migrate:fresh --seed
```

## Smoke Flow

### 1. Create a Storefront

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/storefronts \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "code": "SH-MAIN",
    "name": "Shopify Main Store",
    "kind": "shopify",
    "manage_stocks": true,
    "default_location_id": 1,
    "credentials": {}
  }'
```

### 2. Attach an Eligible Location

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/storefronts/SH-MAIN/locations \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{ "location_code": "WH-A" }'
```

### 3. Create a Policy (Adjusted mode for a specific SKU)

```bash
curl -X POST http://127.0.0.1:8000/api/inventory/storefronts/SH-MAIN/policies \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{
    "sku_id": 1,
    "mode": { "mode": "adjusted", "buffer": 5, "safety_stock": 3 },
    "priority": 200
  }'
```

### 4. Set Safety Stock

```bash
curl -X PUT http://127.0.0.1:8000/api/inventory/storefronts/SH-MAIN/safety-stocks/SKU-001/WH-A \
  -H 'Accept: application/json' \
  -H 'Content-Type: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key' \
  -d '{ "qty": 3, "actor_ref": "user:1" }'
```

### 5. Preview Display Quantities

```bash
curl 'http://127.0.0.1:8000/api/inventory/storefronts/SH-MAIN/display-quantities' \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Expected response for SKU-001 with `available = 42`, buffer = 5, safety_stock = 3:

```json
{
  "data": [
    {
      "sku_code": "SKU-001",
      "qty": 34,
      "mode_used": "adjusted",
      "policy_applied": 1,
      "reason": "adjusted: max(0, available 42 - buffer 5 - safety 3) = 34"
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

### 6. Preview with Location Filter

```bash
curl 'http://127.0.0.1:8000/api/inventory/storefronts/SH-MAIN/display-quantities?location=WH-A' \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

### 7. Test No-Eligible-Location Error

```bash
curl 'http://127.0.0.1:8000/api/inventory/storefronts/SH-MAIN/display-quantities?location=WH-UNKNOWN' \
  -H 'Accept: application/json' \
  -H 'X-Tenant-Code: tes' \
  -H 'X-Inventory-Api-Key: local-inventory-key'
```

Expected response `422`:

```json
{
  "error": {
    "code": "inventory.no_eligible_location",
    "message": "No eligible location could be resolved for this storefront.",
    "details": { "location": "WH-UNKNOWN" }
  }
}
```

## Verification

After implementation, run:

```bash
vendor/bin/pint
php artisan test
npm run build
```

## Expected M004 Result

- Storefronts and location eligibility are configurable via API.
- Policies with active windows resolve correctly at query time.
- All seven mode formulas produce correct quantities and reason strings.
- `display-quantities` responses include `qty`, `mode_used`, `policy_applied`, and `reason` per SKU.
- No display-quantities call creates a ledger entry or balance row.
- Location resolution errors when the location is unrecognised — never silently falls back.
- M005 sync worker can consume `display-quantities` responses directly when it is implemented.
