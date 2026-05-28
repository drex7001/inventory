use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber_init();
    let db_url = std::env::var("DATABASE_URL")?;
    let pool = inventory_db::pool::connect(&db_url, 4).await?;
    inventory_worker::reaper::run(
        pool,
        inventory_worker::reaper::ReaperConfig {
            interval: Duration::from_secs(30),
            batch_size: 100,
        },
    )
    .await;
    Ok(())
}

fn tracing_subscriber_init() {
    // Minimal stub; the server crate has the full pipeline.
}
