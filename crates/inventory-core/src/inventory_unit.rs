use crate::ids::{BatchId, LocationId, SkuId, TenantId, UnitId};
use crate::stock_state::StockState;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};

/// A single tracked physical unit. Only present for SKUs with
/// [`TrackingMode::Serial`](crate::TrackingMode::Serial). For batch- and
/// quantity-tracked SKUs the ledger references `unit_id = None`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InventoryUnit {
    pub id: UnitId,
    pub tenant_id: TenantId,
    pub sku_id: SkuId,
    pub location_id: LocationId,
    pub state: StockState,
    pub batch_id: Option<BatchId>,
    pub serial_number: Option<String>,
    pub expiry: Option<Date>,
    pub purchasing_price: Option<Decimal>,
    pub received_at: OffsetDateTime,
    pub shelf_code: Option<String>,
}
