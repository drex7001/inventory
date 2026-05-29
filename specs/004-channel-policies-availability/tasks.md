# Tasks: Channel Policies and Availability

Status: Draft
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same phase.
- Each implementation task should include or update tests unless explicitly marked as documentation.
- Do not modify M001, M002, or M003 migrations or models.

## Phase 0: Planning Artifacts

- [ ] T001 Review `spec.md`, `plan.md`, `data-model.md`, and `contracts/api.md` for consistency before implementation.
- [ ] T002 Confirm M001 `inventory_balances` has `available` and `safety_stock` columns (gate for Adjusted and Sellable modes).
- [ ] T003 Confirm M002 `reserved` and `committed` are present on `inventory_balances` (gate for Sellable mode correctness).
- [ ] T004 Check whether M003 has added `incoming` to `inventory_balances`; document the result for Backorder mode degradation path.
- [ ] T005 Decide primary key strategy for M004 tables (ULID recommended; must be consistent with M001–M003 choice).

## Phase 1: Schema

- [ ] T006 Create migration for `location_pools` if not already created by M003.
- [ ] T007 Create migration for `storefronts`.
- [ ] T008 Create migration for `storefront_locations`.
- [ ] T009 Create migration for `channel_inventory_policies`.
- [ ] T010 Create migration for `safety_stocks`.
- [ ] T011 Add indexes from `data-model.md` to each migration.
- [ ] T012 Run all M004 migrations with SQLite test configuration and confirm no errors.

## Phase 2: Models and Enums

- [ ] T013 [P] Add `App\Enums\Inventory\ChannelKind` (shopify, daraz, woocommerce, manual, pos).
- [ ] T014 [P] Add `App\Models\Inventory\Storefront` with fillable, casts, and relationships to `StorefrontLocation` and `ChannelInventoryPolicy`.
- [ ] T015 [P] Add `App\Models\Inventory\StorefrontLocation` with composite key and `is_primary` attribute.
- [ ] T016 [P] Add `App\Models\Inventory\ChannelInventoryPolicy` with JSON cast for `mode` column.
- [ ] T017 [P] Add `App\Models\Inventory\SafetyStock` with composite primary key.
- [ ] T018 [P] Add factories for `Storefront`, `ChannelInventoryPolicy`, `SafetyStock`.
- [ ] T019 Add relationship tests for `Storefront` → `StorefrontLocation`, `ChannelInventoryPolicy`, and `SafetyStock`.

## Phase 3: Value Objects and Pure Logic

- [ ] T020 Add `App\ValueObjects\Inventory\DisplayQuantity` (qty nullable int, mode_used string, policy_applied nullable id, reason string).
- [ ] T021 Add mode value objects or sealed class for each of the seven `ChannelExposureMode` variants.
- [ ] T022 Implement `compute_display_quantity` as a pure static method or standalone function.
- [ ] T023 Unit test `physical` mode: `sum(on_hand)` across multiple balance rows.
- [ ] T024 Unit test `sellable` mode: `sum(available)`.
- [ ] T025 Unit test `adjusted` mode: `max(0, sum(available) - buffer - safety_stock)`, including zero floor.
- [ ] T026 Unit test `capped` mode: `min(max, sum(available))`.
- [ ] T027 Unit test `status_only` mode: 1 when available > 0, 0 when available = 0.
- [ ] T028 Unit test `hidden` mode: `qty = null`, reason = "hidden: skip sync".
- [ ] T029 Unit test `backorder` mode: `min(available + incoming, max_backorder)`; verify cap applies.
- [ ] T030 Unit test that `reason` string is non-empty for all seven modes.

## Phase 4: Policy Resolution

- [ ] T031 Implement `App\Services\Inventory\PolicyResolver`.
- [ ] T032 Unit test: highest priority policy wins when two active policies match the same storefront+SKU.
- [ ] T033 Unit test: specificity tie-break — sku+group (3) beats sku-only (2) beats group-only (1) beats neither (0) when priorities are equal.
- [ ] T034 Unit test: policy with `active_from` in the future is not active at now.
- [ ] T035 Unit test: policy with `active_to = now` is NOT active (exclusive upper bound).
- [ ] T036 Unit test: policy with `active_from <= now < active_to` is active.
- [ ] T037 Unit test: no matching policy returns null from resolver; caller uses tenant-default Sellable.
- [ ] T038 Unit test: `sku_id = null` policy matches any SKU.

## Phase 5: Location Resolution

- [ ] T039 Implement `App\Services\Inventory\LocationResolver`.
- [ ] T040 Add `App\Exceptions\Inventory\NoEligibleLocationException` with error code `inventory.no_eligible_location`.
- [ ] T041 Unit test: named location in M2M → resolved to that location.
- [ ] T042 Unit test: named location not in M2M → `NoEligibleLocationException`.
- [ ] T043 Unit test: no location named + default exists → uses default.
- [ ] T044 Unit test: no location named + no default → `NoEligibleLocationException`.
- [ ] T045 Unit test: multi-location storefront with no `location` param → returns all eligible locations for aggregation.

## Phase 6: Storefront CRUD API

- [ ] T046 Add request validation for storefront create/update (`StorefrontRequest`).
- [ ] T047 Add `StorefrontController` with index, show, store, update, destroy.
- [ ] T048 Add routes for storefront CRUD under `/api/inventory/storefronts`.
- [ ] T049 Feature test: create storefront returns 201 with storefront fields.
- [ ] T050 Feature test: duplicate code within tenant returns `inventory.storefront_code_taken`.
- [ ] T051 Feature test: unknown `default_location_id` returns 422.
- [ ] T052 Feature test: update storefront name and kind.
- [ ] T053 Feature test: delete storefront cascades policy and location rows.

