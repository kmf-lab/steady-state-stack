//! Monitor metadata: the fixed settings of actors and channels, the actor status, and the thread info.

// ss[related philosophy.single-wake-up]
use std::sync::Arc;

// ss[related philosophy.structural-hierarchy]
use lazy_static::lazy_static;
// ss[related philosophy.single-wake-up]
use parking_lot::RwLock;
// ss[related philosophy.structural-hierarchy]
use std::collections::HashMap;
// ss[related philosophy.structural-hierarchy]
use std::thread::ThreadId;

// ss[related philosophy.single-wake-up]
use crate::actor_builder_units::{MCPU, Percentile, Work};
// ss[related philosophy.structural-hierarchy]
use crate::channel_builder_units::{Filled, Rate};
// ss[related philosophy.single-wake-up]
use crate::dot::RemoteDetails;
// ss[related philosophy.structural-hierarchy]
use crate::graph_liveliness::ActorIdentity;
// ss[related philosophy.single-wake-up]
use crate::steady_rx::RxMetaDataProvider;
// ss[related philosophy.structural-hierarchy]
use crate::steady_tx::TxMetaDataProvider;
// ss[related philosophy.structural-hierarchy]
use crate::*;

lazy_static! {
    // ss[related philosophy.single-wake-up]
    pub(crate) static ref METADATA_REGISTRY: RwLock<HashMap<usize, Arc<ChannelMetaData>>> =
        RwLock::new(HashMap::new());
}

/// Represents the current status of an actor, including performance metrics and state flags.
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
// ss[related philosophy.single-wake-up]
// ss[impl api.monitor-metadata]
pub struct ActorStatus {
    /// Unique identifier for the actor.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) ident: ActorIdentity,
    /// Total number of times the actor has been restarted.
    // ss[related philosophy.single-wake-up]
    pub(crate) total_count_restarts: u32,
    /// Start time of the current iteration, typically measured in nanoseconds.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) iteration_start: u64,
    /// Accumulated sum of iteration times or counts.
    // ss[related philosophy.single-wake-up]
    pub(crate) iteration_sum: u64,
    /// Indicates whether the actor has stopped.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) bool_stop: bool,
    /// Indicates whether the actor is stalled (not yielding).
    // ss[related philosophy.single-wake-up]
    pub(crate) is_quiet: bool,
    /// Indicates whether the actor is currently blocking.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) bool_blocking: bool,
    /// Total time spent awaiting, measured in nanoseconds.
    // ss[related philosophy.single-wake-up]
    pub(crate) await_total_ns: u64,
    /// Total time spent in unit operations, measured in nanoseconds.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) unit_total_ns: u64,// should not be zero.
    /// Optional information about the thread running the actor.
    // ss[related philosophy.single-wake-up]
    pub(crate) thread_info: Option<ThreadInfo>,
    /// Array tracking counts of different operation types.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) calls: [u16; 6],
}

/// Contains information about the thread on which an actor is running.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
// ss[related philosophy.single-wake-up]
// ss[impl api.monitor-metadata]
pub struct ThreadInfo {
    /// Unique identifier of the thread.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) thread_id: ThreadId,
    #[cfg(feature = "core_display")]
    /// Core on which the thread is running, available if the `core_display` feature is enabled.
    // ss[related philosophy.single-wake-up]
    pub(crate) core: i32,
}

/// Index for single read operations in the `calls` array of `ActorStatus`.
// ss[related philosophy.single-wake-up]
pub(crate) const CALL_SINGLE_READ: usize = 0;
/// Index for batch read operations in the `calls` array of `ActorStatus`.
// ss[related philosophy.structural-hierarchy]
pub(crate) const CALL_BATCH_READ: usize = 1;
/// Index for single write operations in the `calls` array of `ActorStatus`.
// ss[related philosophy.single-wake-up]
pub(crate) const CALL_SINGLE_WRITE: usize = 2;
/// Index for batch write operations in the `calls` array of `ActorStatus`.
// ss[related philosophy.structural-hierarchy]
pub(crate) const CALL_BATCH_WRITE: usize = 3;
/// Index for miscellaneous operations in the `calls` array of `ActorStatus`.
// ss[related philosophy.single-wake-up]
pub(crate) const CALL_OTHER: usize = 4;
/// Index for wait operations in the `calls` array of `ActorStatus`.
// ss[related philosophy.structural-hierarchy]
pub(crate) const CALL_WAIT: usize = 5;

