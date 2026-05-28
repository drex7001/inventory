//! Pure domain for the TES inventory engine. No I/O, no async, no DB.
//!
//! Everything in this crate is referentially transparent and easy to property-test.
//! The two load-bearing functions are [`balance::apply_to_balance`] and
//! [`policy::compute_display_quantity`]. Get those right and the rest of the
//! system hangs off them cleanly.

pub mod balance;
pub mod channel;
pub mod error;
pub mod ids;
pub mod inventory_unit;
pub mod ledger;
pub mod location;
pub mod movement;
pub mod policy;
pub mod reservation;
pub mod sku;
pub mod stock_state;
pub mod transfer;

pub use balance::{apply_to_balance, InventoryBalance};
pub use channel::{
    ChannelCredentials, ChannelExposureMode, ChannelInventoryPolicy, ChannelKind, Storefront,
};
pub use error::DomainError;
pub use ids::*;
pub use inventory_unit::InventoryUnit;
pub use ledger::{ActorKind, ActorRef, ReasonCode, SourceDocType, StockLedgerEntry};
pub use location::{Location, LocationKind, Pool};
pub use movement::MovementType;
pub use policy::{compute_display_quantity, DisplayQuantity};
pub use reservation::{Reservation, ReservationSource, ReservationState};
pub use sku::{Sku, SkuCode, TrackingMode};
pub use stock_state::StockState;
pub use transfer::{Transfer, TransferState, TransferStateError};
