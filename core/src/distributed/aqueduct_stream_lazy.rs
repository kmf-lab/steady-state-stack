//! Part of `core/src/distributed/aqueduct_stream.rs`: the lazy stream wrappers: build the stream channel on first use, then clone the shared Tx/Rx.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Methods for managing lazy-initialized stream channels.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> LazyStream<T> {
    /// Creates a new lazy stream with the specified channel builders for control and payload channels.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) fn new(item_builder: &ChannelBuilder, payload_builder: &ChannelBuilder) -> Self {
        LazyStream {
            control_builder: Mutex::new(Some(item_builder.clone())),
            payload_builder: Mutex::new(Some(payload_builder.clone())),
            channel: Mutex::new(None),
        }
    }

    /// Retrieves or constructs the transmitter channel, returning a thread-safe clone.
    // ss[related distributed.aqueduct-stream]
    pub(crate) async fn get_tx_clone(&self) -> SteadyStreamTx<T> {
        let mut channel = self.channel.lock().await;
        if channel.is_none() {
            let meta_builder = self
                .control_builder
                .lock()
                .await
                .take()
                .expect("internal error: control_builder missing");
            let data_builder = self
                .payload_builder
                .lock()
                .await
                .take()
                .expect("internal error: payload_builder missing");

            let (meta_tx, meta_rx) = meta_builder.eager_build_internal();
            let (data_tx, data_rx) = data_builder.eager_build_internal();

            let tx = Arc::new(Mutex::new(StreamTx::new(meta_tx, data_tx)));
            let rx = Arc::new(Mutex::new(StreamRx::new(meta_rx, data_rx)));
            *channel = Some((tx, rx));
        }
        channel.as_ref().expect("internal error").0.clone()
    }

    /// Retrieves or constructs the receiver channel, returning a thread-safe clone.
    // ss[related distributed.aqueduct-stream]
    pub(crate) async fn get_rx_clone(&self) -> SteadyStreamRx<T> {
        let mut channel = self.channel.lock().await;
        if channel.is_none() {
            let meta_builder = self
                .control_builder
                .lock()
                .await
                .take()
                .expect("internal error: control_builder missing");
            let data_builder = self
                .payload_builder
                .lock()
                .await
                .take()
                .expect("internal error: payload_builder missing");

            let (meta_tx, meta_rx) = meta_builder.eager_build_internal();
            let (data_tx, data_rx) = data_builder.eager_build_internal();

            let tx = Arc::new(Mutex::new(StreamTx::new(meta_tx, data_tx)));
            let rx = Arc::new(Mutex::new(StreamRx::new(meta_rx, data_rx)));
            *channel = Some((tx, rx));
        }
        channel.as_ref().expect("internal error").1.clone()
    }
}

/// Methods for managing lazy-initialized transmitter streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> LazyStreamTx<T> {
    /// Creates a new lazy transmitter stream from a shared lazy stream channel.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) fn new(lazy_channel: Arc<LazyStream<T>>) -> Self {
        LazyStreamTx { lazy_channel }
    }

    /// Retrieves or constructs the underlying transmitter stream, returning a thread-safe clone.
    // ss[related distributed.aqueduct-stream]
    pub fn clone(&self) -> SteadyStreamTx<T> {
        core_exec::block_on(self.lazy_channel.get_tx_clone())
    }

    /// Sends a test frame by transmitting a payload and its metadata.
    ///
    /// Panics if the entire payload cannot be sent or if metadata sending fails.
    // ss[related distributed.aqueduct-stream]
    pub fn testing_send_frame(&self, data: &[u8]) {
        let s = self.clone();

        let mut l = s.try_lock().expect("internal error: try_lock");

        let x = l.payload_channel.shared_send_slice_until_full(data);

        assert_eq!(x, data.len(), "Not all bytes were sent!");
        assert_ne!(x, 0);

        match l.control_channel.shared_try_send(T::testing_new(x as i32)) {
            Ok(_) => {}
            Err(_) => {
                panic!("error sending metadata");
            }
        };
    }

    /// Sends multiple test frames with their metadata and optionally closes the channels.
    ///
    /// Panics if any payload or metadata cannot be sent.
    // ss[related distributed.aqueduct-stream]
    pub fn testing_send_all(&self, data: Vec<(T, &[u8])>, close: bool) {
        let s = self.clone();
        let mut l = s.try_lock().expect("internal error: try_lock");

        for d in data.into_iter() {
            let x = l.payload_channel.shared_send_slice_until_full(d.1);
            match l.control_channel.shared_try_send(T::testing_new(x as i32)) {
                Ok(_) => {}
                Err(_) => {
                    panic!(
                        "error sending metadata, actor must be running or the channel needs to be longer"
                    );
                }
            };
            assert_eq!(x, d.1.len());
        }
        if close {
            l.mark_closed(); // for clean shutdown we tell the actor we have no more data
        }
    }

    /// Closes the underlying control and payload channels, signaling no further data will be sent.
    // ss[related distributed.aqueduct-stream]
    pub fn testing_close(&self) {
        let s = self.clone();
        let mut l = s.try_lock().expect("internal error: try_lock");

        l.payload_channel.mark_closed();
        l.control_channel.mark_closed();
    }
}

/// Methods for managing lazy-initialized receiver streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> LazyStreamRx<T> {
    /// Creates a new lazy receiver stream from a shared lazy stream channel.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) fn new(lazy_channel: Arc<LazyStream<T>>) -> Self {
        LazyStreamRx { lazy_channel }
    }

    /// Retrieves or constructs the underlying receiver stream, returning a thread-safe clone.
    // ss[related distributed.aqueduct-stream]
    pub fn clone(&self) -> SteadyStreamRx<T> {
        core_exec::block_on(self.lazy_channel.get_rx_clone())
    }

    /// Returns the number of available units in the receiver for testing purposes.
    // ss[related distributed.aqueduct-stream]
    pub fn testing_avail_units(&self) -> usize {
        let s = self.clone();
        let mut rx = s.try_lock().expect("internal error: try_lock");
        rx.shared_avail_units().0
    }

    /// Takes all available messages from the receiver for testing purposes.
    // ss[related distributed.aqueduct-stream]
    pub fn testing_take_all(&self) -> Vec<(T, Box<[u8]>)> {
        let s = self.clone();
        let mut rx = s.try_lock().expect("internal error: try_lock");
        let mut count = rx.capacity().min(rx.avail_units().0);
        let mut target = Vec::with_capacity(count);
        while count > 0 {
            target.push(rx.try_take().expect("internal error: try_take"));
            count -= 1;
        }
        target
    }

    /// Waits for a specified number of units to become available or for a timeout, returning whether the condition was met.
    // ss[related distributed.aqueduct-stream]
    pub fn testing_avail_wait(&self, count: usize, timeout_duration: Duration) -> bool {
        core_exec::block_on(async {
            let s = self.clone();
            let mut l = s.lock().await;

            // Define futures and apply .fuse()
            let wait_fut = l.shared_wait_closed_or_avail_units(count).fuse();
            let timeout_fut = Delay::new(timeout_duration).fuse();

            // Pin the futures on the stack
            pin_mut!(wait_fut);
            pin_mut!(timeout_fut);

            select! {
                result = wait_fut => result, // Return the result if wait_fut completes first
                _ = timeout_fut => false,    // Return false if timeout_fut completes first
            }
        })
    }
}
