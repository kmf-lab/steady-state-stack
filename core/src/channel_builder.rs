#![allow(clippy::type_complexity)]
//! The `channel_builder` module provides builder utilities for creating channels between actors.
//! Channels can be eagerly or lazily initialized, grouped into bundles, and used for testing.
//!
//! This module defines the `ChannelBuilder`, channel families (e.g., steady and stream channels),
//! and macros for constructing and monitoring channels in an actor graph.

// ss[related channel.lazy.defer-allocation]
use std::fmt::Debug;
// ss[related philosophy.structural-hierarchy]
use std::ops::Sub;
// ss[related philosophy.structural-hierarchy]
use ringbuf::storage::Heap;
// ss[related channel.lazy.defer-allocation]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use futures::lock::Mutex;
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related channel.lazy.defer-allocation]
use async_ringbuf::AsyncRb;
// ss[related philosophy.structural-hierarchy]
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicUsize, Ordering};
// ss[related philosophy.structural-hierarchy]
use crate::core_exec;

/** Type alias for the underlying storage backing of the channel, using a heap-based ring buffer. */
// ss[related channel.lazy.defer-allocation]
pub(crate) type ChannelBacking<T> = Heap<T>;

/** Type alias for the internal sender component of the channel, wrapping an asynchronous producer. */
// ss[related channel.lazy.defer-allocation]
pub(crate) type InternalSender<T> = AsyncProd<Arc<AsyncRb<ChannelBacking<T>>>>;

/** Type alias for the internal receiver component of the channel, wrapping an asynchronous consumer. */
// ss[related channel.lazy.defer-allocation]
pub(crate) type InternalReceiver<T> = AsyncCons<Arc<AsyncRb<ChannelBacking<T>>>>;

//TODO: 2026, we should use static for all telemetry work.
//      this might lead to a general solution for static in other places
//use ringbuf::storage::Heap;
//use ringbuf::storage::Array;
//use async_ringbuf::traits::Split;

//let rb = AsyncRb::<Heap<u8>>::new(1000).split();
//let rb = AsyncRb::<Array<u8,1000>>::default().split();  //static

// ss[related channel.lazy.defer-allocation]
use async_ringbuf::wrap::{AsyncCons, AsyncProd};
// ss[related philosophy.structural-hierarchy]
use futures::channel::oneshot;
#[allow(unused_imports)]
// ss[related channel.lazy.defer-allocation]
use log::*;
// ss[related philosophy.structural-hierarchy]
use async_ringbuf::traits::Split;
// ss[related philosophy.structural-hierarchy]
use crate::{AlertColor, StdDev, SteadyRx, SteadyTx, Trigger, MONITOR_UNKNOWN};
// ss[related channel.lazy.defer-allocation]
use crate::actor_builder_units::Percentile;
// ss[related philosophy.structural-hierarchy]
use crate::channel_builder_lazy::{LazyChannel, LazySteadyRx, LazySteadyRxBundle, LazySteadyTx, LazySteadyTxBundle};
// ss[related channel.lazy.defer-allocation]
use crate::channel_builder_units::{Filled, Rate};
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{LazySteadyStreamRxBundle, LazySteadyStreamTxBundle, LazyStream, LazyStreamRx, LazyStreamTx, RxChannelMetaDataWrapper, StreamControlItem, TxChannelMetaDataWrapper};
// ss[related philosophy.structural-hierarchy]
use crate::monitor::ChannelMetaData;
// ss[related channel.lazy.defer-allocation]
use crate::steady_config::MAX_TELEMETRY_ERROR_RATE_SECONDS;
// ss[related philosophy.structural-hierarchy]
use crate::telemetry_window::compute_refresh_window_frames;
// ss[related philosophy.structural-hierarchy]
use crate::steady_rx::Rx;
// ss[related channel.lazy.defer-allocation]
use crate::steady_tx::Tx;

/**
 * Default capacity for channels unless explicitly set in the builder.
 *
 * This constant defines the default number of messages a channel can hold. Many applications
 * may rely on this value, so it should not be changed. For specific use cases requiring a
 * different capacity, use a custom builder configuration.
 */
// ss[impl channel.default-capacity]
const DEFAULT_CAPACITY: usize = 64; // do not change

