//! Reproducers for the Aeron subscriber reassembly path (`defrag_has_room_for`, `fragment_consume`,
//! `fragment_flush_ready`). Each test drives the same steps as `poll_aeron_subscription`: ask for
//! room, consume fragments only when room is not zero, then flush and drain.

// ss[related distributed.aqueduct-stream]
use std::time::Instant;
// ss[related philosophy.structural-hierarchy]
use crate::{GraphBuilder, StreamIngress, core_exec};

/// Channel shape for the reproducers: 4 items of 32 bytes, so the payload channel holds 128 bytes.
const ITEMS: usize = 4;
/// Bytes per item of the payload channel.
const BYTES_PER_ITEM: usize = 32;

/// Feeds `msgs` (session, message bytes, fragment size) through the subscriber steps.
/// Returns the bytes delivered per message, in order, or the stall point as an error.
fn reassemble(msgs: &[(i32, Vec<u8>, usize)]) -> Result<Vec<(i32, Vec<u8>)>, String> {
    let mut graph = GraphBuilder::for_testing().build(());
    let (lazy_tx, lazy_rx) = graph
        .channel_builder()
        .with_capacity(ITEMS)
        .build_stream::<StreamIngress>(BYTES_PER_ITEM);
    let mut actor = graph.new_testing_test_monitor("defrag_stall").into_spotlight([], []);
    let steady_tx = lazy_tx.clone();
    let mut tx = core_exec::block_on(steady_tx.lock());
    let mut got: Vec<(i32, Vec<u8>)> = Vec::new();
    for (session, msg, frag) in msgs {
        let mut sent = 0;
        while sent < msg.len() {
            let mut cycles = 0;
            // Same stop rule as the subscriber poll loop: no room means no poll.
            while tx.defrag_has_room_for() == 0 {
                tx.fragment_flush_ready(&mut actor);
                for (item, bytes) in lazy_rx.testing_take_all() {
                    got.push((item.session_id, bytes.to_vec()));
                }
                cycles += 1;
                if cycles > 16 {
                    return Err(format!(
                        "stalled: session {session} message {} bytes, {sent} bytes consumed, room 0 after flush and drain",
                        msg.len()
                    ));
                }
            }
            let len = (*frag).min(msg.len() - sent);
            let is_begin = sent == 0;
            let is_end = sent + len == msg.len();
            tx.fragment_consume(*session, &msg[sent..sent + len], is_begin, is_end, Instant::now());
            sent += len;
        }
    }
    for _ in 0..16 {
        tx.fragment_flush_ready(&mut actor);
        for (item, bytes) in lazy_rx.testing_take_all() {
            got.push((item.session_id, bytes.to_vec()));
        }
        if tx.ready_msg_session.is_empty() {
            break;
        }
    }
    Ok(got)
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| seed.wrapping_add(i as u8)).collect()
}

#[test]
// ss[verify distributed.defrag-progress]
// ss[verify distributed.aqueduct-stream]
fn message_within_one_item_of_capacity_completes() {
    // 112 bytes fits in the 128-byte payload channel. In 8-byte fragments, 104 bytes are
    // consumed, 24 bytes stay vacant, and floor(24 * 4 / 128) = 0 items of room. The old
    // stop rule never polls again, and no flush can free room for a partial message.
    let msg = pattern(112, 1);
    let got = reassemble(&[(7, msg.clone(), 8)]).expect("legal message must complete");
    assert_eq!(got, vec![(7, msg)]);
}

#[test]
// ss[verify distributed.defrag-progress]
// ss[verify distributed.aqueduct-stream]
fn message_that_fills_the_payload_channel_completes() {
    let msg = pattern(ITEMS * BYTES_PER_ITEM, 9);
    let got = reassemble(&[(3, msg.clone(), 1)]).expect("full-size message must complete");
    assert_eq!(got, vec![(3, msg)]);
}

