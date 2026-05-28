#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = std::env::var("DATABASE_URL")?;
    // TODO(M2): LISTEN ledger_changed; refresh secondary projections.
    Ok(())
}
