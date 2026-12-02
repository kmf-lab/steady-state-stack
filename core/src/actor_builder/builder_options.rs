//! Part of `core/src/actor_builder/builder.rs`: the with_* option setters of ActorBuilder (names, cores, telemetry, triggers).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related actor.regeneration-survives]
impl ActorBuilder {
    /// Declare RX/TX channel ids for packing locality (must match `into_spotlight`).
    ///
    /// Required for Kruskal packing; optional for even-split. Does not establish rings.
    /// Prefer [`Self::with_pack_ports_from`] when you hold lazy channel handles.
    // ss[impl graph.pack.incidence-before-start+2]
    pub fn with_pack_ports(
        mut self,
        rx_channel_ids: Vec<usize>,
        tx_channel_ids: Vec<usize>,
    ) -> Self {
        self.pending_pack_ports = Some(crate::graph_liveliness::PackPorts {
            rx_channel_ids,
            tx_channel_ids,
        });
        self
    }

    /// Record pack ports from lazy channel handles without establishing rings.
    // ss[impl graph.pack.incidence-before-start+2]
    pub fn with_pack_ports_from<R, T>(
        self,
        rx: &[&crate::LazySteadyRx<R>],
        tx: &[&crate::LazySteadyTx<T>],
    ) -> Self {
        self.with_pack_ports(
            rx.iter().map(|r| r.pack_channel_id()).collect(),
            tx.iter().map(|t| t.pack_channel_id()).collect(),
        )
    }

    /// Sets the compute refresh window floor and bucket size for telemetry, adjusting the resolution of performance metrics.
    ///
    /// This method fine-tunes telemetry data collection by specifying the minimum refresh rate and window size for
    /// metrics aggregation.
    ///
    /// **Effective window vs. wall clock:** `compute_refresh_window_frames` rounds bucket
    /// counts up to powers of two. The displayed “Window” span is approximately
    /// `telemetry_frame_ms × 2^(refresh_bits + window_bits)`, so a `(1s, 10s)` floor with a ~100ms collector frame
    /// often yields **~12.8s** of samples, not exactly 10s. Use a shorter `window` argument if you need **Avg mCPU**
    /// to converge faster; defaults come from [`ActorBuilder::new`] (`1s` / `10s`).
    ///
    /// # Arguments
    ///
    /// * `refresh` - THE minimum refresh rate as a `Duration`.
    /// * `window` - THE size of the window as a `Duration`.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the updated compute refresh window configuration.
    // ss[related actor.regeneration-survives]
    pub fn with_compute_refresh_window_floor(&self, refresh: Duration, window: Duration) -> Self {
        let mut result = self.clone();
        let (refresh_in_bits, window_in_bits) = ActorBuilder::internal_compute_refresh_window(
            self.frame_rate_ms as u128,
            refresh,
            window,
        );
        result.refresh_rate_in_bits = refresh_in_bits;
        result.window_bucket_in_bits = window_in_bits;
        result
    }

    /// Configures the actor to exclude specific CPU cores from being assigned to it.
    ///
    /// This is useful for avoiding cores reserved for other tasks or balancing system load.
    ///
    /// # Arguments
    ///
    /// * `cores` - A vector of core indices to exclude.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the specified core exclusions.
    // ss[related actor.regeneration-survives]
    pub fn with_core_exclusion(&self, cores: Vec<usize>) -> Self {
        let mut result = self.clone();
        result.excluded_cores = cores;
        result
    }

    /// Configures the actor to use a core balancer for dynamic core allocation.
    ///
    /// THE core balancer distributes actors across available cores to optimize resource usage.
    ///
    /// # Arguments
    ///
    /// * `balancer` - An instance of `CoreBalancer` for core allocation.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the specified core balancer.
    // ss[related actor.regeneration-survives]
    pub fn with_core_balancing(&self, balancer: CoreBalancer) -> Self {
        let mut result = self.clone();
        result.core_balancer = Some(balancer);
        result
    }

    /// Assigns the actor to a specific CPU core explicitly, overriding any balancing or default assignment.
    ///
    /// # Arguments
    ///
    /// * `one_offset_core` - THE one-based index of the core to assign the actor to.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the explicit core assignment.
    // ss[related actor.regeneration-survives]
    pub fn with_explicit_core(&self, one_offset_core: u16) -> Self {
        let mut result = self.clone();
        assert!(
            one_offset_core > 0,
            "Core index must be greater than zero and match your OS task manager."
        );
        let zero_offset_core = one_offset_core - 1;
        result.explicit_core = Some(zero_offset_core.into());
        result
    }

    /// Disables telemetry metric collection for the actor, useful for performance-critical scenarios.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with telemetry disabled.
    // ss[related actor.regeneration-survives]
    pub fn with_no_refresh_window(&self) -> Self {
        let mut result = self.clone();
        result.refresh_rate_in_bits = 0;
        result.window_bucket_in_bits = 0;
        result
    }

    /// Computes the refresh rate and window bucket size in bits based on frame rate and durations.
    ///
    /// Delegates to `compute_refresh_window_frames`: one sample per
    /// telemetry frame (same cadence as channel edge rollups).
    ///
    /// # Arguments
    ///
    /// * `frame_rate_ms` - THE frame rate in milliseconds.
    /// * `refresh` - THE desired refresh duration.
    /// * `window` - THE desired window duration.
    ///
    /// # Returns
    ///
    /// A tuple of `(refresh_in_bits, window_in_bits)` representing the computed values.
    // ss[related actor.regeneration-survives]
    pub(crate) fn internal_compute_refresh_window(
        frame_rate_ms: u128,
        refresh: Duration,
        window: Duration,
    ) -> (u8, u8) {
        compute_refresh_window_frames(frame_rate_ms, refresh, window)
    }