/// Heuristic: per-slot dyn estimate larger than `capacity × 1024` likely includes capacity already.
// ss[related channel.dynamic-payload-estimate]
pub(crate) fn dynamic_payload_estimate_looks_capacity_scaled(capacity: usize, bytes_per_slot: usize) -> bool {
    capacity > 0 && bytes_per_slot > capacity.saturating_mul(1024)
}

/**
 * Builder for configuring and creating channels within the Steady State framework.
 *
 * The `ChannelBuilder` provides a flexible interface for configuring channel properties such as
 * capacity, telemetry metrics, triggers, and labels. It supports both eager and lazy initialization
 * of channels, making it suitable for a variety of actor-based communication scenarios.
 */
#[derive(Clone, Debug, Default)]
// ss[related channel.lazy.defer-allocation]
pub struct ChannelBuilder {
    /// Shared counter for the number of channels created.
    pub(crate) channel_count: Arc<AtomicUsize>,

    /// Channel id reserved at lazy build time (packing incidence without establish).
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) reserved_channel_id: Option<usize>,

    /// Graph packing meta registry (channel_id → capacity, bytes, girth, bundle key).
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) channel_pack_meta: Option<
        Arc<parking_lot::Mutex<std::collections::HashMap<usize, (usize, usize, usize, Option<usize>)>>>,
    >,

    /// The maximum number of messages the channel can hold.
    pub(crate) capacity: usize,

    /// Labels associated with the channel for identification in telemetry outputs.
    labels: &'static [&'static str],

    /// Indicates whether the labels should be displayed in telemetry outputs.
    display_labels: bool,

    /// Bit shift value determining the refresh rate for telemetry data updates.
    refresh_rate_in_bits: u8,

    /// Bit shift value determining the window bucket size for metrics aggregation.
    window_bucket_in_bits: u8,

    //TODO: add size to compute bps and make line expansion fixed.
    /// Scale factor for line expansion in telemetry visualization; NaN indicates disabled.
    line_expansion: f32,

    /// Indicates whether the type of data transmitted should be displayed in telemetry outputs.
    show_type: bool,

    /// Percentiles to track for the channel's filled state, each representing a telemetry row.
    percentiles_filled: Vec<Percentile>,

    /// Percentiles to track for the message rate, each representing a telemetry row.
    percentiles_rate: Vec<Percentile>,

    /// Percentiles to track for message latency, each representing a telemetry row.
    percentiles_latency: Vec<Percentile>,

    /// Standard deviations to track for the filled state, each representing a telemetry row.
    std_dev_filled: Vec<StdDev>,

    /// Standard deviations to track for the message rate, each representing a telemetry row.
    std_dev_rate: Vec<StdDev>,

    /// Standard deviations to track for message latency, each representing a telemetry row.
    std_dev_latency: Vec<StdDev>,

    /// Triggers for message rate with associated alert colors; base color is green if used.
    trigger_rate: Vec<(Trigger<Rate>, AlertColor)>,

    /// Triggers for filled state with associated alert colors; base color is green if used.
    trigger_filled: Vec<(Trigger<Filled>, AlertColor)>,

    /// Triggers for message latency with associated alert colors; base color is green if used.
    trigger_latency: Vec<(Trigger<Duration>, AlertColor)>,

    /// Indicates whether to monitor the average filled state of the channel.
    avg_filled: bool,

    /// Indicates whether to monitor the average message rate through the channel.
    avg_rate: bool,

    /// show min rate
    min_rate: bool,

    /// show max rate
    max_rate: bool,

    /// Indicates whether to monitor the average message latency in the channel.
    avg_latency: bool,

    /// show min latency
    min_latency: bool,

    /// show max latency
    max_latency: bool,

    /// Indicates whether the channel connects to a sidecar for additional processing.
    connects_sidecar: bool,

    /// Indicates whether to display total counts in telemetry outputs.
    show_total: bool,

    /// Indicates whether to monitor the maximum filled state of the channel.
    max_filled: bool,

    /// Indicates whether to monitor the minimum filled state of the channel.
    min_filled: bool,

    /// Interval in milliseconds at which telemetry data is updated.
    frame_rate_ms: u64,

    /// Shared vector of one-shot senders for shutdown notifications, wrapped for thread safety.
    oneshot_shutdown_vec: Arc<Mutex<Vec<oneshot::Sender<()>>>>,

    /// Optional partner name to be stored in metadata.
    partner: Option<&'static str>,

    /// Optional index within a bundle, used for pairing partnered channels.
    pub(crate) bundle_index: Option<usize>,

    /// Number of channels in the bundle, used for rollup display.
    pub(crate) girth: usize,

    /// Indicates whether to display memory usage in telemetry.
    show_memory: bool,

    /// Per-slot heap/referenced payload estimate for telemetry dyn display.
    dynamic_per_slot_estimate: Option<usize>,
}

