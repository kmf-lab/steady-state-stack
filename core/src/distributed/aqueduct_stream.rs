//! Steady stream module for managing lazy-initialized Tx and Rx channels.
//! We use one stream per channel. We can have N streams as a const array
//! going into `aeron_publish` and N streams as a const array coming from
//! `aeron_subscribe`.

// ss[related distributed.aqueduct-stream]
use crate::core_tx::TxCore;
// ss[related philosophy.structural-hierarchy]
use crate::{channel_builder::ChannelBuilder, Rx, SteadyActor, Tx};
// ss[related philosophy.structural-hierarchy]
use ahash::AHashMap;
// ss[related distributed.aqueduct-stream]
use async_ringbuf::wrap::AsyncWrap;
// ss[related philosophy.structural-hierarchy]
use async_ringbuf::AsyncRb;
// ss[related philosophy.structural-hierarchy]
use futures_util::lock::{Mutex, MutexGuard, MutexLockFuture};
// ss[related distributed.aqueduct-stream]
use ringbuf::consumer::Consumer;
// ss[related philosophy.structural-hierarchy]
use ringbuf::producer::Producer;
// ss[related philosophy.structural-hierarchy]
use ringbuf::storage::Heap;
// ss[related distributed.aqueduct-stream]
use ringbuf::traits::{Observer, Split};
// ss[related philosophy.structural-hierarchy]
use std::collections::VecDeque;
// ss[related philosophy.structural-hierarchy]
use std::fmt::{Debug, Formatter};
// ss[related distributed.aqueduct-stream]
use std::num::NonZero;
// ss[related philosophy.structural-hierarchy]
use std::ops::Mul;
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;
// ss[related distributed.aqueduct-stream]
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use futures_timer::Delay;
// ss[related philosophy.structural-hierarchy]
use futures_util::select;
// ss[related distributed.aqueduct-stream]
use crate::core_rx::RxCore;
// ss[related philosophy.structural-hierarchy]
use crate::monitor::ChannelMetaData;
// ss[related philosophy.structural-hierarchy]
use crate::steady_rx::RxMetaDataProvider;
// ss[related distributed.aqueduct-stream]
use crate::steady_tx::TxMetaDataProvider;
// ss[related philosophy.structural-hierarchy]
use crate::core_exec;
// ss[related philosophy.structural-hierarchy]
use futures::future::FutureExt; // For .fuse()
// ss[related distributed.aqueduct-stream]
use futures::pin_mut;
// ss[related philosophy.structural-hierarchy]
use log::{error, trace};
// For pin_mut!

/// Type alias for the identifier used in Aeron, typically a 32-bit integer for stream or session IDs.
// ss[related distributed.aqueduct-stream]
pub type IdType = i32;


//////////////////////////////

/// Trait for items that can be transmitted or received over a stream, providing metadata and construction methods.
// ss[related distributed.aqueduct-stream]
pub trait StreamControlItem: Copy + Send + Sync + 'static {
    /// Creates a new instance for testing purposes with the specified length.
    // ss[related philosophy.structural-hierarchy]
    fn testing_new(length: i32) -> Self;

    /// Returns the length of the item in bytes.
    // ss[related distributed.aqueduct-stream]
    fn length(&self) -> i32;

    /// Constructs a new stream item from a defragmentation entry.
    // ss[related distributed.aqueduct-stream]
    fn from_defrag(defrag_entry: &Defrag<Self>) -> Self;
}

/// Represents an incoming stream fragment, typically part of a multi-part message, with metadata for session and timing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
// ss[depends stream.control-payload]
// ss[related distributed.aqueduct-stream]
pub struct StreamIngress {
    /// Length of the fragment in bytes.
    pub length: i32,
    /// Session identifier for the stream.
    pub session_id: IdType,
    /// Time when the fragment was received.
    pub arrival: Instant,
    /// Time when the fragment was fully processed.
    pub finished: Instant,
}

/// Implementation of default values for incoming stream fragments.
// ss[related distributed.aqueduct-stream]
impl Default for StreamIngress {
    // ss[related philosophy.structural-hierarchy]
    fn default() -> Self {
        let now = Instant::now();
        StreamIngress {
            length: 0,
            session_id: 0,
            arrival: now,
            finished: now,
        }
    }
}

/// Methods for creating and manipulating incoming stream fragments.
// ss[related distributed.aqueduct-stream]
impl StreamIngress {
    /// Creates a new incoming stream fragment with the specified parameters.
    ///
    /// Panics if the length is negative.
    // ss[related distributed.aqueduct-stream]
    pub fn new(length: i32, session_id: i32, arrival: Instant, finished: Instant) -> Self {
        assert!(length >= 0, "Fragment length cannot be negative");
        StreamIngress {
            length,
            session_id,
            arrival,
            finished,
        }
    }

