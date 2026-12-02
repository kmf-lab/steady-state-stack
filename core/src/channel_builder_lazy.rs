//! Lazy channel ends: they allocate the ring only when the actor thread first clones them, and give test send and take helpers.

// ss[related channel.lazy.establish-on-clone]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use std::thread::sleep;
// ss[related philosophy.structural-hierarchy]
use std::time::Duration;
// ss[related channel.lazy.establish-on-clone]
use futures_util::lock::Mutex;
// ss[related philosophy.structural-hierarchy]
use log::warn;
// ss[related philosophy.structural-hierarchy]
use ringbuf::producer::Producer;
// ss[related channel.lazy.establish-on-clone]
use crate::{SteadyRx, SteadyRxBundle, SteadyTx, SteadyTxBundle};
// ss[related philosophy.structural-hierarchy]
use crate::channel_builder::ChannelBuilder;
// ss[related philosophy.structural-hierarchy]
use crate::core_exec;

/// True when `len` test items cannot fit in `vacant` free slots at once.
///
/// An exact fit is not an overflow: the last item takes the last free slot.
fn testing_data_overflows(len: usize, vacant: usize) -> bool {
    len > vacant
}

/**
 * Lazy wrapper for `SteadyTx<T>`, deferring channel allocation until first use.
 *
 * Ensures resources are allocated near the point of use, improving efficiency in actor systems.
 */
#[derive(Debug)]
// ss[related channel.lazy.establish-on-clone]
pub struct LazySteadyTx<T> {
    lazy_channel: Arc<LazyChannel<T>>,
}

impl<T> LazySteadyTx<T> {
    /**
     * Creates a new `LazySteadyTx` instance.
     *
     * # Arguments
     *
     * - `lazy_channel`: Shared reference to the lazy channel configuration.
     *
     * # Returns
     *
     * A new `LazySteadyTx<T>` instance.
     */
    // ss[related channel.lazy.establish-on-clone]
    pub(crate) fn new(lazy_channel: Arc<LazyChannel<T>>) -> Self {
        LazySteadyTx { lazy_channel }
    }

    /// Duplicate this lazy handle without establishing the ring.
    // ss[impl graph.pack.incidence-before-start+2]
    // ss[impl troupe.dynamic-channel-establish]
    pub fn share(&self) -> Self {
        LazySteadyTx {
            lazy_channel: Arc::clone(&self.lazy_channel),
        }
    }

    /// Channel id reserved at `ChannelBuilder::build` without establishing the ring.
    // ss[impl graph.pack.incidence-before-start+2]
    pub fn pack_channel_id(&self) -> usize {
        self.lazy_channel.pack_channel_id()
    }

    /// Configured capacity without establishing the ring.
    // ss[impl graph.pack.incidence-before-start+2]
    pub fn pack_capacity(&self) -> usize {
        self.lazy_channel.pack_capacity()
    }

    /**
     * Clones the transmitter, initializing the channel on first call.
     *
     * Returns a cached `SteadyTx<T>` instance for subsequent calls, ensuring allocation near the actor.
     *
     * # Returns
     *
     * A `SteadyTx<T>` instance for sending data.
     */
    #[allow(clippy::should_implement_trait)]
    // ss[impl channel.lazy.establish-on-clone]
    pub fn clone(&self) -> SteadyTx<T> {
        core_exec::block_on(self.lazy_channel.get_tx_clone())
    }

