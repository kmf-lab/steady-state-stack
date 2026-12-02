//! Aeron subscription and polling logic for SteadyState actors.
//!
//! This module manages the lifecycle and polling of Aeron subscriptions for SteadyState actors,
//! enabling efficient reception of data from distributed streams in high-throughput, low-latency systems.
//! It handles subscription registration, dynamic polling, and connection management, adapting to
//! varying data rates for optimal performance.
//!
//! ## Key Features
//! - **Subscription Registration**: Connects to Aeron streams for each stream in the bundle.
//! - **Dynamic Polling**: Polls subscriptions and adjusts intervals based on data arrival rates.
//! - **Connection Management**: Ensures subscriptions are established and handles disconnections.
//! - **Scalability**: Supports multiple streams (defined by `GIRTH`) in a single actor.
//!
//! ## Usage
//! Used within the SteadyState actor framework to process incoming Aeron streams. The actor initializes
//! via `run`, which delegates to `internal_behavior` for subscription management and polling, or runs
//! a simulated mode for testing.

// ss[related distributed.subscribe-publish]
use std::error::Error;
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related distributed.subscribe-publish]
use aeron::concurrent::atomic_buffer::AtomicBuffer;
// ss[related philosophy.structural-hierarchy]
use aeron::concurrent::logbuffer::frame_descriptor;
// ss[related philosophy.structural-hierarchy]
use aeron::concurrent::logbuffer::header::Header;
// ss[related distributed.subscribe-publish]
use aeron::subscription::Subscription;
// ss[related philosophy.structural-hierarchy]
use aeron::aeron::Aeron;
// ss[related philosophy.structural-hierarchy]
use futures_util::lock::MutexGuard;
// ss[related distributed.subscribe-publish]
use log::*;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aeron_channel_structs::Channel;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{SteadyStreamTxBundle, StreamIngress};
// ss[related distributed.subscribe-publish]
use crate::{SteadyActor, SteadyStreamTxBundleTrait, StreamTx, StreamTxBundleTrait};
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_shadow::SteadyActorShadow;
// ss[related philosophy.structural-hierarchy]
use crate::core_tx::TxCore;
// ss[related distributed.subscribe-publish]
use crate::distributed::polling;
// ss[related philosophy.structural-hierarchy]
use crate::simulate_edge::IntoSimRunner;
// ss[related philosophy.structural-hierarchy]
use crate::state_management::SteadyState;
// ss[related distributed.subscribe-publish]
use crate::yield_now;

/// State for managing Aeron subscriptions within a SteadyState actor.
///
/// Tracks registration IDs assigned by Aeron for each stream in the subscription bundle.
#[derive(Default)]
// ss[related distributed.subscribe-publish]
// ss[impl api.aeron-actor-state]
pub struct AeronSubscribeSteadyState {
    /// Registration IDs for each Aeron subscription, indexed by stream position in the bundle.
    /// Each entry is `None` until the subscription is registered, then holds the Aeron-assigned ID.
    pub sub_reg_id: Vec<Option<i64>>,
}

/// Default round-robin polling interval for Aeron subscriptions.
///
/// Perf tuning only; correctness does not depend on this value (bootstrap poll handles IPC connect).
// ss[related distributed.subscribe-publish]
const ROUND_ROBIN: Option<Duration> = Some(Duration::from_micros(20));

/// Entry point for running an Aeron subscriber actor.
///
/// Initializes the actor, ensures the Aeron media driver is available, and delegates to either
/// internal subscription/polling logic or a simulated behavior for testing.
///
/// # Arguments
/// - `context`: The actor context, providing framework utilities and identity.
/// - `tx`: Bundle of stream transmitters for forwarding incoming data.
/// - `aeron_connect`: Configuration for connecting to the Aeron media driver.
/// - `stream_id`: Base stream ID; each stream in the bundle offsets from this value.
/// - `state`: Shared state tracking subscription registration IDs across restarts.
///
/// # Returns
/// - `Ok(())` on normal shutdown.
/// - `Err` if initialization fails (e.g., media driver unavailable).
///
/// # Panics
/// Panics if internal invariants (e.g., unwrapping subscriptions) fail, indicating a bug.
// ss[related distributed.subscribe-publish]
pub async fn run<const GIRTH: usize>(
    context: SteadyActorShadow,
    tx: SteadyStreamTxBundle<StreamIngress, GIRTH>,
    aeron_connect: Channel,
    stream_id: i32,
    state: SteadyState<AeronSubscribeSteadyState>,
) -> Result<(), Box<dyn Error>> {
    // Convert context to an active actor with no additional metadata (empty array).
    let mut actor = context.into_spotlight([], tx.payload_meta_data());
    if actor.use_internal_behavior {
        // Wait for the Aeron media driver, retrying every 15 seconds if unavailable.
        while actor.aeron_media_driver().is_none() {
            warn!("unable to find Aeron media driver, will try again in 15 sec");
            let mut tx = tx.lock().await;
            if actor.is_running(&mut || tx.mark_closed()) {
                let _ = actor.wait_periodic(Duration::from_secs(15)).await;
            } else {
                return Ok(()); // Exit if actor is stopped during wait.
            }
        }
        // Delegate to internal behavior for subscription and polling management.
        let result = internal_behavior(actor, tx, aeron_connect, stream_id, state).await;
        if let Err(ref e) = result {
            eprintln!("AeronSubscribeBundle actor exited with error: {e}");
        }
        result
    } else {
        // Run simulated behavior for testing, using transmitter clones.
        let te: Vec<_> = tx.iter().cloned().collect();
        let sims: Vec<_> = te.iter().map(|f| f as &dyn IntoSimRunner<_>).collect();
        actor.simulated_behavior(sims).await
    }
}

