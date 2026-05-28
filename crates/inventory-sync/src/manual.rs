use crate::adapter::{
    AdjustmentResult, ChannelAdapter, ChannelError, InventoryAdjustment, InventorySet, SetResult,
};
use async_trait::async_trait;
use inventory_core::{ChannelKind, SkuCode};

/// No-op adapter for in-house storefronts that don't need outbound sync —
/// stock visibility comes from `GET /v1/availability` directly.
pub struct ManualAdapter;

#[async_trait]
impl ChannelAdapter for ManualAdapter {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Manual
    }

    async fn adjust_inventory(
        &self,
        batch: Vec<InventoryAdjustment>,
    ) -> Result<Vec<AdjustmentResult>, ChannelError> {
        Ok(batch
            .into_iter()
            .map(|a| AdjustmentResult {
                request_id: a.request_id,
                channel_doc_id: None,
                success: true,
                error: None,
            })
            .collect())
    }

    async fn set_inventory(
        &self,
        batch: Vec<InventorySet>,
    ) -> Result<Vec<SetResult>, ChannelError> {
        Ok(batch
            .into_iter()
            .map(|s| SetResult {
                request_id: s.request_id,
                channel_doc_id: None,
                success: true,
                error: None,
            })
            .collect())
    }

    async fn pull_product_inventory(
        &self,
        _sku: &SkuCode,
    ) -> Result<Option<i64>, ChannelError> {
        Ok(None)
    }
}
