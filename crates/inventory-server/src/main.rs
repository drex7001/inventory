use clap::Parser;
use std::net::SocketAddr;
use tracing_subscriber::EnvFilter;

#[derive(clap::Parser)]
struct Args {
    /// Service role: api | worker | projector | all
    #[arg(long, default_value = "all", env = "INVENTORY_ROLE")]
    role: String,

    #[arg(long, default_value = "0.0.0.0:8080", env = "SERVER_BIND")]
    bind: SocketAddr,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .json()
        .init();

    let args = Args::parse();
    tracing::info!(role = %args.role, bind = %args.bind, "inventory-server starting");

    let app = inventory_api::router();
    let listener = tokio::net::TcpListener::bind(args.bind).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
