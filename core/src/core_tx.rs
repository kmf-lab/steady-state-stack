//! The `TxCore` contract that every sender implements: send, send slices, and report vacant space.

// ss[related channel.backpressure-never-drop]
use ringbuf::traits::Raw as _; // ringbuf 0.6: advance_read_index/advance_write_index live on Raw
use std::fmt::Debug;
// ss[related philosophy.structural-hierarchy]
use log::{error, trace, warn};
// ss[related philosophy.structural-hierarchy]
use futures_util::{select, FutureExt};
// ss[related channel.backpressure-never-drop]
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use futures::pin_mut;
// ss[related philosophy.structural-hierarchy]
use futures_timer::Delay;
// ss[related channel.backpressure-never-drop]
use ringbuf::traits::Observer;
// ss[related philosophy.structural-hierarchy]
use futures_util::future::{FusedFuture};
// ss[related philosophy.structural-hierarchy]
use async_ringbuf::producer::AsyncProducer;
// ss[related channel.backpressure-never-drop]
use ringbuf::producer::Producer;
// ss[related philosophy.structural-hierarchy]
use crate::monitor_telemetry::SteadyTelemetrySend;
// ss[related philosophy.structural-hierarchy]
use crate::steady_tx::TxDone;
// ss[related channel.backpressure-never-drop]
use crate::{steady_config, ActorIdentity, SendOutcome, SendSaturation, Tx, MONITOR_NOT, MONITOR_UNKNOWN};
// ss[related philosophy.structural-hierarchy]
use crate::yield_now;

/// Trait defining the core functionality for transmitting data in a steady-state system.
///
/// This trait provides a standardized interface for sending messages, managing channel state,
/// and interacting with telemetry in a steady-state actor system. It is designed to be implemented
/// by types that handle data transmission, such as standard channels (`Tx<T>`) and stream-based
/// channels (`StreamTx<StreamControlItem>`). The trait supports both synchronous and asynchronous
/// operations, as well as zero-copy mechanisms through slice-based methods.
// ss[related channel.backpressure-never-drop]
pub trait TxCore {
    /// The type of message that can be sent into the channel.
    // ss[related philosophy.structural-hierarchy]
    type MsgIn<'a>;

    /// The type of message that comes out of the channel.
    // ss[related channel.backpressure-never-drop]
    type MsgOut;

    /// The type used to represent the size or count of messages, typically `usize` for standard
    /// channels or a tuple for streams.
    // ss[related channel.backpressure-never-drop]
    type MsgSize: Copy + Debug;

    /// The type for a slice of messages to be sent, used in zero-copy operations.
    // ss[related channel.backpressure-never-drop]
    type SliceSource<'b> where Self::MsgOut: 'b;

    /// The type for the target slices where messages are written, typically for zero-copy writes.
    // ss[related channel.backpressure-never-drop]
    type SliceTarget<'a> where Self: 'a;

    /// Marks the channel as closed, preventing further sends.
    ///
    /// This method signals that no more messages will be transmitted, often by notifying receivers
    /// through an oneshot channel. It always returns `true` to indicate the request was processed.
    // ss[related channel.backpressure-never-drop]
    fn shared_mark_closed(&mut self);

    /// Sends messages from an iterator until the channel is full.
    ///
    /// This method processes messages from the provided iterator without blocking, stopping when
    /// the channel reaches capacity. It returns the number of messages successfully sent.
    // ss[related channel.backpressure-never-drop]
    fn shared_send_iter_until_full<'a, I: Iterator<Item = Self::MsgIn<'a>>>(&mut self, iter: I) -> usize;

    /// Determines whether it is time to perform periodic logging.
    ///
    /// This method checks if a sufficient amount of time has elapsed since the last log, based on
    /// a predefined interval, to decide if logging should occur.
    // ss[related channel.backpressure-never-drop]
    fn log_perodic(&mut self) -> bool;

    /// Returns a value representing a single unit for message counting.
    ///
    /// For standard channels, this typically returns `1`. For stream channels, it may return a tuple
    /// representing one control item and an estimated payload size.
    // ss[related channel.backpressure-never-drop]
    fn one(&self) -> Self::MsgSize;

    /// Increments telemetry data based on the number of messages sent.
    ///
    /// This method updates the telemetry based on the `TxDone` value, expecting `Normal` for
    /// standard channels and logging a warning if `Stream` is received unexpectedly.
    // ss[related channel.backpressure-never-drop]
    fn telemetry_inc<const LEN: usize>(&mut self, done_count: TxDone, tel: &mut SteadyTelemetrySend<LEN>);

    /// Notifies or resets the monitor, typically by setting a monitor index to a predefined value.
    ///
    /// This method is used to disable or reset monitoring activity for the channel.
    // ss[related channel.backpressure-never-drop]
    fn monitor_not(&mut self);

    /// Returns the capacity of the channel.
    ///
    /// This method provides the total number of messages the channel can hold.
    // ss[related channel.backpressure-never-drop]
    fn shared_capacity(&self) -> Self::MsgSize;

    /// Returns true if the size will fit into the capacity
    // ss[related channel.backpressure-never-drop]
    fn shared_capacity_for(&self, size: Self::MsgSize) -> bool;

    // ss[impl channel.backpressure-never-drop]
    /// Checks if the channel is full.
    ///
    /// Returns `true` if the channel has reached its capacity and cannot accept more messages.
    // ss[related channel.backpressure-never-drop]
    fn shared_is_full(&self) -> bool;

