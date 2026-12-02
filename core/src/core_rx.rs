//! The `RxCore` contract and the slice views (`DoubleSlice`, `QuadSlice`) that receivers use to read without copy.

// ss[related philosophy.zero-copy-discipline]
use ringbuf::traits::Raw as _; // ringbuf 0.6: advance_read_index/advance_write_index live on Raw
use std::fmt::Debug;
// ss[related philosophy.structural-hierarchy]
use log::*;
// ss[related philosophy.structural-hierarchy]
use futures_util::{select, task};
// ss[related philosophy.zero-copy-discipline]
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use ringbuf::traits::Observer;
// ss[related philosophy.zero-copy-discipline]
use futures_util::future::FusedFuture;
// ss[related philosophy.structural-hierarchy]
use async_ringbuf::consumer::AsyncConsumer;
// ss[related philosophy.structural-hierarchy]
use futures_timer::Delay;
// ss[related philosophy.zero-copy-discipline]
use ringbuf::consumer::Consumer;
// ss[related philosophy.structural-hierarchy]
use crate::monitor_telemetry::SteadyTelemetrySend;
// ss[related philosophy.structural-hierarchy]
use crate::{steady_config, Rx, MONITOR_NOT};
// ss[related philosophy.zero-copy-discipline]
use crate::distributed::aqueduct_stream::{StreamControlItem};
// ss[related philosophy.structural-hierarchy]
use crate::steady_rx::RxDone;
// ss[related philosophy.structural-hierarchy]
use futures_util::FutureExt;
// ss[related philosophy.zero-copy-discipline]
use crate::yield_now;

/// Count one peek of the current head so every message hits `is_showstopper`
/// after the same number of peeks.
///
/// The first peek after `take_count` changes is the first look at the new head
/// and counts as one. Later peeks of that same head increment. An empty peek
/// clears the counter. Resetting to zero on the transition peek made later
/// messages need one extra peek before showstopper detection.
// ss[impl philosophy.zero-copy-discipline]
pub(crate) fn note_peek_repeat(
    peek_repeats: &AtomicUsize,
    take_count: &AtomicU32,
    cached_take_count: &AtomicU32,
    saw_item: bool,
) {
    if !saw_item {
        peek_repeats.store(0, Ordering::Relaxed);
        return;
    }
    let take = take_count.load(Ordering::Relaxed);
    let cached = cached_take_count.load(Ordering::Relaxed);
    if cached != take {
        peek_repeats.store(1, Ordering::Relaxed);
        cached_take_count.store(take, Ordering::Relaxed);
    } else {
        peek_repeats.fetch_add(1, Ordering::Relaxed);
    }
}

/// Trait providing an interface for working with a pair of slices as a unified data source.
///
/// This trait enables iteration, conversion to a vector, and length calculation over two slices
/// of the same type, typically used to represent the readable portions of a ring buffer in a
/// steady-state system. It supports zero-copy operations by allowing direct access to the data.
// ss[related philosophy.zero-copy-discipline]
pub trait DoubleSlice<'a, T: 'a> {
    /// Returns an iterator over the combined elements of both slices.
    ///
    /// This method provides a way to iterate over all items in the two slices as a single sequence.
    // ss[related philosophy.zero-copy-discipline]
    fn as_iter(&'a self) -> Box<dyn Iterator<Item = &'a T> + 'a>;

    /// Converts the combined contents of both slices into a single vector.
    ///
    /// This method creates a new vector containing all elements from both slices in order,
    /// requiring the type `T` to be cloneable.
    // ss[related philosophy.zero-copy-discipline]
    fn to_vec(&self) -> Vec<T> where T: Clone;

    /// Returns the total number of elements across both slices.
    ///
    /// This method calculates the combined length of the two slices.
    // ss[related philosophy.zero-copy-discipline]
    fn total_len(&self) -> usize;
}

/// Implementation of `DoubleSlice` for a pair of slices.
///
/// This implementation treats two slices as a single contiguous data source, supporting iteration,
/// vector conversion, and length calculation.
// ss[related philosophy.zero-copy-discipline]
impl<'a, T: 'a> DoubleSlice<'a, T> for (&'a [T], &'a [T]) {
    // ss[related philosophy.structural-hierarchy]
    fn as_iter(&'a self) -> Box<dyn Iterator<Item = &'a T> + 'a> {
        Box::new(self.0.iter().chain(self.1.iter()))
    }
    // ss[related philosophy.zero-copy-discipline]
    fn to_vec(&self) -> Vec<T> where T: Clone {
        let mut v = Vec::with_capacity(self.0.len() + self.1.len());
        v.extend_from_slice(self.0);
        v.extend_from_slice(self.1);
        v
    }
    // ss[related philosophy.zero-copy-discipline]
    fn total_len(&self) -> usize {
        self.0.len() + self.1.len()
    }
}