## Phase 7: Storefront Location API

- [ ] T054 Add `StorefrontLocationController` with attach, detach, set-primary actions.
- [ ] T055 Add routes: `POST .../locations`, `DELETE .../locations/{code}`, `POST .../locations/{code}/set-primary`.
- [ ] T056 Feature test: attach location to storefront; first attachment auto-sets `is_primary`.
- [ ] T057 Feature test: attach second location; `is_primary` remains on first.
- [ ] T058 Feature test: set-primary moves the flag atomically.
- [ ] T059 Feature test: detach non-primary location succeeds.
- [ ] T060 Feature test: detach primary location returns `inventory.cannot_detach_primary`.
- [ ] T061 Feature test: two concurrent set-primary calls result in exactly one `is_primary = true` row.

## Phase 8: Policy CRUD API

- [ ] T062 Add request validation for policy create/update (`ChannelPolicyRequest`), including `active_to > active_from` rule.
- [ ] T063 Add `ChannelPolicyController` with index, show, store, update, destroy.
- [ ] T064 Add routes for policy CRUD under `/api/inventory/storefronts/{code}/policies`.
- [ ] T065 Feature test: create policy with each of the seven mode variants; verify JSON stored correctly.
- [ ] T066 Feature test: `active_to <= active_from` is rejected with 422.
- [ ] T067 Feature test: overlapping active policy with same priority and specificity returns `inventory.policy_overlap`.
- [ ] T068 Feature test: update policy mode; verify updated mode returned.
- [ ] T069 Feature test: delete policy; subsequent display-quantity falls back to Sellable.

## Phase 9: Safety Stock API

- [ ] T070 Add request validation for safety stock set (`SafetyStockRequest`).
- [ ] T071 Add `SafetyStockController` with upsert action.
- [ ] T072 Add route `PUT /api/inventory/storefronts/{code}/safety-stocks/{sku_code}/{location_code}`.
- [ ] T073 Feature test: set safety stock; verify upserted value.
- [ ] T074 Feature test: set safety stock to zero; verify zero stored.
- [ ] T075 Feature test: negative safety stock returns 422.
- [ ] T076 Feature test: safety stock does not create a ledger entry.
- [ ] T077 Feature test: Adjusted mode display quantity is reduced by safety stock value.

## Phase 10: Display-Quantities API

- [ ] T078 Add `DisplayQuantityService` with bulk balance load, bulk policy load, and `compute_display_quantity` loop.
- [ ] T079 Add `DisplayQuantityController`.
- [ ] T080 Add route `GET /api/inventory/storefronts/{code}/display-quantities`.
- [ ] T081 Feature test: Physical mode response includes `qty`, `mode_used = physical`, `reason` with sum.
- [ ] T082 Feature test: Sellable mode response.
- [ ] T083 Feature test: Adjusted mode response; qty floored at zero when buffer > available.
- [ ] T084 Feature test: Capped mode response.
- [ ] T085 Feature test: StatusOnly mode returns 1 or 0.
- [ ] T086 Feature test: Hidden mode returns `qty = null`.
- [ ] T087 Feature test: Backorder mode response.
- [ ] T088 Feature test: no policy → mode_used = sellable, policy_applied = null.
- [ ] T089 Feature test: `manage_stocks = false` storefront returns display quantities normally but envelope includes `manage_stocks: false`.
- [ ] T090 Feature test: `?location=WH-A` named location valid → quantities scoped to that location.
- [ ] T091 Feature test: `?location=WH-X` not in M2M → `inventory.no_eligible_location` 422.
- [ ] T092 Feature test: no location param + default set → uses default.
- [ ] T093 Feature test: no location param + no default → `inventory.no_eligible_location` 422.
- [ ] T094 Feature test: multi-location storefront without location param → quantities aggregated across all eligible locations.
- [ ] T095 Feature test: `?sku_code=SKU-001` filter → only that SKU returned.
- [ ] T096 Feature test: response is paginated; `per_page` is respected.
- [ ] T097 Feature test: display-quantities call writes zero rows to any table.

## Phase 11: Hardening and Documentation

- [ ] T098 Ensure `RefreshDatabase` is active for all M004 feature tests.
- [ ] T099 Run `vendor/bin/pint` and fix formatting.
- [ ] T100 Run `php artisan test` and confirm all M004 tests pass without breaking M001–M003 tests.
- [ ] T101 Run `npm run build` if any frontend or Vite config changed.
- [ ] T102 Review route list: confirm only intended M004 inventory routes are added.
- [ ] T103 Review migrations for tenant indexes, uniqueness constraints, and SQLite compatibility.
- [ ] T104 Review that `compute_display_quantity` has zero database calls in its call stack.
- [ ] T105 Review that no M001 migration or model was modified.
- [ ] T106 Update this task list with completed status before starting Milestone 005.

## Suggested Implementation Order

1. Complete Phases 0 through 3 first. Pure logic tests must pass before any HTTP layer exists.
2. Implement Phase 5 (location resolution) before Phase 10 (display-quantities endpoint).
3. Implement CRUD phases (6–9) in parallel after Phase 4.
4. Implement display-quantities (Phase 10) last, as it depends on all prior services.
5. Do not introduce the outbox or any sync push until M005.