    /// Creates a new fragment and returns it with an owned byte buffer.
    // ss[related distributed.aqueduct-stream]
    pub fn by_box(session_id: i32, arrival: Instant, finished: Instant, p0: &[u8]) -> (StreamIngress, Box<[u8]>) {
        (StreamIngress::new(p0.len() as i32, session_id, arrival, finished), p0.into())
    }

    /// Creates a new fragment and returns it with a reference to the input byte slice.
    // ss[related distributed.aqueduct-stream]
    pub fn by_ref(session_id: i32, arrival: Instant, finished: Instant, p0: &[u8]) -> (StreamIngress, &[u8]) {
        (StreamIngress::new(p0.len() as i32, session_id, arrival, finished), p0)
    }

    /// Alias for `by_ref`, creating a new fragment with a reference to the input byte slice.
    // ss[related distributed.aqueduct-stream]
    pub fn build(session_id: i32, arrival: Instant, finished: Instant, p0: &[u8]) -> (StreamIngress, &[u8]) {
        StreamIngress::by_ref(session_id, arrival, finished, p0)
    }
}

/// Implementation of stream control item functionality for incoming fragments.
// ss[related distributed.aqueduct-stream]
impl StreamControlItem for StreamIngress {
    // ss[related philosophy.structural-hierarchy]
    fn testing_new(length: i32) -> Self {
        StreamIngress {
            length,
            session_id: 0,
            arrival: Instant::now(),
            finished: Instant::now(),
        }
    }

    // ss[related distributed.aqueduct-stream]
    fn length(&self) -> i32 {
        self.length
    }

    // ss[related distributed.aqueduct-stream]
    fn from_defrag(defrag_entry: &Defrag<Self>) -> Self {
        StreamIngress {
            length: defrag_entry.running_length as i32,
            session_id: defrag_entry.session_id,
            arrival: defrag_entry.arrival.expect("defrag must have needed Instant"),
            finished: defrag_entry.finish.expect("defrag must have needed Instant"),
        }
    }
}

/// Represents an outgoing stream message, typically a single-part message with length metadata.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
// ss[depends stream.control-payload]
// ss[related distributed.aqueduct-stream]
pub struct StreamEgress {
    /// Length of the message in bytes.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) length: i32,
}

/// Methods for creating and manipulating outgoing stream messages.
// ss[related distributed.aqueduct-stream]
impl StreamEgress {
    /// Creates a new outgoing stream message and returns it with an owned byte buffer.
    // ss[related philosophy.structural-hierarchy]
    pub fn build(p0: &[u8]) -> (StreamEgress, Box<[u8]>) {
        StreamEgress::by_box(p0)
    }

    /// Creates a new outgoing stream message and returns it with an owned byte buffer.
    // ss[related distributed.aqueduct-stream]
    pub fn by_box(p0: &[u8]) -> (StreamEgress, Box<[u8]>) {
        (StreamEgress::new(p0.len() as i32), p0.into())
    }

    /// Creates a new outgoing stream message and returns it with a reference to the input byte slice.
    // ss[related distributed.aqueduct-stream]
    pub fn by_ref(p0: &[u8]) -> (StreamEgress, &[u8]) {
        (StreamEgress::new(p0.len() as i32), p0)
    }

    /// Creates a new outgoing stream message with the specified length.
    ///
    /// Panics if the length is negative.
    // ss[related distributed.aqueduct-stream]
    pub fn new(length: i32) -> Self {
        assert!(length >= 0, "Message length cannot be negative");
        StreamEgress { length }
    }
}

/// Implementation of stream control item functionality for outgoing messages.
// ss[related distributed.aqueduct-stream]
impl StreamControlItem for StreamEgress {
    // ss[related philosophy.structural-hierarchy]
    fn testing_new(length: i32) -> Self {
        StreamEgress { length }
    }

    // ss[related distributed.aqueduct-stream]
    fn length(&self) -> i32 {
        self.length
    }

    // ss[related distributed.aqueduct-stream]
    fn from_defrag(defrag_entry: &Defrag<Self>) -> Self {
        StreamEgress::new(defrag_entry.running_length as i32)
    }
}

/// Metadata for receiver stream channels, providing introspection for control and payload channels.
// ss[related distributed.aqueduct-stream]
pub struct StreamRxMetaData {
    /// Metadata for the control channel.
    pub control: RxChannelMetaDataWrapper,
    /// Metadata for the payload channel.
    pub payload: RxChannelMetaDataWrapper,
}

/// Wrapper for receiver channel metadata, providing access to channel information.
#[derive(Debug)]
// ss[related distributed.aqueduct-stream]
pub struct RxChannelMetaDataWrapper {
    /// The underlying channel metadata, wrapped in an Arc for thread-safe sharing.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) meta_data: Arc<ChannelMetaData>,
}

/// Implementation of metadata provider for receiver channel wrappers.
// ss[related distributed.aqueduct-stream]
impl RxMetaDataProvider for RxChannelMetaDataWrapper {
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        Arc::clone(&self.meta_data)
    }
}