    /// Configures the actor to monitor a specific CPU usage percentile for performance analysis.
    ///
    /// # Arguments
    ///
    /// * `config` - THE `Percentile` to monitor for CPU usage.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the specified CPU usage percentile.
    // ss[related actor.regeneration-survives]
    pub fn with_mcpu_percentile(&self, config: Percentile) -> Self {
        let mut result = self.clone();
        result.percentiles_mcpu.push(config);
        result
    }

    /// Sets the actor's name with a suffix for telemetry identification.
    ///
    /// # Arguments
    ///
    /// * `name` - THE base name of the actor.
    /// * `suffix` - A numeric suffix for uniqueness.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the specified name and suffix.
    // ss[related actor.regeneration-survives]
    pub fn with_name_and_suffix(&self, name: &'static str, suffix: usize) -> Self {
        let mut result = self.clone();
        result.actor_name = ActorName::new(name, Some(suffix));
        result
    }

    /// Sets the actor's name for telemetry identification.
    ///
    /// # Arguments
    ///
    /// * `name` - THE name of the actor.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the specified name.
    // ss[related actor.regeneration-survives]
    pub fn with_name(&self, name: &'static str) -> Self {
        let mut result = self.clone();
        result.actor_name = ActorName::new(name, None);
        result
    }

    /// Configures whether the actor should never be simulated, ensuring real execution.
    ///
    /// # Arguments
    ///
    /// * `never_simulate` - Flag to prevent simulation.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the simulation setting.
    // ss[related actor.regeneration-survives]
    pub fn never_simulate(&self, never_simulate: bool) -> Self {
        let mut result = self.clone();
        result.never_simulate = never_simulate;
        result
    }

    /// Configures the actor to monitor a specific workload percentile for performance analysis.
    ///
    /// # Arguments
    ///
    /// * `config` - THE `Percentile` to monitor for workload.
    ///
    /// # Returns
    ///
    /// a new `ActorBuilder` instance with the specified workload percentile.
    // ss[related actor.regeneration-survives]
    pub fn with_load_percentile(&self, config: Percentile) -> Self {
        let mut result = self.clone();
        result.percentiles_load.push(config);
        result
    }

    /// Enables average CPU usage monitoring for the actor.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with average CPU monitoring enabled.
    // ss[related actor.regeneration-survives]
    pub fn with_mcpu_avg(&self) -> Self {
        let mut result = self.clone();
        result.avg_mcpu = true;
        result
    }

    /// Enables average graph-load (hotspot) monitoring for the actor.
    ///
    /// **Avg load %** is this actor's share of summed graph mCPU (`100 × this_mcpu / Σ all_mcpu`),
    /// not local CPU utilization (see [`Self::with_mcpu_avg`]).
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with average graph-load monitoring enabled.
    // ss[related actor.regeneration-survives]
    pub fn with_load_avg(&self) -> Self {
        let mut result = self.clone();
        result.avg_load = true;
        result
    }

    /// Sets a CPU usage trigger that raises an alert when exceeded.
    ///
    /// # Arguments
    ///
    /// * `bound` - THE trigger condition based on CPU usage.
    /// * `color` - THE `AlertColor` for the alert.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the CPU trigger.
    // ss[related actor.regeneration-survives]
    pub fn with_mcpu_trigger(&self, bound: Trigger<MCPU>, color: AlertColor) -> Self {
        let mut result = self.clone();
        result.trigger_mcpu.push((bound, color));
        result
    }

    /// Sets a workload trigger that raises an alert when exceeded.
    ///
    /// # Arguments
    ///
    /// * `bound` - THE trigger condition based on workload.
    /// * `color` - THE `AlertColor` for the alert.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the workload trigger.
    // ss[related actor.regeneration-survives]
    pub fn with_load_trigger(&self, bound: Trigger<Work>, color: AlertColor) -> Self {
        let mut result = self.clone();
        result.trigger_load.push((bound, color));
        result
    }

    /// Configures the actor with remote communication details for distributed systems.
    ///
    /// # Arguments
    ///
    /// * `ip_vec` - Vector of IP addresses.
    /// * `match_on` - String to match for communication.
    /// * `is_input` - Flag indicating input or output direction.
    /// * `tech` - Technology identifier for communication.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with remote details.
    // ss[related actor.regeneration-survives]
    pub(crate) fn with_remote_details(
        &self,
        ip_vec: Vec<String>,
        match_on: String,
        is_input: bool,
        tech: &'static str,
    ) -> Self {
        let mut result = self.clone();
        result.remote_details = Some(RemoteDetails {
            ips: ip_vec.join(","),
            match_on,
            tech,
            direction: if is_input { "in" } else { "out" },
        });
        result
    }

    /// Enables thread information in telemetry data.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with thread info enabled.
    // ss[related actor.regeneration-survives]
    pub fn with_thread_info(&self) -> Self {
        let mut result = self.clone();
        result.show_thread_info = true;
        result
    }

    /// Sets the stack size for the actor.
    ///
    /// # Arguments
    ///
    /// * `bytes_count` - THE desired stack size in bytes.
    ///
    /// # Returns
    ///
    /// A new `ActorBuilder` instance with the updated stack size.
    // ss[related actor.regeneration-survives]
    pub fn with_stack_size(&self, bytes_count: usize) -> Self {
        let mut result = self.clone();
        result.stack_size = Some(bytes_count);
        result
    }
}
