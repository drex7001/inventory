//! Test helpers: a per-module Postgres testcontainer plus proptest strategies
//! for the domain types. Used by `integration/` and by individual crate
//! integration tests.

use inventory_db::PgPool;
use testcontainers::{ContainerAsync, ImageExt};
use testcontainers_modules::postgres::Postgres;

pub struct TestPg {
    pub pool: PgPool,
    // Keep the container alive for the lifetime of the test.
    pub _container: ContainerAsync<Postgres>,
}

pub async fn start_pg() -> anyhow::Result<TestPg> {
    use testcontainers::runners::AsyncRunner;

    let container = Postgres::default().with_tag("16-alpine").start().await?;
    let host = container.get_host().await?;
    let port = container.get_host_port_ipv4(5432).await?;
    let url = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    let pool = inventory_db::pool::connect(&url, 4).await?;
    inventory_db::pool::migrate(&pool).await?;
    Ok(TestPg { pool, _container: container })
}

pub mod strategies {
    use inventory_core::MovementType;
    use proptest::prelude::*;

    /// proptest strategy that picks any MovementType uniformly.
    pub fn movement_type() -> impl Strategy<Value = MovementType> {
        use MovementType::*;
        prop_oneof![
            Just(Receipt), Just(SupplierReturnReceipt), Just(CustomerReturnReceipt),
            Just(TransferReceipt), Just(OpeningBalance),
            Just(SaleShipment), Just(PosSale), Just(SupplierReturnShipment),
            Just(TransferShipment), Just(LossWriteOff), Just(DamageWriteOff),
            Just(Reserve), Just(ReleaseReservation), Just(Commit), Just(ReleaseCommitment),
            Just(QcPass), Just(QcFail),
            Just(MarkDamaged), Just(MarkUndamaged), Just(MarkLost), Just(MarkFound),
            Just(AdjustIn), Just(AdjustOut), Just(Rack), Just(Unrack),
        ]
    }
}
