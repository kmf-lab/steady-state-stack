//! Computes per-actor telemetry and formats it as DOT labels and Prometheus text.

// ss[related telemetry.prometheus-metrics]
use std::collections::VecDeque;
// ss[related philosophy.structural-hierarchy]
use hdrhistogram::{Counter, Histogram};
#[allow(unused_imports)]
// ss[related telemetry.prometheus-metrics]
use log::*;
// ss[related philosophy.structural-hierarchy]
use std::cmp;

// ss[related telemetry.prometheus-metrics]
use crate::*;
// ss[related philosophy.structural-hierarchy]
use crate::channel_stats::{DOT_GREEN, DOT_GREY, DOT_ORANGE, DOT_RED, DOT_YELLOW, PLACES_TENS};
// ss[related philosophy.structural-hierarchy]
use crate::channel_stats_labels::{compute_labels, ComputeLabelsConfig, ComputeLabelsLabels};
// ss[related telemetry.prometheus-metrics]
use crate::monitor::ThreadInfo;

/// The `ActorStatsComputer` struct is responsible for computing and maintaining statistics for an actor within the system.
/// It tracks CPU and workload utilization, manages histograms for percentile calculations, and evaluates trigger conditions for alerts.
#[derive(Default)]
// ss[related telemetry.prometheus-metrics]
pub struct ActorStatsComputer {
    /// The unique identifier for the actor, including its name and optional suffix.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) ident: ActorIdentity,

    /// A list of CPU utilization triggers paired with their corresponding alert colors.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) mcpu_trigger: Vec<(Trigger<MCPU>, AlertColor)>, // If used base is green

    /// A list of workload utilization triggers paired with their corresponding alert colors.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) work_trigger: Vec<(Trigger<Work>, AlertColor)>, // If used base is green

    /// The count of frames accumulated in the current bucket before it is finalized and added to history.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) bucket_frames_count: usize, // When this bucket is full we add a new one

    /// The bit shift value representing the refresh rate for telemetry collection.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) refresh_rate_in_bits: u8,

    /// The bit shift value representing the window bucket size for telemetry aggregation.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) window_bucket_in_bits: u8,

    /// The frame rate in milliseconds, used for timing calculations and unit testing.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) frame_rate_ms: u64, // Const at runtime but needed here for unit testing

    /// A string label representing the time window for the current statistics.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) time_label: String,

    /// A list of percentiles to monitor for CPU utilization.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) percentiles_mcpu: Vec<Percentile>, // To show

    /// A list of percentiles to monitor for workload utilization.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) percentiles_work: Vec<Percentile>, // To show

    /// A list of standard deviations to monitor for CPU utilization variability.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) std_dev_mcpu: Vec<StdDev>, // To show

    /// A list of standard deviations to monitor for workload variability.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) std_dev_work: Vec<StdDev>, // To show

    /// Flag to indicate whether to display average CPU utilization in telemetry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_avg_mcpu: bool,

    /// Min mCPU
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_min_mcpu: bool,

    /// Max mCPU
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_max_mcpu: bool,

    /// Flag to indicate whether to display average workload in telemetry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_avg_work: bool,

    /// Max work value
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_min_work: bool,

    /// Min work value
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_max_work: bool,

    /// Flag to enable usage review in telemetry for detailed analysis.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) usage_review: bool,

    /// Flag indicating whether to build a histogram for CPU utilization.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) build_mcpu_histogram: bool,

    /// Flag indicating whether to build a histogram for workload utilization.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) build_work_histogram: bool,

    /// A deque containing historical CPU utilization data blocks.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) history_mcpu: VecDeque<ChannelBlock<u16>>,

    /// A deque containing historical workload utilization data blocks.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) history_work: VecDeque<ChannelBlock<u8>>,

    /// The current CPU utilization data block being accumulated.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) current_mcpu: Option<ChannelBlock<u16>>,

    /// The current workload utilization data block being accumulated.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) current_work: Option<ChannelBlock<u8>>,