    /**
     * Sends all items in a vector to the channel for testing purposes.
     *
     * Blocks until all items are sent, retrying if the channel is full; optionally closes the channel.
     *
     * # Arguments
     *
     * - `data`: Vector of items to send.
     * - `close`: Whether to close the channel after sending.
     *
     * # Panics
     *
     * Panics with "internal error" if the transmitter lock cannot be acquired.
     */
    // ss[impl channel.testing-send-all]
    pub fn testing_send_all(&self, data: Vec<T>, close: bool) {
        // ss[related philosophy.structural-hierarchy]
        use crate::core_tx::TxCore;

        let tx = self.clone();
        let mut tx = tx.try_lock().expect("internal error");

        if testing_data_overflows(data.len(), tx.shared_vacant_units()) {
            let existing = tx.capacity() - tx.shared_vacant_units();
            warn!("test data is larger than the target channel: start the actor/graph consumer before testing_send_all, or lengthen the channel to at least {}"
                 , data.len()+existing);
        }

        for d in data.into_iter() {
            let mut temp = d;
            while let Err(r) = tx.tx.try_push(temp) {
                temp = r;
                sleep(Duration::from_millis(2));
            }
        }
        if close {
            tx.mark_closed(); // for clean shutdown we tell the actor we have no more data
        }
    }

    /**
     * Closes the channel for testing clean shutdowns.
     *
     * Marks the channel as closed, indicating no further data will be sent.
     *
     * # Panics
     *
     * Panics with "internal error" if the transmitter lock cannot be acquired.
     */
    // ss[related channel.lazy.establish-on-clone]
    pub fn testing_close(&self) {
        let tx = self.clone();
        let mut tx = tx.try_lock().expect("internal error");
        tx.mark_closed();
    }
}

/**
 * Lazy wrapper for `SteadyRx<T>`, deferring channel allocation until first use.
 *
 * Similar to `LazySteadyTx`, it ensures resource allocation occurs near the point of use.
 */
#[derive(Debug)]
// ss[related channel.lazy.establish-on-clone]
pub struct LazySteadyRx<T> {
    lazy_channel: Arc<LazyChannel<T>>,
}

impl<T> LazySteadyRx<T> {
    /**
     * Creates a new `LazySteadyRx` instance.
     *
     * # Arguments
     *
     * - `lazy_channel`: Shared reference to the lazy channel configuration.
     *
     * # Returns
     *
     * A new `LazySteadyRx<T>` instance.
     */
    // ss[related channel.lazy.establish-on-clone]
    pub(crate) fn new(lazy_channel: Arc<LazyChannel<T>>) -> Self {
        LazySteadyRx { lazy_channel }
    }

    /// Duplicate this lazy handle without establishing the ring.
    // ss[impl graph.pack.incidence-before-start+2]
    // ss[impl troupe.dynamic-channel-establish]
    pub fn share(&self) -> Self {
        LazySteadyRx {
            lazy_channel: Arc::clone(&self.lazy_channel),
        }
    }

    /// Channel id reserved at `ChannelBuilder::build` without establishing the ring.
    // ss[impl graph.pack.incidence-before-start+2]
    pub fn pack_channel_id(&self) -> usize {
        self.lazy_channel.pack_channel_id()
    }

    /// Configured capacity without establishing the ring.
    // ss[impl graph.pack.incidence-before-start+2]
    pub fn pack_capacity(&self) -> usize {
        self.lazy_channel.pack_capacity()
    }

    /**
     * Clones the receiver, initializing the channel on first call.
     *
     * Returns a cached `SteadyRx<T>` instance for subsequent calls.
     *
     * # Returns
     *
     * A `SteadyRx<T>` instance for receiving data.
     */
    #[allow(clippy::should_implement_trait)]
    // ss[related channel.lazy.establish-on-clone]
    pub fn clone(&self) -> SteadyRx<T> {
        core_exec::block_on(self.lazy_channel.get_rx_clone())
    }

    /**
     * Takes all available items from the channel for testing.
     *
     * Blocks until all items are retrieved, returning them in a vector.
     *
     * # Returns
     *
     * A vector containing all available items from the channel.
     */
    // ss[impl channel.testing-take-all]
    pub fn testing_take_all(&self) -> Vec<T> {
        core_exec::block_on(async {
            let rx = self.lazy_channel.get_rx_clone().await;
            let mut rx = rx.lock().await;
            let mut result = Vec::new();

            while let Some(item) = rx.try_take() {
                result.push(item);
            }

            result
        })
    }
}