/// Wrapper for transmitter channel metadata, providing access to channel information.
#[derive(Debug)]
// ss[related distributed.aqueduct-stream]
pub struct TxChannelMetaDataWrapper {
    /// The underlying channel metadata, wrapped in an Arc for thread-safe sharing.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) meta_data: Arc<ChannelMetaData>,
}

/// Implementation of metadata provider for transmitter channel wrappers.
// ss[related distributed.aqueduct-stream]
impl TxMetaDataProvider for TxChannelMetaDataWrapper {
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        Arc::clone(&self.meta_data)
    }
}

/// Constant defining the bitmask for rate collector indexing.
// ss[related distributed.aqueduct-stream]
pub const RATE_COLLECTOR_MASK: usize = 31;

/// Constant defining the length of the rate collector array.
// ss[related distributed.aqueduct-stream]
pub const RATE_COLLECTOR_LEN: usize = 32;


// ss[related distributed.aqueduct-stream]
#[path = "aqueduct_stream_tx.rs"]
mod aqueduct_stream_tx;
#[path = "aqueduct_stream_rx.rs"]
mod aqueduct_stream_rx;
pub use aqueduct_stream_tx::{StreamTx, Defrag};
pub use aqueduct_stream_rx::StreamRx;

/// Type alias for a thread-safe, mutex-protected receiver stream.
// ss[related distributed.aqueduct-stream]
pub type SteadyStreamRx<T> = Arc<Mutex<StreamRx<T>>>;

/// Type alias for a thread-safe, mutex-protected transmitter stream.
// ss[related distributed.aqueduct-stream]
pub type SteadyStreamTx<T> = Arc<Mutex<StreamTx<T>>>;

/// A lazy-initialized wrapper for stream channels, deferring construction until first use.
#[derive(Debug)]
// ss[related distributed.aqueduct-stream]
pub(crate) struct LazyStream<T: StreamControlItem> {
    /// The builder for the control channel, stored until the channel is constructed.
    control_builder: Mutex<Option<ChannelBuilder>>,
    /// The builder for the payload channel, stored until the channel is constructed.
    payload_builder: Mutex<Option<ChannelBuilder>>,
    /// The constructed transmitter and receiver channels, if initialized.
    channel: Mutex<Option<(SteadyStreamTx<T>, SteadyStreamRx<T>)>>,
}


/// A lazy-initialized wrapper for transmitter streams.
#[derive(Debug)]
// ss[related distributed.aqueduct-stream]
pub struct LazyStreamTx<T: StreamControlItem> {
    /// The underlying lazy stream channel.
    lazy_channel: Arc<LazyStream<T>>,
}


/// A lazy-initialized wrapper for receiver streams.
#[derive(Debug)]
// ss[related distributed.aqueduct-stream]
pub struct LazyStreamRx<T: StreamControlItem> {
    /// The underlying lazy stream channel.
    lazy_channel: Arc<LazyStream<T>>,
}


/// Implementation of metadata provider for receiver streams, selecting between control and payload metadata.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> RxMetaDataProvider for SteadyStreamRx<T> {
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        match self.try_lock() {
            Some(guard) => {
                if guard.spotlight_control {
                    guard.control_channel.channel_meta_data.meta_data()
                } else {
                    guard.payload_channel.channel_meta_data.meta_data()
                }
            }
            None => {
                let guard = core_exec::block_on(self.lock());
                if guard.spotlight_control {
                    guard.control_channel.channel_meta_data.meta_data()
                } else {
                    guard.payload_channel.channel_meta_data.meta_data()
                }
            }
        }
    }
}

/// Implementation of metadata provider for transmitter streams, selecting between control and payload metadata.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> TxMetaDataProvider for SteadyStreamTx<T> {
    // ss[related philosophy.structural-hierarchy]
    fn meta_data(&self) -> Arc<ChannelMetaData> {
        match self.try_lock() {
            Some(guard) => {
                if guard.spotlight_control {
                    guard.control_channel.channel_meta_data.meta_data()
                } else {
                    guard.payload_channel.channel_meta_data.meta_data()
                }
            }
            None => {
                let guard = core_exec::block_on(self.lock());
                if guard.spotlight_control {
                    guard.control_channel.channel_meta_data.meta_data()
                } else {
                    guard.payload_channel.channel_meta_data.meta_data()
                }
            }
        }
    }
}


#[cfg(test)]
// ss[related distributed.aqueduct-stream]
#[path = "aqueduct_stream_tests.rs"]
mod aqueduct_stream_tests;

#[cfg(test)]
#[path = "aqueduct_stream_proptest.rs"]
// ss[related distributed.aqueduct-stream]
mod aqueduct_stream_proptest;

#[path = "aqueduct_stream_lazy.rs"]
mod aqueduct_stream_lazy;
#[allow(unused_imports)]
pub(crate) use aqueduct_stream_lazy::*;

#[path = "aqueduct_stream_bundle.rs"]
mod aqueduct_stream_bundle;
#[allow(unused_imports)]
pub use aqueduct_stream_bundle::*;
