//! Tests for `core/src/distributed/aeron_publish_bundle.rs` (module `aeron_publish_bundle_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `aeron_publish_bundle_tests`; `super` is the parent module.

// ss[related distributed.subscribe-publish]
use super::*;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{
    SteadyStreamTxBundle, SteadyStreamTxBundleTrait, StreamIngress, StreamTxBundleTrait,
};
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::StreamEgress;

/// Number of items to send in tests; increase for extended load testing.
// ss[related distributed.subscribe-publish]
pub const TEST_ITEMS: usize = 200_000_000;

/// Base stream ID for test publications.
// ss[related distributed.subscribe-publish]
pub const STREAM_ID: i32 = 11;
/// Term buffer size in MB; 64MB targets high message rates (e.g., 12M messages/sec).
// ss[related philosophy.structural-hierarchy]
pub const _TERM_MB: i32 = 64;
// A single stream at 64MB maps 400MB of shared memory. For optimal performance,
// tune SO_RCVBUF/SO_SNDBUF and check loopback queue length (e.g., `ip link set lo txqueuelen 10000`).

#[test]
// ss[verify distributed.subscribe-publish]
fn test_publish_state_init() {
    let state = AeronPublishSteadyState::default();
    assert!(state.pub_reg_id.is_empty());
    assert_eq!(state._items_taken, 0);
}

/// Mock sender actor for testing message transmission to Aeron.
///
/// Sends batches of test data to the stream, simulating a producer.
#[allow(deprecated)]
// ss[related distributed.subscribe-publish]
pub async fn mock_sender_run<const GIRTH: usize>(
    context: SteadyActorShadow,
    tx: SteadyStreamTxBundle<StreamEgress, GIRTH>,
) -> Result<(), Box<dyn Error>> {
    let mut actor = context.into_spotlight([], tx.control_meta_data());
    let mut tx = tx.lock().await;

    let data1 = [1, 2, 3, 4, 5, 6, 7, 8];
    let data2 = [9, 10, 11, 12, 13, 14, 15, 16];

    // ss[related distributed.subscribe-publish]
    const BATCH_SIZE: usize = 5000;
    let items: [StreamEgress; BATCH_SIZE] = [StreamEgress { length: 8 }; BATCH_SIZE];
    let mut data: [[u8; 8]; BATCH_SIZE] = [data1; BATCH_SIZE];
    for i in 0..BATCH_SIZE {
        if i % 2 == 0 {
            data[i] = data1;
        } else {
            data[i] = data2;
        }
    }
    let all_bytes: Vec<u8> = data.iter().flatten().copied().collect();

    let mut sent_count = 0;
    while actor.is_running(&mut || tx.mark_closed()) {
        let vacant_items = 200000;
        let data_size = 8;
        let vacant_bytes = vacant_items * data_size;

        let _clean =
            await_for_all!(actor.wait_vacant_bundle(&mut tx, (vacant_items, vacant_bytes), 1));

        let mut remaining = TEST_ITEMS;
        let idx: usize = (0 - STREAM_ID) as usize;
        while remaining > 0 && actor.vacant_units(&mut tx[idx].control_channel) >= BATCH_SIZE {
            actor.send_slice(&mut tx[idx].payload_channel, all_bytes.as_ref());
            actor.send_slice(&mut tx[idx].control_channel, items.as_ref());

            sent_count += BATCH_SIZE;
            remaining -= BATCH_SIZE;
        }

        if sent_count >= TEST_ITEMS {
            tx.mark_closed();
            error!("sender is done");
            return Ok(());
        }
    }
    Ok(())
}

/// Mock receiver actor for testing message consumption from Aeron.
///
/// Consumes messages from the stream, simulating a consumer.
#[allow(deprecated)]
// ss[related distributed.subscribe-publish]
pub async fn mock_receiver_run<const GIRTH: usize>(
    context: SteadyActorShadow,
    rx: SteadyStreamRxBundle<StreamIngress, GIRTH>,
) -> Result<(), Box<dyn Error>> {
    let mut actor = context.into_spotlight(rx.control_meta_data(), []);
    let mut rx = rx.lock().await;

    let _data1 = Box::new([1, 2, 3, 4, 5, 6, 7, 8]);
    let _data2 = Box::new([9, 10, 11, 12, 13, 14, 15, 16]);

    // ss[related distributed.subscribe-publish]
    const WAIT_FOR: usize = 1;

    let mut received_count = 0;
    while actor.is_running(&mut || rx.is_closed_and_empty()) {
        let clean = await_for_all!(actor.wait_avail_bundle(&mut rx, WAIT_FOR, 1));

        if rx[0].try_take().is_some() {
            received_count += 1;
            if received_count >= TEST_ITEMS {
                error!("stop requested");
                actor.request_shutdown().await;
                return Ok(());
            }
        } else if !clean {
            break;
        }
    }
    error!("receiver is done");
    Ok(())
}

// Live Aeron bundle E2E tests live in `core/tests/aeron_integration_ipc_bundle.rs`.