#[test]
// ss[verify distributed.defrag-progress]
// ss[verify distributed.aqueduct-stream]
fn fragment_larger_than_vacant_bytes_is_not_truncated() {
    // Aeron cuts fragments at the MTU, not at bytes per item. Here a 30-byte message waits for
    // a flush (the receiver does not drain), so 98 bytes stay vacant and the room is 3 items.
    // The next 128-byte message comes as one fragment, larger than the vacant bytes.
    let mut graph = GraphBuilder::for_testing().build(());
    let (lazy_tx, lazy_rx) = graph
        .channel_builder()
        .with_capacity(ITEMS)
        .build_stream::<StreamIngress>(BYTES_PER_ITEM);
    let mut actor = graph.new_testing_test_monitor("defrag_big_frag").into_spotlight([], []);
    let steady_tx = lazy_tx.clone();
    let mut tx = core_exec::block_on(steady_tx.lock());
    let first = pattern(30, 1);
    let second = pattern(ITEMS * BYTES_PER_ITEM, 50);
    tx.fragment_consume(5, &first, true, true, Instant::now());
    assert!(tx.defrag_has_room_for() > 0);
    tx.fragment_consume(5, &second, true, true, Instant::now());
    let mut got: Vec<(i32, Vec<u8>)> = Vec::new();
    for _ in 0..8 {
        tx.fragment_flush_ready(&mut actor);
        for (item, bytes) in lazy_rx.testing_take_all() {
            assert_eq!(item.length as usize, bytes.len());
            got.push((item.session_id, bytes.to_vec()));
        }
        if tx.ready_msg_session.is_empty() {
            break;
        }
    }
    assert_eq!(got, vec![(5, first), (5, second)]);
}

#[test]
// ss[verify distributed.defrag-oversize]
// ss[verify distributed.aqueduct-stream]
fn message_larger_than_payload_channel_is_refused_and_stream_continues() {
    // 129 bytes can never fit in the 128-byte payload channel. The subscriber must not stall
    // on it and must not deliver a cut message. The next legal message must arrive.
    let too_big = pattern(ITEMS * BYTES_PER_ITEM + 1, 3);
    let next = pattern(40, 77);
    let got = reassemble(&[(2, too_big, 32), (2, next.clone(), 32)]).expect("stream must continue");
    assert_eq!(got, vec![(2, next)]);
}

/// Feeds raw (session, bytes, is_begin, is_end) fragments, then flushes and drains.
fn feed_raw(frags: &[(i32, Vec<u8>, bool, bool)]) -> Vec<(i32, Vec<u8>)> {
    let mut graph = GraphBuilder::for_testing().build(());
    let (lazy_tx, lazy_rx) = graph
        .channel_builder()
        .with_capacity(ITEMS)
        .build_stream::<StreamIngress>(BYTES_PER_ITEM);
    let mut actor = graph.new_testing_test_monitor("defrag_raw").into_spotlight([], []);
    let steady_tx = lazy_tx.clone();
    let mut tx = core_exec::block_on(steady_tx.lock());
    for (session, bytes, is_begin, is_end) in frags {
        assert!(tx.defrag_has_room_for() > 0);
        tx.fragment_consume(*session, bytes, *is_begin, *is_end, Instant::now());
    }
    tx.fragment_flush_ready(&mut actor);
    lazy_rx
        .testing_take_all()
        .into_iter()
        .map(|(item, bytes)| {
            assert_eq!(item.length as usize, bytes.len());
            (item.session_id, bytes.to_vec())
        })
        .collect()
}

#[test]
// ss[verify distributed.defrag-oversize]
fn fragments_without_their_begin_are_discarded() {
    // The subscriber joined after the begin fragment: the middle and end are skipped,
    // and the next whole message arrives.
    let got = feed_raw(&[
        (4, pattern(10, 1), false, false),
        (4, pattern(10, 2), false, true),
        (4, pattern(12, 3), true, true),
    ]);
    assert_eq!(got, vec![(4, pattern(12, 3))]);
}

#[test]
// ss[verify distributed.defrag-oversize]
fn begin_before_end_discards_the_partial_message() {
    // A complete message waits for a flush, then a partial message is cut short by a new begin.
    // The complete message and the new message arrive; the partial bytes do not.
    let got = feed_raw(&[
        (6, pattern(20, 1), true, true),
        (6, pattern(15, 2), true, false),
        (6, pattern(9, 3), true, true),
    ]);
    assert_eq!(got, vec![(6, pattern(20, 1)), (6, pattern(9, 3))]);
}
