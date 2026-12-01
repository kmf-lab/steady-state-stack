//! Tests for `core/src/macros.rs` (module `macros_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `macros_tests`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::*;
// ss[related philosophy.structural-hierarchy]
use crate::channel_builder::ChannelBuilder;

// ss[verify bundle.split-macro]
#[test]
// ss[related philosophy.structural-hierarchy]
fn test_split_bundle_partitions_lazy_tx_bundle() {
    let builder = ChannelBuilder::default().with_capacity(2);
    let (t0, _) = builder.build_channel::<u8>();
    let (t1, _) = builder.build_channel::<u8>();
    let (t2, _) = builder.build_channel::<u8>();
    let (t3, _) = builder.build_channel::<u8>();
    let bundle = steady_tx_bundle([t0, t1, t2, t3]);
    let (a, b) = split_bundle!(bundle, 2, 2);
    assert_eq!(a.len(), 2);
    assert_eq!(b.len(), 2);
}

#[test]
// ss[verify bundle.split-macro]
fn test_steady_tx_bundle() {
    let builder = ChannelBuilder::default().with_capacity(2);
    let (tx0, _rx0) = builder.build_channel::<u8>();
    let (tx1, _rx1) = builder.build_channel::<u8>();
    let inner: [LazySteadyTx<u8>; 2] = [tx0, tx1];
    let bundle: LazySteadyTxBundle<u8, 2> = steady_tx_bundle(inner);
    assert_eq!(bundle.len(), 2);
}

#[test]
// ss[verify bundle.split-macro]
fn test_steady_rx_bundle() {
    let builder = ChannelBuilder::default().with_capacity(2);
    let (_tx0, rx0) = builder.build_channel::<u8>();
    let (_tx1, rx1) = builder.build_channel::<u8>();
    let inner: [LazySteadyRx<u8>; 2] = [rx0, rx1];
    let bundle: LazySteadyRxBundle<u8, 2> = steady_rx_bundle(inner);
    assert_eq!(bundle.len(), 2);
}

#[test]
// ss[verify bundle.split-macro]
fn test_steady_tx_bundle_active() {
    let builder = ChannelBuilder::default().with_capacity(2);
    let (tx0, _rx0) = builder.build_channel::<u8>();
    let (tx1, _rx1) = builder.build_channel::<u8>();
    let active0 = tx0.clone();
    let active1 = tx1.clone();
    let inner: [SteadyTx<u8>; 2] = [active0, active1];
    let bundle: SteadyTxBundle<u8, 2> = steady_tx_bundle_active(inner);
    assert_eq!(bundle.len(), 2);
}

#[test]
// ss[verify bundle.split-macro]
fn test_steady_rx_bundle_active() {
    let builder = ChannelBuilder::default().with_capacity(2);
    let (_tx0, rx0) = builder.build_channel::<u8>();
    let (_tx1, rx1) = builder.build_channel::<u8>();
    let active0 = rx0.clone();
    let active1 = rx1.clone();
    let inner: [SteadyRx<u8>; 2] = [active0, active1];
    let bundle: SteadyRxBundle<u8, 2> = steady_rx_bundle_active(inner);
    assert_eq!(bundle.len(), 2);
}
