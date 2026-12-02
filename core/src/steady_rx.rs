//! `Rx<T>`: the receive end of a channel, with its metadata and drop handling.

// ss[related philosophy.zero-copy-discipline]
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicUsize, Ordering};
// ss[related philosophy.structural-hierarchy]
use futures_util::{select, task, FutureExt};
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;
// ss[related philosophy.zero-copy-discipline]
use futures_util::lock::{Mutex, MutexLockFuture};
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use log::error;
// ss[related philosophy.zero-copy-discipline]
use futures::channel::oneshot;
// ss[related philosophy.structural-hierarchy]
use futures_util::future::{select_all, FusedFuture};
// ss[related philosophy.structural-hierarchy]
use async_ringbuf::consumer::AsyncConsumer;
// ss[related philosophy.zero-copy-discipline]
use ringbuf::consumer::Consumer;
// ss[related philosophy.structural-hierarchy]
use std::fmt::{Debug, Formatter};
// ss[related philosophy.structural-hierarchy]
use std::ops::{Deref};
// ss[related philosophy.zero-copy-discipline]
use futures_timer::Delay;
// ss[related philosophy.structural-hierarchy]
use crate::channel_builder::InternalReceiver;
// ss[related philosophy.structural-hierarchy]
use crate::monitor::{ChannelMetaData};
// ss[related philosophy.zero-copy-discipline]
use crate::core_rx::RxCore;
// ss[related philosophy.structural-hierarchy]
use crate::{RxBundle, SteadyRxBundle};
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::RxChannelMetaDataWrapper;
// ss[related philosophy.zero-copy-discipline]
use crate::monitor_telemetry::SteadyTelemetrySend;
// ss[related philosophy.structural-hierarchy]
use crate::{MONITOR_UNKNOWN, MONITOR_NOT};

/// Represents a receiver that consumes messages from a channel in a steady-state actor system.
///
/// This struct manages the reception of messages from a channel, providing methods for peeking,
/// taking, and checking the state of the channel. It includes support for telemetry, shutdown
/// detection, and error handling, making it suitable for high-performance, distributed systems.
///
/// # Type Parameters
/// - `T`: The type of messages that the channel can hold.
// ss[related philosophy.zero-copy-discipline]
pub struct Rx<T> {
    /// Internal ring buffer consumer for managing message reception.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) rx: InternalReceiver<T>,
    /// Metadata wrapper for the channel, used in logging and telemetry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) channel_meta_data: RxChannelMetaDataWrapper,
    /// Index for local monitoring, set on first usage.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) local_monitor_index: usize,
    /// Oneshot receiver that signals when the channel is closed.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) is_closed: oneshot::Receiver<()>,
    /// Oneshot receiver that detects shutdown signals for graceful termination.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) oneshot_shutdown: oneshot::Receiver<()>,
    /// Tracks the last checked instance of the transmitter to detect changes.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_checked_tx_instance: u32,
    /// Atomic counter shared with the transmitter to monitor its version.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) tx_version: Arc<AtomicU32>,
    /// Atomic counter for the receiver's version, used for synchronization.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) rx_version: Arc<AtomicU32>,
    /// Timestamp of the last error sent, used to rate-limit error logging.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_error_send: Instant,
    /// Atomic counter incremented on each message take, for bad message detection.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) take_count: AtomicU32,
    /// Cached take count to detect repeated peeks without takes.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) cached_take_count: AtomicU32,
    /// Atomic counter tracking repeated peeks of the same message.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) peek_repeats: AtomicUsize,
    /// Atomic counter for detecting iterator usage drift in telemetry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) iterator_count_drift: Arc<AtomicIsize>,
    /// Unique key for the global metadata registry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) registry_key: usize,
}

// ss[related philosophy.zero-copy-discipline]
impl<T> Drop for Rx<T> {
    // ss[related philosophy.structural-hierarchy]
    fn drop(&mut self) {
        if self.registry_key != 0 {
            crate::monitor::METADATA_REGISTRY.write().remove(&self.registry_key);
        }
    }
}

