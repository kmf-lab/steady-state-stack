//! Part of `core/src/steady_tx.rs`: capacity queries, waits, full-warning and telemetry helpers of `Tx<T>`.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related channel.backpressure-never-drop]
impl<T> Tx<T> {
    /// Retrieves the total capacity of the channel's message buffer.
    ///
    /// This method returns the maximum number of messages the channel can hold at any given time, aiding in buffer size configuration and performance optimization.
    ///
    /// # Returns
    /// A `usize` representing the total capacity of the channel.
    // ss[related channel.backpressure-never-drop]
    pub fn capacity(&self) -> usize {
        self.shared_capacity()
    }

    /// Returns the byte width of one slot in this channel's ring buffer.
    ///
    /// Recorded once at channel build time as `size_of::<T>()` and constant for the
    /// channel's lifetime. Pair with [`Self::capacity`] to compute the reserved buffer
    /// footprint via [`Self::memory_bytes`].
    ///
    /// To show this footprint in the DOT telemetry graph, enable
    /// [`ChannelBuilder::with_memory_usage`](crate::channel_builder::ChannelBuilder::with_memory_usage)
    /// when building the channel.
    ///
    /// # Returns
    /// Bytes per message slot.
    // ss[impl channel.memory-usage-telemetry]
    pub fn width(&self) -> usize {
        self.channel_meta_data.meta_data.type_byte_count
    }

    /// Returns the **reserved** ring-buffer memory for this channel (not live occupancy).
    ///
    /// Computed as `capacity() × width()` — the maximum bytes reserved for queued
    /// messages when the channel is established. This excludes ring-buffer bookkeeping,
    /// telemetry structures, and heap payloads behind pointer-sized types (e.g.
    /// `Box<[u8]>`).
    ///
    /// For DOT display, use [`ChannelBuilder::with_memory_usage`](crate::channel_builder::ChannelBuilder::with_memory_usage).
    /// For heap beyond the ring, see [`Self::dynamic_memory_bytes`].
    ///
    /// # Returns
    /// Reserved buffer footprint in bytes.
    // ss[impl channel.memory-usage-telemetry]
    pub fn memory_bytes(&self) -> usize {
        crate::monitor::channel_ring_memory_footprint(&self.channel_meta_data.meta_data)
    }

    /// Returns the estimated max heap beyond the ring when every slot holds a full payload.
    ///
    /// Zero when no [`ChannelBuilder::with_dynamic_payload_estimate`](crate::channel_builder::ChannelBuilder::with_dynamic_payload_estimate) was set.
    // ss[impl channel.dynamic-payload-estimate]
    pub fn dynamic_memory_bytes(&self) -> usize {
        crate::monitor::channel_dynamic_memory_footprint(&self.channel_meta_data.meta_data)
    }

    /// Logs a warning when the channel reaches full capacity, with rate-limiting applied.
    ///
    /// This internal method issues a warning when the channel cannot accept additional messages, but only if sufficient time has passed since the last warning to avoid overwhelming the log. It includes details such as the actor's identity and message type for context.
    ///
    /// # Parameters
    /// - `ident`: The identity of the actor associated with this channel, providing context for the warning.
    // ss[related channel.backpressure-never-drop]
    pub(crate) fn report_tx_full_warning(&mut self, ident: ActorIdentity) {
        if self.last_error_send.elapsed().as_secs()
            > steady_config::MAX_TELEMETRY_ERROR_RATE_SECONDS as u64
        {
            let type_name = type_name::<T>().split("::").last();
            warn!(
                "{:?} tx full channel #{} {:?} cap:{:?} type:{:?} ",
                ident,
                self.channel_meta_data.meta_data.id,
                self.channel_meta_data.meta_data.labels,
                self.tx.capacity(),
                type_name
            );
            self.last_error_send = Instant::now();
        }
    }

    /// Determines whether the channel is currently at full capacity.
    ///
    /// This method checks if the channel has reached its maximum message limit, which is useful for implementing backpressure or deciding when to pause sending operations.
    ///
    /// # Returns
    /// A `bool` returning `true` if the channel is full, `false` otherwise.
    // ss[related channel.backpressure-never-drop]
    pub fn find_is_full(&self) -> bool {
        self.shared_is_full()
    }

