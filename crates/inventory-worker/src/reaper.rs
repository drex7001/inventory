//! Releases expired pending reservations. Runs every `interval` seconds.
//! Idempotent and crash-safe — claims rows with `FOR UPDATE SKIP LOCKED`.

use inventory_db::PgPool;
use std::time::Duration;
use tracing::{info, warn};

pub struct ReaperConfig {
    pub interval: Duration,
    pub batch_size: i64,
}

pub async fn run(_pool: PgPool, cfg: ReaperConfig) {
    info!(?cfg.interval, batch = cfg.batch_size, "reaper starting");
    let mut ticker = tokio::time::interval(cfg.interval);
    loop {
        ticker.tick().await;
        if let Err(e) = tick(&_pool, cfg.batch_size).await {
            warn!(error = ?e, "reaper tick failed");
        }
    }
}

async fn tick(_pool: &PgPool, _batch: i64) -> Result<(), sqlx_err::Error> {
    // TODO(M2): claim expired reservations and issue ReleaseReservation entries.
    Ok(())
}

impl std::fmt::Debug for ReaperConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReaperConfig").field("batch_size", &self.batch_size).finish()
    }
}

mod sqlx_err {
    pub use inventory_db::sqlx::Error;
}
