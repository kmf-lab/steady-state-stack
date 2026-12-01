//! Part of `core/src/channel_stats.rs`: trigger checks and label text for one channel (alert rules, avg/stddev/percentile comparisons).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related telemetry.channel-labels]
impl ChannelStatsComputer {
    /// Checks if any alert trigger level is met.
    ///
    /// # Arguments
    ///
    /// * `c1` - Reference to an `AlertColor`.
    ///
    /// # Returns
    ///
    /// A boolean indicating if the alert level is met.
    // ss[related telemetry.channel-labels]
    pub(super) fn trigger_alert_level(&mut self, c1: &AlertColor) -> bool {
        self.rate_trigger
            .iter()
            .filter(|f| f.1.eq(c1))
            .any(|f| self.triggered_rate(&f.0))
            || self
                .filled_trigger
                .iter()
                .filter(|f| f.1.eq(c1))
                .any(|f| self.triggered_filled(&f.0))
            || self
                .latency_trigger
                .iter()
                .filter(|f| f.1.eq(c1))
                .any(|f| self.triggered_latency(&f.0))
    }

    /// Checks if a latency trigger is met.
    ///
    /// # Arguments
    ///
    /// * `rule` - Reference to a `Trigger<Duration>`.
    ///
    /// # Returns
    ///
    /// A boolean indicating if the latency trigger is met.
    // ss[related telemetry.channel-labels]
    pub(crate) fn triggered_latency(&self, rule: &Trigger<Duration>) -> bool {
        match rule {
            Trigger::AvgAbove(duration) => self.avg_latency(duration).is_gt(),
            Trigger::AvgBelow(duration) => self.avg_latency(duration).is_lt(),
            Trigger::StdDevsAbove(std_devs, duration) => {
                self.stddev_latency(std_devs, duration).is_gt()
            }
            Trigger::StdDevsBelow(std_devs, duration) => {
                self.stddev_latency(std_devs, duration).is_lt()
            }
            Trigger::PercentileAbove(percentile, duration) => {
                self.percentile_latency(percentile, duration).is_gt()
            }
            Trigger::PercentileBelow(percentile, duration) => {
                self.percentile_latency(percentile, duration).is_lt()
            }
        }
    }

    /// Checks if a rate trigger is met.
    ///
    /// # Arguments
    ///
    /// * `rule` - Reference to a `Trigger<Rate>`.
    ///
    /// # Returns
    ///
    /// A boolean indicating if the rate trigger is met.
    // ss[related telemetry.channel-labels]
    pub(crate) fn triggered_rate(&self, rule: &Trigger<Rate>) -> bool {
        match rule {
            Trigger::AvgBelow(rate) => {
                let window_in_ms =
                    self.frame_rate_ms << (self.window_bucket_in_bits + self.refresh_rate_in_bits);
                actor_stats::avg_rational(
                    window_in_ms as u128,
                    PLACES_TENS as u128,
                    &self.current_rate,
                    rate.rational_ms(),
                )
                .is_lt()
            }
            Trigger::AvgAbove(rate) => {
                let window_in_ms =
                    self.frame_rate_ms << (self.window_bucket_in_bits + self.refresh_rate_in_bits);
                actor_stats::avg_rational(
                    window_in_ms as u128,
                    PLACES_TENS as u128,
                    &self.current_rate,
                    rate.rational_ms(),
                )
                .is_gt()
            }
            Trigger::StdDevsBelow(std_devs, expected_rate) => actor_stats::stddev_rational(
                self.rate_std_dev(),
                self.window_bucket_in_bits + self.refresh_rate_in_bits,
                std_devs,
                &self.current_rate,
                expected_rate.rational_ms(),
            )
            .is_lt(),
            Trigger::StdDevsAbove(std_devs, expected_rate) => actor_stats::stddev_rational(
                self.rate_std_dev(),
                self.window_bucket_in_bits + self.refresh_rate_in_bits,
                std_devs,
                &self.current_rate,
                expected_rate.rational_ms(),
            )
            .is_gt(),
            Trigger::PercentileAbove(percentile, rate) => {
                actor_stats::percentile_rational(percentile, &self.current_rate, rate.rational_ms())
                    .is_gt()
            }
            Trigger::PercentileBelow(percentile, rate) => {
                actor_stats::percentile_rational(percentile, &self.current_rate, rate.rational_ms())
                    .is_lt()
            }
        }
    }

