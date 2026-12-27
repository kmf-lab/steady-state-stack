//! Part of `core/src/steady_rx.rs`: take, peek, wait and shutdown helpers of `Rx<T>`.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related philosophy.zero-copy-discipline]
impl<T> Rx<T> {
    /// Returns the unique identifier of the channel.
    ///
    /// Each channel has a unique ID, which is useful for logging, debugging, or associating telemetry
    /// data with specific channels.
    ///
    /// # Returns
    /// The channel's unique ID as a `usize`.
    // ss[related philosophy.zero-copy-discipline]
    pub fn id(&self) -> usize {
        self.channel_meta_data.meta_data.id
    }

    /// Checks if the transmitter instance has changed since the last check.
    ///
    /// This method detects if the transmitter has been updated or replaced, which might indicate a
    /// configuration change or restart. It updates the last checked instance if a change is detected.
    ///
    /// # Returns
    /// `true` if the transmitter instance has changed, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    pub fn tx_instance_changed(&mut self) -> bool {
        let id = self.tx_version.load(Ordering::SeqCst);
        if id == self.last_checked_tx_instance {
            false
        } else {
            self.last_checked_tx_instance = id;
            true
        }
    }

    /// Resets the last checked transmitter instance to the current instance.
    ///
    /// This method updates the receiver's internal state to reflect the current transmitter instance,
    /// typically called after handling a detected change.
    // ss[related philosophy.zero-copy-discipline]
    pub fn tx_instance_reset(&mut self) {
        let id = self.tx_version.load(Ordering::SeqCst);
        self.last_checked_tx_instance = id;
    }

    /// Checks if the channel is both closed and empty.
    ///
    /// This method verifies if the channel is closed (no more messages will be sent) and has no remaining
    /// messages to process. It is essential for shutdown procedures to ensure all data is handled before termination.
    ///
    /// # Returns
    /// `true` if the channel is closed and empty, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    pub fn is_closed_and_empty(&mut self) -> bool {
        if self.is_closed.is_terminated() {
            self.shared_is_empty()
        } else if self.shared_is_empty() {
            let waker = task::noop_waker();
            let mut context = task::Context::from_waker(&waker);
            // The sender pushes all data before it closes. Check empty again after the
            // close is seen, or data pushed between the two checks is lost at shutdown.
            self.is_closed.poll_unpin(&mut context).is_ready() && self.shared_is_empty()
        } else {
            false
        }
    }

    /// Checks if the channel is closed.
    ///
    /// This method determines if the channel has been closed, meaning no further messages will be sent,
    /// without checking for remaining messages.
    ///
    /// # Returns
    /// `true` if the channel is closed, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    pub fn is_closed(&mut self) -> bool {
        if self.is_closed.is_terminated() {
            true
        } else {
            let waker = task::noop_waker();
            let mut context = task::Context::from_waker(&waker);
            self.is_closed.poll_unpin(&mut context).is_ready()
        }
    }

    /// Checks if the channel is currently empty.
    ///
    /// This method indicates whether there are any messages available in the channel, helping decide
    /// whether to wait for messages or proceed with other tasks.
    ///
    /// # Returns
    /// `true` if the channel is empty, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    pub fn is_empty(&self) -> bool {
        self.shared_is_empty()
    }

    /// Returns the total capacity of the channel.
    ///
    /// This method provides the maximum number of messages the channel can hold, aiding in configuration
    /// analysis and bottleneck identification.
    ///
    /// # Returns
    /// The channel's capacity as a `usize`.
    // ss[related philosophy.zero-copy-discipline]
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
    // ss[impl channel.dynamic-payload-estimate]
    pub fn dynamic_memory_bytes(&self) -> usize {
        crate::monitor::channel_dynamic_memory_footprint(&self.channel_meta_data.meta_data)
    }

    /// Returns the number of messages currently available in the channel.
    ///
    /// This method indicates how many messages are ready to be consumed, assisting in load management
    /// and task prioritization.
    ///
    /// # Returns
    /// The number of available messages as a `usize`.
    // ss[related philosophy.zero-copy-discipline]
    pub fn avail_units(&mut self) -> usize {
        self.shared_avail_units()
    }

    /// Asynchronously retrieves and removes a single message from the channel.
    ///
    /// This method waits until a message is available or a shutdown is requested. It is designed for
    /// asynchronous workflows where blocking is undesirable.
    ///
    /// # Returns
    /// `Some(T)` if a message is available, `None` if the channel is closed and empty.
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) async fn shared_take_async(&mut self) -> Option<T> {
        let mut one_down = &mut self.oneshot_shutdown;
        let result = if !one_down.is_terminated() {
            let mut operation = &mut self.rx.pop();
            select! { _ = one_down => self.rx.try_pop(), p = operation => p }
        } else {
            self.rx.try_pop()
        };
        if result.is_some() {
            self.take_count.fetch_add(1, Ordering::Relaxed);
        }
        result
    }

    /// Asynchronously retrieves and removes a single message from the channel with an optional timeout.
    ///
    /// This method waits for a message up to a specified duration, returning early if the timeout expires
    /// or a shutdown occurs.
    ///
    /// # Parameters
    /// - `timeout`: An optional duration to wait for a message.
    ///
    /// # Returns
    /// `Some(T)` if a message is available within the timeout, `None` if the timeout expires or the channel is closed and empty.
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) async fn shared_take_async_timeout(
        &mut self,
        timeout: Option<Duration>,
    ) -> Option<T> {
        let mut one_down = &mut self.oneshot_shutdown;
        let result = if !one_down.is_terminated() {
            let mut operation = &mut self.rx.pop();
            if let Some(timeout) = timeout {
                let mut timeout = Delay::new(timeout).fuse();
                select! {
                    _ = one_down => self.rx.try_pop(),
                    p = operation => p,
                    _ = timeout => self.rx.try_pop()
                }
            } else {
                select! {
                    _ = one_down => self.rx.try_pop(),
                    p = operation => p
                }
            }
        } else {
            self.rx.try_pop()
        };
        if result.is_some() {
            self.take_count.fetch_add(1, Ordering::Relaxed);
        }
        result
    }

    /// Provides an iterator that takes messages from the channel.
    ///
    /// This method returns an iterator that removes and yields messages until the channel is empty,
    /// suitable for batch processing of all available messages.
    ///
    /// # Returns
    /// An iterator yielding the messages in the channel.
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) fn shared_take_into_iter(&mut self) -> impl Iterator<Item = T> + '_ {
        CountingIterator::new(self.rx.pop_iter(), &self.take_count)
    }

    /// Provides an iterator over the messages currently in the channel without removing them.
    ///
    /// This method allows inspecting all available messages without consumption, mirroring the behavior
    /// of `try_peek_iter` but used internally.
    ///
    /// # Returns
    /// An iterator yielding references to the messages in the channel.
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) fn shared_try_peek_iter(&self) -> impl Iterator<Item = &T> {
        self.rx.iter()
    }

    /// Asynchronously waits for a specified number of messages to be available, then returns an iterator over them.
    ///
    /// This method waits until the channel has at least the specified number of messages or a shutdown
    /// occurs, then provides an iterator for peeking at the available messages.
    ///
    /// # Parameters
    /// - `wait_for_count`: The number of messages to wait for.
    /// - `timeout`: An optional duration to wait before timing out.
    ///
    /// # Returns
    /// An iterator yielding references to the messages in the channel.
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) async fn _shared_peek_async_iter_timeout(
        &mut self,
        wait_for_count: usize,
        timeout: Option<Duration>,
    ) -> impl Iterator<Item = &T> {
        let mut one_down = &mut self.oneshot_shutdown;
        if !one_down.is_terminated() {
            let mut operation = &mut self.rx.wait_occupied(wait_for_count);
            if let Some(timeout) = timeout {
                let mut timeout = Delay::new(timeout).fuse();
                select! {
                    _ = one_down => {},
                    _ = operation => {},
                    _ = timeout => {}
                };
            } else {
                select! {
                    _ = one_down => {},
                    _ = operation => {}
                };
            }
        }
        self.rx.iter()
    }

    /// Takes a slice of messages from the channel, counting every message taken.
    ///
    /// This method removes multiple messages into a provided slice and adds the number of messages
    /// actually taken to the take counter. Telemetry uses it instead of
    /// [`RxCore::shared_take_slice`](crate::RxCore::shared_take_slice) because that method advances
    /// the take counter by one per batch call (one telemetry frame), whereas the telemetry collector
    /// needs the per-message count so its channel fill and rate accounting stays exact.
    ///
    /// # Parameters
    /// - `elems`: A mutable slice to store the taken messages.
    ///
    /// # Returns
    /// The number of messages taken.
    ///
    /// # Requirements
    /// The message type `T` must implement the `Copy` trait.
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) fn shared_take_slice_counting_messages(&mut self, elems: &mut [T]) -> usize
    where
        T: Copy,
    {
        let count = self.rx.pop_slice(elems);
        self.take_count.fetch_add(count as u32, Ordering::Relaxed);
        count
    }

    /// Records telemetry data for a receive operation.
    ///
    /// CRITICAL FIX: This method now ensures that the local_monitor_index is resolved
    /// before attempting to record telemetry. Previously, if the index was MONITOR_UNKNOWN,
    /// the call to process_event would attempt resolution, but if it failed or if the
    /// index was already MONITOR_NOT, counts would be silently dropped. This fix ensures
    /// we explicitly resolve the index and validate it before recording.
    ///
    /// # Parameters
    /// - `done`: The receive operation result containing the count of items received.
    /// - `tel`: The telemetry send structure to record the event in.
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) fn telemetry_inc<const LEN: usize>(
        &mut self,
        done: RxDone,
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
                "Telemetry channel {} has invalid index {} (MONITOR_UNKNOWN or MONITOR_NOT). Count {} lost.",
                self.channel_meta_data.meta_data.id, self.local_monitor_index, *done
            );
        }
    }
}
