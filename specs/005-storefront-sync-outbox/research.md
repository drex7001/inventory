# Research Notes: Storefront Sync Outbox

Status: Draft

---

## Decision: Transactional outbox, not a synchronous channel call inside the ledger write

**Rationale.** A stock movement must be durable before the channel is called. Making the channel API call inside the database transaction would hold the transaction open across a network round-trip (potentially seconds), blocking other writes on the same rows and making every stock write dependent on the channel's availability. Instead, the ledger write emits a database row atomically and returns immediately. A separate drain worker makes the channel call asynchronously.

**Rejected alternative.** Call the channel adapter synchronously after the transaction commits. This is the "outbox-less" pattern. It introduces a window between the commit and the call where a process crash silently drops the update. The legacy TES app suffered exactly this failure (see below).

**Legacy pain it fixes.** The legacy CodeIgniter application maintained a `stock_update_logs` table. Stock mutations were made by 23 separate methods on `Model\Stock_availability`, each updating a subset of 15 derived columns. The log insert was a separate statement after the column updates, with no explicit transaction coupling the two. A process crash, a PHP fatal error, or a slow queue consumer between the column update and the log insert would produce stock changes that were never synced to any storefront. Operators noticed discrepancies days later. The result was a chronic, self-repairing-by-drift loop: manual corrections → new drift → more manual corrections.

---

## Decision: Write the outbox row inside the same database transaction as the ledger entry

**Rationale.** Atomicity is the key property. If the ledger insert succeeds but the outbox insert fails (or vice versa), the system is split: either stock changed without a sync event (missed update) or a sync event exists for a write that never happened (ghost update). By writing both inside one `DB::transaction`, the database guarantees they either both commit or both roll back.

**Rejected alternative.** Write the outbox row in an event listener that fires after the Eloquent `saved` event. Laravel's `saved` event fires after the Eloquent save but outside the caller's transaction boundary unless explicitly wrapped. A developer who forgets to wrap the listener in a transaction reintroduces the dual-write window.

**Legacy pain it fixes.** The `Queue::process_stock_update_logs` loop in the legacy app drained `stock_update_logs` rows that may not have existed for every write, because the log insert was outside any transaction coupling it to the stock mutation. The transactional outbox closes this gap at the schema level.

---

## Decision: FOR UPDATE SKIP LOCKED for the drain worker in production; portable lease for SQLite tests

**Rationale.** `FOR UPDATE SKIP LOCKED` is the canonical Postgres pattern for a multi-worker job queue: each worker issues a `SELECT ... FOR UPDATE SKIP LOCKED LIMIT n` to claim a batch of rows without blocking other workers or being blocked by them. Locked rows are skipped atomically. This gives horizontal scaling of drain workers with no coordination overhead.

SQLite does not support `SKIP LOCKED`. Silently using it would break the test suite on SQLite. Instead, the portable claim predicate is:

```sql
WHERE status = 'pending'
  AND available_after <= ?
  AND (locked_until IS NULL OR locked_until < ?)
ORDER BY created_at ASC
LIMIT ?
```

The worker then updates `locked_by` and `locked_until` in a follow-up statement. This is not concurrency-safe on Postgres (two workers can claim the same row in the window between the SELECT and the UPDATE), but it is correct in a single-worker test environment and in Postgres with a single drain worker process. M007 upgrades the claim to `FOR UPDATE SKIP LOCKED` for Postgres production.

**Rejected alternative.** Require Postgres for tests. This would mean every developer running tests locally and every CI environment needs a running Postgres instance. The current test posture (SQLite in memory) is faster, simpler, and more portable.

**Legacy pain it fixes.** The legacy `Queue::process_stock_update_logs` polling loop had no lease mechanism. If two PHP workers started simultaneously, both could claim the same log row, producing double-write. The lease (`locked_by` + `locked_until`) makes concurrent workers safe even without `SKIP LOCKED` as long as only one worker runs in the test environment.

---

## Decision: request_id as channel-side idempotency key

**Rationale.** Channel APIs such as Shopify's `inventoryAdjustQuantities` mutation accept a client-generated reference that prevents double-application of the same adjustment if the call is retried after a timeout. The outbox row stores a stable `request_id` (UUID generated at emit time) that is passed unchanged on every retry of that row. If the channel receives the same `request_id` twice it returns the original result instead of applying the adjustment again.

**Rejected alternative.** Use the ledger entry's `idempotency_key` as the channel idempotency key. The ledger idempotency key is a tenant-scoped business key chosen by the caller (e.g., `order-12345-ship`). Passing it directly to the channel leaks internal business keys to third-party systems. A separate `request_id` keeps the channel-facing key opaque and regeneratable on manual retry.

