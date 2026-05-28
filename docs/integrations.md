# Integrations — TES Inventory Engine

> **What this document is.** A consumer-facing guide to how external systems (the legacy ops back-office, the POS app, storefronts, and background sync workers) integrate with the inventory engine. It documents the engine's generalization model, the per-consumer endpoint usage, and the authentication, idempotency, and error conventions each consumer follows.
>
> If you are adding a new consumer (a wholesale portal, a mobile picker app, a B2B EDI feed), this is the document that tells you what shape to fit into.

## 1. Generalization principle

The inventory engine is **consumer-agnostic**. There is no "POS API" or "ops API" or "Shopify API" inside the service — there is one engine that exposes:

- A REST surface for transactional writes and external integration.
- A GraphQL surface for admin reads and reporting.
- An outbound channel-adapter layer for storefront sync.

Each external system (ops back-office, POS, Shopify, etc.) is a **consumer** that uses some subset of this surface. The engine doesn't model "where the request came from"; it models *what* the request is doing.

What differs per consumer is:

| Aspect | Varies per consumer |
|---|---|
| Authentication credentials | API key vs JWT, scopes |
| Default tenant + storefront context | derived from auth, not request body |
| Subset of endpoints actually called | each consumer uses a slice |
| Idempotency key construction | each consumer has its own scheme |
| Expected error handling | each consumer recovers differently |
| Display policy at read time | resolved through `channel_inventory_policies` |

What is **invariant** across consumers:

- Every write needs an idempotency key.
- Every write produces ≥1 ledger entry; no consumer bypasses the ledger.
- Every read of `available` is honoured the same way regardless of caller — the engine never asks "are you the POS or are you Shopify" before answering.

This principle is locked in [`constitution.md`](constitution.md) Articles I, III, and VII.

## 2. Consumers at a glance

```
┌────────────────────────┐     ┌─────────────────────┐
│  Ops back-office       │     │  POS terminals      │
│  (CodeIgniter PHP)     │     │  (cashier app)      │
│   ─ stock-in (GRN)     │     │   ─ scan items      │
│   ─ adjustments        │     │   ─ reserve cart    │
│   ─ transfers          │     │   ─ complete sale   │
│   ─ audits, reporting  │     │   ─ park / recall   │
│   ─ returns to supplier│     │   ─ customer returns│
└────────┬───────────────┘     └──────────┬──────────┘
         │ HTTPS                          │ HTTPS
         │ API key (service)              │ JWT (cashier user)
         ▼                                ▼
   ┌─────────────────────────────────────────────────┐
   │           Inventory Engine  (Rust)              │
   │   REST / GraphQL  +  outbound sync workers      │
   │   ─ ledger (truth)                              │
   │   ─ balances (projection)                       │
   │   ─ reservations                                │
   │   ─ channel policies                            │
   │   ─ outbox                                      │
   └─────────────────────────────────────────────────┘
         ▲                                ▲
         │ HTTPS                          │ outbound HTTPS
         │ API key (storefront read)      │ API tokens
         │                                │
┌────────┴───────────┐     ┌──────────────┴──────────┐
│  Storefronts       │     │   Channel adapters       │
│  (Shopify Web,     │     │   (push to Shopify,      │
│   Daraz Web, …)    │     │    Daraz, …)             │
│   ─ availability   │     │   ─ inventorySet/Adjust  │
│     read           │     │   ─ outbox drain         │
└────────────────────┘     └──────────────────────────┘
```

Four kinds of consumer:

1. **Ops back-office** — the CodeIgniter app. High-volume admin writes; needs the full surface.
2. **POS terminals** — a UI used by cashiers. Low-latency read + reserve + sale; needs scan + reservation + sale endpoints.
3. **Storefronts** — Shopify, Daraz, etc. They mostly *receive* pushed quantities from us via the channel adapters. They occasionally call `/v1/availability` to confirm.
4. **Background workers** — the engine's own workers (reaper, outbox sync, projector). Internal; not really "integrations" but listed here for completeness.

## 3. Consumer details

### 3.1 Ops back-office (CodeIgniter)

**Who it is.** The PHP app at [tops/](../../tops/). The team's day-to-day back-office: receiving, transfers, returns, manual adjustments, reporting, supplier management.

**How it authenticates.** One API key per environment, hashed with Argon2id, stored in `api_keys`. Scopes: `inventory:write`, `inventory:read`. The key prefix appears in admin UIs; the secret is held in the PHP app's encrypted config.

**Tenant + storefront context.** Single tenant in v1; derived from the API key. Storefront context is supplied per request when relevant.

**Endpoints it uses.**