/**
 * Structure managing lazy initialization of a channel.
 *
 * Holds the builder configuration and channel instance, initializing the channel on demand.
 */
#[derive(Debug)]
// ss[related channel.lazy.establish-on-clone]
pub(crate) struct LazyChannel<T> {
    builder: Mutex<Option<ChannelBuilder>>,
    channel: Mutex<Option<(SteadyTx<T>, SteadyRx<T>)>>,
    /// Reserved at build time without establishing the ring (packing incidence).
    // ss[impl graph.pack.incidence-before-start+2]
    pack_id: usize,
    // ss[impl graph.pack.incidence-before-start+2]
    pack_capacity: usize,
    // ss[impl graph.pack.incidence-before-start+2]
    #[allow(dead_code)]
    pack_girth: usize,
    // ss[impl graph.pack.incidence-before-start+2]
    #[allow(dead_code)]
    pack_bundle_index: Option<usize>,
}

impl<T> LazyChannel<T> {
    /**
     * Creates a new `LazyChannel` instance.
     *
     * Reserves a stable channel id and records packing meta **without** establishing the ring.
     *
     * # Arguments
     *
     * - `builder`: Reference to the `ChannelBuilder` to configure the channel.
     *
     * # Returns
     *
     * A new `LazyChannel<T>` instance.
     */
    // ss[related channel.lazy.establish-on-clone]
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) fn new(builder: &ChannelBuilder) -> Self {
        use std::sync::atomic::Ordering;
        let pack_id = builder.channel_count.fetch_add(1, Ordering::SeqCst);
        let pack_capacity = builder.capacity;
        let pack_girth = builder.girth.max(1);
        let pack_bundle_index = builder.bundle_index;
        let mut stored = builder.clone();
        stored.reserved_channel_id = Some(pack_id);
        if let Some(meta) = &builder.channel_pack_meta {
            // byte footprint unknown until T is known; capacity drives Kruskal order.
            let bytes = pack_capacity.saturating_mul(8);
            let bundle_key = if pack_girth > 1 {
                Some(pack_id.saturating_sub(pack_bundle_index.unwrap_or(0)))
            } else {
                None
            };
            meta.lock()
                .insert(pack_id, (pack_capacity, bytes, pack_girth, bundle_key));
        }
        LazyChannel {
            builder: Mutex::new(Some(stored)),
            channel: Mutex::new(None),
            pack_id,
            pack_capacity,
            pack_girth,
            pack_bundle_index,
        }
    }

    /// Channel id reserved at lazy build (does not establish).
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) fn pack_channel_id(&self) -> usize {
        self.pack_id
    }

    /// Configured capacity (does not establish).
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) fn pack_capacity(&self) -> usize {
        self.pack_capacity
    }

    /**
     * Retrieves or initializes the transmitter, returning a clone.
     *
     * # Returns
     *
     * A `SteadyTx<T>` instance, initializing the channel if necessary.
     *
     * # Panics
     *
     * Panics with "internal error" if the builder is taken more than once or channel access fails.
     */
    // ss[related channel.lazy.establish-on-clone]
    pub(crate) async fn get_tx_clone(&self) -> SteadyTx<T> {
        let mut channel = self.channel.lock().await;
        if channel.is_none() {
            let b = self
                .builder
                .lock()
                .await
                .take()
                .expect("internal error, only done once");
            *channel = Some(b.eager_build());
        }
        channel.as_ref().expect("internal error").0.clone()
    }

    /**
     * Retrieves or initializes the receiver, returning a clone.
     *
     * # Returns
     *
     * A `SteadyRx<T>` instance, initializing the channel if necessary.
     *
     * # Panics
     *
     * Panics with "internal error" if the builder is taken more than once or channel access fails.
     */
    // ss[related channel.lazy.establish-on-clone]
    pub(crate) async fn get_rx_clone(&self) -> SteadyRx<T> {
        let mut channel = self.channel.lock().await;
        if channel.is_none() {
            let b = self
                .builder
                .lock()
                .await
                .take()
                .expect("internal error, only done once");
            *channel = Some(b.eager_build());
        }
        channel.as_ref().expect("internal error").1.clone()
    }
}

