//! Drains `inventory_outbox` rows to channel adapters with exponential
//! backoff. Wakes on `pg_notify('outbox_ready', storefront_id)`.

use inventory_db::PgPool;
use tracing::info;

pub async fn run(_pool: PgPool) {
    info!("outbox worker starting");
    // TODO(M2): LISTEN outbox_ready; claim+dispatch loop.
}