| Use case | Endpoint | Notes |
|---|---|---|
| Receive a PO | `POST /v1/receipts` | Replaces [Api::stock_in](../../tops/application/controllers/Api.php) |
| Create warehouse / store | `POST /v1/admin/locations` | Replaces [gman/Warehouse_controller::store](../../tops/application/controllers/gman/Warehouse_controller.php) |
| Update warehouse | `PUT /v1/admin/locations/:id` | Address, fulfilable_cities, sellable flag |
| Create / update pool | `POST /v1/admin/pools` / `PUT /v1/admin/pools/:id` | Replaces [gman/Pool_controller](../../tops/application/controllers/gman/Pool_controller.php) |
| Link storefront ↔ location | `PUT /v1/storefronts/:id/locations` | Sets the M2M and the `is_primary` flag (which mirrors `default_location_id`) |
| Open transfer | `POST /v1/transfers` | Creates in `Pending` state |
| Add items to transfer | `POST /v1/transfers/:id/items` | While `Pending` / `Processing`; no stock effect yet |
| Ship transfer | `POST /v1/transfers/:id/ship` | `Processing → InTransit`; writes `TransferShipment` ledger entry |
| Receive transfer | `POST /v1/transfers/:id/receive` | `InTransit → Completed`; writes `TransferReceipt`; discrepancies become `AdjustOut` |
| Cancel transfer | `POST /v1/transfers/:id/cancel` | Reverses any prior shipment under same `correlation_id` |
| Customer return | `POST /v1/returns/customer` + `POST /v1/returns/customer/:id/resolve` | Two-step: receive then inspect |
| Supplier return | `POST /v1/returns/supplier` | Replaces [Supplier_return::save_transfer](../../tops/application/models/supplier_return.php) |
| Manual adjustment | `POST /v1/adjustments` | Mandatory `reason_code` + `actor_id` |
| Mark damaged / lost / found / racked | `POST /v1/units/:id/mark` | Per-unit state flip for serialized SKUs |
| Cancel an order's commitment | `POST /v1/orders/:id/cancel` | Releases committed back to available |
| Read availability | `GET /v1/availability` | Uses ops's own storefront context (typically *Physical* mode) |
| Read balances | `GET /v1/balances`, `GET /v1/skus/:sku/ledger` | Reporting dashboards |
| Force adjustment (admin only) | `mutation forceAdjust` (GraphQL) | Restricted by JWT scope; writes a ledger row with reason `MANUAL_OVERRIDE` |

**Current-warehouse context.** Ops users carry their currently selected warehouse per-request via the `X-Current-Location` header (location code or UUID). The PHP adapter maps the legacy `Users::get_current_user_config_val('currentwarehouse')` value to this header. The engine does **not** maintain server-side per-user warehouse state; absence of the header on a write that needs it returns an error rather than silently defaulting (constitution Article XI).

**Idempotency.** The PHP adapter constructs keys deterministically from the source document. For example, a GRN with id `GRN-2026-00321` line 4 uses key `grn:GRN-2026-00321:line:4`. A retry of the same GRN produces no duplicate ledger entry.

**Error handling.** The PHP adapter exposes the engine's status codes verbatim:
- `409 insufficient_stock` — surface to the user; do not retry without resolution.
- `409 negative_balance` — log + page on-call; this is a tripwire.
- `5xx` — retry with the same idempotency key.

