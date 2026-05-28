use inventory_db::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
}
