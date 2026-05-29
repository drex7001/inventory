# Implementation Plan: Channel Policies and Availability

Status: Draft
Spec: `spec.md`
Milestone: `milestone.md`

## Summary

Implement the channel policy layer on top of the stable M001 + M002 ledger and balance projection. The implementation adds storefronts, location eligibility, time-windowed policies, safety stocks, and a pure `compute_display_quantity` service. No outbound sync is introduced in this milestone.

## Technical Context

- Runtime: PHP 8.3. Framework: Laravel 13. Tests: Pest.
- M001 provides: `inventory_balances` with `on_hand`, `available`, `safety_stock`, `reserved`, `committed`.
- M002 provides: `reserved`, `committed` movements; `available` formula stable.
- M003 advisory: `incoming` column on `inventory_balances` (Backorder mode degrades gracefully if absent).
- Database posture: SQLite for tests; migrations must be portable.
- Auth posture: existing `X-Inventory-Api-Key` + `X-Tenant-Code` from M001.

## Constitution Gates

- `compute_display_quantity` writes nothing.
- Location resolution has no silent fallback.
- Safety stocks are never modified by movements or balance projection.
- `manage_stocks = false` does not disable display-quantity reads.
- No outbox or sync push is introduced.
- No M001 ledger semantics are changed.

## Proposed Structure

```text
app/
  Enums/Inventory/
    ChannelKind.php
    ExposureMode.php
  Http/Controllers/Api/Inventory/
    StorefrontController.php
    StorefrontLocationController.php
    ChannelPolicyController.php
    SafetyStockController.php
    DisplayQuantityController.php
  Http/Requests/Inventory/
    StorefrontRequest.php
    StorefrontLocationRequest.php
    ChannelPolicyRequest.php
    SafetyStockRequest.php
    DisplayQuantityRequest.php
  Models/Inventory/
    Storefront.php
    StorefrontLocation.php
    ChannelInventoryPolicy.php
    SafetyStock.php
  Services/Inventory/
    DisplayQuantityService.php
    PolicyResolver.php
    LocationResolver.php
  ValueObjects/Inventory/
    DisplayQuantity.php
    ChannelExposureMode/
      Physical.php
      Sellable.php
      Adjusted.php
      Capped.php
      StatusOnly.php
      Hidden.php
      Backorder.php
database/
  migrations/
    YYYYMMDD_create_storefronts_table.php
    YYYYMMDD_create_storefront_locations_table.php
    YYYYMMDD_create_channel_inventory_policies_table.php
    YYYYMMDD_create_safety_stocks_table.php
  factories/Inventory/
    StorefrontFactory.php
    ChannelInventoryPolicyFactory.php
    SafetyStockFactory.php
tests/
  Feature/Inventory/
    StorefrontCrudTest.php
    StorefrontLocationTest.php
    ChannelPolicyTest.php
    SafetyStockTest.php
    DisplayQuantityTest.php
  Unit/Inventory/
    ComputeDisplayQuantityTest.php
    PolicyResolverTest.php
    LocationResolverTest.php
```

## API Routing Plan

Extend existing `/api/inventory` route group from M001:

```
POST   /api/inventory/storefronts
GET    /api/inventory/storefronts
GET    /api/inventory/storefronts/{code}
PUT    /api/inventory/storefronts/{code}
DELETE /api/inventory/storefronts/{code}

POST   /api/inventory/storefronts/{code}/locations
DELETE /api/inventory/storefronts/{code}/locations/{location_code}
POST   /api/inventory/storefronts/{code}/locations/{location_code}/set-primary

POST   /api/inventory/storefronts/{code}/policies
GET    /api/inventory/storefronts/{code}/policies
GET    /api/inventory/storefronts/{code}/policies/{id}
PUT    /api/inventory/storefronts/{code}/policies/{id}
DELETE /api/inventory/storefronts/{code}/policies/{id}

PUT    /api/inventory/storefronts/{code}/safety-stocks/{sku_code}/{location_code}

GET    /api/inventory/storefronts/{code}/display-quantities
```

## Database Plan

Create migrations for:

- `storefronts`
- `storefront_locations` (with application-enforced single-primary rule)
- `channel_inventory_policies`
- `safety_stocks`
- `location_pools` if not already created by M003