    /// Checks if a filled trigger is met.
    ///
    /// # Arguments
    ///
    /// * `rule` - Reference to a `Trigger<Filled>`.
    ///
    /// # Returns
    ///
    /// A boolean indicating if the filled trigger is met.
    // ss[related telemetry.channel-labels]
    pub(crate) fn triggered_filled(&self, rule: &Trigger<Filled>) -> bool {
        match rule {
            Trigger::AvgAbove(Filled::Percentage(percent_full_num, percent_full_den)) => self
                .avg_filled_percentage(percent_full_num, percent_full_den)
                .is_gt(),
            Trigger::AvgBelow(Filled::Percentage(percent_full_num, percent_full_den)) => self
                .avg_filled_percentage(percent_full_num, percent_full_den)
                .is_lt(),
            Trigger::AvgAbove(Filled::Exact(exact_full)) => {
                self.avg_filled_exact(exact_full).is_gt()
            }
            Trigger::AvgBelow(Filled::Exact(exact_full)) => {
                self.avg_filled_exact(exact_full).is_lt()
            }
            Trigger::StdDevsAbove(
                std_devs,
                Filled::Percentage(percent_full_num, percent_full_den),
            ) => self
                .stddev_filled_percentage(std_devs, percent_full_num, percent_full_den)
                .is_gt(),
            Trigger::StdDevsBelow(
                std_devs,
                Filled::Percentage(percent_full_num, percent_full_den),
            ) => self
                .stddev_filled_percentage(std_devs, percent_full_num, percent_full_den)
                .is_lt(),
            Trigger::StdDevsAbove(std_devs, Filled::Exact(exact_full)) => {
                self.stddev_filled_exact(std_devs, exact_full).is_gt()
            }
            Trigger::StdDevsBelow(std_devs, Filled::Exact(exact_full)) => {
                self.stddev_filled_exact(std_devs, exact_full).is_lt()
            }
            Trigger::PercentileAbove(
                percentile,
                Filled::Percentage(percent_full_num, percent_full_den),
            ) => self
                .percentile_filled_percentage(percentile, percent_full_num, percent_full_den)
                .is_gt(),
            Trigger::PercentileBelow(
                percentile,
                Filled::Percentage(percent_full_num, percent_full_den),
            ) => self
                .percentile_filled_percentage(percentile, percent_full_num, percent_full_den)
                .is_lt(),
            Trigger::PercentileAbove(percentile, Filled::Exact(exact_full)) => {
                self.percentile_filled_exact(percentile, exact_full).is_gt()
            }
            Trigger::PercentileBelow(percentile, Filled::Exact(exact_full)) => {
                self.percentile_filled_exact(percentile, exact_full).is_lt()
            }
        }
    }