/// Polls a single Aeron subscription for new data and processes fragments.
///
/// Reads available fragments from the subscription, updates data rate statistics, and computes
/// the next poll interval based on observed traffic patterns.
///
/// # Arguments
/// - `tx_item`: Stream transmitter for handling incoming fragments.
/// - `sub`: The Aeron subscription to poll.
/// - `actor`: Actor instance for telemetry and shutdown checks.
/// - `now`: Current time, used for timing and statistics.
///
/// # Returns
/// Duration to wait before the next poll, calculated dynamically.
///
/// # Notes
/// - Processes fragments up to the channel’s capacity, respecting defragmentation limits.
/// - Uses a `PollScheduler` to adapt polling intervals based on data arrival rates.
// ss[related distributed.subscribe-publish]
async fn poll_aeron_subscription<C: SteadyActor>(
    tx_item: &mut StreamTx<StreamIngress>,
    sub: &mut Subscription,
    actor: &mut C,
    now: Instant,
) -> Duration {
    let mut count_down = 4; // Limits polling iterations to prevent infinite loops.
    loop {
        let mut input_bytes: u32 = 0;
        let mut input_frags: u32 = 0;

        loop {
            let remaining_poll = tx_item.defrag_has_room_for();
            if remaining_poll == 0 {
                break; // Stop polling if no room for more fragments.
            }

            // Poll subscription and process each fragment.
            let got_count = sub.poll(
                &mut |buffer: &AtomicBuffer, offset: i32, length: i32, header: &Header| {
                    debug_assert!(
                        length <= tx_item.payload_channel.capacity() as i32,
                        "Internal error, slice is too large"
                    );

                    let flags = header.flags();
                    let is_begin = 0 != (flags & frame_descriptor::BEGIN_FRAG);
                    let is_end = 0 != (flags & frame_descriptor::END_FRAG);

                    // Forward fragment to the transmitter for processing.
                    tx_item.fragment_consume(
                        header.session_id(),
                        buffer.as_sub_slice(offset, length),
                        is_begin,
                        is_end,
                        now,
                    );
                    input_bytes += length as u32;
                    input_frags += 1;
                },
                remaining_poll as i32,
            );

            if got_count <= 0 || got_count == remaining_poll as i32 {
                break; // Exit if no more fragments or limit reached.
            }
            yield_now().await; // Yield to allow other tasks to run.
        }

        // Flush ready messages and update output stats.
        if !tx_item.ready_msg_session.is_empty() {
            let (now_sent_messages, now_sent_bytes) = tx_item.fragment_flush_ready(actor);
            let current_vacant_items = tx_item.control_channel.shared_vacant_units() as i32;
            let current_vacant_bytes = tx_item.payload_channel.shared_vacant_units() as i32;

            let duration = now.duration_since(tx_item.last_output_instant);
            tx_item.store_output_data_rate(duration, now_sent_messages, now_sent_bytes);
            tx_item.last_output_instant = now;
            tx_item.set_stored_vacant_values(current_vacant_items, current_vacant_bytes);
        }

        // Update input stats if fragments were received.
        if input_frags > 0 {
            let duration = now.duration_since(tx_item.last_input_instant);
            tx_item.store_input_data_rate(duration, input_frags, input_bytes);
            tx_item.last_input_instant = now;
        } else {
            break; // Exit if no new fragments.
        }
        count_down -= 1;
        if count_down == 0 {
            break;
        }
    }

    // Calculate next poll interval using observed data rates.
    let (avg, std) = tx_item.guess_duration_between_arrivals();
    let (min, max) = tx_item.next_poll_bounds();

    let mut scheduler = polling::PollScheduler::new();
    scheduler.set_max_delay_ns(max.as_nanos() as u64);
    scheduler.set_min_delay_ns(min.as_nanos() as u64);
    scheduler.set_std_dev_ns(std.as_nanos() as u64);
    scheduler.set_expected_moment_ns(avg.as_nanos() as u64);
    let waited_ns = now.duration_since(tx_item.last_input_instant).as_nanos() as u64;
    let ns = scheduler.compute_next_delay_ns(waited_ns);
    trace!("end of poll method {} ", ns);
    Duration::from_nanos(ns)
}


#[cfg(test)]
// ss[related distributed.subscribe-publish]
#[path = "aeron_subscribe_bundle_tests.rs"]
mod aeron_subscribe_bundle_tests;

#[cfg(test)]
// ss[related distributed.subscribe-publish]
#[path = "aeron_subscribe_bundle_graph_tests.rs"]
mod aeron_subscribe_bundle_graph_tests;

#[path = "aeron_subscribe_bundle_behavior.rs"]
mod aeron_subscribe_bundle_behavior;
#[allow(unused_imports)]
pub(crate) use aeron_subscribe_bundle_behavior::*;
