//! Persistence layer. Wraps sqlx, exposes typed repositories that take a
//! `&mut Transaction<'_, Postgres>` so the service layer composes them
//! transactionally.

pub mod pool;
pub mod projection;
pub mod sql_mapping;

pub use pool::PgPool;
pub use sqlx;
