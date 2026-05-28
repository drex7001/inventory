use crate::ids::{LocationId, PoolId, TenantId};
use serde::{Deserialize, Serialize};

/// What kind of place stock can sit. The Rust engine generalizes warehouses,
/// retail stores, virtual buckets, and in-transit pseudo-locations behind a
/// single [`Location`] type because they all share the same ledger and balance
/// machinery. The team's day-to-day vocabulary is "warehouse" — that's a
/// `Location` with `kind = Warehouse`. See
/// [`docs/warehouses.md`](../../../../docs/warehouses.md) for the warehouse
/// model in depth.
///
/// **Suppliers are not locations.** The legacy `supplierfacility` table
/// conflated owned warehouses (`suppliers_id = 274`) with supplier facilities
/// via a magic id. That's [Article XI](../../../../docs/constitution.md) of
/// our constitution: no magic singletons. Supplier identity for receipts and
/// supplier returns lives on `source_doc_type = PurchaseOrder | Return` +
/// `source_doc_id`, never as a `LocationKind`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationKind {
    /// A physical warehouse we own. The default kind.
    Warehouse,
    /// A retail store / POS-bearing location. Stock is held here for OTC sales.
    Store,
    /// A logical bucket not tied to physical space (e.g. "online reserved").
    Virtual,
    /// In-flight stock between two of our locations.
    Transit,
}

/// A stock-holding place. The team's word "warehouse" maps to `Location` with
/// `kind = Warehouse`; the broader type covers stores, virtual buckets, and
/// transit so the ledger/balance pipeline doesn't fork.
///
/// Address and contact fields are optional because not every kind has them
/// (a `Virtual` bucket doesn't), but warehouses and stores should populate
/// them — order routing reads `fulfilable_cities` and reporting reads address.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Location {
    pub id: LocationId,
    pub tenant_id: TenantId,
    pub code: String,
    pub name: String,
    pub kind: LocationKind,
    /// Group of storefronts + warehouses that share inventory access. A
    /// storefront pulls stock from every Warehouse-kind location in the
    /// same pool unless overridden by a `storefront_locations` row.
    pub pool_id: Option<PoolId>,
    /// Whether the engine may push stock at this location to storefront
    /// channels. Mirrors legacy `supplierfacility.sellable`.
    pub sellable: bool,
    pub street_address: Option<String>,
    pub city: Option<String>,
    pub province: Option<String>,
    pub postal_code: Option<String>,
    pub region: Option<String>,
    pub telephone_1: Option<String>,
    pub telephone_2: Option<String>,
    /// Cities this location is allowed to fulfil orders to. Empty list = no
    /// restriction; non-empty = order routing must match one of these. Mirrors
    /// the legacy `supplierfacility.fulfilable_cities`.
    #[serde(default)]
    pub fulfilable_cities: Vec<String>,
}

impl Location {
    /// Whether this location is allowed to fulfil an order destined to the
    /// given city. Case-insensitive; an empty `fulfilable_cities` list means
    /// no restriction (the legacy convention).
    pub fn can_fulfil_city(&self, city: &str) -> bool {
        if self.fulfilable_cities.is_empty() {
            return true;
        }
        let needle = city.trim().to_ascii_lowercase();
        self.fulfilable_cities
            .iter()
            .any(|c| c.trim().eq_ignore_ascii_case(&needle))
    }
}

/// A group of locations + storefronts that share stock visibility. A storefront
/// in pool P sells from any warehouse in pool P unless an explicit per-storefront
/// override is set. Mirrors the legacy `pool_id` column shared across
/// `storefronts` and `supplierfacility`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pool {
    pub id: PoolId,
    pub tenant_id: TenantId,
    pub code: String,
    pub name: String,
}