/// Metadata configuration for an actor, used for monitoring and performance analysis.
///
/// This struct holds settings and identifiers for tracking an actor's behavior within the Steady State framework.
#[derive(Clone, Default, Debug)]
// ss[related philosophy.single-wake-up]
// ss[impl api.monitor-metadata]
pub struct ActorMetaData {
    /// Unique identifier for the actor.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) ident: ActorIdentity,
    /// Details for remote communication, present if the actor operates in a distributed system.
    // ss[related philosophy.single-wake-up]
    pub(crate) remote_details: Option<RemoteDetails>,
    /// Indicates whether to monitor the average microcontroller processing unit (MCPU) usage.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) avg_mcpu: bool,
    /// Indicates whether to monitor the average work performed by the actor.
    // ss[related philosophy.single-wake-up]
    pub(crate) avg_work: bool,
    /// Indicates whether to include thread information in telemetry data.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_thread_info: bool,
    /// Percentiles to track for MCPU usage metrics.
    pub percentiles_mcpu: Vec<Percentile>,
    /// Percentiles to track for work metrics.
    pub percentiles_work: Vec<Percentile>,
    /// Standard deviations to track for MCPU usage metrics.
    pub std_dev_mcpu: Vec<StdDev>,
    /// Standard deviations to track for work metrics.
    pub std_dev_work: Vec<StdDev>,
    /// Triggers for MCPU usage that raise alerts with associated colors.
    pub trigger_mcpu: Vec<(Trigger<MCPU>, AlertColor)>,
    /// Triggers for work metrics that raise alerts with associated colors.
    pub trigger_work: Vec<(Trigger<Work>, AlertColor)>,
    /// Bit shift value determining the refresh rate of monitoring data.
    pub refresh_rate_in_bits: u8,
    /// Bit shift value determining the window bucket size for metrics aggregation.
    pub window_bucket_in_bits: u8,
    /// Indicates whether to periodically review the actor's usage.
    pub usage_review: bool,
}

/// Immutable metadata for a communication channel, defining its properties and monitoring settings.
///
/// This struct is finalized during channel creation and used for telemetry and performance tracking.
#[derive(Clone, Default, Debug, PartialEq)]
// ss[related philosophy.single-wake-up]
// ss[impl api.monitor-metadata]
pub struct ChannelMetaData {
    /// Unique identifier for the channel.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) id: usize,
    /// Descriptive labels for the channel, aiding in identification.
    // ss[related philosophy.single-wake-up]
    pub(crate) labels: Vec<&'static str>,
    /// Maximum number of items the channel can hold.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) capacity: usize,
    /// Indicates whether to display labels in telemetry output.
    // ss[related philosophy.single-wake-up]
    pub(crate) display_labels: bool,
    /// Factor for expanding line displays in visualizations.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) line_expansion: f32,
    /// Optional type descriptor for display purposes.
    // ss[related philosophy.single-wake-up]
    pub(crate) show_type: Option<&'static str>,
    /// Bit shift value for the refresh rate of channel metrics.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) refresh_rate_in_bits: u8,
    /// Bit shift value for the window bucket size in channel metrics aggregation.
    // ss[related philosophy.single-wake-up]
    pub(crate) window_bucket_in_bits: u8,
    /// Percentiles to track for the channel's filled state.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) percentiles_filled: Vec<Percentile>,
    /// Percentiles to track for the data rate through the channel.
    // ss[related philosophy.single-wake-up]
    pub(crate) percentiles_rate: Vec<Percentile>,
    /// Percentiles to track for latency within the channel.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) percentiles_latency: Vec<Percentile>,
    /// Standard deviations to track for the channel's filled state.
    // ss[related philosophy.single-wake-up]
    pub(crate) std_dev_inflight: Vec<StdDev>,
    /// Standard deviations to track for the channel's data rate.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) std_dev_consumed: Vec<StdDev>,
    /// Standard deviations to track for the channel's latency.
    // ss[related philosophy.single-wake-up]
    pub(crate) std_dev_latency: Vec<StdDev>,
    /// Triggers for data rate that raise alerts with associated colors.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) trigger_rate: Vec<(Trigger<Rate>, AlertColor)>,
    /// Triggers for filled state that raise alerts with associated colors.
    // ss[related philosophy.single-wake-up]
    pub(crate) trigger_filled: Vec<(Trigger<Filled>, AlertColor)>,
    /// Triggers for latency that raise alerts with associated colors.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) trigger_latency: Vec<(Trigger<Duration>, AlertColor)>,
    /// Indicates whether to monitor the average filled state.
    // ss[related philosophy.single-wake-up]
    pub(crate) avg_filled: bool,
    /// Indicates whether to monitor the average data rate.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) avg_rate: bool,
    /// Indicates whether to monitor the average latency.
    // ss[related philosophy.single-wake-up]
    pub(crate) avg_latency: bool,
    /// Indicates whether to monitor the minimum filled state.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) min_filled: bool,
    /// Indicates whether to monitor the maximum filled state.
    // ss[related philosophy.single-wake-up]
    pub(crate) max_filled: bool,
    /// Indicates whether to monitor the minimum rate.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) min_rate: bool,
    /// Indicates whether to monitor the maximum rate.
    // ss[related philosophy.single-wake-up]
    pub(crate) max_rate: bool,
    /// Indicates whether to monitor the minimum latency.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) min_latency: bool,
    /// Indicates whether to monitor the maximum latency.
    // ss[related philosophy.single-wake-up]
    pub(crate) max_latency: bool,