    /// Determines whether the channel currently contains no messages.
    ///
    /// This method is helpful for monitoring the channel's state or ensuring it is empty before performing specific actions, such as shutdown.
    ///
    /// # Returns
    /// A `bool` returning `true` if the channel is empty, `false` otherwise.
    // ss[related channel.backpressure-never-drop]
    pub fn find_is_empty(&self) -> bool {
        self.shared_is_empty()
    }

    /// Calculates the number of available slots remaining in the channel.
    ///
    /// This method provides the count of messages that can still be sent before the channel becomes full, supporting dynamic flow control or backpressure strategies.
    ///
    /// # Returns
    /// A `usize` representing the number of vacant units in the channel.
    // ss[related channel.backpressure-never-drop]
    pub fn vacant_units(&self) -> usize {
        self.shared_vacant_units()
    }

    /// Asynchronously waits until the channel has at least the specified number of vacant units.
    ///
    /// This method suspends execution until the channel has enough free space to accommodate the requested number of messages, making it suitable for regulating message flow in asynchronous contexts.
    ///
    /// # Parameters
    /// - `count`: The number of vacant units to wait for.
    ///
    /// # Returns
    /// A `bool` returning `true` if the required vacant units are available, `false` if the wait is interrupted by a shutdown signal.
    // ss[related channel.backpressure-never-drop]
    pub async fn wait_vacant_units(&mut self, count: usize) -> bool {
        self.shared_wait_shutdown_or_vacant_units(count).await
    }

    /// Asynchronously waits until the channel contains no messages.
    ///
    /// This method is ideal for scenarios requiring confirmation that all messages have been processed, such as prior to system shutdown or a state transition.
    ///
    /// # Returns
    /// A `bool` returning `true` if the channel becomes empty, `false` if the wait is interrupted by a shutdown signal.
    // ss[related channel.backpressure-never-drop]
    pub async fn wait_empty(&mut self) -> bool {
        self.shared_wait_empty().await
    }

    /// Sends a slice of messages to the channel until it reaches full capacity.
    ///
    /// This internal method attempts to transmit as many messages as possible from the provided slice, stopping when the channel can no longer accept additional messages. It requires the message type to implement the `Copy` trait.
    ///
    /// # Parameters
    /// - `slice`: A slice of messages to be sent through the channel.
    ///
    /// # Returns
    /// A `usize` indicating the number of messages successfully sent.
    // ss[related channel.backpressure-never-drop]
    pub(crate) fn shared_send_slice_until_full(&mut self, slice: &[T]) -> usize
    where
        T: Copy,
    {
        debug_assert!(
            self.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        self.tx.push_slice(slice)
    }

    /// Records telemetry data for a transmission operation.
    ///
    /// CRITICAL FIX: This method ensures that the local_monitor_index is resolved
    /// before attempting to record telemetry. Previously, if the index was MONITOR_UNKNOWN,
    /// the call to process_event would attempt resolution, but if it failed or if the
    /// index was already MONITOR_NOT, counts would be silently dropped. This fix ensures
    /// we explicitly resolve the index and validate it before recording.
    ///
    /// # Parameters
    /// - `done`: The transmission operation result containing the count of items sent.
    /// - `tel`: The telemetry send structure to record the event in.
    // ss[related channel.backpressure-never-drop]
    #[allow(dead_code)] // used by Rx path; Tx keeps symmetric API for future monitor wiring
    // ss[related philosophy.structural-hierarchy]
    pub(crate) fn telemetry_inc<const LEN: usize>(
        &mut self,
        done: TxDone,
        tel: &mut SteadyTelemetrySend<LEN>,
    ) {
        // CRITICAL FIX: Resolve lazy index if not yet established
        if self.local_monitor_index == MONITOR_UNKNOWN {
            self.local_monitor_index =
                crate::monitor::find_my_index(tel, self.channel_meta_data.meta_data.id);
        }

        // Only record if we have a valid index
        if self.local_monitor_index < MONITOR_NOT {
            self.local_monitor_index = tel.process_event(
                self.local_monitor_index,
                self.channel_meta_data.meta_data.id,
                *done as isize,
            );
        } else {
            // Log error once to avoid spam, but indicate counts are being dropped
            error!(
                "Telemetry TX channel {} has invalid index {} (MONITOR_UNKNOWN or MONITOR_NOT). Count {} lost.",
                self.channel_meta_data.meta_data.id, self.local_monitor_index, *done
            );
        }
    }
}
