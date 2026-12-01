//! Part of `core/src/channel_stats.rs`: per-frame accumulation and the label/metric compute pass for one channel.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related telemetry.channel-labels]
impl ChannelStatsComputer {
    /// Accumulates data frames for filled, rate, and latency.
    ///
    /// # Arguments
    ///
    /// * `filled` - The filled value.
    /// *
    // ss[related telemetry.channel-labels]
    pub(crate) fn accumulate_data_frame(&mut self, filled: u64, rate: u64) {
        self.history_filled.iter_mut().for_each(|f| {
            if let Some(h) = &mut f.histogram {
                //full is full so if filled is greater than high we use high which is the capacity for 100% full
                if let Err(e) = h.record(filled.min(h.high())) {
                    error!("unexpected, unable to record filled {} err: {} hist: {:?} \n filled value is larger than channel capacity? {:?} ", filled, e, f.histogram, Backtrace::force_capture());
                }
            }
            let filled: u64 = PLACES_TENS * filled;
            f.runner = f.runner.saturating_add(filled as u128);
            f.sum_of_squares = f.sum_of_squares.saturating_add((filled as u128).pow(2));
        });

        self.history_rate.iter_mut().for_each(|f| {
            if let Some(h) = &mut f.histogram {
                if let Err(e) = h.record(rate) {
                    // Histogram only does raw values
                    error!("unexpected, unable to record rate {} err: {}", rate, e);
                }
            }
            let rate: u64 = PLACES_TENS * rate;
            f.runner = f.runner.saturating_add(rate as u128);
            f.sum_of_squares = f.sum_of_squares.saturating_add((rate as u128).pow(2));
        });

        self.history_latency.iter_mut().for_each(|f| {
            let frame_rate_macros = self.frame_rate_ms * 1000;
            let latency_micros: u64 = if rate == 0 {
                0u64
            } else {
                //we converted out ms to microseconds
                (filled * frame_rate_macros) / rate
            };

            if let Some(h) = &mut f.histogram {
                if let Err(e) = h.record(latency_micros) {
                    error!(
                        "unexpected, unable to record inflight {} err: {}",
                        latency_micros, e
                    );
                }
            }

            f.runner = f.runner.saturating_add(latency_micros as u128);
            f.sum_of_squares = f
                .sum_of_squares
                .saturating_add((latency_micros as u128).pow(2));
        });

        self.bucket_frames_count += 1;
        if self.bucket_frames_count >= (1 << self.refresh_rate_in_bits) {
            self.bucket_frames_count = 0;

            if self.history_filled.len() >= (1 << self.window_bucket_in_bits) {
                self.current_filled = self.history_filled.pop_front();
            }
            if self.history_rate.len() >= (1 << self.window_bucket_in_bits) {
                self.current_rate = self.history_rate.pop_front();
            }
            if self.history_latency.len() >= (1 << self.window_bucket_in_bits) {
                self.current_latency = self.history_latency.pop_front();
            }

            if self.build_filled_histogram {
                // If we cannot create a histogram we act like the window is disabled and provide no data
                match Histogram::<u64>::new_with_bounds(1, self.capacity as u64, 0) {
                    Ok(h) => {
                        self.history_filled.push_back(ChannelBlock {
                            histogram: Some(h),
                            runner: 0,
                            sum_of_squares: 0,
                        });
                    }
                    Err(e) => {
                        error!(
                            "unexpected, unable to create histogram of 1 to {} capacity with sigfig {} err: {}",
                            self.capacity, 2, e
                        );
                    }
                }
            } else {
                self.history_filled.push_back(ChannelBlock::default());
            }

            if self.build_rate_histogram {
                // If we cannot create a histogram we act like the window is disabled and provide no data
                match Histogram::<u64>::new(2) {
                    Ok(h) => {
                        self.history_rate.push_back(ChannelBlock {
                            histogram: Some(h),
                            runner: 0,
                            sum_of_squares: 0,
                        });
                    }
                    Err(e) => {
                        error!(
                            "unexpected, unable to create histogram of 2 sigfig err: {}",
                            e
                        );
                    }
                }
            } else {
                self.history_rate.push_back(ChannelBlock::default());
            }

            if self.build_latency_histogram {
                // If we cannot create a histogram we act like the window is disabled and provide no data
                match Histogram::<u64>::new(2) {
                    Ok(h) => {
                        self.history_latency.push_back(ChannelBlock {
                            histogram: Some(h),
                            runner: 0,
                            sum_of_squares: 0,
                        });
                    }
                    Err(e) => {
                        error!(
                            "unexpected, unable to create histogram of 2 sigfig err: {}",
                            e
                        );
                    }
                }
            } else {
                self.history_latency.push_back(ChannelBlock::default());
            }
        }
    }