    /// A string containing Prometheus-style labels for metrics.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) prometheus_labels: String,

    /// Flag to indicate whether to display thread information in telemetry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_thread_id: bool,
    /// Flag to indicate whether the actor has not sent updates in a while
    /// If an node has no work and is not using any CPU then it will not send deltas, that is ok.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) is_quiet: bool, //this is NOT a problem, it might just have nothing worth reporting
}

/// Escapes text embedded in a Graphviz double-quoted `label` attribute fragment.
// ss[related telemetry.prometheus-metrics]
fn append_escaped_dot_label_line(out: &mut String, src: &str) {
    for ch in src.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
}

// ss[related telemetry.prometheus-metrics]
impl ActorStatsComputer {

    /// Initializes the `ActorStatsComputer` with the provided actor metadata and frame rate.
    ///
    /// This method sets up the internal state based on the actor's configuration, including triggers,
    /// percentiles, and standard deviations to monitor. It also prepares the histograms if needed.
    ///
    /// # Arguments
    ///
    /// * `meta` - The metadata of the actor, containing configuration for telemetry and triggers.
    /// * `frame_rate_ms` - The frame rate in milliseconds for telemetry data collection.
    // ss[related telemetry.prometheus-metrics]
    pub(crate) fn init(&mut self, meta: Arc<ActorMetaData>, frame_rate_ms: u64) {
        self.ident = meta.ident;

        // Prometheus labels
        self.prometheus_labels.push_str("actor_name=\"");
        self.prometheus_labels.push_str(meta.ident.label.name);
        self.prometheus_labels.push('"');

        if let Some(suffix) = meta.ident.label.suffix {
            self.prometheus_labels.push_str(", ");
            self.prometheus_labels.push_str("actor_suffix=\"");
            self.prometheus_labels.push_str(itoa::Buffer::new().format(suffix));
            self.prometheus_labels.push('"');
        }

        // TODO: Perf, we could pre-filter these by color here since they will not change again.
        // This might be needed for faster updates.
        self.mcpu_trigger.clone_from(&meta.trigger_mcpu);
        self.work_trigger.clone_from(&meta.trigger_work);

        self.frame_rate_ms = frame_rate_ms;
        self.refresh_rate_in_bits = meta.refresh_rate_in_bits;
        self.window_bucket_in_bits = meta.window_bucket_in_bits;
        
        // Match channel_stats: wall-clock window ≈ frame_ms * 2^(refresh+window) bits of samples.
        let total_ms = self.frame_rate_ms as u128
            * (1u128 << (meta.refresh_rate_in_bits + meta.window_bucket_in_bits));
        self.time_label = time_label(total_ms);

        self.show_avg_mcpu = meta.avg_mcpu;
        self.show_avg_work = meta.avg_work;
        self.percentiles_mcpu.clone_from(&meta.percentiles_mcpu);
        self.percentiles_work.clone_from(&meta.percentiles_work);
        self.std_dev_mcpu.clone_from(&meta.std_dev_mcpu);
        self.std_dev_work.clone_from(&meta.std_dev_work);
        self.usage_review = meta.usage_review;
        self.show_thread_id = meta.show_thread_info;

        let trigger_uses_histogram = self.mcpu_trigger.iter().any(|t|
            matches!(t, (Trigger::PercentileAbove(_, _), _) | (Trigger::PercentileBelow(_, _), _))
        );
        self.build_mcpu_histogram = trigger_uses_histogram || !self.percentiles_mcpu.is_empty();

        if self.build_mcpu_histogram {
            let mcpu_top = 1024;
            match Histogram::<u16>::new_with_bounds(1, mcpu_top, 1) {
                Ok(h) => {
                    self.history_mcpu.push_back(ChannelBlock {
                        histogram: Some(h),
                        runner: 0,
                        sum_of_squares: 0,
                    });
                }
                Err(e) => {
                    error!("unexpected, unable to create histogram of 1 to {} capacity with sigfig {} err: {}", mcpu_top, 2, e);
                }
            }
        } else {
            self.history_mcpu.push_back(ChannelBlock::default());
        }

        let trigger_uses_histogram = self.work_trigger.iter().any(|t|
            matches!(t, (Trigger::PercentileAbove(_, _), _) | (Trigger::PercentileBelow(_, _), _))
        );
        self.build_work_histogram = trigger_uses_histogram || !self.percentiles_work.is_empty();

        if self.build_work_histogram {
            let work_top = 100;
            match Histogram::<u8>::new_with_bounds(1, work_top, 1) {
                Ok(h) => {
                    self.history_work.push_back(ChannelBlock {
                        histogram: Some(h),
                        runner: 0,
                        sum_of_squares: 0,
                    });
                }
                Err(e) => {
                    error!("unexpected, unable to create histogram of 1 to {} capacity with sigfig {} err: {}", work_top, 2, e);
                }
            }
        } else {
            self.history_work.push_back(ChannelBlock::default());
        }
    }






}