Use SQLite-compatible column types. Do not use partial unique indexes in migrations (SQLite limitation). Enforce single-primary rule in a service transaction.

## Domain Services

- `PolicyResolver`: loads active policies for a storefront, filters by SKU, sorts by priority + specificity, returns the winning policy or null.
- `LocationResolver`: validates a named location against the storefront M2M, or returns the default, or throws `NoEligibleLocationException`.
- `DisplayQuantityService`: orchestrates bulk balance load, bulk policy load, calls `compute_display_quantity` per SKU, returns paginated `DisplayQuantity` collection.
- `compute_display_quantity`: pure static function — no database access, no side effects. Takes balances array, policies array, now timestamp. Returns `DisplayQuantity`.

## Mode Value Objects

Each `ChannelExposureMode` variant is a PHP value object or enum case. The `mode` JSON column stores the discriminator. On read, a factory maps the JSON to the correct PHP object. Each variant implements a `compute(array $balances, array $params): array` method returning `[qty, reason]`.

## Phases

### Phase 0: Planning Artifacts

Review spec packet for consistency. Confirm M001 + M002 gates are met. Decide primary key strategy (ULID recommended for consistency).

### Phase 1: Schema and Models

Add storefronts, storefront_locations, channel_inventory_policies, safety_stocks migrations. Add Eloquent models, factories. Add enums for ChannelKind and ExposureMode discriminator.

### Phase 2: Value Objects and Pure Logic

Implement `ChannelExposureMode` value objects. Implement `compute_display_quantity` as a pure function. Unit test all seven formulas and the policy resolution algorithm.

### Phase 3: Services and Location Resolution

Implement `PolicyResolver`, `LocationResolver`, `DisplayQuantityService`. Unit test location resolution: named-valid, named-invalid, default fallback, no-default error.

### Phase 4: CRUD APIs

Implement storefront CRUD, location attach/detach/set-primary, policy CRUD, safety-stock upsert. Add feature tests.

### Phase 5: Display-Quantities Endpoint

Implement `DisplayQuantityController`. Add feature tests for each mode, for manage_stocks flag, for paginated multi-SKU response.

### Phase 6: Hardening

Add policy overlap detection on write. Add migration tests. Run pint, tests, build.

## Testing Plan

- Unit tests: all seven mode formulas with known inputs (no database).
- Unit tests: `PolicyResolver` with overlapping priorities, active windows, specificity tie-breaks.
- Unit tests: `LocationResolver` with named-valid, named-not-in-M2M, no-location-uses-default, no-default-errors.
- Feature tests: storefront CRUD (happy path, duplicate code, unknown location).
- Feature tests: location attach/detach/set-primary (including cannot-detach-primary).
- Feature tests: policy CRUD (active windows, overlap detection).
- Feature tests: safety stock upsert (positive, zero, negative rejected).
- Feature tests: `display-quantities` (each mode, manage_stocks=false, hidden mode, paginated, named location valid/invalid).
- Migration tests via `RefreshDatabase`.

## Verification Commands

```bash
vendor/bin/pint
php artisan test
npm run build
```

## Risks and Mitigations

- Risk: SQLite does not support partial unique indexes for `is_primary`.
  Mitigation: Enforce single-primary atomically in the `StorefrontLocation` service; cover with a test that proves concurrent set-primary does not produce two primary rows.
- Risk: M003 `incoming` column may not exist.
  Mitigation: `compute_display_quantity` defaults `incoming = 0` if the column is absent; log a warning for backorder mode.
- Risk: Policy JSON column requires careful casting in Eloquent.
  Mitigation: Define a cast or accessor on `ChannelInventoryPolicy` that hydrates the mode JSON into the correct PHP value object.
- Risk: `display-quantities` over thousands of SKUs may be slow if policies are loaded per-SKU.
  Mitigation: Bulk-load all active policies for the storefront once, then match in PHP; add a composite index on `(tenant_id, storefront_id, active_from, active_to)`.

## Exit Review

M004 is complete when:

- All tasks in `tasks.md` are complete.
- All seven mode formulas are unit-tested.
- Policy resolution order is proven by tests.
- Location resolution error is proven by test.
- Display-quantities preview returns `reason` strings for all modes.
- No display-quantities call writes any database row.
- M005 (outbox + sync worker) can start without changing M004 policy or balance semantics.