    /// Computes the standard deviation for rate.
    ///
    /// # Returns
    ///
    /// The computed standard deviation for rate.
    #[inline]
    // ss[related telemetry.channel-labels]
    pub(crate) fn rate_std_dev(&self) -> f32 {
        if let Some(c) = &self.current_rate {
            actor_stats::compute_std_dev(
                self.refresh_rate_in_bits + self.window_bucket_in_bits,
                1 << (self.refresh_rate_in_bits + self.window_bucket_in_bits),
                c.runner,
                c.sum_of_squares,
            )
        } else {
            info!("skipping std no current data");
            0f32
        }
    }

    /// Computes the standard deviation for filled.
    ///
    /// # Returns
    ///
    /// The computed standard deviation for filled.
    #[inline]
    // ss[related telemetry.channel-labels]
    pub(crate) fn filled_std_dev(&self) -> f32 {
        if let Some(c) = &self.current_filled {
            actor_stats::compute_std_dev(
                self.refresh_rate_in_bits + self.window_bucket_in_bits,
                1 << (self.refresh_rate_in_bits + self.window_bucket_in_bits),
                c.runner,
                c.sum_of_squares,
            )
        } else {
            0f32
        }
    }

    /// Computes the standard deviation for latency.
    ///
    /// # Returns
    ///
    /// The computed standard deviation for latency.
    #[inline]
    // ss[related telemetry.channel-labels]
    pub(crate) fn latency_std_dev(&self) -> f32 {
        if let Some(c) = &self.current_latency {
            actor_stats::compute_std_dev(
                self.refresh_rate_in_bits + self.window_bucket_in_bits,
                1 << (self.refresh_rate_in_bits + self.window_bucket_in_bits),
                c.runner,
                c.sum_of_squares,
            )
        } else {
            0f32
        }
    }

    /// Rolling-window average fill as a whole percent (0–100), matching [`Self::compute_filled_labels`] / [`channel_stats_labels::compute_labels`] integer path.
    /// Returns `None` if avg filled is disabled, the window has no `current_filled` sample yet,
    /// **or** the window sum (`runner`) is zero (idle/cold channel with no data).
    /// Returning `None` for idle channels is critical so that bundle/partner rollup logic
    /// treats them uniformly as "no data" and omits the `Avg fill:` line entirely rather than
    /// printing "0%, 0%, 0%, …" which is unhelpful noise.
    // ss[related telemetry.channel-labels]
    pub(crate) fn avg_filled_whole_percent(&self) -> Option<u8> {
        if !self.show_avg_filled {
            return None;
        }
        let current = self.current_filled.as_ref()?;
        // Idle channel with a zero-data window — treat as "no sample" so rollups skip it.
        if current.runner == 0 {
            return None;
        }
        let window_bits = self.window_bucket_in_bits + self.refresh_rate_in_bits;
        let denominator = 10u128.saturating_mul(self.capacity as u128);
        if denominator == 0 {
            return None;
        }
        let avg_numer = (1u128 * current.runner) >> window_bits;
        let pct = (avg_numer / denominator).min(100) as u8;
        Some(pct)
    }

    /// DOT label body: type lines, optional display labels, rate / filled / latency blocks.
    // ss[related telemetry.channel-labels]
    pub(crate) fn append_visual_metric_lines(
        &self,
        display_label: &mut String,
        metric_text: &mut String,
        filled_mode: FilledVisualMode,
    ) {
        self.show_type.iter().for_each(|f| {
            display_label.push_str(f);
            display_label.push('\n');
        });

        self.display_labels.as_ref().iter().for_each(|labels| {
            labels.iter().for_each(|f| {
                display_label.push_str(f);
                display_label.push(' ');
            });
            display_label.push('\n');
        });

        if let Some(ref current_rate) = self.current_rate {
            self.compute_rate_labels(display_label, metric_text, &current_rate);
        }
        if let Some(ref current_filled) = self.current_filled {
            let suppress_avg = matches!(filled_mode, FilledVisualMode::SuppressAvgOnly);
            self.compute_filled_labels_inner(
                display_label,
                metric_text,
                &current_filled,
                suppress_avg,
            );
        }
        if let Some(ref current_latency) = self.current_latency {
            self.compute_latency_labels(display_label, metric_text, &current_latency);
        }
    }

