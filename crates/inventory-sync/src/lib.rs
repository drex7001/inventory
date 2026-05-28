//! Channel adapters for outbound storefront sync (Shopify, Daraz, ...).
//! Each adapter implements [`ChannelAdapter`]; the outbox worker dispatches
//! rows to the right one.

pub mod adapter;
pub mod shopify;
pub mod daraz;
pub mod manual;

pub use adapter::{
    AdjustmentResult, ChannelAdapter, ChannelError, InventoryAdjustment, InventorySet, SetResult,
};
