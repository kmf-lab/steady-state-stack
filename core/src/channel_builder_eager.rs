//! Part of `core/src/channel_builder.rs`: turn the builder into channel metadata and build the Tx/Rx pair (eager build paths).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related channel.lazy.defer-allocation]
impl ChannelBuilder {
    /**
     * Converts the builder configuration into `ChannelMetaData` for telemetry.
     *
     * Finalizes metadata with type information if enabled, used for monitoring.
     *
     * # Arguments
     *
     * - `type_name`: Static string name of the transmitted type.
     * - `type_byte_count`: Size in bytes of the transmitted type.
     *
     * # Returns
     *
     * a `ChannelMetaData` instance encapsulating the builder’s configuration.
     *
     * # Panics
     *
     * Panics if `capacity` is zero, as a valid channel requires a positive capacity.
     */
    // ss[related channel.lazy.defer-allocation]
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) fn to_meta_data(
        &self,
        type_name: &'static str,
        type_byte_count: usize,
    ) -> ChannelMetaData {
        assert!(self.capacity > 0);
        // Prefer id reserved at lazy `build` so packing incidence matches established meta.
        let channel_id = match self.reserved_channel_id {
            Some(id) => id,
            None => self.channel_count.fetch_add(1, Ordering::SeqCst),
        };
        let show_type = if self.show_type {
            Some(type_name.split("::").last().unwrap_or(""))
        } else {
            None
        };

        ChannelMetaData {
            id: channel_id,
            labels: self.labels.into(),
            display_labels: self.display_labels,
            window_bucket_in_bits: self.window_bucket_in_bits,
            refresh_rate_in_bits: self.refresh_rate_in_bits,
            line_expansion: self.line_expansion,
            show_type,
            type_byte_count,
            percentiles_filled: self.percentiles_filled.clone(),
            percentiles_rate: self.percentiles_rate.clone(),
            percentiles_latency: self.percentiles_latency.clone(),
            std_dev_inflight: self.std_dev_filled.clone(),
            std_dev_consumed: self.std_dev_rate.clone(),
            std_dev_latency: self.std_dev_latency.clone(),
            trigger_rate: self.trigger_rate.clone(),
            trigger_filled: self.trigger_filled.clone(),
            trigger_latency: self.trigger_latency.clone(),
            min_filled: self.min_filled,
            max_filled: self.max_filled,
            min_rate: self.min_rate,
            max_rate: self.max_rate,
            min_latency: self.min_latency,
            max_latency: self.max_latency,
            capacity: self.capacity,
            avg_filled: self.avg_filled,
            avg_rate: self.avg_rate,
            avg_latency: self.avg_latency,
            connects_sidecar: self.connects_sidecar,
            partner: self.partner,
            bundle_index: self.bundle_index,
            show_total: self.show_total,
            girth: self.girth,
            show_memory: self.show_memory,
            ring_slot_byte_count: type_byte_count,
            dynamic_per_slot_estimate: self.dynamic_per_slot_estimate,
        }
    }

    /// Finalizes the channel configuration and creates the channel with the specified settings.
    /// This method ties together all the configured options, applying them to the newly created channel.
    // ss[related channel.lazy.defer-allocation]
    pub const UNSET: u32 = u32::MAX;

    /**
     * Eagerly builds a channel for internal use, returning raw transmitter and receiver structs.
     *
     * Constructs a channel immediately, setting up telemetry and shutdown mechanisms.
     *
     * # Type Parameters
     *
     * - `T`: Type of data to transmit through the channel.
     *
     * # Returns
     *
     * a tuple of `Tx<T>` and `Rx<T>` representing the raw transmitter and receiver.
     */
    // ss[related channel.lazy.defer-allocation]
    pub(crate) fn eager_build_internal<T>(&self) -> (Tx<T>, Rx<T>) {
        let now = Instant::now().sub(Duration::from_secs(
            1 + MAX_TELEMETRY_ERROR_RATE_SECONDS as u64,
        ));

        let ring_slot_byte_count = size_of::<T>();
        if self.show_memory
            && self.dynamic_per_slot_estimate.is_some()
            && dynamic_payload_estimate_looks_capacity_scaled(
                self.capacity,
                self.dynamic_per_slot_estimate.unwrap_or(0),
            )
        {
            warn!(
                "channel dynamic_per_slot_estimate looks capacity-scaled for capacity {} \
                 — dyn telemetry may be wrong",
                self.capacity
            );
        }
        let type_string_name = std::any::type_name::<T>();
        let channel_meta_data = Arc::new(self.to_meta_data(type_string_name, ring_slot_byte_count));
        let (sender_tx, receiver_tx) = oneshot::channel();
        let (sender_rx, receiver_rx) = oneshot::channel();

        if let Some(mut osv) = self.oneshot_shutdown_vec.try_lock() {
            osv.push(sender_tx);
            osv.push(sender_rx);
        } else {
            let osv_arc = self.oneshot_shutdown_vec.clone();
            let oneshots_future = async move {
                let mut oneshots = osv_arc.lock().await;
                oneshots.push(sender_tx);
                oneshots.push(sender_rx);
            };
            core_exec::block_on(oneshots_future);
        }

        let (sender_is_closed, receiver_is_closed) = oneshot::channel();
        let tx_version = Arc::new(AtomicU32::new(Self::UNSET));
        let rx_version = Arc::new(AtomicU32::new(Self::UNSET));

        //let rb = AsyncRb::<Heap<u8>>::new(1000).split();;
        //let rb = AsyncRb::<Array<u8,1000>>::default().split();
        let rb = AsyncRb::<ChannelBacking<T>>::new(self.capacity);
        let (tx, rx) = rb.split();
        (
            Tx {
                tx,
                channel_meta_data: TxChannelMetaDataWrapper {
                    meta_data: Arc::clone(&channel_meta_data),
                },
                local_monitor_index: MONITOR_UNKNOWN,
                make_closed: Some(sender_is_closed),
                last_error_send: now,
                oneshot_shutdown: receiver_tx,
                registry_key: 0,
            },
            Rx {
                rx,
                channel_meta_data: RxChannelMetaDataWrapper {
                    meta_data: Arc::clone(&channel_meta_data),
                },
                local_monitor_index: MONITOR_UNKNOWN,
                is_closed: receiver_is_closed,
                last_error_send: now,
                oneshot_shutdown: receiver_rx,
                rx_version: rx_version.clone(),
                tx_version: tx_version.clone(),
                last_checked_tx_instance: tx_version.load(Ordering::SeqCst),
                take_count: AtomicU32::new(0),
                cached_take_count: AtomicU32::new(0),
                peek_repeats: AtomicUsize::new(0),
                iterator_count_drift: Arc::new(AtomicIsize::new(0)),
                registry_key: 0,
            },
        )
    }

    /**
     * Eagerly builds a channel, returning wrapped transmitter and receiver.
     *
     * Constructs a channel immediately, primarily for testing; prefer `build` for lazy initialization.
     *
     * # Type Parameters
     *
     * - `T`: Type of data to transmit through the channel.
     *
     * # Returns
     *
     * a tuple of `SteadyTx<T>` and `SteadyRx<T>` representing the transmitter and receiver.
     */
    // ss[impl channel.eager-build-test]
    pub fn eager_build<T>(&self) -> (SteadyTx<T>, SteadyRx<T>) {
        let (tx, rx) = self.eager_build_internal();
        let tx_meta = tx.channel_meta_data.meta_data.clone();
        let rx_meta = rx.channel_meta_data.meta_data.clone();

        let tx_arc = Arc::new(Mutex::new(tx));
        let rx_arc = Arc::new(Mutex::new(rx));

        let tx_key = Arc::as_ptr(&tx_arc) as usize;
        let rx_key = Arc::as_ptr(&rx_arc) as usize;

        if let Some(mut guard) = tx_arc.try_lock() {
            guard.registry_key = tx_key;
        }
        if let Some(mut guard) = rx_arc.try_lock() {
            guard.registry_key = rx_key;
        }

        let mut reg = crate::monitor::METADATA_REGISTRY.write();
        reg.insert(tx_key, tx_meta);
        reg.insert(rx_key, rx_meta);

        (tx_arc, rx_arc)
    }
}