    /// Computes the average filled percentage.
    ///
    /// # Arguments
    ///
    /// * `percent_full_num` - The numerator for the percentage full.
    /// * `percent_full_den` - The denominator for the percentage full.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn avg_filled_percentage(
        &self,
        percent_full_num: &u64,
        percent_full_den: &u64,
    ) -> Ordering {
        if let Some(current_inflight) = &self.current_filled {
            (current_inflight.runner * *percent_full_den as u128).cmp(
                &((*percent_full_num as u128 * PLACES_TENS as u128 * self.capacity as u128)
                    << (self.window_bucket_in_bits + self.refresh_rate_in_bits)),
            )
        } else {
            Ordering::Equal // Unknown
        }
    }

    /// Computes the average filled exact value.
    ///
    /// # Arguments
    ///
    /// * `exact_full` - The exact value for the filled amount.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn avg_filled_exact(&self, exact_full: &u64) -> Ordering {
        if let Some(current_inflight) = &self.current_filled {
            current_inflight.runner.cmp(
                &((*exact_full as u128 * PLACES_TENS as u128)
                    << (self.window_bucket_in_bits + self.refresh_rate_in_bits)),
            )
        } else {
            Ordering::Equal // Unknown
        }
    }

    // ss[related telemetry.channel-labels]
    pub(crate) fn compute_rate_labels(
        &self,
        target_telemetry_label: &mut String,
        target_metric: &mut String,
        current_block: &&ChannelBlock<u64>,
    ) {
        // Per-frame rollup: each sample represents one collector/server frame tick.
        // Because PLACES_TENS == 1000, the conversion to per/sec is:
        //   avg_per_sec = (avg_scaled_per_frame) / frame_rate_ms.
        let config = ComputeLabelsConfig::channel_config(
            self,
            (1u64, self.frame_rate_ms),
            (PLACES_TENS, self.frame_rate_ms),
            u64::MAX,
            self.show_avg_rate,
            self.show_min_rate,
            self.show_max_rate,
        );
        let labels = ComputeLabelsLabels {
            label: "rate",
            unit: "per/sec",
            _prometheus_labels: &self.prometheus_labels,
            int_only: false,
            fixed_digits: 0,
        };
        channel_stats_labels::compute_labels(
            config,
            current_block,
            labels,
            &self.std_dev_rate,
            &self.percentiles_rate,
            target_metric,
            target_telemetry_label,
        );
    }

    // ss[related telemetry.channel-labels]
    pub(crate) fn compute_filled_labels_inner(
        &self,
        display_label: &mut String,
        metric_target: &mut String,
        current_block: &&ChannelBlock<u64>,
        suppress_avg_filled: bool,
    ) {
        let show_avg = self.show_avg_filled && !suppress_avg_filled;

        // Use avg_filled_whole_percent() as the single source of truth for the
        // average filled percentage (see PROBLEM #3). Call it here and manually
        // format the line, then suppress the generic path's duplicate computation
        // by passing show_avg: false.
        if show_avg {
            if let Some(pct) = self.avg_filled_whole_percent() {
                // Display label: "Avg filled: N %\n"
                display_label.push_str("Avg filled: ");
                let mut buf = itoa::Buffer::new();
                let s = buf.format(pct);
                display_label.push_str(s);
                display_label.push_str(" %\n");

                // Prometheus metric: avg_filled{labels} N\n
                #[cfg(feature = "prometheus_metrics")]
                {
                    metric_target.push_str("avg_filled{");
                    metric_target.push_str(&self.prometheus_labels);
                    metric_target.push_str("} ");
                    metric_target.push_str(s);
                    metric_target.push('\n');
                }
            }
        }

        //NOTE: the runner stores 1000*fill value so we need 100/1000*capacity to get a normal percentage
        let config = ComputeLabelsConfig::channel_config(
            self,
            (1u64, 10u64 * self.capacity as u64),
            (1u64, 1u64),
            100,
            false,
            self.show_min_filled,
            self.show_max_filled,
        );
        let labels = ComputeLabelsLabels {
            label: "filled",
            unit: "%",
            _prometheus_labels: &self.prometheus_labels,
            int_only: false,
            fixed_digits: 0,
        };
        channel_stats_labels::compute_labels(
            config,
            current_block,
            labels,
            &self.std_dev_filled,
            &self.percentiles_filled,
            metric_target,
            display_label,
        );
    }

    // ss[related telemetry.channel-labels]
    pub(crate) fn compute_latency_labels(
        &self,
        display_label: &mut String,
        metric_target: &mut String,
        current_block: &&ChannelBlock<u64>,
    ) {
        let config = ComputeLabelsConfig::channel_config(
            self,
            (1, 1),
            (1, 1),
            u64::MAX,
            self.show_avg_latency,
            self.show_min_latency,
            self.show_max_latency,
        );
        let labels = ComputeLabelsLabels {
            label: "latency",
            unit: "µs",
            _prometheus_labels: &self.prometheus_labels,
            int_only: false,
            fixed_digits: 0,
        };
        channel_stats_labels::compute_labels(
            config,
            current_block,
            labels,
            &self.std_dev_latency,
            &self.percentiles_latency,
            metric_target,
            display_label,
        );
    }

    /// Milliseconds per second constant.
    // ss[related telemetry.channel-labels]
    pub(super) const MS_PER_SEC: u64 = 1000;

    /// Computes the average latency.
    ///
    /// # Arguments
    ///
    /// * `duration` - The duration value.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn avg_latency(&self, duration: &Duration) -> Ordering {
        if let Some(current_latency) = &self.current_latency {
            assert_eq!(Self::MS_PER_SEC, PLACES_TENS); // We assume this with as_micros below
            current_latency.runner.cmp(
                &(duration.as_micros()
                    * (1u128 << (self.window_bucket_in_bits + self.refresh_rate_in_bits))),
            )
        } else {
            Ordering::Equal // Unknown
        }
    }

    /// Computes the standard deviation for filled exact value.
    ///
    /// # Arguments
    ///
    /// * `std_devs` - The standard deviation value.
    /// * `exact_full` - The exact value for the filled amount.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn stddev_filled_exact(&self, std_devs: &StdDev, exact_full: &u64) -> Ordering {
        if let Some(current_inflight) = &self.current_filled {
            let std_deviation = (self.filled_std_dev() * std_devs.value()) as u128;
            let avg =
                current_inflight.runner >> (self.window_bucket_in_bits + self.refresh_rate_in_bits);
            // Inflight > avg + f*std
            (avg + std_deviation).cmp(&(*exact_full as u128 * PLACES_TENS as u128))
        } else {
            Ordering::Equal // Unknown
        }
    }

    /// Computes the standard deviation for filled percentage.
    ///
    /// # Arguments
    ///
    /// * `std_devs` - The standard deviation value.
    /// * `percent_full_num` - The numerator for the percentage full.
    /// * `percent_full_den` - The denominator for the percentage full.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn stddev_filled_percentage(
        &self,
        std_devs: &StdDev,
        percent_full_num: &u64,
        percent_full_den: &u64,
    ) -> Ordering {
        if let Some(current_inflight) = &self.current_filled {
            let std_deviation = (self.filled_std_dev() * std_devs.value()) as u128;
            let avg =
                current_inflight.runner >> (self.window_bucket_in_bits + self.refresh_rate_in_bits);
            // Inflight > avg + f*std
            ((avg + std_deviation) * *percent_full_den as u128)
                .cmp(&(*percent_full_num as u128 * self.capacity as u128 * PLACES_TENS as u128))
        } else {
            Ordering::Equal // Unknown
        }
    }

    /// Computes the standard deviation for latency.
    ///
    /// # Arguments
    ///
    /// * `std_devs` - The standard deviation value.
    /// * `duration` - The duration value.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn stddev_latency(&self, std_devs: &StdDev, duration: &Duration) -> Ordering {
        if let Some(current_latency) = &self.current_latency {
            assert_eq!(1000, PLACES_TENS); // We assume this with as_micros below
            let std_deviation = (self.latency_std_dev() * std_devs.value()) as u128;
            let avg =
                current_latency.runner >> (self.window_bucket_in_bits + self.refresh_rate_in_bits);
            // Inflight > avg + f*std
            (avg + std_deviation).cmp(&(duration.as_micros()))
        } else {
            Ordering::Equal // Unknown
        }
    }

    /// Computes the percentile for filled exact value.
    ///
    /// # Arguments
    ///
    /// * `percentile` - The percentile value.
    /// * `exact_full` - The exact value for the filled amount.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn percentile_filled_exact(
        &self,
        percentile: &Percentile,
        exact_full: &u64,
    ) -> Ordering {
        if let Some(current_inflight) = &self.current_filled {
            if let Some(h) = &current_inflight.histogram {
                let in_flight = h.value_at_percentile(percentile.percentile()) as u128;
                in_flight.cmp(&(*exact_full as u128))
            } else {
                Ordering::Equal // Unknown
            }
        } else {
            Ordering::Equal // Unknown
        }
    }

    /// Computes the percentile for filled percentage.
    ///
    /// # Arguments
    ///
    /// * `percentile` - The percentile value.
    /// * `percent_full_num` - The numerator for the percentage full.
    /// * `percent_full_den` - The denominator for the percentage full.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn percentile_filled_percentage(
        &self,
        percentile: &Percentile,
        percent_full_num: &u64,
        percent_full_den: &u64,
    ) -> Ordering {
        if let Some(current_inflight) = &self.current_filled {
            if let Some(h) = &current_inflight.histogram {
                let filled = h.value_at_percentile(percentile.percentile()) as u128;
                (filled * *percent_full_den as u128)
                    .cmp(&(*percent_full_num as u128 * self.capacity as u128))
            } else {
                Ordering::Equal // Unknown
            }
        } else {
            Ordering::Equal // Unknown
        }
    }

    /// Computes the percentile for latency.
    ///
    /// # Arguments
    ///
    /// * `percentile` - The percentile value.
    /// * `duration` - The duration value.
    ///
    /// # Returns
    ///
    /// An ordering indicating the comparison result.
    // ss[related telemetry.channel-labels]
    pub(crate) fn percentile_latency(
        &self,
        percentile: &Percentile,
        duration: &Duration,
    ) -> Ordering {
        if let Some(current_latency) = &self.current_latency {
            if let Some(h) = &current_latency.histogram {
                let latency = h.value_at_percentile(percentile.percentile()) as u128;
                latency.cmp(&(duration.as_micros()))
            } else {
                Ordering::Equal // Unknown
            }
        } else {
            Ordering::Equal // Unknown
        }
    }
}
