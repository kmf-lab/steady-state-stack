//! Part of `core/src/channel_builder.rs`: the with_* option setters of ChannelBuilder (capacity, labels, triggers, refresh window).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related channel.lazy.defer-allocation]
impl ChannelBuilder {
    /**
     * Configures the refresh rate and window size for telemetry data collection.
     *
     * Adjusts how frequently telemetry data is refreshed and the size of the aggregation window,
     * optimizing for performance and accuracy based on the provided durations.
     *
     * # IMPORTANT: Channel rollups are per-frame (server already quantizes telemetry into frames).
     * This method sizes the refresh/window in *frames*.
     *
     * # Arguments
     *
     * - `refresh`: Desired minimum refresh rate as a `Duration`.
     * - `window`: Desired aggregation window size as a `Duration`.
     *
     * # Returns
     *
     * a new `ChannelBuilder` instance with updated telemetry settings.
     */
    // ss[related channel.lazy.defer-allocation]
    pub fn with_compute_refresh_window_floor(&self, refresh: Duration, window: Duration) -> Self {
        let mut result = self.clone();
        let (refresh_in_bits, window_in_bits) =
            compute_refresh_window_frames(self.frame_rate_ms as u128, refresh, window);
        result.refresh_rate_in_bits = refresh_in_bits;
        result.window_bucket_in_bits = window_in_bits;
        result
    }

    /**
     * Disables telemetry metric collection for the channel.
     *
     * Sets the refresh rate and window size to zero, eliminating telemetry overhead for performance-critical scenarios.
     *
     * # Returns
     *
     * a new `ChannelBuilder` instance with telemetry disabled.
     */
    // ss[related channel.lazy.defer-allocation]
    pub fn with_no_refresh_window(&self) -> Self {
        let mut result = self.clone();
        result.refresh_rate_in_bits = 0;
        result.window_bucket_in_bits = 0;
        result
    }

    /**
     * Disables the display of total counts in telemetry outputs.
     *
     * By default, totals are shown; this method hides them if not needed.
     *
     * # Returns
     *
     * a new `ChannelBuilder` instance with total counts display disabled.
     */
    // ss[related channel.lazy.defer-allocation]
    pub fn with_no_totals(&self) -> Self {
        let mut result = self.clone();
        result.show_total = false;
        result
    }

    /**
     * Enables reserved buffer memory display in telemetry and the DOT graph.
     *
     * When enabled, DOT shows **ring** (`capacity × size_of::<T>()`) and optional **dyn**
     * (estimated heap beyond the ring via [`with_dynamic_payload_estimate`](Self::with_dynamic_payload_estimate)).
     * Exposed programmatically via [`Tx::memory_bytes`](crate::steady_tx::Tx::memory_bytes) and
     * [`Tx::dynamic_memory_bytes`](crate::steady_tx::Tx::dynamic_memory_bytes) after locking.
     *
     * **DOT graph display:**
     * - Single channel — edge label gains a `Memory: …B` line.
     * - Partnered channels (`with_partner`) — merged edge header shows the **combined**
     *   footprint of all lanes (e.g. `stream [0] (1KB)`); per-lane footprints appear in
     *   the tooltip.
     * - Bundles — bundle header shows the **summed** footprint of every edge in the bundle;
     *   the same total appears in the bundle tooltip.
     *
     * **Caveat:** footprint is the reserved ring-buffer maximum. It does not include
     * bookkeeping overhead, telemetry structures, or heap payloads behind pointer-sized
     * types (e.g. `Box<[u8]>`).
     *
     * # Returns
     *
     * A new `ChannelBuilder` instance with memory usage display enabled.
     */
    // ss[impl channel.memory-usage-telemetry]
    pub fn with_memory_usage(&self) -> Self {
        let mut result = self.clone();
        result.show_memory = true;
        result
    }

    /// Per-slot estimate of heap/referenced payload beyond the ring (`capacity × per_slot` dyn ceiling).
    ///
    /// # WARNING
    ///
    /// `bytes_per_slot` is **extra** heap per message at full occupancy, not ring slot size.
    /// Do not pass `capacity × per_slot` — capacity is applied again for the dyn total.
    /// Ring memory always remains `capacity × size_of::<T>()`.
    // ss[impl channel.dynamic-payload-estimate]
    pub fn with_dynamic_payload_estimate(&self, bytes_per_slot: usize) -> Self {
        if self.show_memory
            && dynamic_payload_estimate_looks_capacity_scaled(self.capacity, bytes_per_slot)
        {
            warn!(
                "with_dynamic_payload_estimate({bytes_per_slot}) looks capacity-scaled for capacity {} \
                 — pass per-slot heap bytes, not ring total",
                self.capacity
            );
        }
        let mut result = self.clone();
        result.dynamic_per_slot_estimate = Some(bytes_per_slot);
        result
    }

    /**
     * Sets the maximum capacity of the channel.
     *
     * Specifies how many messages the channel can hold before blocking or dropping, depending on configuration.
     *
     * # Arguments
     *
     * - `capacity`: Maximum number of messages the channel can hold.
     *
     * # Returns
     *
     * a new `ChannelBuilder` instance with the specified capacity.
     */
    // ss[related channel.lazy.defer-allocation]
    pub fn with_capacity(&self, capacity: usize) -> Self {
        let mut result = self.clone();
        result.capacity = capacity;
        result
    }

    /**
     * Enables display of the channel’s data type in telemetry outputs.
     *
     * Useful for debugging and understanding data flow in monitoring outputs.
     *
     * # Returns
     *
     * a new `ChannelBuilder` instance with type display enabled.
     */
    // ss[related channel.lazy.defer-allocation]
    pub fn with_type(&self) -> Self {
        let mut result = self.clone();
        result.show_type = true;
        result
    }

    /**
     * Enables line expansion in telemetry visualization with a specified scale factor.
     *
     * Enhances visualization of data trends; scale determines expansion or contraction.
     *
     * # Arguments
     *
     * - `scale`: Scale factor (e.g., 1.0 for default, >1.0 for expansion, <1.0 for contraction).
     *
     * # Returns
     *
     * a new `ChannelBuilder` instance with line expansion configured.
     */
    // ss[related channel.lazy.defer-allocation]
    pub fn with_line_expansion(&self, scale: f32) -> Self {
        let mut result = self.clone();
        result.line_expansion = scale;
        result
    }

    /**
     * Sets a partner name for the channel to facilitate pairing based on shared tasks.
     *
     * # Arguments
     * - `partner`: A static string literal identifying the partner or task.
     */
    // ss[related channel.lazy.defer-allocation]
    pub fn with_partner(&self, partner: &'static str) -> Self {
        let mut result = self.clone();
        result.partner = Some(partner);
        result
    }
}
