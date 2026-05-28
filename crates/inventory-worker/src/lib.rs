//! Long-running background tasks. Three binaries: `reaper` (releases expired
//! reservations), `sync` (drains the outbox to channels), `projector`
//! (LISTEN/NOTIFY consumer for non-balance projections).

pub mod reaper;
pub mod outbox;