/// Trait for copying data from a pair of slices into a single target slice.
///
/// This trait defines a method to efficiently copy data from two source slices into a mutable
/// target slice, typically used in batch operations within a steady-state system.
// ss[related philosophy.zero-copy-discipline]
pub trait DoubleSliceCopy<'a, T: 'a> {
    /// Copies data from the pair of slices into the provided target slice.
    ///
    /// This method fills the target slice with as many elements as possible from the two source
    /// slices, returning the number of items copied. It is designed for efficient data transfer
    /// and requires the type `T` to be copyable.
    // ss[related philosophy.zero-copy-discipline]
    fn copy_into_slice(&self, target: &mut [T]) -> RxDone where T: Copy;
}

/// Implementation of `DoubleSliceCopy` for a pair of slices.
///
/// This implementation handles copying from two source slices into a single target slice,
/// ensuring the target is filled to its capacity or until the source data is exhausted.
// ss[related philosophy.zero-copy-discipline]
impl<'a, T: 'a> DoubleSliceCopy<'a, T> for (&'a [T], &'a [T]) {
    // ss[related philosophy.structural-hierarchy]
    fn copy_into_slice(&self, target: &mut [T]) -> RxDone where T: Copy {
        let (a, b) = *self;
        let mut copied = 0;

        let n = a.len().min(target.len());
        if n > 0 {
            target[..n].copy_from_slice(&a[..n]);
            copied += n;
        }

        if copied < target.len() {
            let m = b.len().min(target.len() - copied);
            if m > 0 {
                target[copied..copied + m].copy_from_slice(&b[..m]);
                copied += m;
            }
        }

        RxDone::Normal(copied)
    }
}


/// Trait defining the core functionality for receiving data in a steady-state system.
///
/// This trait provides a standardized interface for receiving messages, managing channel state,
/// and interacting with telemetry in a steady-state actor system. It is designed to be implemented
/// by types that handle data reception, such as standard channels (`Rx<T>`) and stream-based
/// channels (`StreamRx<StreamControlItem>`). The trait supports both synchronous and asynchronous
/// operations, as well as zero-copy mechanisms through slice-based methods.
// ss[related philosophy.zero-copy-discipline]
pub trait RxCore {
    /// The type of message item stored in the channel.
    // ss[related philosophy.structural-hierarchy]
    type MsgItem;

    /// The type of message that is taken out of the channel.
    // ss[related philosophy.zero-copy-discipline]
    type MsgOut;

    /// The type used to peek at a message without removing it.
    // ss[related philosophy.zero-copy-discipline]
    type MsgPeek<'a> where Self: 'a;

    /// The type used to represent the size or count of messages, typically `usize` for standard
    /// channels or a tuple for streams.
    // ss[related philosophy.zero-copy-discipline]
    type MsgSize: Copy + Debug;

    /// The type for a slice of messages to be peeked at, used in zero-copy operations.
    // ss[related philosophy.zero-copy-discipline]
    type SliceSource<'a> where Self: 'a;

    /// The type for the target slice where messages are copied during take operations.
    // ss[related philosophy.zero-copy-discipline]
    type SliceTarget<'b> where Self::MsgOut: 'b;

    /// Copies available messages from the channel into the provided target slice.
    ///
    /// This method attempts to fill the target slice with messages from the channel, returning
    /// the number of messages copied. It is used for efficient batch processing and requires
    /// the message item type to be copyable.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_take_slice(&mut self, target: Self::SliceTarget<'_>) -> RxDone where Self::MsgItem: Copy;

    /// Provides direct access to the available slices of the channel for zero-copy peeking.
    ///
    /// This method returns the readable portions of the channel’s buffer, allowing direct access
    /// to the underlying memory without copying.
    // ss[impl philosophy.zero-copy-discipline]
    fn shared_peek_slice(&mut self) -> Self::SliceSource<'_>;

    /// Returns a value representing a single unit for message counting.
    ///
    /// For standard channels, this typically returns `1`. For stream channels, it may return a tuple
    /// representing one control item and an estimated payload size.
    // ss[related philosophy.zero-copy-discipline]
    fn one(&self) -> Self::MsgSize;

    /// Asynchronously peeks at the next message with an optional timeout.
    ///
    /// This method waits for a message to become available or for a shutdown signal, returning
    /// a reference to the message if available within the timeout period.
    #[allow(async_fn_in_trait)]
    // ss[related philosophy.zero-copy-discipline]
    async fn shared_peek_async_timeout(&mut self, timeout: Option<Duration>) -> Option<Self::MsgPeek<'_>>;

    /// Increments telemetry data based on the number of messages received.
    ///
    /// This method updates the telemetry system with the count of messages or bytes received,
    /// depending on the channel type and the provided `RxDone` value.
    // ss[related philosophy.zero-copy-discipline]
    fn telemetry_inc<const LEN: usize>(&mut self, done_count: RxDone, tel: &mut SteadyTelemetrySend<LEN>);