---

## Decision: absolute_qty (Set) rows supersede accumulated delta rows

**Rationale.** Delta rows accumulate adjustments from a known baseline. If previous deltas were not delivered (dropped, dead-lettered, or out-of-order), the accumulated delta no longer represents the correct quantity. An `absolute_qty` row tells the channel exactly what the quantity should be, regardless of what was previously delivered. When the drain worker finds a pending `absolute_qty` row for a `(storefront_id, sku_id)`, it marks all older pending `delta` rows as `superseded` before dispatching the Set. This prevents the channel from misinterpreting stale deltas after a repair.

**Rejected alternative.** Replay all deltas from the beginning. Requires knowing the channel's starting baseline, which is unreliable. Set operations are idempotent and self-describing.

**Legacy pain it fixes.** The legacy system had no repair mechanism. When the `stock_update_logs` drain loop dropped rows, the only recovery was a manual stock count that pushed the correct number to the storefront — exactly the `absolute_qty` pattern. Formalising it as a first-class row type makes repair automatic via reconciliation.

---

## Decision: Reconciliation is a periodic job, not a real-time guarantee

**Rationale.** Real-time reconciliation on every write would require a synchronous channel pull inside or immediately after the transaction, negating the async benefit of the outbox. Instead, a scheduled reconciliation job (configurable interval, default: hourly) pulls channel-reported quantities, compares them with `compute_display_quantity`, and emits Set repair rows for divergences. The outbox drain then delivers those repairs on the normal drain cycle.

**Rejected alternative.** Trust the outbox drain alone to keep channels in sync. For most operations this is correct. However, external events (manual channel edits, channel-side bugs, long dead-letter periods) can create divergence that the drain alone cannot detect. Reconciliation is the safety net.

**Drift self-healing model.** Divergence is detected → repair row emitted → drain delivers Set → channel updated. The only open window between detection and delivery is the drain interval (seconds to minutes). This is the same ethos as M001's replay verification: the system can always prove its state is correct and correct it autonomously.

---

## Decision: Hidden policy and manage_stocks=false produce no outbox row

**Rationale.** Emitting an outbox row for a Hidden SKU would require the drain worker to skip it anyway (since there is no quantity to push). Emitting for a `manage_stocks=false` storefront would cause a channel API call that is likely to fail or produce unintended side effects. Filtering at emit time eliminates unnecessary rows from the outbox, keeps the table lean, and avoids the drain worker needing policy awareness.

**Rejected alternative.** Emit a row and have the drain worker discard it. This adds row volume and requires the drain worker to re-evaluate policies that were already evaluated at emit time. Emit-time filtering is cleaner and consistent with the Rust design's `compute_display_quantity` skip logic (`qty = None` means skip).

---

## Decision: Reserve and Commit movements emit outbox rows

**Rationale.** From the Rust `movement.rs`:

> Internal state changes (Reserve, Commit) do affect `available` and therefore the displayed quantity on storefronts.

`affects_storefront_qty()` returns `true` for `Reserve` and `Commit`. A customer browsing Shopify should see the available count decrease as soon as a reservation is placed, not only when the item ships. Emitting an outbox row at reservation time ensures the channel reflects real availability.

**Rejected alternative.** Only emit on physical movements (on_hand changes). This would allow customers to over-add to cart during a reservation window because the channel still shows the pre-reservation quantity. Correct reservation accounting requires the channel to see the post-reservation display quantity.

---

## Open Questions

- What is the production drain worker deployment model: a Laravel queue worker, a scheduled artisan command, or a dedicated process? The spec leaves this as an implementation choice; the command interface is the same regardless.
- What is the correct Shopify API version and GraphQL mutation (`inventoryAdjustQuantities` vs `inventorySetQuantities`) for each channel kind? This is adapter-internal detail deferred to implementation.
- Should `request_id` be stable across manual retries (so the channel deduplicates the repair), or should it be regenerated on retry (so the channel treats it as a new authoritative value)? Current spec: stable across retries. This should be confirmed with channel documentation before implementation.
- What is the maximum batch size for each channel adapter? Configurable per adapter; document minimum safe default.
- Should reconciliation compare against all SKUs in our system or only SKUs the channel already knows about? Currently: all SKUs visible on the storefront per `storefront_locations`. Needs confirmation for Daraz and WooCommerce catalog sync behaviour.
- How should the drain worker handle a storefront whose credentials have been rotated mid-flight? The adapter will return `AuthException`; the row should backoff and dead-letter. Credential rotation recovery is out of scope for M005.
