use async_trait::async_trait;
use inventory_core::{ChannelKind, SkuCode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum ChannelError {
    #[error("transport: {0}")]
    Transport(String),
    #[error("authentication: {0}")]
    Auth(String),
    #[error("rate limited: retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    #[error("channel rejected request: {0}")]
    BadRequest(String),
    #[error("channel returned 5xx: {0}")]
    Upstream(String),
    #[error("not configured")]
    NotConfigured,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InventoryAdjustment {
    pub sku: SkuCode,
    pub delta: i64,
    pub request_id: Uuid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InventorySet {
    pub sku: SkuCode,
    pub absolute_qty: i64,
    pub request_id: Uuid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdjustmentResult {
    pub request_id: Uuid,
    pub channel_doc_id: Option<String>,
    pub success: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetResult {
    pub request_id: Uuid,
    pub channel_doc_id: Option<String>,
    pub success: bool,
    pub error: Option<String>,
}

#[async_trait]
pub trait ChannelAdapter: Send + Sync {
    fn kind(&self) -> ChannelKind;

    async fn adjust_inventory(
        &self,
        batch: Vec<InventoryAdjustment>,
    ) -> Result<Vec<AdjustmentResult>, ChannelError>;

    async fn set_inventory(
        &self,
        batch: Vec<InventorySet>,
    ) -> Result<Vec<SetResult>, ChannelError>;

    async fn pull_product_inventory(
        &self,
        sku: &SkuCode,
    ) -> Result<Option<i64>, ChannelError>;
}
