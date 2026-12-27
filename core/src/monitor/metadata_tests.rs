//! Tests for `core/src/monitor/metadata.rs` (module `tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `tests`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::{
    ActorMetaData, ActorStatus, CALL_BATCH_READ, CALL_BATCH_WRITE, CALL_OTHER, CALL_SINGLE_READ,
    CALL_SINGLE_WRITE, CALL_WAIT, ChannelMetaData, METADATA_REGISTRY, RxMetaDataHolder,
    TxMetaDataHolder,
};
// ss[related philosophy.single-wake-up]
use crate::actor_builder_units::{MCPU, Percentile, Work};
// ss[related philosophy.structural-hierarchy]
use crate::channel_builder_units::{Filled, Rate};
// ss[related philosophy.structural-hierarchy]
use crate::metrics::{AlertColor, StdDev, Trigger};
// ss[related philosophy.single-wake-up]
use crate::graph_liveliness::ActorIdentity;
// ss[related philosophy.structural-hierarchy]
use crate::steady_rx::RxMetaDataProvider;
// ss[related philosophy.structural-hierarchy]
use crate::steady_tx::TxMetaDataProvider;
// ss[related philosophy.single-wake-up]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use std::time::Duration;

#[test]
// ss[verify philosophy.single-wake-up]
fn tx_and_rx_metadata_provider_clone_metadata() {
    let channel = Arc::new(ChannelMetaData {
        id: 7,
        capacity: 64,
        ..Default::default()
    });
    let tx: super::TxMetaData = channel.clone();
    assert_eq!(TxMetaDataProvider::meta_data(&tx).id, 7);
    assert_eq!(RxMetaDataProvider::meta_data(&channel).id, 7);
}

#[test]
// ss[verify philosophy.single-wake-up]
fn metadata_holders_return_inner_arrays() {
    let a = Arc::new(ChannelMetaData {
        id: 1,
        ..Default::default()
    });
    let b = Arc::new(ChannelMetaData {
        id: 2,
        ..Default::default()
    });
    let tx_holder = TxMetaDataHolder::new([a.clone()]);
    let rx_holder = RxMetaDataHolder::new([b.clone()]);
    let tx_arr = tx_holder.meta_data();
    let rx_arr = rx_holder.meta_data();
    assert_eq!(tx_arr[0].id, 1);
    assert_eq!(rx_arr[0].id, 2);
}

#[test]
// ss[verify philosophy.single-wake-up]
fn actor_status_and_metadata_defaults() {
    let status = ActorStatus::default();
    assert_eq!(status.ident, ActorIdentity::default());
    assert!(!status.bool_stop);

    let meta = ActorMetaData::default();
    assert!(meta.trigger_mcpu.is_empty());
    assert!(meta.trigger_work.is_empty());
    assert!(!meta.avg_mcpu);
}

#[test]
// ss[verify philosophy.single-wake-up]
fn call_index_constants_are_ordered_and_distinct() {
    assert_eq!(CALL_SINGLE_READ, 0);
    assert_eq!(CALL_BATCH_READ, 1);
    assert_eq!(CALL_SINGLE_WRITE, 2);
    assert_eq!(CALL_BATCH_WRITE, 3);
    assert_eq!(CALL_OTHER, 4);
    assert_eq!(CALL_WAIT, 5);
    let indices = [
        CALL_SINGLE_READ,
        CALL_BATCH_READ,
        CALL_SINGLE_WRITE,
        CALL_BATCH_WRITE,
        CALL_OTHER,
        CALL_WAIT,
    ];
    for (i, &a) in indices.iter().enumerate() {
        for (j, &b) in indices.iter().enumerate() {
            if i != j {
                assert_ne!(a, b);
            }
        }
    }
}