// ss[related philosophy.zero-copy-discipline]
impl<T> Debug for Rx<T> {
    // ss[related philosophy.structural-hierarchy]
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rx") // TODO: Add more details for debugging purposes.
    }
}

// ss[related philosophy.zero-copy-discipline]
impl<T> RxMetaDataProvider for Rx<T> {
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        Arc::clone(&self.channel_meta_data.meta_data)
    }
}
// ss[related philosophy.zero-copy-discipline]
impl<T> Rx<T> {

    /// Retrieves metadata for this receiver in a single-element array.
    ///
    /// This provides consistency with bundle interfaces, allowing a single
    /// receiver to be treated as a collection of metadata providers.
    // ss[related philosophy.zero-copy-discipline]
    pub fn meta_data(&self) -> [&dyn RxMetaDataProvider; 1] {
        [self as &dyn RxMetaDataProvider]
    }

    /// Attempts to peek at a slice of messages from the channel without removing them.
    ///
    /// This method fills the provided mutable slice with as many messages as possible from the channel,
    /// up to the slice's length, without consuming them. It updates internal counters for bad message
    /// detection and returns the number of messages copied. If no messages are available, it resets the
    /// peek repeat counter.
    ///
    /// # Parameters
    /// - `elems`: A mutable slice where peeked messages are stored.
    ///
    /// # Returns
    /// The number of messages copied into the slice.
    ///
    /// # Requirements
    /// The message type `T` must implement the `Copy` trait.
    #[inline]
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) fn shared_try_peek_slice(&self, elems: &mut [T]) -> usize
    where
        T: Copy,
    {
        let count: usize = self.rx.peek_slice(elems);
        crate::core_rx::note_peek_repeat(
            &self.peek_repeats,
            &self.take_count,
            &self.cached_take_count,
            count > 0,
        );
        count
    }

    /// Attempts to peek at the next message in the channel without removing it.
    ///
    /// This method checks if a message is available and returns a reference to it if present. It updates
    /// internal counters to monitor repeated peeks, which helps identify messages that might need special
    /// handling, such as moving to a dead letter queue. If no message is available, it resets the peek
    /// repeat counter.
    ///
    /// # Returns
    /// `Some(&T)` if a message is available, `None` if the channel is empty.
    #[inline]
    // ss[related philosophy.zero-copy-discipline]
    pub(crate) fn shared_try_peek(&self) -> Option<&T> {
        let result = self.rx.try_peek();
        crate::core_rx::note_peek_repeat(
            &self.peek_repeats,
            &self.take_count,
            &self.cached_take_count,
            result.is_some(),
        );
        result
    }

    /// Checks if the same message is being peeked multiple times, indicating a potential bad message.
    ///
    /// This method determines if the number of repeated peeks exceeds a specified threshold, suggesting
    /// that the message might be problematic and should be handled differently, such as logging or dropping it.
    /// It relies on the peek repeat counter and only evaluates if a message is present.
    ///
    /// # Parameters
    /// - `threshold`: The number of repeated peeks after which the message is considered bad.
    ///
    /// # Returns
    /// `true` if the peek count exceeds the threshold, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    pub fn is_showstopper(&self, threshold: usize) -> bool {
        assert_ne!(threshold, 0, "Threshold must be greater than zero.");
        assert_ne!(threshold, 1, "Threshold of one is not meaningful for detection.");

        if self.rx.try_peek().is_some() {
            let take_count = self.take_count.load(Ordering::Relaxed);
            let cached_take_count = self.cached_take_count.load(Ordering::Relaxed);
            if cached_take_count == take_count {
                self.peek_repeats.load(Ordering::Relaxed) >= threshold
            } else {
                false
            }
        } else {
            false
        }
    }

    /// Attempts to take a single message from the channel.
    ///
    /// This convenience method removes and returns the next available message from the channel. It wraps
    /// a core take operation and is useful for straightforward message consumption scenarios.
    ///
    /// # Returns
    /// `Some(T)` if a message is available, `None` if the channel is empty.
    // ss[related philosophy.zero-copy-discipline]
    pub fn try_take(&mut self) -> Option<T> {
        if let Some((_done, msg)) = self.shared_try_take() {
            Some(msg)
        } else {
            None
        }
    }

    /// Attempts to peek at the next message in the channel without removing it.
    ///
    /// This method provides a public interface to inspect the next message without consuming it, useful
    /// for decision-making or conditional processing before taking the message.
    ///
    /// # Returns
    /// `Some(&T)` if a message is available, `None` if the channel is empty.
    // ss[related philosophy.zero-copy-discipline]
    pub fn try_peek(&self) -> Option<&T> {
        self.shared_try_peek()
    }

    /// Attempts to peek at a slice of messages from the channel without removing them.
    ///
    /// This method allows inspecting multiple messages at once by filling a provided mutable slice.
    /// It is non-blocking and useful for batch inspection or processing decisions without consumption.
    ///
    /// # Parameters
    /// - `elems`: A mutable slice to store the peeked messages, with its length setting the maximum number of messages to peek.
    ///
    /// # Returns
    /// The number of messages copied into the slice.
    ///
    /// # Requirements
    /// The message type `T` must implement the `Copy` trait.
    // ss[related philosophy.zero-copy-discipline]
    pub fn try_peek_slice(&self, elems: &mut [T]) -> usize
    where
        T: Copy,
    {
        self.shared_try_peek_slice(elems)
    }

    /// Returns an iterator over the messages currently in the channel without removing them.
    ///
    /// This method provides an iterator for inspecting all available messages in the channel, enabling
    /// examination or filtering before deciding to consume them.
    ///
    /// # Returns
    /// An iterator yielding references to the messages in the channel.
    // ss[related philosophy.zero-copy-discipline]
    pub fn try_peek_iter(&self) -> impl Iterator<Item = &T> {
        self.shared_try_peek_iter()
    }
}

