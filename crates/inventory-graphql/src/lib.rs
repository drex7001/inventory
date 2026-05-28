//! GraphQL surface for admin reporting and read-heavy queries. Mutations are
//! limited to admin overrides and route through the same service layer the
//! REST handlers use, so they go through the same ledger pipeline.

use async_graphql::{EmptyMutation, EmptySubscription, Object, Schema};

pub struct Query;

#[Object]
impl Query {
    async fn ping(&self) -> &'static str {
        "pong"
    }
}

pub type AppSchema = Schema<Query, EmptyMutation, EmptySubscription>;

pub fn schema() -> AppSchema {
    Schema::build(Query, EmptyMutation, EmptySubscription).finish()
}
