#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_url = std::env::var("DATABASE_URL")?;
    let pool = inventory_db::pool::connect(&db_url, 4).await?;
    inventory_worker::outbox::run(pool).await;
    Ok(())
}
