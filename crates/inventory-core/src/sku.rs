use crate::ids::{SkuId, TenantId};
use serde::{Deserialize, Serialize};

/// How a SKU's stock is tracked. The legacy CodeIgniter app stored every unit
/// as one row in `inventory` even when there was no real serial number; here
/// we let each SKU declare its model so non-serialized goods don't bloat the
/// ledger with per-unit rows.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackingMode {
    /// One `InventoryUnit` row per physical unit, with serial number and history.
    Serial,
    /// Grouped by batch_id; quantity per batch, with expiry and lot data.
    Batch,
    /// Bulk quantity per (sku, location); ledger entries reference no unit_id.
    Quantity,
}

#[derive(Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SkuCode(String);

impl SkuCode {
    pub fn new(code: impl Into<String>) -> Result<Self, &'static str> {
        let s: String = code.into();
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.len() > 100 {
            Err("sku code must be 1..=100 chars after trim")
        } else {
            Ok(Self(trimmed.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for SkuCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sku {
    pub id: SkuId,
    pub tenant_id: TenantId,
    pub code: SkuCode,
    pub supplier_sku: Option<String>,
    pub name: String,
    pub tracking: TrackingMode,
    pub has_expiry: bool,
    pub warranty_months: Option<u16>,
    pub weight_grams: Option<u32>,
}
