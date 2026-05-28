use crate::balance::InventoryBalance;
use crate::channel::{ChannelExposureMode, ChannelInventoryPolicy, Storefront};
use crate::ids::{PolicyId, SkuId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// What [`compute_display_quantity`] returns: the number to expose, the mode it
/// resolved to, and a human-readable explanation for audit / debugging.
///
/// `qty = None` means "do not sync this storefront for this SKU at all" (the
/// `Hidden` mode). The outbox skips rows where this is None.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayQuantity {
    pub sku_id: SkuId,
    pub qty: Option<i64>,
    pub mode_used: ChannelExposureMode,
    pub policy_applied: Option<PolicyId>,
    pub reason: String,
}

/// Pure projection of `(balances, policies) → DisplayQuantity`. The only
/// function the sync worker consults to decide what to push to a storefront.
///
/// **Resolution order.** Among the policies that match `(storefront, sku)` and
/// are active at `now`, the one with the highest `priority` wins; ties are
/// broken by [`ChannelInventoryPolicy::specificity`]. If no policy matches,
/// the tenant-default `Sellable` mode is used.
///
/// **Inputs.** `balances` are summed across the visible locations the caller
/// has already filtered. `policies` should already be filtered to this
/// storefront. `incoming` is the sum of open incoming-stock entries that
/// matter for Backorder lead-time calculations.
pub fn compute_display_quantity(
    sku_id: SkuId,
    storefront: &Storefront,
    balances: &[&InventoryBalance],
    policies: &[&ChannelInventoryPolicy],
    now: OffsetDateTime,
) -> DisplayQuantity {
    let (mode, policy_id) = match resolve_policy(sku_id, storefront, policies, now) {
        Some(p) => (p.mode.clone(), Some(p.id)),
        None => (ChannelExposureMode::Sellable, None),
    };

    let on_hand: i64 = balances.iter().map(|b| b.on_hand).sum();
    let available: i64 = balances.iter().map(|b| b.available).sum();
    let incoming: i64 = balances.iter().map(|b| b.incoming).sum();

    let (qty, reason) = match &mode {
        ChannelExposureMode::Physical => (Some(on_hand), format!("physical sum = {on_hand}")),
        ChannelExposureMode::Sellable => (Some(available), format!("sellable sum = {available}")),
        ChannelExposureMode::Adjusted { buffer, safety_stock } => {
            let q = (available - buffer - safety_stock).max(0);
            (
                Some(q),
                format!(
                    "adjusted: max(0, available {available} - buffer {buffer} - safety {safety_stock}) = {q}"
                ),
            )
        }
        ChannelExposureMode::Capped { max } => {
            let q = available.min(*max);
            (Some(q), format!("capped: min(available {available}, max {max}) = {q}"))
        }
        ChannelExposureMode::StatusOnly => {
            let q = if available > 0 { 1 } else { 0 };
            (Some(q), format!("status_only: available {available} -> {q}"))
        }
        ChannelExposureMode::Hidden => (None, "hidden: skip sync".to_owned()),
        ChannelExposureMode::Backorder { lead_days, max_backorder } => {
            let raw = available + incoming;
            let q = raw.min(*max_backorder);
            (
                Some(q),
                format!(
                    "backorder lead_days={lead_days}: min(available {available} + incoming {incoming}, cap {max_backorder}) = {q}"
                ),
            )
        }
    };

    DisplayQuantity { sku_id, qty, mode_used: mode, policy_applied: policy_id, reason }
}

fn resolve_policy<'a>(
    sku_id: SkuId,
    storefront: &Storefront,
    policies: &[&'a ChannelInventoryPolicy],
    now: OffsetDateTime,
) -> Option<&'a ChannelInventoryPolicy> {
    policies
        .iter()
        .copied()
        .filter(|p| p.tenant_id == storefront.tenant_id && p.storefront_id == storefront.id)
        .filter(|p| p.sku_id.map_or(true, |s| s == sku_id))
        .filter(|p| p.is_active_at(now))
        .max_by_key(|p| (p.priority, p.specificity()))
}
