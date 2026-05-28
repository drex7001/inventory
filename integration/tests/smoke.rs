//! Sanity smoke for the integration crate. The real M1 tests
//! (`reserve_commit_fulfill`, `chaos_concurrent_reserve`, `replay_projection`)
//! land alongside the repository implementations.

#[test]
fn core_types_round_trip_json() {
    use inventory_core::{StockState, MovementType};
    let s = serde_json::to_string(&StockState::OnHand).unwrap();
    assert_eq!(s, "\"on_hand\"");
    let m = serde_json::to_string(&MovementType::PosSale).unwrap();
    assert_eq!(m, "\"pos_sale\"");
}