/// Converts a duration in milliseconds to a human-readable time label string.
///
/// This function determines the most appropriate unit (seconds, minutes, hours, or days) based on the duration
/// and formats the label accordingly.
///
/// # Arguments
///
/// * `total_ms` - The total duration in milliseconds.
///
/// # Returns
///
/// A string representing the duration in a human-readable format.
// ss[related telemetry.prometheus-metrics]
pub(crate) fn time_label(total_ms: u128) -> String {
    let seconds = total_ms as f64 / 1000.0;
    let minutes = seconds / 60.0;
    let hours = minutes / 60.0;
    let days = hours / 24.0;

    if days >= 1.0 {
        if days < 1.1 { "day".to_string() } else { format!("{:.1} days", days) }
    } else if hours >= 1.0 {
        if hours < 1.1 { "hr".to_string() } else { format!("{:.1} hrs", hours) }
    } else if minutes >= 1.0 {
        if minutes < 1.1 { "min".to_string() } else { format!("{:.1} mins", minutes) }
    } else if seconds < 1.1 { "sec".to_string() } else { format!("{:.1} secs", seconds) }
}

/// Compares the average value from the current data block to a given rational threshold.
///
/// This function calculates the average based on the runner and divisor, then compares it to the provided rational value.
///
/// # Arguments
///
/// * `run_divisor` - The divisor for calculating the average from the runner.
/// * `units` - The units for scaling the rational comparison.
/// * `current` - The optional current channel block containing the runner.
/// * `rational` - The rational threshold as a tuple (numerator, denominator).
///
/// # Returns
///
/// A `cmp::Ordering` indicating whether the average is less than, equal to, or greater than the threshold.
// ss[related telemetry.prometheus-metrics]
pub(crate) fn avg_rational<T: Counter>(run_divisor: u128, units: u128, current: &Option<ChannelBlock<T>>, rational: (u64, u64)) -> cmp::Ordering {
    if let Some(current) = current {
        //println!("current.runner {} run_divisor {} rational.0 {} rational.1 {}", current.runner, run_divisor, rational.0, rational.1);
        //println!("actual {} limit {} units {}", current.runner/(run_divisor),(units * rational.0 as u128)/(rational.1 as u128),units);
        (current.runner * rational.1 as u128).cmp(&( units * run_divisor * rational.0 as u128))
    } else {
        cmp::Ordering::Equal // Unknown
    }
}

/// Compares a value derived from standard deviation to a given rational threshold.
///
/// This function calculates a value based on the average and standard deviation, then compares it to the provided rational value.
///
/// # Arguments
///
/// * `std_dev` - The standard deviation value.
/// * `window_bits` - The number of bits representing the window size.
/// * `std_devs` - The standard deviation multiplier.
/// * `current` - The optional current channel block containing the runner.
/// * `expected` - The expected rational value as a tuple (numerator, denominator).
///
/// # Returns
///
/// A `cmp::Ordering` indicating whether the computed value is less than, equal to, or greater than the threshold.
// ss[related telemetry.prometheus-metrics]
pub(crate) fn stddev_rational<T: Counter>(
    _std_dev: f32,
    window_bits: u8,
    std_devs: &StdDev,
    current: &Option<ChannelBlock<T>>,
    expected: (u64, u64)
) -> cmp::Ordering {
    if let Some(current) = current {
        let std_deviation = (_std_dev * std_devs.value()) as u128;
        (expected.1 as u128 * ((current.runner >> window_bits) + std_deviation)).cmp(&(PLACES_TENS as u128 * expected.0 as u128))
    } else {
        cmp::Ordering::Equal // Unknown
    }
}

