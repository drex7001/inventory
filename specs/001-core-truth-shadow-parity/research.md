# Research Notes: Core Truth + Shadow Parity

Status: Draft

## Decision: Implement the next milestone in Laravel

Rationale:

- The current working tree is a Laravel 13 application.
- The old Rust workspace and docs are deleted locally.
- Reintroducing Rust would expand scope before the first useful inventory milestone.

Rejected alternative:

- Restore the old Rust workspace and continue from the prior scaffold. That would fight the current repo state and delay usable Laravel planning.

## Decision: API-first, no M1 UI

Rationale:

- The current frontend is the default Laravel welcome page.
- The milestone needs domain correctness more than presentation.
- Internal tools and tests can exercise the API directly.

Rejected alternative:

- Build an admin dashboard first. This adds UX scope before ledger invariants are proven.

## Decision: Internal API key auth for M1

Rationale:

- The app has no auth scaffold.
- API key middleware is enough for internal shadow-mode endpoints.
- It avoids adding Sanctum or Breeze before user and role needs are clear.

Rejected alternative:

- Install a full auth stack immediately. Useful later, not required for this milestone.

## Decision: Ledger write-through projection

Rationale:

- Each accepted movement writes a ledger entry and updates the current balance in one transaction.
- Reads stay simple.
- Replay can prove balances are rebuildable.

Rejected alternative:

- Compute balances only by summing the ledger on every read. This is simpler conceptually but will not scale for operational reads.

## Decision: Portable migrations for M1

Rationale:

- Tests currently use SQLite in memory.
- Laravel migrations should avoid database-specific triggers, generated columns, and row-level security in M1.
- Production hardening can add database-specific locks and policies later.

Rejected alternative:

- Require Postgres immediately. Stronger production guarantees, but larger setup burden and less aligned with the current skeleton.

## Decision: Snapshot parity before legacy direct connector

Rationale:

- Shadow parity can be modeled by importing legacy snapshot rows.
- This keeps the milestone testable without a live legacy MySQL connection.
- A direct connector can be an implementation detail later.

Rejected alternative:

- Build direct legacy MySQL verification first. Useful in production, but it makes local and CI tests harder.

## Decision: Model serial and batch tracking, enforce quantity behavior only

Rationale:

- The old design anticipated serial, batch, and quantity tracking.
- M1 should not block future schema compatibility.
- Serial and batch enforcement requires inventory units and batch tables, which are beyond the first milestone.

Rejected alternative:

- Ignore tracking type. That would create a migration problem when serial and batch stock arrives.

## Open Questions

- What is the canonical default tenant code for TES production?
- What are the canonical legacy SKU and warehouse/location identifiers?
- Which legacy statuses should be included in opening balance snapshots?
- Should damaged and lost quantities reduce `on_hand` or remain classified inside on-hand stock in later milestones?
- Which actors should be seeded for migration, system jobs, and integrations?
