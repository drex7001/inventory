use crate::ids::{LedgerEntryId, LocationId, TenantId, TransferId};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;

/// Lifecycle states of an inter-warehouse transfer. The legacy CodeIgniter
/// app encoded these as raw integers (10 / 50 / 80 / 120) compared all over
/// the codebase. Article XIII of the constitution says no raw integer state
/// comparisons — adding a state has to be a compile-error if any consumer
/// forgets to handle it.
///
/// Lifecycle:
///
/// ```text
///                       cancel()
///   Pending ─── add ──▶ Processing ─── ship ──▶ InTransit ─── receive ──▶ Completed
///      │                    │                        │
///      └─── cancel ─────────┴───────── cancel ───────┘
/// ```
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferState {
    /// Header created, no items yet. No stock effect.
    Pending,
    /// Items have been added to the transfer. No stock effect — items are
    /// still freely available at origin until shipment.
    Processing,
    /// Shipped from origin; the matching `TransferShipment` ledger entry
    /// has been written. Stock at origin: `on_hand --`, `in_transfer ++`.
    InTransit,
    /// Received at destination; `TransferReceipt` written. Stock at dest:
    /// `on_hand ++`, `in_transfer --`. Terminal.
    Completed,
    /// Aborted before completion. Terminal. Any ledger effect already
    /// produced (e.g. shipment) must be reversed by an explicit
    /// `TransferReceipt` back at origin under the same correlation id.
    Cancelled,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TransferStateError {
    #[error("cannot transition transfer from {from:?} to {to:?}")]
    Invalid {
        from: TransferState,
        to: TransferState,
    },
}

impl TransferState {
    /// Whether `next` is a legal successor of `self`. Used both by domain
    /// logic and by tests; the matrix is the contract.
    pub fn can_transition_to(self, next: TransferState) -> bool {
        use TransferState::*;
        matches!(
            (self, next),
            (Pending, Processing)
                | (Pending, Cancelled)
                | (Processing, InTransit)
                | (Processing, Cancelled)
                | (InTransit, Completed)
                | (InTransit, Cancelled)
        )
    }

    /// Apply a transition, returning the new state or an error.
    pub fn transition(self, next: TransferState) -> Result<TransferState, TransferStateError> {
        if self.can_transition_to(next) {
            Ok(next)
        } else {
            Err(TransferStateError::Invalid { from: self, to: next })
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, TransferState::Completed | TransferState::Cancelled)
    }
}

/// An inter-warehouse stock transfer. The ledger holds the truth (the
/// `TransferShipment` + `TransferReceipt` entries); this struct holds the
/// workflow state and the references back to those entries.
///
/// Adding items to a transfer is recorded in a separate `transfer_items`
/// table — not modeled in `inventory-core` because it's pure persistence
/// detail without invariants the compiler cares about.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transfer {
    pub id: TransferId,
    pub tenant_id: TenantId,
    pub from_location_id: LocationId,
    pub to_location_id: LocationId,
    pub state: TransferState,
    pub description: Option<String>,
    pub created_by: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    /// Ledger row written at the `Processing → InTransit` transition.
    pub shipment_entry_id: Option<LedgerEntryId>,
    /// Ledger row written at the `InTransit → Completed` transition.
    pub receipt_entry_id: Option<LedgerEntryId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn happy_path_transitions() {
        let mut s = TransferState::Pending;
        s = s.transition(TransferState::Processing).unwrap();
        s = s.transition(TransferState::InTransit).unwrap();
        s = s.transition(TransferState::Completed).unwrap();
        assert!(s.is_terminal());
    }

    #[test]
    fn cancel_legal_from_non_terminal() {
        for from in [TransferState::Pending, TransferState::Processing, TransferState::InTransit] {
            assert!(from.can_transition_to(TransferState::Cancelled), "{from:?}");
        }
    }

    #[test]
    fn completed_cannot_transition_anywhere() {
        let s = TransferState::Completed;
        for to in [
            TransferState::Pending,
            TransferState::Processing,
            TransferState::InTransit,
            TransferState::Completed,
            TransferState::Cancelled,
        ] {
            assert!(!s.can_transition_to(to), "Completed -> {to:?}");
        }
    }

    #[test]
    fn cancelled_cannot_transition_anywhere() {
        let s = TransferState::Cancelled;
        for to in [
            TransferState::Pending,
            TransferState::Processing,
            TransferState::InTransit,
            TransferState::Completed,
            TransferState::Cancelled,
        ] {
            assert!(!s.can_transition_to(to), "Cancelled -> {to:?}");
        }
    }

    #[test]
    fn cannot_skip_states() {
        let s = TransferState::Pending;
        // Pending -> InTransit must go through Processing first.
        assert!(s.transition(TransferState::InTransit).is_err());
        assert!(s.transition(TransferState::Completed).is_err());
    }

    #[test]
    fn cannot_self_transition() {
        for from in [
            TransferState::Pending,
            TransferState::Processing,
            TransferState::InTransit,
        ] {
            assert!(!from.can_transition_to(from), "{from:?} -> {from:?}");
        }
    }
}
