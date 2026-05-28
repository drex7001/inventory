use crate::adapter::{
    AdjustmentResult, ChannelAdapter, ChannelError, InventoryAdjustment, InventorySet, SetResult,
};
use async_trait::async_trait;
use inventory_core::{ChannelKind, SkuCode};

pub struct DarazAdapter {
    pub api_url: String,
    pub api_key: String,
    pub seller_id: String,
}

#[async_trait]
impl ChannelAdapter for DarazAdapter {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Daraz
    }

    async fn adjust_inventory(
        &self,
        _batch: Vec<InventoryAdjustment>,
    ) -> Result<Vec<AdjustmentResult>, ChannelError> {
        Err(ChannelError::NotConfigured)
    }

    async fn set_inventory(
        &self,
        _batch: Vec<InventorySet>,
    ) -> Result<Vec<SetResult>, ChannelError> {
        Err(ChannelError::NotConfigured)
    }

    async fn pull_product_inventory(
        &self,
        _sku: &SkuCode,
    ) -> Result<Option<i64>, ChannelError> {
        Err(ChannelError::NotConfigured)
    }
}