// ss[related philosophy.zero-copy-discipline]
impl<T> Rx<T> {

















}

/// An iterator that counts the number of items taken from the channel.
///
/// This struct wraps an existing iterator and increments a counter each time an item is yielded,
/// aiding in telemetry or logging of message processing.
// ss[related philosophy.zero-copy-discipline]
pub(crate) struct CountingIterator<'a, I> {
    iter: I,
    counter: &'a AtomicU32,
}

// ss[related philosophy.zero-copy-discipline]
impl<'a, I> CountingIterator<'a, I> {
    /// Creates a new counting iterator with the given iterator and counter.
    ///
    /// This constructor initializes the iterator with the provided components, linking it to the take
    /// counter for tracking.
    ///
    /// # Parameters
    /// - `iter`: The iterator to wrap.
    /// - `count`: The atomic counter to increment.
    ///
    /// # Returns
    /// A new `CountingIterator` instance.
    // ss[related philosophy.zero-copy-discipline]
    pub fn new(iter: I, count: &'a AtomicU32) -> Self {
        CountingIterator { iter, counter: count }
    }
}

// ss[related philosophy.zero-copy-discipline]
impl<I> Iterator for CountingIterator<'_, I>
where
    I: Iterator,
{
    // ss[related philosophy.zero-copy-discipline]
    type Item = I::Item;

    /// Yields the next item from the underlying iterator and increments the counter.
    ///
    /// Each time an item is retrieved, the counter is updated atomically to reflect the number of
    /// messages processed.
    ///
    /// # Returns
    /// `Some(I::Item)` if an item is available, `None` if the iterator is exhausted.
    // ss[related philosophy.zero-copy-discipline]
    fn next(&mut self) -> Option<Self::Item> {
        let item = self.iter.next();
        if item.is_some() {
            self.counter.fetch_add(1, Ordering::Relaxed);
        }
        item
    }
}

