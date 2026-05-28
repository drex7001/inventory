use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum DomainError {
    #[error("insufficient stock: requested {requested}, available {available}")]
    InsufficientStock { requested: i64, available: i64 },

    #[error("invalid quantity: must be non-zero, got {0}")]
    ZeroQuantity(i64),

    #[error("serialized item movements must move exactly one unit, got quantity {0}")]
    SerializedQuantityMustBeUnit(i64),

    #[error("reason code required for movement {movement:?}")]
    MissingReasonCode { movement: crate::MovementType },

    #[error("reservation {0} is not in pending state")]
    ReservationNotPending(crate::ReservationId),

    #[error("reservation {0} has expired")]
    ReservationExpired(crate::ReservationId),

    #[error("movement would drive balance negative: {field} would become {would_be}")]
    NegativeBalance { field: &'static str, would_be: i64 },

    #[error("policy resolution failed: no policy matched and no tenant default")]
    NoPolicyMatch,

    #[error("invalid input: {0}")]
    Invalid(String),
}

pub type DomainResult<T> = Result<T, DomainError>;