    /// Indicates whether the channel connects to a sidecar process.
    // ss[related philosophy.single-wake-up]
    pub(crate) connects_sidecar: bool,
    /// Optional partner name used to pair channels for shared tasks.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) partner: Option<&'static str>,
    /// Optional index within a bundle, used for pairing partnered channels.
    // ss[related philosophy.single-wake-up]
    pub(crate) bundle_index: Option<usize>,
    /// Byte size of the data type transmitted through the channel.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) type_byte_count: usize,
    /// Indicates whether to display total metrics in telemetry.
    // ss[related philosophy.single-wake-up]
    pub(crate) show_total: bool,
    /// Number of channels in the bundle, used for rollup display.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) girth: usize,
    /// Indicates whether to display memory usage in telemetry.
    // ss[related philosophy.single-wake-up]
    pub(crate) show_memory: bool,
    /// Bytes per ring slot (`size_of::<T>()` at channel build).
    // ss[related channel.ring-memory-footprint]
    pub(crate) ring_slot_byte_count: usize,
    /// Per-slot heap/referenced payload estimate for telemetry (`capacity × estimate` when set).
    // ss[related channel.dynamic-payload-estimate]
    pub(crate) dynamic_per_slot_estimate: Option<usize>,
}

/// Static ring slab: `capacity × ring_slot_byte_count`.
// ss[impl channel.ring-memory-footprint]
pub(crate) fn channel_ring_memory_footprint(meta: &ChannelMetaData) -> usize {
    meta.capacity * meta.ring_slot_byte_count
}

/// Estimated max heap beyond the ring when every slot holds a full off-ring payload.
// ss[impl channel.dynamic-payload-estimate]
pub(crate) fn channel_dynamic_memory_footprint(meta: &ChannelMetaData) -> usize {
    meta.dynamic_per_slot_estimate
        .map(|per_slot| meta.capacity * per_slot)
        .unwrap_or(0)
}

/// Type alias for transmitter channel metadata, shared via an atomic reference count.
// ss[related philosophy.single-wake-up]
// ss[impl api.monitor-metadata]
pub type TxMetaData = Arc<ChannelMetaData>;

/// Provides access to transmitter metadata, facilitating macro usage.
///
/// This trait implementation allows easy retrieval of `TxMetaData` instances.
// ss[related philosophy.single-wake-up]
impl TxMetaDataProvider for TxMetaData {
    /// Returns a clone of the transmitter metadata.
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> TxMetaData {
        self.clone()
    }
}

/// Holds a fixed-size array of transmitter metadata instances.
// ss[related philosophy.single-wake-up]
pub struct TxMetaDataHolder<const LEN: usize> {
    /// Array of transmitter metadata.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) array: [TxMetaData; LEN],
}

// ss[related philosophy.single-wake-up]
impl<const LEN: usize> TxMetaDataHolder<LEN> {
    /// Creates a new holder with the specified array of transmitter metadata.
    // ss[related philosophy.structural-hierarchy]
    pub fn new(array: [TxMetaData; LEN]) -> Self {
        TxMetaDataHolder { array }
    }

    /// Returns the array of transmitter metadata.
    // ss[related philosophy.single-wake-up]
    pub fn meta_data(self) -> [TxMetaData; LEN] {
        self.array
    }
}

/// Type alias for receiver channel metadata, shared via an atomic reference count.
// ss[related philosophy.single-wake-up]
// ss[impl api.monitor-metadata]
pub type RxMetaData = Arc<ChannelMetaData>;

/// Provides access to receiver metadata, facilitating macro usage.
///
/// This trait implementation allows easy retrieval of `RxMetaData` instances.
// ss[related philosophy.single-wake-up]
impl RxMetaDataProvider for Arc<ChannelMetaData> {
    /// Returns a clone of the receiver metadata.
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        self.clone()
    }
}

/// Holds a fixed-size array of receiver metadata instances.
// ss[related philosophy.single-wake-up]
pub struct RxMetaDataHolder<const LEN: usize> {
    /// Array of receiver metadata.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) array: [RxMetaData; LEN],
}

// ss[related philosophy.single-wake-up]
impl<const LEN: usize> RxMetaDataHolder<LEN> {
    /// Creates a new holder with the specified array of receiver metadata.
    // ss[related philosophy.structural-hierarchy]
    pub fn new(array: [RxMetaData; LEN]) -> Self {
        RxMetaDataHolder { array }
    }

    /// Returns the array of receiver metadata.
    // ss[related philosophy.single-wake-up]
    pub fn meta_data(self) -> [RxMetaData; LEN] {
        self.array
    }
}

#[cfg(test)]
// ss[related philosophy.single-wake-up]
#[path = "metadata_tests.rs"]
mod tests;