/// Compares a percentile value from the histogram to a given rational threshold.
///
/// This function retrieves the value at the specified percentile from the histogram and compares it to the provided rational value.
///
/// # Arguments
///
/// * `percentile` - The percentile to evaluate.
/// * `consumed` - The optional current channel block containing the histogram.
/// * `rational` - The rational threshold as a tuple (numerator, denominator).
///
/// # Returns
///
/// A `cmp::Ordering` indicating whether the percentile value is less than, equal to, or greater than the threshold.
// ss[related telemetry.prometheus-metrics]
pub(crate) fn percentile_rational<T: Counter>(percentile: &Percentile, consumed: &Option<ChannelBlock<T>>, rational: (u64, u64)) -> cmp::Ordering {
    if let Some(current_consumed) = consumed {
        if let Some(h) = &current_consumed.histogram {
            let measured_rate_ms = h.value_at_percentile(percentile.percentile()) as u128;
            (measured_rate_ms * rational.1 as u128).cmp(&(rational.0 as u128))
        } else {
            cmp::Ordering::Equal // Unknown
        }
    } else {
        cmp::Ordering::Equal // Unknown
    }
}

/// Computes the standard deviation for a given set of parameters.
///
/// This function calculates the standard deviation using the sum of squares and runner values, handling large numbers carefully to avoid overflow.
///
/// # Arguments
///
/// * `bits` - The number of bits used in calculations.
/// * `window` - The size of the window for averaging.
/// * `runner` - The accumulated runner value.
/// * `sum_sqr` - The accumulated sum of squares.
///
/// # Returns
///
/// THE computed standard deviation as a float.
#[inline]
// ss[related telemetry.prometheus-metrics]
pub(crate) fn compute_std_dev(bits: u8, window: usize, runner: u128, sum_sqr: u128) -> f32 {
    if runner < SQUARE_LIMIT {
        let r2_scaled = (runner * runner) >> bits;
        if sum_sqr > r2_scaled {
            (((sum_sqr - r2_scaled) >> bits) as f32).max(0.0).sqrt() // TODO: 2025 someday we may need to implement sqrt for u128
        } else {
            0.0
        }
    } else {
        ((sum_sqr as f32 / window as f32) - (runner as f32 / window as f32).powi(2)).max(0.0).sqrt()
    }
}

/// The maximum value for the runner before special handling is needed in standard deviation calculations.
// ss[related telemetry.prometheus-metrics]
pub(crate) const SQUARE_LIMIT: u128 = (1 << 64) - 1;

/// The `ChannelBlock` struct holds statistical data for a channel, including an optional histogram and running totals for calculations.
///
/// # Type Parameters
///
/// * `T` - The counter type used in the histogram.
#[derive(Default, Debug)]
// ss[related telemetry.prometheus-metrics]
pub(crate) struct ChannelBlock<T> where T: Counter {
    /// An optional histogram for storing distribution data.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) histogram: Option<Histogram<T>>,

    /// The accumulated runner value for average calculations.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) runner: u128,

    /// The accumulated sum of squares for variance calculations.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) sum_of_squares: u128,
}


#[cfg(test)]
// ss[related telemetry.prometheus-metrics]
#[path = "actor_stats_embedded_tests.rs"]
mod actor_stats_embedded_tests;

#[path = "actor_stats_triggers.rs"]
mod actor_stats_triggers;

#[path = "actor_stats_compute.rs"]
mod actor_stats_compute;