**Where it lives in PHP.** One file: [`InventoryService.php`](../../tops/application/libraries/InventoryService.php) (to be created at cutover). Method signatures mirror the legacy `Stock_availability` / `Inventory_mdl` mutators so call sites barely change. See [`architecture.md` §7](architecture.md#7-integration-with-the-codeigniter-app) for the legacy → new call map.

---

### 3.2 POS terminals

**Who it is.** The cashier-facing application running on store terminals. It scans items, builds a cart, completes sales, parks and recalls held sales, and processes in-store returns.

**How it authenticates.** JWT issued per cashier user, claims include `sub` (user id), `tenant_id`, `roles`, `station_id`, `default_storefront_id`. Short-lived (4 hours); refresh by re-login. JWT lives in the terminal's secure store.

**Tenant + storefront context.** Derived from the JWT — `tenant_id` and `default_storefront_id` come from the claims. The storefront is the POS-mode storefront for that store (a `Storefront` row of `ChannelKind::Pos`). One per physical store; each maps to its location.

**Endpoints it uses.**

| Use case | Endpoint | Notes |
|---|---|---|
| Scan a barcode | `POST /v1/units/scan` | Returns sku, unit, current state, availability at this location |
| Add line to cart (reserve) | `POST /v1/reservations` | `source: { kind: pos, user_id, station }`; `expires_at = now + 30 min` |
| Park a sale | (no-op in engine) | Reservations have an expiry that survives the parked state; reaper releases if cashier doesn't recall |
| Recall a parked sale | `POST /v1/reservations/:id/refresh` *(M2)* | Extends the expiry |
| Remove a cart line | `POST /v1/reservations/:id/release` | Reason: `cart_remove` |
| Complete the sale | `POST /v1/pos/sales` | Single call that converts reservations → `PosSale` ledger entries atomically |
| Customer return at till | `POST /v1/returns/customer` + immediate `/resolve` | Same engine endpoints as ops, but resolved on the spot |
| Look up stock at neighbour stores | `GET /v1/availability?sku=X&storefront=Y` | For "we don't have it but the other store does" |

**Idempotency.** Each terminal generates a UUIDv7 per cart line + per sale. Retries of the same line use the same key. The `POST /v1/pos/sales` request carries `idempotency_key = "pos:" + terminal_id + ":" + sale_uuid`.

**Latency budget.** The hot path is `POST /v1/units/scan` → `POST /v1/reservations`. Target ≤ 50 ms p99 end-to-end. The advisory-lock + balance-update pattern in [`architecture.md` §4](architecture.md#4-the-hot-write-path-reserve--commit--fulfill) is designed for this.

**Offline resilience.** Network blips at the till can't lose sales:

- The terminal queues writes locally if the engine is unreachable.
- Each queued write already has its idempotency key set client-side.
- When connection returns, the terminal replays in order. The engine handles retries as no-ops.
- The terminal must not allow new reservations while offline beyond a configured window (default 5 min) — that's a policy decision per tenant; we expose a `GET /v1/health/ready` probe so the terminal knows the engine state.

**Error handling.** POS expects user-visible messages, so the terminal maps engine errors to cashier-readable text:
- `409 insufficient_stock` → "Only N available at this store. Try another store?"
- `409 reservation_expired` → "Cart timed out. Re-scan items."
- `4xx authentication` → "Logged out. Please log in again."
- `5xx` → "Cannot reach inventory. Retry in a few seconds." (terminal continues retrying in background).

**Where it lives.** The POS app is a separate project (not in this repo). The contract it implements is the REST surface documented here. M2 will add a thin TypeScript client (`@tes/inventory-pos-client`) that wraps the relevant endpoints with type-safe DTOs.

---

### 3.3 Storefronts (Shopify, Daraz, …)

**Who they are.** External sales channels we push inventory to and occasionally pull from.

**How they "integrate."** Two flows:

1. **Outbound** — we push availability to them. Driven by the **outbox worker** ([`architecture.md` §6](architecture.md#6-outbound-sync)), not by inbound requests from the storefront. The worker calls the storefront's GraphQL/REST inventory mutations using the appropriate channel adapter.
2. **Inbound** — storefront places orders that flow into our system via the legacy CodeIgniter app's order ingestion (`Cron::site_orders`). The Rust service is **not** the order ingest path; it only owns inventory state changes that those orders cause. The PHP order ingest calls `POST /v1/reservations/:id/commit` and `POST /v1/orders/:id/fulfill` when orders confirm and ship.

**Authentication.** Per-storefront credentials stored in `storefronts.credentials` (JSONB). The shape is adapter-specific (Shopify uses `X-Shopify-Access-Token`; Daraz uses an API key + signature).

**Endpoints they touch (rarely).**

| Use case | Endpoint | Notes |
|---|---|---|
| Confirm availability before checkout | `GET /v1/availability` | Optional; most storefronts trust their cached qty |
| Webhook back to us | Not currently used | Storefront webhooks land in PHP; PHP calls Rust |

**Display policy.** Resolved per `(storefront, sku, location_group)` via `channel_inventory_policies`. The outbox worker computes `DisplayQuantity` at sync time and pushes that number; the storefront's customer sees what the policy decides. The policy is set in the admin UI (M2) or directly via REST/GraphQL.

**Error handling on outbound push.** The worker treats transient adapter failures (timeouts, rate limits, 5xx) as retryable with exponential backoff via the `available_after` column. Permanent failures (400, 401, 403) advance the row to `dead` status and surface a Prometheus alert. Manual replay is a one-line CLI: `inventory-cli sync replay --outbox-id=…`.

---

### 3.4 Background workers (internal)

Three workers run continuously. They are not "external integrations," but the engine treats their requests with the same auth + idempotency machinery so the same code paths cover them.

| Worker | What it does | Endpoint or mechanism |
|---|---|---|
| Reaper | Releases expired pending reservations | Direct DB access via `inventory-db` repos; produces `ReleaseReservation` ledger entries |
| Outbox sync | Drains `inventory_outbox` to channel adapters | Direct DB access + `inventory-sync::ChannelAdapter` |
| Projector | Refreshes secondary projections from `LISTEN ledger_changed` | Direct DB access |

Workers authenticate to Postgres as the `application_role` like the API process does. They run inside the same `inventory-server` binary, scheduled by Tokio, or split out at deploy time via `--role worker`.

## 4. Per-consumer endpoint matrix

A condensed view of which consumer uses which endpoint. `R` = read, `W` = write, `—` = not used.

| Endpoint | Ops | POS | Storefront | Worker |
|---|:---:|:---:|:---:|:---:|
| `POST /v1/units/scan` | — | W | — | — |
| `POST /v1/pos/sales` | — | W | — | — |
| `POST /v1/reservations` | R/W* | W | — | — |
| `POST /v1/reservations/:id/commit` | W | — | — | — |
| `POST /v1/reservations/:id/release` | W | W | — | W (reaper) |
| `POST /v1/orders/:id/fulfill` | W | — | — | — |
| `POST /v1/orders/:id/cancel` | W | — | — | — |
| `POST /v1/receipts` | W | — | — | — |
| `POST /v1/transfers` + `/receive` | W | — | — | — |
| `POST /v1/returns/customer` | W | W | — | — |
| `POST /v1/returns/supplier` | W | — | — | — |
| `POST /v1/adjustments` | W | — | — | — |
| `POST /v1/units/:id/mark` | W | W (damaged at till) | — | — |
| `GET /v1/availability` | R | R | R (rarely) | — |
| `GET /v1/balances` | R | — | — | — |
| `GET /v1/skus/:sku/ledger` | R | — | — | — |
| `PUT /v1/storefronts/:id/policies/:policy_id` | W (admin) | — | — | — |
| `POST /v1/sync/storefronts/:id/push` | W (manual) | — | — | W |
| `POST /v1/sync/storefronts/:id/pull` | W (drift) | — | — | — |
| GraphQL admin schema | R + admin W | — | — | — |

*Ops reserves only for the "manual hold" workflow (e.g., a customer call); routine ops adjustments don't reserve.

## 5. Authentication summary

| Consumer | Mechanism | Issued by | Key claim |
|---|---|---|---|
| Ops (CodeIgniter) | API key | Operator (admin UI) | Stored in PHP encrypted config |
| POS terminal | JWT (HS256/RS256) | TES auth service | `sub`, `tenant_id`, `station_id`, `default_storefront_id` |
| Admin UI / GraphQL | JWT | TES auth service | `sub`, `tenant_id`, `roles=[admin, ops]` |
| Sync workers | n/a (in-process) | n/a | DB-level via `application_role` |
| Storefront adapter calls (outbound) | Storefront's own auth | The storefront vendor | Per-channel; held in `storefronts.credentials` |

API keys are hashed with Argon2id. JWTs are validated with `jsonwebtoken`. Both pass through the same Axum middleware that attaches `tenant_id` to the request extensions.

## 6. Idempotency conventions per consumer

| Consumer | Key format | Example |
|---|---|---|
| Ops PHP adapter | `<source_doc_type>:<source_doc_id>[:<line_no>]` | `grn:GRN-2026-00321:line:4` |
| POS terminal | `pos:<terminal_id>:<uuid_v7>` | `pos:T-COLOMBO-03:01HZ…` |
| Storefront order ingest (via PHP) | `order:<storefront_code>:<external_order_id>` | `order:SH:5012398401` |
| Outbox worker | `outbox:<outbox_id>` (towards channel) | `outbox:31415` |

The engine doesn't care about the format — it just stores and unique-indexes whatever string the client sends. The conventions above are what each consumer commits to so a retry from the same source produces a no-op.

## 7. Versioning and stability

REST endpoints are versioned in the URL (`/v1/…`). Breaking changes ship under `/v2/…`; the old version stays alive for at least one milestone.

The PHP adapter pins to one major version. Future Rust client crates (`inventory-pos-client`, `inventory-php-client` if we generate one) will too.

GraphQL has no URL version; schema changes follow GraphQL conventions (additive changes free, removals deprecated for one milestone before removal).

## 8. Adding a new consumer

If a new consumer wants in (mobile picker app, wholesale portal, B2B EDI, a forecasting service):

1. Decide its auth mechanism — service keys or per-user JWT.
2. Pick the subset of REST + GraphQL it needs from the table above.
3. Decide its idempotency-key convention.
4. If it needs a different display policy, register a `channel_inventory_policies` row for it.
5. Decide if it's a *consumer of truth* (calls into the engine) or a *target of truth* (the engine pushes to it via a new `ChannelAdapter` impl).
6. Document the integration here, in its own §3.N subsection.

The engine itself almost never needs to change. The generalization is the feature.

## 9. Where to read next

- [`spec.md`](spec.md) — what the engine does and why.
- [`architecture.md`](architecture.md) — how the engine is structured internally.
- [`constitution.md`](constitution.md) — the durable rules every consumer respects.
- [`tasks.md`](tasks.md) — the roadmap; POS cutover is in M2.
- [`adr/`](adr/) — individual architectural decisions.
