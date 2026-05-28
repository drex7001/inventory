use crate::ids::{LocationId, PoolId, PolicyId, SkuId, StorefrontId, TenantId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    Shopify,
    Daraz,
    WooCommerce,
    Manual,
    Pos,
}

/// Opaque blob of channel credentials. Serialized form is implementation
/// defined per channel; nothing in `inventory-core` consults its contents.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChannelCredentials(pub serde_json::Value);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Storefront {
    pub id: StorefrontId,
    pub tenant_id: TenantId,
    /// Legacy 2-char prefix (`SH`, `DZ`, `WC`) mapped to a stable id here.
    pub code: String,
    pub name: String,
    pub kind: ChannelKind,
    pub pool_id: Option<PoolId>,
    /// If `false`, the storefront is read-only; we don't push stock to it.
    pub manage_stocks: bool,
    pub default_location_id: LocationId,
    pub credentials: ChannelCredentials,
}

/// How a storefront exposes its inventory to customers. The legacy app had
/// only one mode — push the raw warehouse count. Per the product spec, each
/// storefront should be able to display physical, sellable, adjusted, capped,
/// status-only, hidden, or backorder quantities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ChannelExposureMode {
    /// Show `sum(on_hand)` across visible locations.
    Physical,
    /// Show `sum(available)`.
    Sellable,
    /// Show `max(0, sum(available) - buffer - safety_stock)`.
    Adjusted { buffer: i64, safety_stock: i64 },
    /// Show `min(max, sum(available))`.
    Capped { max: i64 },
    /// 1 if any stock, 0 if not. Used to expose "in stock" without a number.
    StatusOnly,
    /// Do not sync this storefront for this SKU.
    Hidden,
    /// Allow overselling up to `max_backorder` units, promising delivery in
    /// `lead_days`. Available + lead-time-incoming, capped.
    Backorder { lead_days: u16, max_backorder: i64 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChannelInventoryPolicy {
    pub id: PolicyId,
    pub tenant_id: TenantId,
    pub storefront_id: StorefrontId,
    /// `None` = applies to every SKU as a fallback.
    pub sku_id: Option<SkuId>,
    /// `None` = applies to every location the storefront sees.
    pub location_group_id: Option<PoolId>,
    pub mode: ChannelExposureMode,
    /// Higher number wins; ties broken by specificity.
    pub priority: i16,
    pub active_from: Option<OffsetDateTime>,
    pub active_to: Option<OffsetDateTime>,
}

impl ChannelInventoryPolicy {
    /// Returns true if this policy is currently active at the given instant.
    pub fn is_active_at(&self, t: OffsetDateTime) -> bool {
        self.active_from.is_none_or(|from| from <= t)
            && self.active_to.is_none_or(|to| t < to)
    }

    /// Specificity score for tie-breaking when two policies have the same
    /// priority. Higher = more specific (sku+group beats sku alone).
    pub fn specificity(&self) -> u8 {
        (self.sku_id.is_some() as u8) << 1 | (self.location_group_id.is_some() as u8)
    }
}
