# Research Notes: Serial and Batch Tracking

Status: Draft

## Decision: Activate serial and batch tracking in Milestone 006, after ledger foundations are stable

Rationale:

- M001 explicitly deferred serial and batch enforcement with the note "Model serial and batch tracking, enforce quantity behavior only". M002 through M005 proved the ledger, balance projection, reservation, transfer, and outbox foundations stable under load.
- Activating tracking modes before the ledger was stable would have required parallel schema work that could have destabilized the foundation. The deferral was correct.
- The legacy system's `inventory.po_out_number` field encoded stock states as bare string literals (`'MANUAL_SALE'`, `'LOST'`, `''` for in-stock). These strings were compared with raw equality checks across at least five CodeIgniter model files. There was no exhaustiveness guarantee, no type system preventing a new state from being silently ignored, and no mechanism for auditing which physical unit moved. Activating the typed `StockState` enum with enforced transitions permanently fixes this.

Rejected alternative:

- Activate tracking as part of M003 (transfers). Rejected because M003 added transfers before the balance projection was proven stable across all states. Activating QC, damage, and loss counters simultaneously with transfer in-transit accounting would have made root-cause analysis of balance drift harder.

Legacy pain it fixes:

- The legacy `stock_availability.php` model had 23 mutator methods updating columns directly. Any one of them could set a column to a negative value without checking others. The `apply_to_balance` function in `balance.rs` — and its Laravel equivalent — is a single pure projection rule that checks for negatives after every step. This replaces 23 mutable methods with one immutable projection.

## Decision: FEFO as the default batch allocation strategy, with FIFO fallback

Rationale:

- FEFO (First Expiry First Out) is the universally accepted standard for any goods that carry an expiry date — pharmaceuticals, food, dated electronics warranties. Picking the soonest-expiring batch first minimizes write-offs.
- FIFO (First In First Out, ordered by `batch.created_at`) is the correct fallback when batches have no expiry date, because older stock should move before newer stock regardless.
- The Rust design's `batch` table already carries `expiry DATE` as a nullable column, signaling that non-expiring goods were anticipated.

Rejected alternative:

- LIFO (Last In First Out). Used in accounting for cost basis but actively harmful for physical stock rotation. Rejected unconditionally for physical goods.
- Manual batch selection per pick. Adds operator friction for every pick and creates inconsistency. FEFO automated selection is the right default; a future milestone may expose a manual override for special cases.

Legacy pain it fixes:

- The legacy system had no batch concept at all. FIFO stock rotation was a manual discipline. In practice, the inventory audit CSVs (`stock_audit_all_2026-02-11.csv` referenced in `balance.rs`) show negative `sellable_qty` values, which is only possible when an operator sold stock from a batch they did not know was older. FEFO makes the correct pick automatic.

## Decision: One `inventory_unit` row per serialized physical unit; units reference their current state and location

Rationale:

- The Rust `InventoryUnit` struct carries `state`, `location_id`, and `shelf_code` as mutable fields. This is the correct design: the row represents a physical object, and physical objects move between locations and change state over time.
- Alternatives that embed state into the ledger only (no unit row, reconstruct state by replaying ledger) work but make scan-by-serial O(n ledger entries) instead of O(1). At warehouse scale, scan latency is a hard requirement.
- A unit row with a mutable `state` and `location_id` does not violate ledger immutability because the ledger entry is still written first and is the authoritative cause of the state change. The unit row is a projection, not a source of truth.

Rejected alternative:

- Store all unit state in the ledger and compute current state on read. Correct in theory but violates NFR-004 (scan latency) at scale. The unit row is a pre-projected read model.

Legacy pain it fixes:

- The legacy system never had a per-unit row. Every "unit" was a quantity on `stock_availability`. Finding where a specific serial number was required querying `inventory.po_out_number`, joining `po_out_items`, and matching a free-text `serial_no` column that had no uniqueness constraint and was populated inconsistently.

## Decision: Terminal states (`Shipped`, `ReturnedToSupplier`) are enforced at the service layer; no movement may transition out of them

Rationale:

- The Rust `StockState` design names `Shipped` and `ReturnedToSupplier` as terminal in comments and by convention. Formalizing this in the Laravel service as a validation rule prevents accidental re-activation of shipped units.
- Shipping a unit a second time (double-ship) is a real operational error. The terminal state check is the safety gate.

Rejected alternative:

- Allow a `recall_from_shipped` movement to reactivate a shipped unit. This creates domain complexity before the need is proven. A future milestone can add it if supplier recalls require it.

## Decision: `QcPass` and `QcFail` operate from both `QualityControl` and `ReturnedPendingInspection`

Rationale:

- Both states represent stock awaiting inspection. Reusing the same movements for both simplifies the operator interface and the balance projection: one movement type to learn, one projection rule to maintain.
- The Rust `balance.rs` confirms `QcPass` decrements `quality_control`. Adding `returned_pending` to the same projection rule is a natural extension.

Rejected alternative:

- Separate movement types (`ReturnQcPass`, `ReturnQcFail`). Adds movement type proliferation for no domain distinction. Rejected.

## Decision: `Rack` and `Unrack` movements record shelf code but produce zero balance delta

Rationale:

- The Rust `movement.rs` already specifies `Rack | Unrack => {}` in `apply_to_balance`, confirming they have no balance effect.
- However, they do update `inventory_unit.shelf_code`. This is a physical organization action, not a stock movement. Recording them in the ledger is still valuable for audit (when was this unit moved to shelf B12?).

Rejected alternative:

- Do not record Rack/Unrack in the ledger. This loses shelf placement history, which warehouse managers need for investigations.

## Decision: `serial_number` uniqueness is scoped to `(tenant_id, sku_id)`, not globally

Rationale:

- The Rust migration `UNIQUE (tenant_id, sku_id, serial_number)` confirms this scope.
- Serial numbers are manufacturer-assigned and often reused across product lines. A serial number that is unique for one SKU category may appear on a different SKU from a different supplier. Scoping uniqueness to `(tenant, sku)` avoids false conflicts.

Rejected alternative:

- Global uniqueness per tenant. This would prevent legitimate receipt of different SKUs that happen to share a serial number format (e.g., two different cable models with sequential numeric serials). Rejected.

## Decision: FEFO tie-breaking by `batch_id` ascending (lexicographic for UUIDs)

Rationale:

- When two batches share the same expiry date, any deterministic rule is acceptable. Lexicographic `batch_id` order is simple, deterministic, and does not require a separate tiebreak column.

Rejected alternative:

- Tie-break by `created_at`. Introduces a sub-second race condition during simultaneous batch creation. `batch_id` (UUID) is more stable.

## Decision: Tracking mode is locked once the first ledger entry exists for a SKU

Rationale:

- Changing from `quantity` to `serial` after receipts exist would leave ledger entries with no `unit_id`, making replay produce different results depending on whether the replay ran before or after the mode change. This is an invariant violation.

Rejected alternative:

- Allow mode changes with a migration-style backfill. This is future work if the need arises; for M006 the safe default is to lock the mode.

## Decision: `backordered` is a demand field, not a physical state

Rationale:

- `Backordered` in the `StockState` enum represents demand accepted without stock. It is not a physical location for a unit. The balance `backordered` field counts unfulfilled demand, not physical units.
- Units never enter `Backordered` state. The balance counter increases when a `backordered` ledger entry is accepted and decreases on `backorder_release`. This differs from all other states which also have a per-unit row.

Rejected alternative:

- Model backorder as a unit state. This implies units physically exist in a backordered condition, which is false. Backorder is a demand obligation. Rejected.

## Decision: Balance fields `picked` and `packaged` reduce `sellable` but not `on_hand`

Rationale:

- The Rust `is_physically_present` returns true for `Picked` and `Packaged`. These units are physically in the warehouse (pulled from shelf, in a box) but they are no longer available to sell.
- They must be excluded from `sellable` to prevent double-selling. But they are still physically present and should appear in `on_hand` for cycle count purposes.
- `sellable = on_hand - reserved - committed - picked - packaged - quality_control - returned_pending - damaged - lost - safety_stock`.

Rejected alternative:

- Reduce `on_hand` when picking. This would make replay ambiguous: an `on_hand` decrease could mean a shipment or a pick. Keeping pick state separate and explicit is correct.

## Open Questions

- Should QC routing be a boolean on `skus` or a separate `sku_receiving_policies` table? A boolean is simpler for M006; a policy table is more flexible for future rules (e.g., mandatory photography on receipt). Recommend boolean for now with a note to extract in M007.
- What is the canonical sentinel location for `InTransfer` units? Options: (a) keep `location_id` as the from-location and rely on state alone, (b) introduce a virtual transit location per tenant. Option (a) is simpler; option (b) makes location queries consistent. Recommend option (a) for M006 with a migration note.
- Should expired batch sales be a hard rejection or a soft warning requiring operator override? M006 spec says hard rejection. If operators regularly need to sell near-expired stock via approved override, a `force` flag with reason code could be added in M007.
- Are purchase prices (cost data on `inventory_units.purchasing_price`) used for COGS reporting or is that deferred? The Rust design includes it; M006 should capture the column but COGS calculation is out of scope.
- Should `manufacture_date` be required on batches or optional? The Rust migration has no `manufacture_date` column; the spec adds it. Confirm with inventory lead whether it is operationally needed.
