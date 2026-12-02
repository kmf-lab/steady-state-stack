//! Computes per-channel telemetry (fill, rate, latency) and picks the DOT edge color from the alert triggers.

// ss[related telemetry.channel-labels]
use std::backtrace::Backtrace;
// ss[related philosophy.structural-hierarchy]
use std::cmp::Ordering;
// ss[related philosophy.structural-hierarchy]
use std::collections::VecDeque;
#[allow(unused_imports)]
// ss[related telemetry.channel-labels]
use log::*;
// ss[related philosophy.structural-hierarchy]
use crate::*;
// ss[related philosophy.structural-hierarchy]
use hdrhistogram::{Histogram};

// ss[related telemetry.channel-labels]
use crate::actor_stats::{ChannelBlock};
// ss[related philosophy.structural-hierarchy]
use crate::channel_stats_labels;
// ss[related philosophy.structural-hierarchy]
use crate::channel_stats_labels::{ComputeLabelsConfig, ComputeLabelsLabels};

/// Constants representing the colors used in the dot graph.
// ss[related telemetry.channel-labels]
pub(crate) const DOT_GREEN: &str = "green";
// ss[related philosophy.structural-hierarchy]
pub(crate) const DOT_YELLOW: &str = "yellow";
// ss[related philosophy.structural-hierarchy]
pub(crate) const DOT_ORANGE: &str = "orange";
// ss[related telemetry.channel-labels]
pub(crate) const DOT_RED: &str = "red";
// ss[related philosophy.structural-hierarchy]
pub(crate) const DOT_GREY: &str = "grey";

/// Array representing the pen width values for the dot graph.
// ss[related telemetry.channel-labels]
static _DOT_PEN_WIDTH: [&str; 16] = [
    "4", "6", "8", "10", "12", "14", "16", "18", "20", "22", "24", "26", "28", "30", "32", "34"
];



/// Struct for computing statistics of a communication channel.
#[derive(Default, Debug)]
// ss[related telemetry.channel-labels]
pub struct ChannelStatsComputer {
    // ss[related philosophy.structural-hierarchy]
    pub(crate) display_labels: Option<Vec<&'static str>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) line_expansion: f32,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_type: Option<&'static str>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) type_byte_count: usize, // Used to know bytes/sec sent
    // ss[related philosophy.structural-hierarchy]
    pub(crate) percentiles_filled: Vec<Percentile>, // To show
    // ss[related philosophy.structural-hierarchy]
    pub(crate) percentiles_rate: Vec<Percentile>, // To show
    // ss[related philosophy.structural-hierarchy]
    pub(crate) percentiles_latency: Vec<Percentile>, // To show
    // ss[related philosophy.structural-hierarchy]
    pub(crate) std_dev_filled: Vec<StdDev>, // To show
    // ss[related philosophy.structural-hierarchy]
    pub(crate) std_dev_rate: Vec<StdDev>, // To show
    // ss[related philosophy.structural-hierarchy]
    pub(crate) std_dev_latency: Vec<StdDev>, // To show
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_avg_filled: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_avg_rate: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_avg_latency: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_min_filled: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_max_filled: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_min_latency: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_max_latency: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_min_rate: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_max_rate: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) rate_trigger: Vec<(Trigger<Rate>, AlertColor)>, // If used base is green
    // ss[related philosophy.structural-hierarchy]
    pub(crate) filled_trigger: Vec<(Trigger<Filled>, AlertColor)>, // If used base is green
    // ss[related philosophy.structural-hierarchy]
    pub(crate) latency_trigger: Vec<(Trigger<Duration>, AlertColor)>, // If used base is green
    // ss[related philosophy.structural-hierarchy]
    pub(crate) history_filled: VecDeque<ChannelBlock<u64>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) history_rate: VecDeque<ChannelBlock<u64>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) history_latency: VecDeque<ChannelBlock<u64>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) bucket_frames_count: usize, // When this bucket is full we add a new one
    // ss[related philosophy.structural-hierarchy]
    pub(crate) refresh_rate_in_bits: u8,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) window_bucket_in_bits: u8,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) frame_rate_ms: u64, // Const at runtime but needed here for unit testing
    // ss[related philosophy.structural-hierarchy]
    pub(crate) time_label: String,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) prev_take: i64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) capacity: usize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) build_filled_histogram: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) build_rate_histogram: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) build_latency_histogram: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) current_filled: Option<ChannelBlock<u64>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) current_rate: Option<ChannelBlock<u64>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) current_latency: Option<ChannelBlock<u64>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) prometheus_labels: String,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_total: bool,

    // ss[related philosophy.structural-hierarchy]
    pub(crate) saturation_score: f64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_send: i64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_take: i64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_total: i64,

    // ss[related philosophy.structural-hierarchy]
    pub(crate) partner: Option<&'static str>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) bundle_index: Option<usize>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) girth: usize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) total_consumed: u128,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) ring_memory_footprint: usize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) dynamic_memory_footprint: usize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_memory: bool,
}

