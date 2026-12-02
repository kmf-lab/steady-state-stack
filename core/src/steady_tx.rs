//! `Tx<T>`: the send end of a channel, with its metadata and the close on drop.

// ss[related channel.backpressure-never-drop]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use log::{error, warn};
// ss[related philosophy.structural-hierarchy]
use futures_util::{FutureExt};
// ss[related channel.backpressure-never-drop]
use std::any::type_name;
// ss[related philosophy.structural-hierarchy]
use std::backtrace::Backtrace;
// ss[related philosophy.structural-hierarchy]
use std::time::{Instant};
// ss[related channel.backpressure-never-drop]
use futures::channel::oneshot;
// ss[related philosophy.structural-hierarchy]
use futures_util::lock::{Mutex, MutexLockFuture};
// ss[related philosophy.structural-hierarchy]
use ringbuf::traits::Observer;
// ss[related channel.backpressure-never-drop]
use ringbuf::producer::Producer;
// ss[related philosophy.structural-hierarchy]
use futures_util::future::{select_all};
// ss[related philosophy.structural-hierarchy]
use std::fmt::Debug;
// ss[related channel.backpressure-never-drop]
use std::ops::Deref;
// ss[related philosophy.structural-hierarchy]
use std::thread;
// ss[related philosophy.structural-hierarchy]
use crate::{steady_config, ActorIdentity, SteadyTxBundle, TxBundle};
// ss[related channel.backpressure-never-drop]
use crate::channel_builder::InternalSender;
// ss[related philosophy.structural-hierarchy]
use crate::core_tx::TxCore;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{TxChannelMetaDataWrapper};
// ss[related channel.backpressure-never-drop]
use crate::monitor::{ChannelMetaData};
// ss[related philosophy.structural-hierarchy]
use crate::monitor_telemetry::SteadyTelemetrySend;
// ss[related philosophy.structural-hierarchy]
use crate::{MONITOR_UNKNOWN, MONITOR_NOT};

/// Represents a transmission channel for sending messages of type `T`.
///
/// This struct encapsulates the core functionality for transmitting messages within a steady-state actor system. It manages an internal ring buffer for queuing messages, tracks channel metadata for logging and telemetry, and provides mechanisms for lifecycle management, such as closing the channel and detecting shutdown signals. It is designed to support both synchronous and asynchronous workflows, ensuring reliable and efficient message delivery.
// ss[related channel.backpressure-never-drop]
pub struct Tx<T> {
    /// The internal sender that manages the ring buffer for message transmission.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) tx: InternalSender<T>,
    /// A wrapper around metadata for the channel, utilized for logging and telemetry purposes.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) channel_meta_data: TxChannelMetaDataWrapper,
    /// An index assigned for local monitoring, initialized upon first use of the channel.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) local_monitor_index: usize,
    /// The timestamp of the last error transmission, used to enforce rate-limiting on error logs.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_error_send: Instant,
    /// An optional sender for signaling that the channel has been closed, facilitating lifecycle control.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) make_closed: Option<oneshot::Sender<()>>,
    /// A receiver for detecting shutdown signals, enabling graceful termination of the channel.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) oneshot_shutdown: oneshot::Receiver<()>,
    /// Unique key for the global metadata registry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) registry_key: usize,
}

// ss[related channel.backpressure-never-drop]
impl<T> Drop for Tx<T> {
    // ss[related philosophy.structural-hierarchy]
    fn drop(&mut self) {
        if self.registry_key != 0 {
            crate::monitor::METADATA_REGISTRY.write().remove(&self.registry_key);
        }
    }
}

// ss[related channel.backpressure-never-drop]
impl<T> Debug for Tx<T> {
    /// Formats the `Tx` struct for debugging purposes.
    ///
    /// This implementation provides a basic representation of the struct. Future enhancements may include additional details for improved debugging visibility.
    // ss[related channel.backpressure-never-drop]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tx") // TODO: Enhance with more detailed information in the future.
    }
}

// Satisfy the trait for the raw struct
// ss[related channel.backpressure-never-drop]
impl<T> TxMetaDataProvider for Tx<T> {
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        Arc::clone(&self.channel_meta_data.meta_data)
    }
}

// ss[related channel.backpressure-never-drop]
impl<T> Tx<T> {

    /// Retrieves metadata for this transmitter in a single-element array.
    ///
    /// This provides consistency with bundle interfaces, allowing a single
    /// transmitter to be treated as a collection of metadata providers.
    // ss[related channel.backpressure-never-drop]
    pub fn meta_data(&self) -> [&dyn TxMetaDataProvider; 1] {
        [self as &dyn TxMetaDataProvider]
    }

    /// Retrieves the unique identifier assigned to this transmission channel.
    ///
    /// Each channel is assigned a distinct ID, which is useful for tracking, debugging, or associating telemetry data with specific channels.
    ///
    /// # Returns
    /// A `usize` representing the channel's unique identifier.
    // ss[related channel.backpressure-never-drop]
    pub fn id(&self) -> usize {
        self.channel_meta_data.meta_data.id
    }

    /// Signals that the channel is closed and will no longer accept new messages.
    ///
    /// This method marks the channel as closed in an idempotent manner, meaning multiple calls have the same effect as a single call. Once closed, new messages cannot be sent, though any queued messages may still be processed by the receiver.
    ///
    /// # Returns
    /// A `bool` indicating `true` if the channel was successfully marked as closed, `false` otherwise.
    // ss[related channel.backpressure-never-drop]
    pub fn mark_closed(&mut self) -> bool {
        self.shared_mark_closed();
        true
    }












}

