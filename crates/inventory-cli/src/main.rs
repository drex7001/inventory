use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "inventory-cli", version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// One-shot migration from the legacy MySQL `stock_availability` table
    /// into the Postgres ledger as `OpeningBalance` entries.
    MigrateMysql {
        #[arg(long, env = "LEGACY_MYSQL_URL")]
        source_dsn: String,
        #[arg(long, env = "TENANT_ID")]
        tenant: String,
    },

    /// Diff Rust balances against the legacy MySQL `stock_availability`.
    /// Outputs a CSV in the shape of `stock_audit_all_2026-02-11.csv`.
    Verify {
        #[arg(long, env = "LEGACY_MYSQL_URL")]
        against_mysql: String,
    },

    /// Rebuild `inventory_balances` from the ledger and diff against the live
    /// projection. Any non-zero diff is a P1.
    ReplayAudit {
        #[arg(long)]
        as_of: Option<String>,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().init();
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::MigrateMysql { source_dsn: _, tenant: _ } => {
            anyhow::bail!("not implemented yet (M1)")
        }
        Cmd::Verify { against_mysql: _ } => anyhow::bail!("not implemented yet (M1)"),
        Cmd::ReplayAudit { as_of: _ } => anyhow::bail!("not implemented yet (M1)"),
    }
}