/// How DOT multi-lane rollup treats the filled block when rebuilding an edge label from [`ChannelStatsComputer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// ss[related telemetry.channel-labels]
pub(crate) enum FilledVisualMode {
    /// Full filled block (avg/min/max/percentiles/stddev) — normal `compute` path.
    Full,
    /// Omit only the avg filled line so DOT can append a per-lane comma rollup.
    SuppressAvgOnly,
}

// ss[related telemetry.channel-labels]
impl ChannelStatsComputer {

    /// Initializes the `ChannelStatsComputer` with metadata and settings.
    ///
    /// # Arguments
    ///
    /// * `meta` - A reference to `ChannelMetaData` containing channel metadata.
    /// * `from_actor` - The ID of the actor sending data.
    /// * `to_actor` - The ID of the actor receiving data.
    /// * `frame_rate_ms` - The frame rate in milliseconds.
    // ss[related telemetry.channel-labels]
    pub(crate) fn init(&mut self, meta: &Arc<ChannelMetaData>, from_actor: ActorName, to_actor: ActorName, frame_rate_ms: u64) {
        assert!(meta.capacity > 0, "capacity must be greater than 0");
        self.capacity = meta.capacity;
        self.show_total = meta.show_total;
        self.partner = meta.partner;
        self.bundle_index = meta.bundle_index;
        self.girth = meta.girth;
        self.total_consumed = 0;
        self.ring_memory_footprint = crate::monitor::channel_ring_memory_footprint(meta);
        self.dynamic_memory_footprint = crate::monitor::channel_dynamic_memory_footprint(meta);
        self.show_memory = meta.show_memory;

        meta.labels.iter().for_each(|f| {
            self.prometheus_labels.push_str(f);
            self.prometheus_labels.push_str("=\"T\", ");
        });
        if let Some(type_str) = meta.show_type {
            self.prometheus_labels.push_str("type=\"");
            self.prometheus_labels.push_str(type_str);
            self.prometheus_labels.push_str("\", ");
        }

        self.prometheus_labels.push_str("from=\"");
        self.prometheus_labels.push_str(from_actor.name);
        if let Some(suf) = from_actor.suffix {
            self.prometheus_labels.push_str(itoa::Buffer::new().format(suf));
        }
        self.prometheus_labels.push_str("\", ");

        self.prometheus_labels.push_str("to=\"");
        self.prometheus_labels.push_str(to_actor.name);
        if let Some(suf) = to_actor.suffix {
            self.prometheus_labels.push_str(itoa::Buffer::new().format(suf));
        }
        self.prometheus_labels.push('"');

        self.frame_rate_ms = frame_rate_ms;
        self.refresh_rate_in_bits = meta.refresh_rate_in_bits;
        self.window_bucket_in_bits = meta.window_bucket_in_bits;

        // Channel rollups are per-frame (server already quantizes to frames).
        // Total window duration = frame_rate_ms * 2^(refresh_bits + window_bits).
        let total_ms = self.frame_rate_ms as u128
            * (1u128 << (meta.refresh_rate_in_bits + meta.window_bucket_in_bits));
        self.time_label = actor_stats::time_label(total_ms);

        self.display_labels = if meta.display_labels {
            Some(meta.labels.clone())
        } else {
            None
        };
        self.line_expansion = meta.line_expansion;
        self.show_type = meta.show_type;
        self.type_byte_count = meta.type_byte_count;
        self.show_avg_filled = meta.avg_filled;
        self.show_avg_rate = meta.avg_rate;
        self.show_avg_latency = meta.avg_latency;
        self.show_max_filled = meta.max_filled;
        self.show_min_filled = meta.min_filled;
        self.show_max_rate = meta.max_rate;
        self.show_min_rate = meta.min_rate;
        self.show_max_latency = meta.max_latency;
        self.show_min_latency = meta.min_latency;


        self.percentiles_filled.clone_from(&meta.percentiles_filled);
        self.percentiles_rate.clone_from(&meta.percentiles_rate);
        self.percentiles_latency.clone_from(&meta.percentiles_latency);
        self.std_dev_filled.clone_from(&meta.std_dev_inflight);
        self.std_dev_rate.clone_from(&meta.std_dev_consumed);
        self.std_dev_latency.clone_from(&meta.std_dev_latency);
        self.rate_trigger.clone_from(&meta.trigger_rate);
        self.filled_trigger.clone_from(&meta.trigger_filled);
        self.latency_trigger.clone_from(&meta.trigger_latency);

        // Set the build * histograms last after we bring in all the triggers
        let trigger_uses_histogram = self.show_max_filled  || self.show_min_filled || self.filled_trigger.iter().any(|t|
            matches!(t, (Trigger::PercentileAbove(_, _), _) | (Trigger::PercentileBelow(_, _), _))
        );

        self.build_filled_histogram = trigger_uses_histogram || !self.percentiles_filled.is_empty();

        if self.build_filled_histogram {
            match Histogram::<u64>::new_with_bounds(1, self.capacity as u64, 0) {
                Ok(h) => {
                    self.history_filled.push_back(ChannelBlock {
                        histogram: Some(h),
                        runner: 0,
                        sum_of_squares: 0,
                    });
                }
                Err(e) => {
                    error!("unexpected, unable to create histogram of 1 to {} capacity with sigfig {} err: {}", self.capacity, 2, e);
                }
            }
        } else {
            self.history_filled.push_back(ChannelBlock::default());
        }

        let trigger_uses_histogram = self.show_max_rate  || self.show_min_rate || self.rate_trigger.iter().any(|t|
            matches!(t, (Trigger::PercentileAbove(_, _), _) | (Trigger::PercentileBelow(_, _), _))
        );
        self.build_rate_histogram = trigger_uses_histogram || !self.percentiles_rate.is_empty();

        if self.build_rate_histogram {
            match Histogram::<u64>::new(2) {
                Ok(h) => {
                    self.history_rate.push_back(ChannelBlock {
                        histogram: Some(h),
                        runner: 0,
                        sum_of_squares: 0,
                    });
                }
                Err(e) => {
                    error!("unexpected, unable to create histogram of 2 sigfig err: {}", e);
                }
            }
        } else {
            self.history_rate.push_back(ChannelBlock::default());
        }

        let trigger_uses_histogram = self.show_max_latency || self.show_min_latency || self.latency_trigger.iter().any(|t|
            matches!(t, (Trigger::PercentileAbove(_, _), _) | (Trigger::PercentileBelow(_, _), _))
        );
        self.build_latency_histogram = trigger_uses_histogram || !self.percentiles_latency.is_empty();

        if self.build_latency_histogram {
            match Histogram::<u64>::new(2) {
                Ok(h) => {
                    self.history_latency.push_back(ChannelBlock {
                        histogram: Some(h),
                        runner: 0,
                        sum_of_squares: 0,
                    });
                }
                Err(e) => {
                    error!("unexpected, unable to create histogram of 2 sigfig err: {}", e);
                }
            }
        } else {
            self.history_latency.push_back(ChannelBlock::default());
        }
        self.prev_take = 0i64;
        self.saturation_score = 0.0;
        self.last_send = 0;
        self.last_take = 0;
        self.last_total = 0;
    }
























}

/// The number of decimal places used for tens.
// ss[related telemetry.channel-labels]
pub(crate) const PLACES_TENS: u64 = 1000u64;


#[cfg(test)]
// ss[related telemetry.channel-labels]
#[path = "channel_stats_embedded_tests.rs"]
mod channel_stats_embedded_tests;

#[path = "channel_stats_triggers.rs"]
mod channel_stats_triggers;

#[path = "channel_stats_compute.rs"]
mod channel_stats_compute;