    /// Notifies or resets the monitor, typically by setting a monitor index to a predefined value.
    ///
    /// This method is used to disable or reset monitoring activity for the channel.
    // ss[related philosophy.zero-copy-discipline]
    fn monitor_not(&mut self);

    /// Returns the capacity of the channel.
    ///
    /// This method provides the total number of messages the channel can hold.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_capacity(&self) -> Self::MsgSize;

    /// returns true if size is less than or equal to the capacity
    // ss[related philosophy.zero-copy-discipline]
    fn shared_capacity_for(&self, size: Self::MsgSize) -> bool;

    /// Determines whether it is time to perform periodic logging.
    ///
    /// This method checks if a sufficient amount of time has elapsed since the last log, based on
    /// a predefined interval, to decide if logging should occur.
    // ss[related philosophy.zero-copy-discipline]
    fn log_periodic(&mut self) -> bool;

    /// Checks if the channel is empty.
    ///
    /// Returns `true` if there are no messages currently in the channel.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_is_empty(&self) -> bool;

    /// Returns the number of available units in the channel.
    ///
    /// This method indicates how many messages are ready to be taken from the channel.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_avail_units(&mut self) -> Self::MsgSize;

    /// returns true if the message size is less than or equal to the available count
    // ss[related philosophy.zero-copy-discipline]
    fn shared_avail_units_for(&mut self, size: Self::MsgSize) -> bool;

    /// Waits for either shutdown or for a specified number of units to become available.
    ///
    /// This asynchronous method returns `true` if the specified number of units became available,
    /// or `false` if a shutdown signal was received instead.
    #[allow(async_fn_in_trait)]
    // ss[related philosophy.zero-copy-discipline]
    async fn shared_wait_shutdown_or_avail_units(&mut self, count: Self::MsgSize) -> bool;

    /// Waits for either the channel to close or for a specified number of units to become available.
    ///
    /// This method returns `true` if the units became available, or `false` if the channel was closed
    /// before the units were available.
    #[allow(async_fn_in_trait)]
    // ss[related philosophy.zero-copy-discipline]
    async fn shared_wait_closed_or_avail_units(&mut self, size: usize) -> bool;

    /// using the count of messages which we have capacity for, the items_count is adjusted to fit.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_validate_capacity_items(&self, items_count: usize) -> usize;

    /// avail items count only; this is just the count of messages, nothing else.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_avail_items_count(&mut self) -> usize;

    /// Waits until a specified number of units become available.
    ///
    /// This asynchronous method blocks until the channel has at least the requested number of units,
    /// returning `true` when the condition is met.
    #[allow(async_fn_in_trait)]
    // ss[related philosophy.zero-copy-discipline]
    async fn shared_wait_avail_units(&mut self, size: Self::MsgSize) -> bool;

    /// Attempts to take a single message from the channel without blocking.
    ///
    /// Returns `Some((RxDone, Self::MsgOut))` if a message was taken, or `None` if the channel is empty.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_try_take(&mut self) -> Option<(RxDone, Self::MsgOut)>;

    /// Advances the read index by a specified number of units.
    ///
    /// This method is used in zero-copy operations to manually update the read position after
    /// directly accessing the channel’s buffer. It returns an `RxDone` value indicating the
    /// number of units advanced.
    // ss[related philosophy.zero-copy-discipline]
    fn shared_advance_index(&mut self, request: Self::MsgSize) -> RxDone;

    /// Checks if the channel is both closed and empty.
    ///
    /// This method returns `true` if the channel has been closed and contains no more messages,
    /// indicating that no further data will be received.
    // ss[related philosophy.zero-copy-discipline]
    fn is_closed_and_empty(&mut self) -> bool;
}


/// Unit tests for asynchronous operations in `RxCore` implementations.
///
/// This module contains tests to verify the correctness of asynchronous methods in the `RxCore`
/// trait, focusing on peeking, waiting for available units, and handling shutdown or closure scenarios.
#[cfg(test)]
// ss[related philosophy.zero-copy-discipline]
#[cfg(test)]
// ss[related philosophy.zero-copy-discipline]
#[path = "core_rx_async_tests.rs"]
mod core_rx_async_tests;


#[cfg(test)]
#[path = "core_rx_slice_proptest.rs"]
// ss[related philosophy.zero-copy-discipline]
mod core_rx_slice_proptest;

#[path = "core_rx_impl.rs"]
mod core_rx_impl;
#[allow(unused_imports)]
pub(crate) use core_rx_impl::*;

#[path = "core_rx_slices.rs"]
mod core_rx_slices;
#[allow(unused_imports)]
pub use core_rx_slices::*;