// ss[related channel.lazy.defer-allocation]
impl ChannelBuilder {
    /**
     * Creates a new `ChannelBuilder` instance with default settings.
     *
     * Initializes the builder with a shared channel counter, shutdown sender vector, and frame rate.
     *
     * # IMPORTANT: Telemetry rollups advance once per frame (`frame_rate_ms`) on the metrics
     * collector. Actor and channel rolling windows use the same frame-based bit sizing
     * ([`crate::telemetry_window::compute_refresh_window_frames`]). Sub-sampling in
     * `relay_stats_smartly` only affects how often an actor may send telemetry, not window depth.
     *
     * # Arguments
     *
     * - `channel_count`: Shared atomic counter tracking the number of channels created.
     * - `oneshot_shutdown_vec`: Shared vector of one-shot senders for shutdown signals.
     * - `frame_rate_ms`: Frame rate in milliseconds for telemetry updates.
     *
     * # Returns
     *
     * a new `ChannelBuilder` instance with default configurations applied.
     */
    // ss[related channel.lazy.defer-allocation]
    pub(crate) fn new(
        channel_count: Arc<AtomicUsize>,
        oneshot_shutdown_vec: Arc<Mutex<Vec<oneshot::Sender<()>>>>,
        frame_rate_ms: u64,
    ) -> ChannelBuilder {
        // Build default refresh/window in *frames*.
        let (refresh_in_bits, window_in_bits) = compute_refresh_window_frames(
            frame_rate_ms as u128,
            Duration::from_secs(1),
            Duration::from_secs(10),
        );

        ChannelBuilder {
            channel_count,
            reserved_channel_id: None,
            channel_pack_meta: None,
            capacity: DEFAULT_CAPACITY,
            labels: &[],
            display_labels: false,
            oneshot_shutdown_vec,
            refresh_rate_in_bits: refresh_in_bits,
            window_bucket_in_bits: window_in_bits,
            line_expansion: f32::NAN, // use 1.0 as the default
            show_type: false,
            percentiles_filled: Vec::with_capacity(0),
            percentiles_rate: Vec::with_capacity(0),
            percentiles_latency: Vec::with_capacity(0),
            std_dev_filled: Vec::with_capacity(0),
            std_dev_rate: Vec::with_capacity(0),
            std_dev_latency: Vec::with_capacity(0),
            trigger_rate: Vec::with_capacity(0),
            trigger_filled: Vec::with_capacity(0),
            trigger_latency: Vec::with_capacity(0),
            avg_filled: false,
            avg_rate: false,
            min_rate: false,
            max_rate: false,
            avg_latency: false,
            min_latency: false,
            max_filled: false,
            min_filled: false,
            connects_sidecar: false,
            show_total: true, //default to show total
            frame_rate_ms,
            max_latency: false,
            partner: None,
            bundle_index: None,
            girth: 1,
            show_memory: false,
            dynamic_per_slot_estimate: None,
        }
    }



}

/**
 * Asserts that the number of available units in the receiver equals the expected value.
 *
 * Logs an error and panics if the assertion fails, including file and line number for debugging.
 *
 * # Arguments
 *
 * - `$self`: Expression evaluating to a `LazySteadyRx<T>` reference (e.g., `&instance`).
 * - `$expected`: Expected number of available units (`usize`).
 *
 * # Panics
 *
 * Panics if available units do not match the expected value, with detailed error information.
 */
