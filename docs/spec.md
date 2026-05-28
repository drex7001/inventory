# Spec — TES Inventory Engine

> **What this document is.** A high-level product specification: the *what* and *why*. It deliberately avoids implementation details (those live in [`architecture.md`](architecture.md)) and avoids work breakdown (that's [`tasks.md`](tasks.md)). Edit this when the *product* changes, not when the *code* does.

## 1. Problem

The TES CodeIgniter app at [tops/](../../tops/) has an inventory module that corrupts stock counts in production. The cause is structural: 15 derived quantity columns kept manually in sync by 23 mutator methods, no transactions, no audit log for aggregate adjustments, and no real reservation model. Reconciliation runs regularly because drift is the steady state. The team treats the symptom (reset jobs, audit CSVs) rather than the cause.

On top of that, the business now wants to expose **different stock quantities to different storefronts** (Shopify, Daraz, POS, future wholesale portal) — buffered, capped, or hidden depending on the channel — which the current single-quantity model cannot express without bespoke scripts per storefront.

## 2. Goal

Build a standalone Rust service that:

1. Owns inventory truth in a way that makes drift impossible (append-only ledger + rebuildable projection).
2. Lets each storefront expose its own stock view via a policy engine, while checkout always validates against the real available quantity.
3. Coexists with the existing CodeIgniter app through HTTP, so other modules keep working unchanged.

Only the inventory module is replaced. The new service is the single source of truth for stock; everything else (orders, customers, suppliers, shipping, accounting) stays in PHP.

## 3. User scenarios

These are the moments where the system has to be right. Failure in any of them is what the project exists to prevent.

### 3.1 POS sale at the till
A cashier scans an item and finishes the sale. Stock for that SKU at that store drops by one. A second, slow double-tap of the "complete sale" button must not deduct twice. The receipt prints in under a second.

### 3.2 Customer adds to cart on Shopify
The storefront calls the inventory engine for the display quantity. The engine resolves the customer's storefront's policy (say, *Adjusted with buffer=2, safety=3*) and returns a number. If the policy says *Hidden*, no quantity is shown. If two customers each try to reserve the last unit at the same time, exactly one succeeds.

### 3.3 Online order is confirmed
The system commits the cart reservation to an order. `available` no longer reflects the cart hold — it reflects a real commitment. The storefront sync pushes the new visible quantity to Shopify within seconds.

### 3.4 Warehouse receives a PO
Goods arrive and are scanned in. The engine records one ledger row per movement, with a reference back to the PO, the receiver's user id, and the receipt timestamp. The new units are immediately visible as `on_hand` and `available` (unless the SKU is in QC mode).

### 3.5 A unit is damaged
A picker marks an item damaged. `on_hand` doesn't change — the unit is still physically here — but `available` drops, `damaged` increases, and an audit row records who, when, and why. The storefront sync updates the displayed quantity automatically.

### 3.6 An order is shipped
A shipment goes out. The committed quantity becomes a `SaleShipment` ledger entry. `on_hand` and `committed` both decrease. Reporting can prove the unit's history end-to-end.

### 3.7 Daily ops reads the dashboard
An ops user queries balances across all warehouses for a SKU, sees the full ledger for last week, and exports a CSV of adjustments by reason code. No reconciliation step is needed — the numbers are correct by construction.

### 3.8 A new storefront launches
The admin adds the storefront in the engine, picks an exposure mode, and orders start flowing immediately. No code change. No deploy.

### 3.9 A new warehouse opens in Kandy
The admin creates the location (kind = Warehouse) with its address, phones, and the list of cities it fulfils to. It's added to a pool. Storefronts in that pool can now source from it. No legacy "supplier_id = 274" magic, no hardcoded "warehouse #2 is the default" — every reference is by id.

### 3.10 Receiving a PO at a specific warehouse
A GRN is processed at the Colombo warehouse for a 50-unit batch. The receiver scans each unit; ledger rows are written with `location_id = colombo`. Stock at Colombo goes up by 50; stock at other warehouses is unchanged. The storefront that pulls from Colombo updates within seconds.

### 3.11 Inter-warehouse transfer
An ops user opens a transfer from Colombo to Kandy. State goes Pending → Processing as items are added. Once the truck leaves, state advances to InTransit; the engine writes a `TransferShipment` ledger entry at Colombo (`on_hand --`, `in_transfer ++`). When Kandy scans the arrival, state goes to Completed; the engine writes the matching `TransferReceipt` (`on_hand ++`, `in_transfer --`). Discrepancies become an explicit `AdjustOut` row with reason `TRANSFER_DISCREPANCY`.

### 3.12 An ops user operates from the Kandy warehouse today
At login the user picks a warehouse. Every UI action carries the chosen warehouse as request context — no server-side preference, no JWT re-issue when they switch. The engine never picks a default warehouse for them; if the context is absent the request errors with a clear message.

## 4. Functional requirements

Each is numbered, testable, and traceable to one or more scenarios above.

- **FR-001** Every stock change appends to the ledger; no in-place updates of stock state are possible.
- **FR-002** Balances are derivable from the ledger at any point in time, byte-identical to the live projection.
- **FR-003** Reservations have an expiry; expired pending reservations are released automatically.
- **FR-004** Concurrent reservations against the same SKU at the same location cannot oversell.
- **FR-005** Every write endpoint accepts an idempotency key; retries are no-ops, not duplicates.
- **FR-006** A storefront's displayed quantity is a pure function of the inventory state and the storefront's policy. Checkout never validates against the displayed quantity; only against `available`.
- **FR-007** Each storefront, optionally per SKU and per location group, can choose its exposure mode: *Physical*, *Sellable*, *Adjusted(buffer, safety)*, *Capped(max)*, *StatusOnly*, *Hidden*, or *Backorder(lead, max)*.
- **FR-008** Every stock movement records the actor (user / service / system) and a reason code; manual adjustments and write-offs cannot be saved without one.
- **FR-009** A serialized SKU's units are individually tracked; a quantity-tracked SKU's stock is summarized per location with no per-unit row.
- **FR-010** Outbound storefront sync is event-driven from ledger commits; if a channel is down, retries continue with exponential backoff and the system catches up automatically when it recovers.
- **FR-011** Tenants are isolated at the database level; a query that forgets to filter by tenant returns zero rows by default.
- **FR-012** The legacy CodeIgniter app integrates by calling REST endpoints over HTTP. No shared database. No dual writes after cutover.
- **FR-013** Opening balances can be migrated from the legacy MySQL `stock_availability` table as `OpeningBalance` ledger entries with a documented reason code.
- **FR-014** A drift-detection CLI compares the Rust service's balances against the legacy MySQL system and emits a CSV in the same shape as the team's existing `stock_audit_all_*.csv` files.
- **FR-015** Locations (warehouses, stores, virtual, transit) are first-class entities with address, contact, and `fulfilable_cities` data. Order routing reads `fulfilable_cities`; an empty list means no restriction.
- **FR-016** Pools group locations and storefronts. A storefront in pool P can source from any location in pool P that is also linked via `storefront_locations`. The storefront's `default_location_id` is the primary fulfilment choice; resolution order is: request-specified → storefront default → error.
- **FR-017** Inter-warehouse transfers have a typed state machine (Pending / Processing / InTransit / Completed / Cancelled). Transitions are validated at the domain layer; the InTransit and Completed transitions write the matching `TransferShipment` and `TransferReceipt` ledger entries atomically.
- **FR-018** The "currently selected warehouse" for an ops user is carried per request (header or body), not as server-side state. Absence is an error, not a silent fallback to a singleton.
- **FR-019** No location, supplier id, system user id, channel prefix, or workflow status is hardcoded as a magic literal in the engine. All such values are configuration. (Constitution Articles XI–XIII enforce this.)
- **FR-020** Suppliers are not locations in our model. The legacy `supplierfacility` table conflated owned warehouses (`suppliers_id = 274`) with supplier facilities; we explicitly do not. Supplier identity for receipts and returns lives on `source_doc_type = PurchaseOrder | Return` + `source_doc_id`.

## 5. Key entities

Mentioned by role, not modeled here. The data model lives in [`architecture.md`](architecture.md).

- **SKU** — what's tracked. Has a tracking mode (serial / batch / quantity).
- **Location** — where stock physically sits. Warehouses, stores, virtual locations, transit, suppliers.
- **Inventory unit** — a single serialized physical item (only for serial-mode SKUs).
- **Ledger entry** — one append-only record of a stock movement.
- **Balance** — the cached projection of all ledger entries for one (SKU, location).
- **Reservation** — a soft hold with an expiry.
- **Storefront** — an external sales channel (Shopify, Daraz, POS, wholesale).
- **Channel policy** — a rule that decides what a storefront displays.
- **Outbox row** — a queued instruction to push a quantity to a storefront.

## 6. Out of scope

- Orders, customers, suppliers, shipping, accounting, returns *workflow* (just inventory effects).
- Forecasting, replenishment automation, demand prediction.
- Generic WMS depth (bin/rack/shelf-level moves, wave picking, putaway rules).
- Custom-rule expression DSL for exposure modes (the seven enum modes are it for v1).
- WooCommerce adapter at v1; deferred to M3.
- Dual-write between Rust and the legacy MySQL `stock_availability`.

## 7. Success criteria

The engine is successful when:

1. The legacy `Stock_audit_lib` reconciliation library can be retired without anyone noticing.
2. The chaos integration test (200 concurrent reserves against `on_hand=50`) shows exactly 50 successes and 150 `InsufficientStock` errors, deterministically.
3. Two storefronts can be configured to show different quantities for the same SKU without any code change.
4. The full ledger for any SKU is one query away, with actor, reason, and source-document trail.
5. Adding a new movement type is a one-place enum change; the compiler enforces every consumer handles it.
6. The cutover from the legacy module is one PR per call site, reversible, with seven consecutive days of shadow-mode parity proven beforehand.

## 8. Open clarifications

To resolve before M2 detailed planning starts:

- Multi-tenancy at v1: TES is single-tenant. We carry `tenant_id` in the schema for future flexibility, but do we expose tenant management through admin APIs, or hardcode one default tenant at boot?
- Auth model for the admin GraphQL: JWT (issued by an external IdP) or local-only API keys for the first release?
- POS station identity: do POS reservations carry a station id (for in-store-pickup later), or only the cashier user id?
- Reservation TTL defaults: cart 30 minutes? POS hold unlimited until session ends? Per-tenant or hardcoded?

## 9. Related documents

- [`constitution.md`](constitution.md) — durable principles every change must respect.
- [`architecture.md`](architecture.md) — three-layer model, data flow, key components.
- [`integrations.md`](integrations.md) — how ops, POS, storefronts, and workers consume the engine.
- [`tasks.md`](tasks.md) — main tasks (M1, M2, M3). Sub-tasks land per milestone.
- [`adr/`](adr/) — individual architectural decisions.
