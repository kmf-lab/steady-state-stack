//! Part of `core/src/actor_stats.rs`: per-frame accumulation, alert triggers and standard deviations for one actor.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related telemetry.prometheus-metrics]
impl ActorStatsComputer {
    /// Accumulates a new data frame for CPU and workload utilization.
    ///
    /// This method updates the running totals and histograms for the current bucket. When the bucket
    /// is full, it is moved to the history, and a new bucket is started.
    ///
    /// # Arguments
    ///
    /// * `mcpu` - The CPU utilization value for the current frame.
    /// * `work` - The workload utilization value for the current frame.
    // ss[related telemetry.prometheus-metrics]
    pub(crate) fn accumulate_data_frame(&mut self, mcpu: u16, work: u16) {
        assert!(mcpu <= 1024, "mcpu out of range {}", mcpu);
        // trace!("accumulating data frame on mCPU {}",mcpu);

        self.history_mcpu.iter_mut().for_each(|f| {
            if let Some(h) = &mut f.histogram {
                if let Err(e) = h.record(mcpu as u64) {
                    error!("unexpected, unable to record inflight {} err: {}", mcpu, e);
                }
            }
            f.runner = f.runner.saturating_add(mcpu as u128);
            f.sum_of_squares = f.sum_of_squares.saturating_add((mcpu as u128).pow(2));
        });

        self.history_work.iter_mut().for_each(|f| {
            if let Some(h) = &mut f.histogram {
                if let Err(e) = h.record(work as u64) {
                    error!("unexpected, unable to record inflight {} err: {}", work, e);
                }
            }
            f.runner = f.runner.saturating_add(work as u128);
            f.sum_of_squares = f.sum_of_squares.saturating_add((work as u128).pow(2));
        });

        self.bucket_frames_count += 1;
        if self.bucket_frames_count >= (1 << self.refresh_rate_in_bits) {
            self.bucket_frames_count = 0;

            if self.history_mcpu.len() >= (1 << self.window_bucket_in_bits) {
                self.current_mcpu = self.history_mcpu.pop_front();
            }
            if self.history_work.len() >= (1 << self.window_bucket_in_bits) {
                self.current_work = self.history_work.pop_front();
            }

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
                        error!(
                            "unexpected, unable to create histogram of 1 to {} capacity with sigfig {} err: {}",
                            mcpu_top, 2, e
                        );
                    }
                }
            } else {
                self.history_mcpu.push_back(ChannelBlock::default());
            }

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
                        error!(
                            "unexpected, unable to create histogram of 1 to {} capacity with sigfig {} err: {}",
                            work_top, 2, e
                        );
                    }
                }
            } else {
                self.history_work.push_back(ChannelBlock::default());
            }
        }
    }

    /// Checks if any triggers for a specific alert level have been activated.
    ///
    /// This method evaluates all triggers associated with the given alert color and returns `true`
    /// if any of them are currently active based on the accumulated statistics.
    ///
    /// # Arguments
    ///
    /// * `c1` - The alert color to check for.
    ///
    /// # Returns
    ///
    /// `true` if any trigger for the specified alert level is active, otherwise `false`.
    // ss[related telemetry.prometheus-metrics]
    pub(crate) fn trigger_alert_level(&mut self, c1: &AlertColor) -> bool {
        //TODO: create vec for each color to avoid the filter here.

        (self
            .mcpu_trigger
            .iter()
            .filter(|f| f.1.eq(c1))
            .any(|f| self.triggered_mcpu(&f.0)))
            || (self
                .work_trigger
                .iter()
                .filter(|f| f.1.eq(c1))
                .any(|f| self.triggered_work(&f.0)))
    }

    /// Determines if a specific CPU utilization trigger condition is met.
    ///
    /// This method evaluates the given trigger rule against the current CPU utilization statistics.
    ///
    /// # Arguments
    ///
    /// * `rule` - The trigger rule to evaluate.
    ///
    /// # Returns
    ///
    /// `true` if the trigger condition is satisfied, otherwise `false`.
    // ss[related telemetry.prometheus-metrics]
    pub(crate) fn triggered_mcpu(&self, rule: &Trigger<MCPU>) -> bool {
        match rule {
            Trigger::AvgBelow(mcpu) => {
                //println!("check below: {:?} {:?}", mcpu, self.current_mcpu);
                let run_divisor = 1 << (self.window_bucket_in_bits + self.refresh_rate_in_bits);
                avg_rational(run_divisor, 1, &self.current_mcpu, (mcpu.mcpu() as u64, 1)).is_lt()
            }
            Trigger::AvgAbove(mcpu) => {
                // println!("check above: {:?} {:?}", mcpu, self.current_mcpu);
                let run_divisor = 1 << (self.window_bucket_in_bits + self.refresh_rate_in_bits);
                avg_rational(run_divisor, 1, &self.current_mcpu, (mcpu.mcpu() as u64, 1)).is_gt()
            }
            Trigger::StdDevsBelow(std_devs, mcpu) => {
                let window_bits = self.window_bucket_in_bits + self.refresh_rate_in_bits;
                stddev_rational(
                    self.mcpu_std_dev(),
                    window_bits,
                    std_devs,
                    &self.current_mcpu,
                    (mcpu.mcpu() as u64, 1),
                )
                .is_lt()
            }
            Trigger::StdDevsAbove(std_devs, mcpu) => {
                let window_bits = self.window_bucket_in_bits + self.refresh_rate_in_bits;
                stddev_rational(
                    self.mcpu_std_dev(),
                    window_bits,
                    std_devs,
                    &self.current_mcpu,
                    (mcpu.mcpu() as u64, 1),
                )
                .is_gt()
            }
            Trigger::PercentileAbove(percentile, mcpu) => {
                percentile_rational(percentile, &self.current_mcpu, (mcpu.mcpu() as u64, 1)).is_gt()
            }
            Trigger::PercentileBelow(percentile, mcpu) => {
                percentile_rational(percentile, &self.current_mcpu, (mcpu.mcpu() as u64, 1)).is_lt()
            }
        }
    }

    /// Determines if a specific workload utilization trigger condition is met.
    ///
    /// This method evaluates the given trigger rule against the current workload utilization statistics.
    ///
    /// # Arguments
    ///
    /// * `rule` - The trigger rule to evaluate.
    ///
    /// # Returns
    ///
    /// `true` if the trigger condition is satisfied, otherwise `false`.
    // ss[related telemetry.prometheus-metrics]
    pub(super) fn triggered_work(&self, rule: &Trigger<Work>) -> bool {
        match rule {
            Trigger::AvgBelow(work) => {
                // println!("check below: {:?} {:?}", work, self.current_mcpu);
                let run_divisor = 1 << (self.window_bucket_in_bits + self.refresh_rate_in_bits);
                avg_rational(run_divisor, 100, &self.current_work, work.rational()).is_lt()
            }
            Trigger::AvgAbove(work) => {
                // println!("check below: {:?} {:?}", work, self.current_mcpu);
                let run_divisor = 1 << (self.window_bucket_in_bits + self.refresh_rate_in_bits);
                avg_rational(run_divisor, 100, &self.current_work, work.rational()).is_gt()
            }
            Trigger::StdDevsBelow(std_devs, work) => {
                let window_bits = self.window_bucket_in_bits + self.refresh_rate_in_bits;
                stddev_rational(
                    self.work_std_dev(),
                    window_bits,
                    std_devs,
                    &self.current_work,
                    work.rational(),
                )
                .is_lt()
            }
            Trigger::StdDevsAbove(std_devs, work) => {
                let window_bits = self.window_bucket_in_bits + self.refresh_rate_in_bits;
                stddev_rational(
                    self.work_std_dev(),
                    window_bits,
                    std_devs,
                    &self.current_work,
                    work.rational(),
                )
                .is_gt()
            }
            Trigger::PercentileAbove(percentile, work) => {
                percentile_rational(percentile, &self.current_work, work.rational()).is_gt()
            }
            Trigger::PercentileBelow(percentile, work) => {
                percentile_rational(percentile, &self.current_work, work.rational()).is_lt()
            }
        }
    }

    /// Computes the standard deviation of CPU utilization based on the current data.
    ///
    /// This method calculates the standard deviation using the accumulated sum of squares and runner values.
    ///
    /// # Returns
    ///
    /// The standard deviation as a float, or 0.0 if no data is available.
    #[inline]
    // ss[related telemetry.prometheus-metrics]
    pub(crate) fn mcpu_std_dev(&self) -> f32 {
        if let Some(c) = &self.current_mcpu {
            compute_std_dev(
                self.refresh_rate_in_bits + self.window_bucket_in_bits,
                1 << (self.refresh_rate_in_bits + self.window_bucket_in_bits),
                c.runner,
                c.sum_of_squares,
            )
        } else {
            trace!("skipping std no current data");
            0f32
        }
    }

    /// Computes the standard deviation of workload utilization based on the current data.
    ///
    /// This method calculates the standard deviation using the accumulated sum of squares and runner values.
    ///
    /// # Returns
    ///
    /// The standard deviation as a float, or 0.0 if no data is available.
    #[inline]
    // ss[related telemetry.prometheus-metrics]
    pub(crate) fn work_std_dev(&self) -> f32 {
        if let Some(c) = &self.current_work {
            compute_std_dev(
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
}