#[macro_export]
// ss[impl testing.assert-steady-rx]
macro_rules! assert_steady_rx_eq_count {
    ($self:expr, $expected:expr) => {{
        let rx = $self.clone();
        let measured = if let Some(mut rx) = rx.try_lock() {
            rx.avail_units()
        } else {
            error!("Unable to lock rx for testing");
            panic!("Unable to lock rx for testing");
        };

        if $expected != measured {
            error!(
                "Assertion failed: {} == {} at {}:{}",
                $expected,
                measured,
                file!(),
                line!()
            );
            panic!(
                "Assertion failed at {}:{}: expected {} == measured {}",
                file!(),
                line!(),
                $expected,
                measured
            );
        }
    }};
}

/**
 * Asserts that the number of available units in the receiver exceeds the expected value.
 *
 * Logs an error and panics if the assertion fails, including file and line number.
 *
 * # Arguments
 *
 * - `$self`: Expression evaluating to a `LazySteadyRx<T>` reference (e.g., `&instance`).
 * - `$expected`: Value that available units should exceed (`usize`).
 *
 * # Panics
 *
 * Panics if available units are not greater than the expected value.
 */
#[macro_export]
// ss[related channel.lazy.defer-allocation]
macro_rules! assert_steady_rx_gt_count {
    ($self:expr, $expected:expr) => {{
        let rx = $self.clone();
        let measured = if let Some(mut rx) = rx.try_lock() {
            rx.avail_units()
        } else {
            error!("Unable to lock rx for testing");
            panic!("Unable to lock rx for testing");
        };
        if !(measured > $expected) {
            error!(
                "Assertion failed: {} > {} at {}:{}",
                $expected,
                measured,
                file!(),
                line!()
            );
            panic!(
                "Assertion failed at {}:{}: expected {} > measured {}",
                file!(),
                line!(),
                $expected,
                measured
            );
        }
    }};
}

/**
 * Asserts that values taken from the receiver match the expected sequence.
 *
 * Panics if there are insufficient values or mismatches, including file and line number.
 *
 * # Arguments
 *
 * - `$self`: Expression evaluating to a `LazySteadyRx<T>` reference (e.g., `&instance`).
 * - `$expected`: Iterable of expected values (e.g., `Vec<T>`).
 *
 * # Type Constraints
 *
 * - `T: PartialEq + Debug`: Type must support equality comparison and debug formatting.
 *
 * # Panics
 *
 * Panics if values are unavailable or do not match expected values.
 */
#[macro_export]
// ss[related channel.lazy.defer-allocation]
macro_rules! assert_steady_rx_eq_take {
    ($self:expr, $expected:expr) => {{
        let rx = $self.clone();

       if let Some(mut rx) = rx.try_lock() {

            for ex in $expected.into_iter() {
                match rx.try_take() {
                    None => {
                        error!("Expected value but found none");
                        panic!(
                        "Expected value but none available at {}:{}",
                        file!(),
                        line!()
                    )},
                    Some(taken) => {
                        if !ex.eq(&taken) {
                            error!(
                                "Assertion failed: {:?} == {:?} at {}:{}",
                                ex,
                                taken,
                                file!(),
                                line!()
                            );
                            panic!(
                                "Assertion failed at {}:{}: expected {:?} == taken {:?}",
                                file!(),
                                line!(),
                                ex,
                                taken
                            );
                        }
                    }
                }
            }


        } else {
            error!("Unable to lock rx for testing");
            panic!("Unable to lock rx for testing");
        }


    }};
}

// // Simple helper function for streams
// fn stream_bytes(bytes: &[u8]) -> (StreamEgress, Box<[u8]>) {
//     (StreamEgress::new(bytes.len() as i32), bytes.to_vec().into_boxed_slice())
// }



// ss[related channel.lazy.defer-allocation]
#[path = "channel_builder_telemetry.rs"]
mod channel_builder_telemetry;

// ss[related channel.lazy.defer-allocation]
#[path = "channel_builder_build.rs"]
mod channel_builder_build;

#[cfg(test)]
// ss[related channel.lazy.defer-allocation]
#[path = "channel_builder_tests.rs"]
mod channel_builder_tests;

#[path = "channel_builder_eager.rs"]
mod channel_builder_eager;

#[path = "channel_builder_options.rs"]
mod channel_builder_options;
