//! Write-through projection. The pure projection function lives in
//! [`inventory_core::apply_to_balance`]; this module's job is to fetch the
//! current balance row inside a transaction, apply the entry, and write it
//! back. Adding it here (rather than in core) keeps the I/O concerns out of
//! the pure domain crate.

use inventory_core::{InventoryBalance, StockLedgerEntry};
use sqlx::{Postgres, Transaction};

/// Fetch `inventory_balances` for the entry's `(tenant, sku, location)`
/// (creating a zero row if absent), apply the projection in-memory, and
/// upsert the row back. Caller must hold the relevant advisory lock and
/// have opened the transaction.
pub async fn project_into_balance(
    tx: &mut Transaction<'_, Postgres>,
    entry: &StockLedgerEntry,
) -> Result<InventoryBalance, ProjectionError> {
    let _ = (tx, entry);
    // TODO(M1): implement balance SELECT FOR UPDATE + apply + UPSERT.
    // Placeholder so the crate compiles until the migrations land.
    unimplemented!("project_into_balance: lands with M1 migrations")
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectionError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Domain(#[from] inventory_core::DomainError),
}