#[test]
// ss[verify philosophy.single-wake-up]
fn metadata_registry_populated_by_eager_channel_build() {
    // ss[related philosophy.structural-hierarchy]
    use crate::channel_builder::ChannelBuilder;
    // ss[related philosophy.structural-hierarchy]
    use std::sync::Arc;

    let (tx, rx) = ChannelBuilder::test_channel_builder()
        .with_capacity(32)
        .eager_build::<u64>();

    let tx_key = Arc::as_ptr(&tx) as usize;
    let rx_key = Arc::as_ptr(&rx) as usize;

    let reg = METADATA_REGISTRY.read();
    assert!(
        reg.contains_key(&tx_key),
        "eager build must register tx metadata by SteadyTx arc pointer key"
    );
    assert!(
        reg.contains_key(&rx_key),
        "eager build must register rx metadata by SteadyRx arc pointer key"
    );
    assert_eq!(reg.get(&tx_key).unwrap().capacity, 32);
    assert_eq!(reg.get(&rx_key).unwrap().capacity, 32);
    // Drop the read guard before calling meta_data() (which also acquires METADATA_REGISTRY.read());
    // parking_lot::RwLock is writer-preferring, so re-entrant read() deadlocks if any parallel thread awaits write().
    drop(reg);

    // Telemetry uses lock-free registry lookup; must not fall back to default metadata.
    assert_eq!(tx.meta_data().capacity, 32);
    assert_eq!(rx.meta_data().capacity, 32);
}

#[test]
// ss[verify philosophy.single-wake-up]
fn actor_metadata_trigger_and_percentile_fields() {
    let meta = ActorMetaData {
        ident: ActorIdentity::new(1, "worker", None),
        avg_mcpu: true,
        avg_work: true,
        show_thread_info: true,
        percentiles_mcpu: vec![Percentile::p90()],
        percentiles_work: vec![Percentile::p50()],
        std_dev_mcpu: vec![StdDev::one()],
        std_dev_work: vec![StdDev::two()],
        trigger_mcpu: vec![(Trigger::AvgAbove(MCPU::m512()), AlertColor::Orange)],
        trigger_work: vec![(Trigger::AvgBelow(Work::p50()), AlertColor::Yellow)],
        refresh_rate_in_bits: 4,
        window_bucket_in_bits: 8,
        usage_review: true,
        ..Default::default()
    };
    assert!(meta.avg_mcpu);
    assert_eq!(meta.trigger_mcpu.len(), 1);
    assert_eq!(meta.percentiles_work.len(), 1);
    assert_eq!(meta.std_dev_mcpu[0].value(), 1.0);
}

#[test]
// ss[verify philosophy.single-wake-up]
fn channel_metadata_triggers_and_flags_equality() {
    let a = ChannelMetaData {
        id: 3,
        capacity: 128,
        trigger_rate: vec![(Trigger::AvgAbove(Rate::per_seconds(50)), AlertColor::Red)],
        trigger_filled: vec![(Trigger::AvgBelow(Filled::p50()), AlertColor::Yellow)],
        trigger_latency: vec![(
            Trigger::PercentileAbove(Percentile::p99(), Duration::from_millis(10)),
            AlertColor::Orange,
        )],
        avg_filled: true,
        avg_rate: true,
        avg_latency: true,
        max_filled: true,
        show_total: true,
        girth: 2,
        ..Default::default()
    };
    let b = a.clone();
    assert_eq!(a, b);
    assert_eq!(a.trigger_rate.len(), 1);
    assert!(a.avg_latency);
}

#[test]
// ss[verify philosophy.single-wake-up]
fn actor_status_calls_array_tracks_operations() {
    let mut status = ActorStatus::default();
    status.calls[CALL_SINGLE_READ] = 3;
    status.calls[CALL_BATCH_WRITE] = 7;
    status.unit_total_ns = 100;
    status.await_total_ns = 10;
    assert_eq!(status.calls[CALL_SINGLE_READ], 3);
    assert_eq!(status.calls[CALL_BATCH_WRITE], 7);
}
