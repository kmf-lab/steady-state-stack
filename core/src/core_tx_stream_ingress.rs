//! Part of `core/src/core_tx_stream.rs`: TxCore for `StreamTx<StreamIngress>` (inbound stream send path with defrag).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Implementation of `TxCore` for stream-based channels with `StreamIngress`.
///
/// This implementation manages a dual-channel system with a control channel for `StreamIngress`
/// items and a payload channel for byte data, ensuring synchronized transmission of control
/// messages and their associated payloads.
// ss[related channel.stream-dual-buffer]
impl TxCore for StreamTx<StreamIngress> {
    /// The type of message sent into the channel, a tuple of a `StreamIngress` item and its payload bytes.
    // ss[related philosophy.structural-hierarchy]
    type MsgIn<'a> = (StreamIngress, &'a [u8]);

    /// The type of message that comes out of the channel, the `StreamIngress` control item.
    // ss[related channel.stream-dual-buffer]
    type MsgOut = StreamIngress;

    /// The type used to count messages, a tuple of control items and payload bytes.
    // ss[related channel.stream-dual-buffer]
    type MsgSize = (usize, usize);

    /// The type for a slice of messages, a tuple of control item slices and payload byte slices.
    // ss[related channel.stream-dual-buffer]
    type SliceSource<'b> = (&'b [StreamIngress], &'b [u8]);

    /// The type for target slices, providing four mutable slices for control and payload buffers.
    // ss[related channel.stream-dual-buffer]
    type SliceTarget<'a> = (
        &'a mut [std::mem::MaybeUninit<StreamIngress>],
        &'a mut [std::mem::MaybeUninit<StreamIngress>],
        &'a mut [std::mem::MaybeUninit<u8>],
        &'a mut [std::mem::MaybeUninit<u8>],
    );

    /// Returns a `TxDone` value indicating one control item and its payload size were processed.
    // ss[related channel.stream-dual-buffer]
    fn done_one(&self, one: &Self::MsgIn<'_>) -> TxDone {
        TxDone::Stream(1, one.1.len())
    }

    /// Advances the write indices for both control and payload channels if sufficient space exists.
    ///
    /// This method moves the write positions forward for both channels, returning the number of
    /// control items and bytes advanced, or zero if space is insufficient.
    // ss[related channel.stream-dual-buffer]
    fn shared_advance_index(&mut self, count: Self::MsgSize) -> TxDone {
        let control_avail = self.control_channel.tx.vacant_len();
        let payload_avail = self.payload_channel.tx.vacant_len();
        if count.0 <= control_avail && count.1 <= payload_avail {
            unsafe {
                self.payload_channel.tx.advance_write_index(count.1);
                self.control_channel.tx.advance_write_index(count.0);
            }
            TxDone::Stream(count.0, count.1)
        } else {
            TxDone::Stream(0, 0)
        }
    }

    /// Marks both control and payload channels as closed.
    ///
    /// Sends closure signals through the oneshot channels for both control and payload, logging
    /// trace messages if the receivers are already dropped. Always returns `true`.
    // ss[related channel.stream-dual-buffer]
    fn shared_mark_closed(&mut self) {
        if let Some(c) = self.control_channel.make_closed.take() {
            let result = c.send(());
            if result.is_err() {
                trace!("close called but the receiver already dropped");
            }
        }
        if let Some(c) = self.payload_channel.make_closed.take() {
            let result = c.send(());
            if result.is_err() {
                trace!("close called but the receiver already dropped");
            }
        }
    }

    /// Returns a tuple representing one control item and an estimated payload size.
    ///
    /// The payload size is calculated as the ratio of payload channel capacity to control channel capacity.
    // ss[related channel.stream-dual-buffer]
    fn one(&self) -> Self::MsgSize {
        (
            1,
            self.payload_channel.capacity() / self.control_channel.capacity(),
        )
    }

    /// Checks if enough time has elapsed since the last error send for periodic logging.
    ///
    /// Uses the control channel’s timer, returning `true` if the interval exceeds the configured
    /// maximum telemetry error rate, resetting the timer.
    // ss[related channel.stream-dual-buffer]
    fn log_perodic(&mut self) -> bool {
        if self.control_channel.last_error_send.elapsed().as_secs()
            < steady_config::MAX_TELEMETRY_ERROR_RATE_SECONDS as u64
        {
            false
        } else {
            self.control_channel.last_error_send = Instant::now();
            true
        }
    }

    /// Sends control items and their payloads from an iterator until the channels are full.
    ///
    /// Processes items up to the control channel’s capacity, waiting synchronously for payload
    /// space if needed. Returns the number of control items sent. Includes debug assertions
    /// to ensure the channels are not closed.
    // ss[related channel.stream-dual-buffer]
    fn shared_send_iter_until_full<'a, I: Iterator<Item = Self::MsgIn<'a>>>(
        &mut self,
        iter: I,
    ) -> usize {
        debug_assert!(
            self.control_channel.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        debug_assert!(
            self.payload_channel.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        let mut count = 0;
        let item_limit = self.control_channel.tx.vacant_len();
        let limited_iter = iter.take(item_limit);
        for (item, payload) in limited_iter {
            assert_eq!(item.length(), payload.len() as i32);
            if payload.len() > self.payload_channel.tx.vacant_len() {
                warn!(
                    "stream payload channel is full: need {} bytes, {} vacant; waiting for room (raise the payload capacity to avoid this wait)",
                    payload.len(),
                    self.payload_channel.tx.vacant_len()
                );
                let _ = core_exec::block_on(self.payload_channel.tx.wait_vacant(payload.len()));
            }
            let _ = self.payload_channel.tx.push_slice(payload);
            let _ = self.control_channel.tx.try_push(item);
            count += 1;
        }
        count
    }

    /// Increments telemetry for both control and payload channels.
    ///
    /// Updates telemetry with the number of control items and payload bytes sent, logging a
    /// warning if a `Normal` value is received instead of the expected `Stream`.
    // ss[related channel.stream-dual-buffer]
    fn telemetry_inc<const LEN: usize>(
        &mut self,
        done_count: TxDone,
        tel: &mut SteadyTelemetrySend<LEN>,
    ) {
        match done_count {
            TxDone::Normal(i) => {
                warn!("internal error should have gotten Stream");
                self.control_channel.local_monitor_index = tel.process_event(
                    self.control_channel.local_monitor_index,
                    self.control_channel.channel_meta_data.meta_data.id,
                    i as isize,
                );
            }
            TxDone::Stream(i, p) => {
                self.control_channel.local_monitor_index = tel.process_event(
                    self.control_channel.local_monitor_index,
                    self.control_channel.channel_meta_data.meta_data.id,
                    i as isize,
                );
                self.payload_channel.local_monitor_index = tel.process_event(
                    self.payload_channel.local_monitor_index,
                    self.payload_channel.channel_meta_data.meta_data.id,
                    p as isize,
                );
            }
        }
    }

    /// Disables monitoring for both control and payload channels.
    ///
    /// Sets the monitor indices to a predefined constant to stop monitoring activity.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn monitor_not(&mut self) {
        self.control_channel.local_monitor_index = MONITOR_NOT;
        self.payload_channel.local_monitor_index = MONITOR_NOT;
    }

    /// Returns the capacity of the control channel.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn shared_capacity(&self) -> Self::MsgSize {
        (
            self.control_channel.tx.capacity().get(),
            self.payload_channel.tx.capacity().get(),
        )
    }
    // ss[related channel.stream-dual-buffer]
    fn shared_capacity_for(&self, size: Self::MsgSize) -> bool {
        let cap = self.shared_capacity();
        size <= cap
    }

    /// Checks if the control channel is full.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn shared_is_full(&self) -> bool {
        self.control_channel.tx.is_full()
    }

    /// Checks if the control channel is empty.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn shared_is_empty(&self) -> bool {
        self.control_channel.tx.is_empty()
    }

    /// Returns the number of vacant units in the control channel.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn shared_vacant_units(&self) -> Self::MsgSize {
        (
            self.control_channel.tx.vacant_len(),
            self.payload_channel.tx.vacant_len(),
        )
    }
    // ss[related channel.stream-dual-buffer]
    fn shared_vacant_units_for(&self, size: Self::MsgSize) -> bool {
        let vacant = self.shared_vacant_units();
        vacant >= size
    }

    /// Waits for either shutdown or for the specified units to become vacant in both channels.
    ///
    /// Returns `true` if both channels have sufficient space or are empty, otherwise waits
    /// asynchronously, returning `false` on shutdown or `true` when space is available.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    async fn shared_wait_shutdown_or_vacant_units(&mut self, count: Self::MsgSize) -> bool {
        if (self.control_channel.tx.is_empty() || self.control_channel.tx.vacant_len() >= count.0)
            && (self.payload_channel.tx.is_empty()
                || self.payload_channel.tx.vacant_len() >= count.1)
        {
            true
        } else {
            let icap = self.control_channel.capacity();
            let pcap = self.payload_channel.capacity();
            let mut one_down = &mut self.control_channel.oneshot_shutdown;
            if !one_down.is_terminated() {
                let operation = async {
                    let _ = self.control_channel.tx.wait_vacant(count.0.min(icap)).await;
                    let _ = self.payload_channel.tx.wait_vacant(count.1.min(pcap)).await;
                };
                select! { _ = one_down => false, _ = operation.fuse() => true, }
            } else {
                yield_now().await;
                false
            }
        }
    }

    /// Waits until the specified units become vacant in both channels.
    ///
    /// Returns `true` immediately if enough space exists, otherwise waits asynchronously until
    /// both control and payload channels have the required vacant units.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    async fn shared_wait_vacant_units(&mut self, count: Self::MsgSize) -> bool {
        if self.control_channel.tx.vacant_len() >= count.0
            && self.payload_channel.tx.vacant_len() >= count.1
        {
            true
        } else {
            let _ = self.control_channel
                .tx
                .wait_vacant(count.0.min(self.control_channel.capacity()))
                .await;
            let _ = self.payload_channel
                .tx
                .wait_vacant(count.1.min(self.payload_channel.capacity()))
                .await;
            true
        }
    }

    /// Waits for the control channel to become empty or for a shutdown signal.
    ///
    /// Returns `true` if the control channel empties, or `false` if shutdown occurs first.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    async fn shared_wait_empty(&mut self) -> bool {
        let mut one_down = &mut self.control_channel.oneshot_shutdown;
        if !one_down.is_terminated() {
            let mut operation = &mut self
                .control_channel
                .tx
                .wait_vacant(usize::from(self.control_channel.tx.capacity()));
            select! { _ = one_down => false, _ = operation => true, }
        } else {
            self.control_channel.tx.capacity().get() == self.control_channel.tx.vacant_len()
        }
    }

    /// Sends a slice of control items and their corresponding payload bytes.
    ///
    /// Attempts to send as many items as possible, limited by the vacant space in both channels,
    /// returning the number of control items and bytes sent.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn shared_send_slice(&mut self, slice: Self::SliceSource<'_>) -> TxDone
    where
        Self::MsgOut: Copy,
    {
        let mut items_sent = 0;
        let mut bytes_sent = 0;
        let (ingress_items, payload_bytes) = slice;
        if !ingress_items.is_empty() {
            let item_vacant = self.control_channel.tx.vacant_len();
            let payload_vacant = self.payload_channel.tx.vacant_len();
            for &ingress in ingress_items.iter().take(item_vacant) {
                let len = ingress.length() as usize;
                if bytes_sent + len > payload_bytes.len() || bytes_sent + len > payload_vacant {
                    break;
                }
                let payload_chunk = &payload_bytes[bytes_sent..bytes_sent + len];
                let pushed = self.payload_channel.tx.push_slice(payload_chunk);
                if pushed != len {
                    break;
                }
                if self.control_channel.tx.try_push(ingress).is_err() {
                    break;
                }
                items_sent += 1;
                bytes_sent += len;
            }
        }
        TxDone::Stream(items_sent, bytes_sent)
    }

    /// Provides access to vacant slices in both control and payload channels for zero-copy writing.
    ///
    /// Returns four mutable slices representing the writable portions of both buffers.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn shared_poke_slice(&mut self) -> Self::SliceTarget<'_> {
        let (item_a, item_b) = self.control_channel.tx.vacant_slices_mut();
        let (payload_a, payload_b) = self.payload_channel.tx.vacant_slices_mut();
        (item_a, item_b, payload_a, payload_b)
    }

    /// Attempts to send a single control item and its payload without blocking.
    ///
    /// Returns `Ok` with the number of items and bytes sent if successful, or `Err` with the
    /// control item if either channel lacks sufficient space. Includes debug assertions for closure.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    fn shared_try_send(&mut self, msg: Self::MsgIn<'_>) -> Result<TxDone, Self::MsgOut> {
        let (item, payload) = msg;
        assert_eq!(item.length(), payload.len() as i32);
        debug_assert!(
            self.control_channel.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        debug_assert!(
            self.payload_channel.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        if self.payload_channel.tx.vacant_len() >= item.length() as usize
            && self.control_channel.tx.vacant_len() >= 1
        {
            let _ = self.payload_channel.tx.push_slice(payload);
            let _ = self.control_channel.tx.try_push(item);
            Ok(TxDone::Stream(1, payload.len()))
        } else {
            Err(item)
        }
    }

    /// Core asynchronous send method for stream channels with timeout and saturation handling.
    ///
    /// Attempts an immediate send of both control item and payload, applying saturation strategies
    /// if needed, and waits for space, shutdown, or timeout, returning the outcome.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    async fn shared_send_async_core(
        &mut self,
        msg: Self::MsgIn<'_>,
        ident: ActorIdentity,
        saturation: SendSaturation,
        timeout: Option<Duration>,
    ) -> SendOutcome<Self::MsgOut> {
        self.shared_send_async_core_impl(msg, ident, saturation, timeout).await
    }

    /// Performs an asynchronous send without a timeout for stream channels.
    ///
    /// Delegates to the core method with no timeout, simplifying the interface for stream sends.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    async fn shared_send_async(
        &mut self,
        msg: Self::MsgIn<'_>,
        ident: ActorIdentity,
        saturation: SendSaturation,
    ) -> SendOutcome<Self::MsgOut> {
        self.shared_send_async_core(msg, ident, saturation, None)
            .await
    }

    /// Performs an asynchronous send with an optional timeout for stream channels.
    ///
    /// Delegates to the core method, allowing specification of a timeout for the stream send operation.
    #[inline]
    // ss[related channel.stream-dual-buffer]
    async fn shared_send_async_timeout(
        &mut self,
        msg: Self::MsgIn<'_>,
        ident: ActorIdentity,
        saturation: SendSaturation,
        timeout: Option<Duration>,
    ) -> SendOutcome<Self::MsgOut> {
        self.shared_send_async_core(msg, ident, saturation, timeout)
            .await
    }
}

#[path = "core_tx_stream_ingress_send.rs"]
mod core_tx_stream_ingress_send;
