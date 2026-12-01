//! Tests for `core/src/distributed/aeron_subscribe_bundle.rs` (module `aeron_subscribe_bundle_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `aeron_subscribe_bundle_tests`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::*;

#[test]
// ss[verify distributed.subscribe-publish]
fn test_subscribe_state_init() {
    let state = AeronSubscribeSteadyState::default();
    assert!(state.sub_reg_id.is_empty());
}

#[test]
// ss[verify distributed.subscribe-publish]
fn test_subscribe_state_resize() {
    let mut state = AeronSubscribeSteadyState::default();
    let girth = 5;
    while state.sub_reg_id.len() < girth {
        state.sub_reg_id.push(None);
    }
    assert_eq!(state.sub_reg_id.len(), 5);
}
