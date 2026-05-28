//! HTTP handlers grouped by resource. Each module owns the endpoints
//! documented in [`docs/integrations.md`](../../../../../docs/integrations.md).
//!
//! Handlers are intentionally thin: parse → call service layer → map errors →
//! return JSON. No business logic here.

pub mod health;
pub mod pos;
pub mod transfers;