/// Defines an interface for accessing metadata about a transmission channel.
///
/// This trait ensures that implementing types can provide metadata, such as channel ID and labels, for purposes like logging, debugging, or telemetry.
// ss[related channel.backpressure-never-drop]
pub trait TxMetaDataProvider: Debug {
    /// Retrieves the metadata associated with the transmission channel.
    ///
    /// This method provides a shared reference to the channel's metadata, ensuring thread-safe access to its details.
    ///
    /// # Returns
    /// An atomically reference-counted pointer (`Arc`) to the channel's metadata.
    // ss[related channel.backpressure-never-drop]
    fn meta_data(&self) -> Arc<ChannelMetaData>;
}

// ss[related channel.backpressure-never-drop]
impl<T: Send + Sync> TxMetaDataProvider for Mutex<Tx<T>> {
    /// Retrieves the metadata for a transmission channel wrapped in a `Mutex`.
    ///
    /// This implementation attempts to acquire the mutex lock to access the channel's metadata, retrying with a yield if the lock is unavailable. It logs an error if the lock cannot be obtained after numerous attempts, indicating a potential contention issue.
    ///
    /// # Returns
    /// An `Arc` pointing to the channel's metadata.
    // ss[related channel.backpressure-never-drop]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        let mut count = 0;
        loop {
            if let Some(guard) = self.try_lock() {
                return Arc::clone(&guard.deref().channel_meta_data.meta_data);
            }
            thread::yield_now();
            count += 1;

            // Logs an error if the lock cannot be acquired after many attempts, aiding in diagnosing lock contention.
            if 10000 == count {
                let backtrace = Backtrace::capture();
                error!("{:?}", backtrace);
                error!("got stuck on meta_data, unable to get lock on ChannelMetaData");
            }
        }
    }
}

// ss[related channel.backpressure-never-drop]
impl<T: Send + Sync> TxMetaDataProvider for Arc<Mutex<Tx<T>>> {
    /// Retrieves the metadata for a transmission channel wrapped in an `Arc<Mutex>`.
    ///
    /// This implementation performs a lock-free lookup in the global metadata registry using the Arc's pointer address as a key. This avoids contention with the channel's data path and prevents deadlocks during telemetry collection.
    ///
    /// # Returns
    /// An `Arc` pointing to the channel's metadata, or a default instance if not found.
    // ss[related channel.backpressure-never-drop]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        let key = Arc::as_ptr(self) as usize;
        if let Some(meta) = crate::monitor::METADATA_REGISTRY.read().get(&key) {
            return Arc::clone(meta);
        }
        Arc::new(ChannelMetaData::default())
    }
}


/// Represents the result of a transmission operation in a steady-state system.
///
/// This enum distinguishes between standard and stream-based transmission outcomes, tracking the number of items sent and, for streams, the number of bytes transmitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// ss[related channel.backpressure-never-drop]
pub enum TxDone {
    /// Represents a standard transmission with the count of items sent.
    Normal(usize),
    /// Represents a stream transmission with counts of items and bytes sent.
    Stream(usize, usize),
}

// ss[related channel.backpressure-never-drop]
impl TxDone {
    /// Retrieves the number of items sent during the transmission.
    ///
    /// This method provides a unified way to access the item count, applicable to both normal and stream variants.
    ///
    /// # Returns
    /// A `usize` representing the number of items sent.
    // ss[related channel.backpressure-never-drop]
    pub fn item_count(&self) -> usize {
        match *self {
            TxDone::Normal(count) => count,
            TxDone::Stream(first, _) => first,
        }
    }

    /// Retrieves the number of payload bytes sent, if applicable.
    ///
    /// This method returns the byte count for stream transmissions, or `None` for standard transmissions where byte count is not tracked.
    ///
    /// # Returns
    /// An `Option<usize>` containing the byte count for stream operations, or `None` for normal operations.
    // ss[related channel.backpressure-never-drop]
    pub fn payload_count(&self) -> Option<usize> {
        match *self {
            TxDone::Normal(_) => None,
            TxDone::Stream(_, second) => Some(second),
        }
    }
}

// ss[related channel.backpressure-never-drop]
impl Deref for TxDone {
    // ss[related philosophy.structural-hierarchy]
    type Target = usize;

    /// Allows dereferencing to the item count of the transmission.
    ///
    /// This implementation enables `TxDone` to be used as a `usize` representing the item count in contexts where such dereferencing is supported.
    // ss[related channel.backpressure-never-drop]
    fn deref(&self) -> &usize {
        match self {
            TxDone::Normal(count) => count,
            TxDone::Stream(first, _) => first,
        }
    }
}

// Smoke tests for LazySteadyTx and LazySteadyRx to verify basic functionality.
#[cfg(test)]
// ss[related channel.backpressure-never-drop]

// Smoke tests for LazySteadyTx and LazySteadyRx.
#[cfg(test)]
// ss[related channel.backpressure-never-drop]
#[path = "steady_tx_lazy_tests.rs"]
mod steady_lazy_tests;

#[cfg(test)]
// ss[related channel.backpressure-never-drop]
#[path = "steady_tx_done_tests.rs"]
mod tx_done_tests;


#[path = "steady_tx_bundle.rs"]
mod steady_tx_bundle;
#[allow(unused_imports)]
pub use steady_tx_bundle::*;

#[path = "steady_tx_ops.rs"]
mod steady_tx_ops;
