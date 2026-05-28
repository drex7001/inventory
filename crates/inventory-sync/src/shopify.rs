//! Shopify GraphQL inventoryAdjustQuantities / inventorySetQuantities adapter.
//! Mirrors `application/libraries/Storefront/Shopify.php` in the legacy app.
//! Skeleton only; real GraphQL wiring lands in M2.

use crate::adapter::{
    AdjustmentResult, ChannelAdapter, ChannelError, InventoryAdjustment, InventorySet, SetResult,
};
use async_trait::async_trait;
use inventory_core::{ChannelKind, SkuCode};

pub struct ShopifyAdapter {
    pub shop_domain: String,
    pub access_token: String,
    pub api_version: String,
    pub location_gid: String,
}

#[async_trait]
impl ChannelAdapter for ShopifyAdapter {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Shopify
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