/// Trait defining the required methods for providing receiver metadata.
// ss[related philosophy.zero-copy-discipline]
pub trait RxMetaDataProvider: Debug {
    /// Retrieves metadata associated with the receiver.
    ///
    /// This method provides access to the channel's metadata, such as its ID and name, for use in
    /// logging, debugging, and telemetry.
    ///
    /// # Returns
    /// A shared reference to the channel's metadata.
    // ss[related philosophy.zero-copy-discipline]
    fn meta_data(&self) -> Arc<ChannelMetaData>;
}

// ss[related philosophy.zero-copy-discipline]
impl<T: Send + Sync> RxMetaDataProvider for Mutex<Rx<T>> {
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        loop {
            if let Some(guard) = self.try_lock() {
                return Arc::clone(&guard.deref().channel_meta_data.meta_data);
            }
            std::thread::yield_now();
            error!("got stuck");
        }
    }
}

// ss[related philosophy.zero-copy-discipline]
impl<T: Send + Sync> RxMetaDataProvider for Arc<Mutex<Rx<T>>> {
    /// Retrieves metadata associated with the receiver.
    ///
    /// This implementation performs a lock-free lookup in the global metadata registry using the Arc's pointer address as a key. This avoids contention with the channel's data path and prevents deadlocks during telemetry collection.
    ///
    /// # Returns
    /// A shared reference to the channel's metadata, or a default instance if not found.
    // ss[related philosophy.zero-copy-discipline]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        let key = Arc::as_ptr(self) as usize;
        if let Some(meta) = crate::monitor::METADATA_REGISTRY.read().get(&key) {
            return Arc::clone(meta);
        }
        Arc::new(ChannelMetaData::default())
    }
}


/// Represents the outcome of a receive operation in a steady-state system.
///
/// This enum distinguishes between normal and stream-based receive operations, providing item and
/// byte counts for telemetry or logging purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// ss[related philosophy.zero-copy-discipline]
pub enum RxDone {
    /// Indicates a standard receive operation with the number of items received.
    Normal(usize),
    /// Indicates a stream receive operation with the number of items and bytes received.
    Stream(usize, usize),
}

// ss[related philosophy.zero-copy-discipline]
impl RxDone {
    /// Returns the number of items received.
    ///
    /// This method extracts the item count from either variant, providing a consistent way to access
    /// this information.
    ///
    /// # Returns
    /// The number of items as a `usize`.
    // ss[related philosophy.zero-copy-discipline]
    pub fn item_count(&self) -> usize {
        match *self {
            RxDone::Normal(count) => count,
            RxDone::Stream(first, _) => first,
        }
    }

    /// Returns the number of payload bytes received, if applicable.
    ///
    /// This method retrieves the byte count for stream operations, returning `None` for normal operations.
    ///
    /// # Returns
    /// `Some(usize)` for stream operations, `None` for normal operations.
    // ss[related philosophy.zero-copy-discipline]
    pub fn payload_count(&self) -> Option<usize> {
        match *self {
            RxDone::Normal(_) => None,
            RxDone::Stream(_, second) => Some(second),
        }
    }
}

// ss[related philosophy.zero-copy-discipline]
impl Deref for RxDone {
    // ss[related philosophy.structural-hierarchy]
    type Target = usize;

    /// Allows dereferencing to the item count.
    ///
    /// This enables treating `RxDone` as its item count in contexts where a `usize` is expected.
    // ss[related philosophy.zero-copy-discipline]
    fn deref(&self) -> &usize {
        match self {
            RxDone::Normal(count) => count,
            RxDone::Stream(first, _) => first,
        }
    }
}


#[cfg(test)]
// ss[related philosophy.zero-copy-discipline]
#[path = "steady_rx_tests.rs"]
mod steady_rx_tests;

#[path = "steady_rx_ops.rs"]
mod steady_rx_ops;

#[path = "steady_rx_bundle.rs"]
mod steady_rx_bundle;
#[allow(unused_imports)]
pub use steady_rx_bundle::*;