    /// Checks if the channel is empty.
    ///
    /// Returns `true` if there are no messages currently in the channel.
    // ss[related channel.backpressure-never-drop]
    fn shared_is_empty(&self) -> bool;

    /// Returns the number of vacant units in the channel.
    ///
    /// This method indicates how many more messages can be sent before the channel is full.
    // ss[related channel.backpressure-never-drop]
    fn shared_vacant_units(&self) -> Self::MsgSize;

    /// Return true if this message size will fit in the vacant space
    // ss[related channel.backpressure-never-drop]
    fn shared_vacant_units_for(&self, size: Self::MsgSize) -> bool;

    /// Waits for either shutdown or for a specified number of units to become vacant.
    ///
    /// This asynchronous method returns `true` if the specified number of units became available,
    /// or `false` if a shutdown signal was received instead.
    #[allow(async_fn_in_trait)]
    // ss[related channel.backpressure-never-drop]
    async fn shared_wait_shutdown_or_vacant_units(&mut self, count: Self::MsgSize) -> bool;

    /// Waits until a specified number of units become vacant.
    ///
    /// This asynchronous method blocks until the channel has enough free space to accommodate
    /// the requested number of units, returning `true` when the condition is met.
    #[allow(async_fn_in_trait)]
    // ss[related channel.backpressure-never-drop]
    async fn shared_wait_vacant_units(&mut self, count: Self::MsgSize) -> bool;

    /// Waits for the channel to become empty or for a shutdown signal.
    ///
    /// This asynchronous method returns `true` if the channel empties, or `false` if a shutdown
    /// is triggered before the channel becomes empty.
    #[allow(async_fn_in_trait)]
    // ss[related channel.backpressure-never-drop]
    async fn shared_wait_empty(&mut self) -> bool;

    /// Advances the write index by a specified number of units.
    ///
    /// This method is used in zero-copy operations to manually update the write position after
    /// directly writing to the channel's buffer. It returns a `TxDone` value indicating the
    /// number of units advanced.
    // ss[related channel.backpressure-never-drop]
    fn shared_advance_index(&mut self, request: Self::MsgSize) -> TxDone;

    /// Sends a slice of messages to the channel.
    ///
    /// This method attempts to send all messages in the provided slice, returning a `TxDone`
    /// value with the number of items successfully sent.
    // ss[related channel.backpressure-never-drop]
    fn shared_send_slice(&mut self, source: Self::SliceSource<'_>) -> TxDone where Self::MsgOut: Copy;

    /// Provides direct access to the vacant slices of the channel for zero-copy writing.
    ///
    /// This method returns the writable portions of the channel's buffer, allowing direct
    /// manipulation of the underlying memory.
    // ss[related channel.backpressure-never-drop]
    fn shared_poke_slice(&mut self) -> Self::SliceTarget<'_>;

    /// Attempts to send a single message without blocking.
    ///
    /// Returns `Ok(TxDone)` if the message was sent successfully, or `Err(Self::MsgOut)` if
    /// the channel is full and the message could not be sent.
    // ss[related channel.backpressure-never-drop]
    fn shared_try_send(&mut self, msg: Self::MsgIn<'_>) -> Result<TxDone, Self::MsgOut>;

    /// Core asynchronous send method with support for timeouts.
    ///
    /// This method attempts to send a message asynchronously, applying the specified saturation
    /// strategy if the channel is full and respecting an optional timeout. It returns a `SendOutcome`
    /// indicating success or failure.
    #[allow(async_fn_in_trait)]
    // ss[related channel.backpressure-never-drop]
    async fn shared_send_async_core(
        &mut self,
        msg: Self::MsgIn<'_>,
        ident: ActorIdentity,
        saturation: SendSaturation,
        timeout: Option<Duration>,
    ) -> SendOutcome<Self::MsgOut>;

    /// Asynchronous send with an optional timeout.
    ///
    /// This method delegates to `shared_send_async_core`, providing a convenient interface for
    /// sending with a timeout parameter.
    #[allow(async_fn_in_trait)]
    // ss[related channel.backpressure-never-drop]
    async fn shared_send_async_timeout(
        &mut self,
        msg: Self::MsgIn<'_>,
        ident: ActorIdentity,
        saturation: SendSaturation,
        timeout: Option<Duration>,
    ) -> SendOutcome<Self::MsgOut>;

    /// Asynchronous send without a timeout.
    ///
    /// This method delegates to `shared_send_async_core` with no timeout, offering a simpler
    /// interface for non-time-sensitive sends.
    #[allow(async_fn_in_trait)]
    // ss[related channel.backpressure-never-drop]
    async fn shared_send_async(
        &mut self,
        msg: Self::MsgIn<'_>,
        ident: ActorIdentity,
        saturation: SendSaturation,
    ) -> SendOutcome<Self::MsgOut>;

    /// Handles the completion of sending one message.
    ///
    /// This method returns a `TxDone` value indicating the result of sending a single message,
    /// typically used to report the number of items or bytes sent.
    // ss[related channel.backpressure-never-drop]
    fn done_one(&self, one: &Self::MsgIn<'_>) -> TxDone;
}


// Unit-tests for the combined TxCore / RxCore behavior


#[cfg(test)]
// ss[related channel.backpressure-never-drop]
#[path = "core_tx_tests.rs"]
mod core_tx_tests;

#[path = "core_tx_impl.rs"]
mod core_tx_impl;
#[allow(unused_imports)]
pub(crate) use core_tx_impl::*;