/// Type alias for an array of lazy-initialized transmitters with a fixed size.
///
/// Simplifies the usage of a bundle of transmitters that are initialized on first use.
///
/// # Type Parameters
/// - `T`: The type of data being transmitted.
/// - `GIRTH`: The fixed size of the transmitter array.
// ss[related channel.lazy.establish-on-clone]
pub type LazySteadyTxBundle<T, const GIRTH: usize> = [LazySteadyTx<T>; GIRTH];

/// Trait for cloning lazy transmitter bundles with initialization.
///
/// Defines the behavior for cloning a bundle of lazy transmitters, triggering initialization.
// ss[related channel.lazy.establish-on-clone]
pub trait LazySteadyTxBundleClone<T, const GIRTH: usize> {
    /// Clones the bundle of transmitters, lazily initializing the channels.
    ///
    /// # Returns
    /// - `SteadyTxBundle<T, GIRTH>`: A fully initialized bundle of transmitters.
    // ss[related channel.lazy.establish-on-clone]
    fn clone(&self) -> SteadyTxBundle<T, GIRTH>;
}

// ss[impl bundle.clone-establishes]
impl<T, const GIRTH: usize> LazySteadyTxBundleClone<T, GIRTH> for LazySteadyTxBundle<T, GIRTH> {
    // ss[related philosophy.structural-hierarchy]
    fn clone(&self) -> SteadyTxBundle<T, GIRTH> {
        let tx_clones: Vec<SteadyTx<T>> = self.iter().map(|l| l.clone()).collect();
        match tx_clones.try_into() {
            Ok(array) => Arc::new(array),
            Err(_) => panic!("Internal error, bad length"),
        }
    }
}

/// Type alias for an array of lazy-initialized receivers with a fixed size.
///
/// Simplifies the usage of a bundle of receivers that are initialized on first use.
///
/// # Type Parameters
/// - `T`: The type of data being received.
/// - `GIRTH`: The fixed size of the receiver array.
// ss[related channel.lazy.establish-on-clone]
pub type LazySteadyRxBundle<T, const GIRTH: usize> = [LazySteadyRx<T>; GIRTH];

/// Trait for cloning lazy receiver bundles with initialization.
///
/// Defines the behavior for cloning a bundle of lazy receivers, triggering initialization.
// ss[related channel.lazy.establish-on-clone]
pub trait LazySteadyRxBundleClone<T, const GIRTH: usize> {
    /// Clones the bundle of receivers, lazily initializing the channels.
    ///
    /// # Returns
    /// - `SteadyRxBundle<T, GIRTH>`: A fully initialized bundle of receivers.
    // ss[related channel.lazy.establish-on-clone]
    fn clone(&self) -> SteadyRxBundle<T, GIRTH>;
}

// ss[impl bundle.clone-establishes]
impl<T, const GIRTH: usize> LazySteadyRxBundleClone<T, GIRTH> for LazySteadyRxBundle<T, GIRTH> {
    // ss[related philosophy.structural-hierarchy]
    fn clone(&self) -> SteadyRxBundle<T, GIRTH> {
        let rx_clones: Vec<SteadyRx<T>> = self.iter().map(|l| l.clone()).collect();
        match rx_clones.try_into() {
            Ok(array) => Arc::new(array),
            Err(_) => panic!("Internal error, bad length"),
        }
    }
}

// Smoke tests for LazySteadyTx and LazySteadyRx to verify basic functionality.
#[cfg(test)]
// ss[related channel.lazy.establish-on-clone]
#[path = "channel_builder_lazy_steady_lazy_tests.rs"]
mod steady_lazy_tests;