    /// Computes and updates the labels and metrics for the channel.
    ///
    /// # Arguments
    ///
    /// * `display_label` - Mutable reference to a string for storing the display label (visual graph).
    /// * `metric_text` - Mutable reference to a string for storing the metric text (Prometheus).
    /// * `from_id` - The ID of the actor sending data.
    /// * `send` - The send value.
    /// * `take` - The take value.
    ///
    /// # Returns
    ///
    /// A tuple containing the line color and line thickness.
    // ss[related telemetry.channel-labels]
    pub(crate) fn compute(
        &mut self,
        display_label: &mut String,
        metric_text: &mut String,
        from_id: Option<ActorName>,
        send: i64,
        take: i64,
    ) -> (&'static str, String) {
        display_label.clear();

        if self.capacity == 0 {
            return (DOT_GREY, "1".to_string());
        }
        assert!(
            self.capacity > 0,
            "capacity must be greater than 0 from actor {:?}, this was probably not init",
            from_id
        );

        #[cfg(debug_assertions)]
        if take > send {
            error!(
                "actor: {:?} take:{} is greater than send:{} ",
                from_id, take, send
            );
            panic!(
                "Internal error: take ({}) is greater than send ({})",
                take, send
            );
        }
        assert!(
            send >= take,
            "internal error send {} must be greater or eq than take {}",
            send,
            take
        );
        // Compute the running totals

        let inflight: u64 = (send - take) as u64;

        // Fix monotonicity: handle potential counter resets by using deltas
        let delta_consumed = if take >= self.prev_take {
            (take - self.prev_take) as u64
        } else {
            take as u64 // Counter reset, treat current take as the delta
        };
        self.total_consumed += delta_consumed as u128;

        self.accumulate_data_frame(inflight, delta_consumed);
        self.prev_take = take;
        self.last_send = send;
        self.last_take = take;
        self.last_total = inflight as i64;
        self.saturation_score = (inflight as f64 / self.capacity as f64).clamp(0.0, 1.0);

        ////////////////////////////////////////////////
        //  Build the labels
        ////////////////////////////////////////////////
        #[cfg(feature = "prometheus_metrics")]
        {
            metric_text.clear();

            metric_text.push_str("inflight{");
            metric_text.push_str(&self.prometheus_labels);
            metric_text.push_str("} ");
            metric_text.push_str(itoa::Buffer::new().format(inflight));
            metric_text.push('\n');

            metric_text.push_str("send_total{");
            metric_text.push_str(&self.prometheus_labels);
            metric_text.push_str("} ");
            metric_text.push_str(itoa::Buffer::new().format(send));
            metric_text.push('\n');

            metric_text.push_str("take_total{");
            metric_text.push_str(&self.prometheus_labels);
            metric_text.push_str("} ");
            metric_text.push_str(itoa::Buffer::new().format(take));
            metric_text.push('\n');
        }

        let line_thick = "1".to_string();

        // CRITICAL FIX: Previous code used 'dummy_label' here which discarded the visual metrics.
        // The display_label must receive the rate/filled/latency text so it appears on the DOT graph edge.
        // Prometheus metrics are written to metric_text separately within these functions.
        self.append_visual_metric_lines(display_label, metric_text, FilledVisualMode::Full);

        // NOTE: Capacity is now moved to the tooltip in dot.rs.

        // Set the default color based on activity (saturation)
        let mut line_color = if self.saturation_score > 0.8 {
            DOT_RED
        } else if self.saturation_score > 0.4 {
            DOT_ORANGE
        } else if self.saturation_score > 0.1 {
            DOT_YELLOW
        } else {
            DOT_GREY
        };

        // Triggers can override the base activity color
        if self.trigger_alert_level(&AlertColor::Yellow) {
            line_color = DOT_YELLOW;
        };
        if self.trigger_alert_level(&AlertColor::Orange) {
            line_color = DOT_ORANGE;
        };
        if self.trigger_alert_level(&AlertColor::Red) {
            line_color = DOT_RED;
        };

        (line_color, line_thick)
    }
}
