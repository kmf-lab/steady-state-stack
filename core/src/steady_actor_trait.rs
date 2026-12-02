//! Part of `core/src/steady_actor.rs`: the SteadyActor trait: the full actor API that shadow and spotlight implement.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Trait for all steady actors, providing core actor and channel operations.
///
/// This trait is designed for single-threaded actor execution, and assumes
/// that all types passed between actors are `Send + Sync`.
#[allow(async_fn_in_trait)]
// ss[related actor.run-dispatcher]
pub trait SteadyActor {
    /// Returns the frame rate in milliseconds for this actor.
    // ss[related philosophy.structural-hierarchy]
    fn frame_rate_ms(&self) -> u64;

    /// which regeneration is this actor. starts at zero and goes up each time the actor is restarted.
    // ss[related actor.run-dispatcher]
    fn regeneration(&self) -> u32;

    /// Returns an optional reference to the Aeron media driver.
    // ss[related actor.run-dispatcher]
    fn aeron_media_driver(&self) -> Option<Arc<Mutex<Aeron>>>;

    // ss[impl philosophy.structural-hierarchy]
    // ss[impl testing.stage-manager-integration]
    /// Runs the actor in a simulated environment with the provided simulation runners.
    // ss[related philosophy.structural-hierarchy]
    async fn simulated_behavior(
        self,
        sims: Vec<&dyn IntoSimRunner<Self>>,
    ) -> Result<(), Box<dyn Error>>;

    /// Sets the log level for the entire application.
    // ss[related actor.run-dispatcher]
    fn loglevel(&self, loglevel: crate::LogLevel);

    /// Relays telemetry data to endpoints, throttling if called too frequently.
    ///
    /// Returns `true` if data was sent, `false` if throttled.
    // ss[related actor.run-dispatcher]
    fn relay_stats_smartly(&mut self) -> bool;

    /// Relays all collected telemetry data to endpoints, ignoring throttling.
    ///
    /// May overload telemetry if called too frequently.
    // ss[related actor.run-dispatcher]
    fn relay_stats(&mut self);

    /// Periodically relays telemetry data at the specified interval.
    ///
    /// Returns `true` if the full interval elapsed, `false` if interrupted by shutdown.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn relay_stats_periodic(&mut self, duration_rate: Duration) -> bool;

    /// Checks if the actor's liveliness state matches any of the provided states.
    ///
    /// Returns `true` if a match is found.
    // ss[related actor.run-dispatcher]
    fn is_liveliness_in(&self, target: &[GraphLivelinessState]) -> bool;

    /// Returns `true` if the actor is in the "building" liveliness state.
    // ss[related actor.run-dispatcher]
    fn is_liveliness_building(&self) -> bool;

    /// Returns `true` if the actor is in the "running" liveliness state.
    // ss[related actor.run-dispatcher]
    fn is_liveliness_running(&self) -> bool;

    /// Returns `true` if the actor is in the "stop requested" liveliness state.
    // ss[related actor.run-dispatcher]
    fn is_liveliness_stop_requested(&self) -> bool;

    /// Returns an optional shutdown timeout duration if the actor is shutting down.
    // ss[related actor.run-dispatcher]
    fn is_liveliness_shutdown_timeout(&self) -> Option<Duration>;

    /// Flushes defragmented messages from the given transmitters and defrag state.
    ///
    /// Returns a tuple of (messages flushed, fragments flushed, optional error code).
    // ss[related actor.run-dispatcher]
    fn flush_defrag_messages<S: StreamControlItem>(
        &mut self,
        item: &mut Tx<S>,
        data: &mut Tx<u8>,
        defrag: &mut Defrag<S>,
    ) -> (u32, u32, Option<i32>);

    /// Waits for a consistent periodic interval between calls, accounting for work time.
    ///
    /// Returns `true` if the full interval elapsed, `false` if interrupted by shutdown.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_periodic(&self, duration_rate: Duration) -> bool;
    /// Waits for a fixed interval between calls, regardless of work time.
    ///
    /// Returns `true` if the full interval elapsed, `false` if interrupted by shutdown.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_timeout(&self, timeout: Duration) -> bool;

    /// Asynchronously waits for the specified duration.
    // ss[related actor.run-dispatcher]
    async fn wait(&self, duration: Duration);

    /// Waits until at least `count` units are available in the receiver.
    ///
    /// Returns `true` if available, `false` if interrupted.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_avail<T: RxCore>(&self, this: &mut T, size: usize) -> bool;

    /// Waits until at least `count` units are available in a bundle of receivers.
    ///
    /// Returns `true` if available, `false` if interrupted.
    ///
    /// ⚠️ **Deprecated**: Prefer [`wait_avail_index`](SteadyActor::wait_avail_index) which
    /// returns the index of the first ready channel.
    // ss[impl bundle.deprecated-bundle-waits+2]
    #[deprecated(
        since = "0.3.0",
        note = "Use wait_avail_index instead, which returns the index of the first ready channel"
    )]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_avail_bundle<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        size: usize,
        ready_channels: usize,
    ) -> bool;

    /// Waits for a receiver in a bundle to have at least its required item count.
    ///
    /// Each position in `counts` maps positionally to the bundle. The method waits until at
    /// least one channel satisfies `avail_units >= counts[i]`, then returns its index.
    /// Positions with `counts[i] == 0` are skipped immediately.
    ///
    /// When several channels are ready, the monitor picks the next candidate in **round-robin**
    /// order (internal cursor per call site: last returned index, next scan starts at
    /// `(last + 1) % len`) to reduce low-index starvation. If the winning index would equal the
    /// previous return, a **synchronous** scan prefers another ready lane when one exists.
    /// Fairness is best-effort when multiple waits complete concurrently via `FuturesUnordered`.
    ///
    /// **Telemetry:** Unlike [`wait_avail`](SteadyActor::wait_avail), this method does **not**
    /// use the telemetry-dirty yield/short-timeout path; it blocks until data is ready or shutdown.
    ///
    /// **Capacity:** Unlike [`wait_avail`](SteadyActor::wait_avail), per-lane counts are **not**
    /// passed through [`RxCore::shared_validate_capacity_items`];
    /// clamp or validate `counts` at the call site if needed.
    ///
    /// **All-zero counts:** If every `counts[i] == 0`, no lane is waited on and this returns
    /// `None` (same as an empty bundle), not to be confused with shutdown alone.
    ///
    /// Returns `Some(index)` of the chosen ready channel, or `None` if interrupted by shutdown.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: Some(index) = lane ready, None = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_avail_index<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        counts: &[usize],
    ) -> Option<usize>;

    /// Waits for a future to complete or until shutdown is signaled.
    ///
    /// Returns `true` if the future completed, `false` if shutdown occurred.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_future_void<F>(&self, fut: F) -> bool
    where
        F: FusedFuture<Output = ()> + 'static + Send + Sync;

    /// Waits until at least `count` vacant units are available in the transmitter.
    ///
    /// Returns `true` if available, `false` if interrupted.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_vacant<T: TxCore>(&self, this: &mut T, count: T::MsgSize) -> bool;

    /// Waits until at least `count` vacant units are available in a bundle of transmitters.
    ///
    /// Returns `true` if available, `false` if interrupted.
    ///
    /// ⚠️ **Deprecated**: Prefer [`wait_vacant_index`](SteadyActor::wait_vacant_index) which
    /// returns the index of the first ready channel.
    #[deprecated(
        since = "0.3.0",
        note = "Use wait_vacant_index instead, which returns the index of the first ready channel"
    )]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related actor.run-dispatcher]
    async fn wait_vacant_bundle<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        count: T::MsgSize,
        ready_channels: usize,
    ) -> bool;

    /// Waits for a transmitter in a bundle to have at least its required vacant count.
    ///
    /// Each position in `counts` maps positionally to the bundle. The method waits until at
    /// least one channel satisfies `vacant_units` for `counts[i]` (via
    /// [`TxCore::shared_vacant_units_for`]), then
    /// returns its index. For typical `MsgSize = usize`, a threshold of **zero** is trivially
    /// satisfiable and that lane still participates in round-robin like any other lane (this
    /// differs from [`SteadyTxBundleTrait::wait_vacant_index`](crate::steady_tx::SteadyTxBundleTrait::wait_vacant_index),
    /// which returns the first zero-count index without waiting).
    ///
    /// When several channels are ready, the monitor uses **round-robin** among lanes (separate
    /// internal cursor: next scan starts at `(last + 1) % len`) to reduce low-index starvation.
    /// If the winning index would equal the previous return, a **synchronous** scan prefers
    /// another ready lane when one exists. Fairness is best-effort when multiple waits complete
    /// concurrently via `FuturesUnordered`.
    ///
    /// **Telemetry:** Unlike [`wait_vacant`](SteadyActor::wait_vacant), this method does **not**
    /// use the telemetry-dirty yield path; it blocks until vacancy or shutdown.
    ///
    /// Returns `Some(index)` of the chosen ready channel, or `None` if interrupted by shutdown.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: Some(index) = lane ready, None = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_vacant_index<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        counts: &[T::MsgSize],
    ) -> Option<usize>;

    /// Waits until some lane index satisfies **both** RX availability and TX vacancy at once.
    ///
    /// For each index `i`, RX is ready when `avail_counts[i] == 0` or
    /// `avail_units >= avail_counts[i]`, and TX is ready when `shared_vacant_units_for(vacant_counts[i])`
    /// is true (including when `vacant_counts[i]` is zero).
    ///
    /// Returns the next ready lane in **round-robin** order (internal cursor: after returning
    /// `i`, the next scan starts at `(i + 1) % len`) to reduce low-index starvation. Each lane
    /// waits on a **single** paired future (RX avail and TX vacancy for that index) until both
    /// sides satisfy their thresholds. If the winning index would equal the previous return, a
    /// **synchronous** scan prefers another fully ready lane when one exists.
    ///
    /// Returns `None` on shutdown. Empty bundles return `None`. If no lane can ever satisfy both
    /// sides, this may wait indefinitely (application-level deadlock).
    ///
    /// **Telemetry:** Like other index waits, this does not use the [`wait_avail`](SteadyActor::wait_avail) /
    /// [`wait_vacant`](SteadyActor::wait_vacant) telemetry-dirty yield path.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: Some(index) = lane ready, None = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_avail_vacant_index<R: RxCore, T: TxCore>(
        &self,
        rx: &mut RxCoreBundle<'_, R>,
        tx: &mut TxCoreBundle<'_, T>,
        avail_counts: &[usize],
        vacant_counts: &[T::MsgSize],
    ) -> Option<usize>;

    /// Waits until a shutdown signal is received.
    ///
    /// Always returns `true`.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_shutdown(&self) -> bool;

    /// Peeks at the next available slice in the receiver without advancing the index.
    // ss[related actor.run-dispatcher]
    fn peek_slice<'b, T>(&self, this: &'b mut T) -> T::SliceSource<'b>
    where
        T: RxCore;

    /// Advances the take index in the receiver by the specified count.
    ///
    /// Returns the result of the operation.
    // ss[related actor.run-dispatcher]
    fn advance_take_index<T: RxCore>(&mut self, this: &mut T, count: T::MsgSize) -> RxDone;

    /// Takes a slice from the receiver into the provided target buffer.
    ///
    /// Returns the result of the operation.
    // ss[related actor.run-dispatcher]
    fn take_slice<T: RxCore>(&mut self, this: &mut T, target: T::SliceTarget<'_>) -> RxDone
    where
        T::MsgItem: Copy;

    /// Sends a slice from the provided source buffer into the transmitter.
    ///
    /// Returns the result of the operation.
    // ss[related actor.run-dispatcher]
    fn send_slice<T: TxCore>(&mut self, this: &mut T, source: T::SliceSource<'_>) -> TxDone
    where
        T::MsgOut: Copy;

    /// Peeks at the next available slice in the transmitter for writing.
    // ss[related actor.run-dispatcher]
    fn poke_slice<'b, T>(&self, this: &'b mut T) -> T::SliceTarget<'b>
    where
        T: TxCore;

    /// Advances the send index in the transmitter by the specified count.
    ///
    /// Returns the result of the operation.
    // ss[related actor.run-dispatcher]
    fn advance_send_index<T: TxCore>(&mut self, this: &mut T, count: T::MsgSize) -> TxDone;

    /// Attempts to peek at the next message in the receiver without removing it.
    ///
    /// Returns `Some(&T)` if a message is available, or `None` if empty.
    // ss[related actor.run-dispatcher]
    fn try_peek<'a, T>(&'a self, this: &'a mut Rx<T>) -> Option<&'a T>;

    /// Returns an iterator over the messages currently in the receiver without removing them.
    // ss[related actor.run-dispatcher]
    fn try_peek_iter<'a, T>(&'a self, this: &'a mut Rx<T>) -> impl Iterator<Item = &'a T> + 'a;

    /// Checks if the receiver is currently empty.
    ///
    /// Returns `true` if empty, `false` otherwise.
    // ss[related actor.run-dispatcher]
    fn is_empty<T: RxCore>(&self, this: &mut T) -> bool;

    /// Returns the number of available units in the receiver.
    // ss[related actor.run-dispatcher]
    fn avail_units<T: RxCore>(&self, this: &mut T) -> T::MsgSize;

    /// Asynchronously peeks at the next available message in the receiver without removing it.
    ///
    /// Returns `Some` if a message is available, or `None` if the channel is closed.
    // ss[related actor.run-dispatcher]
    async fn peek_async<'a, T: RxCore>(&'a self, this: &'a mut T) -> Option<T::MsgPeek<'a>>;

    /// Sends messages from an iterator to the transmitter until it is full.
    ///
    /// Returns the number of messages successfully sent.
    // ss[related actor.run-dispatcher]
    fn send_iter_until_full<T, I: Iterator<Item = T>>(
        &mut self,
        this: &mut Tx<T>,
        iter: I,
    ) -> usize;

    /// Attempts to send a single message to the transmitter without blocking.
    ///
    /// Returns a `SendOutcome` indicating success or blockage.
    // ss[related actor.run-dispatcher]
    fn try_send<T: TxCore>(&mut self, this: &mut T, msg: T::MsgIn<'_>) -> SendOutcome<T::MsgOut>;

    /// Attempts to take a message from the receiver if available.
    ///
    /// Returns `Some(T)` if a message is available, or `None` if empty.
    // ss[related actor.run-dispatcher]
    fn try_take<T: RxCore>(&mut self, this: &mut T) -> Option<T::MsgOut>;

    /// Checks if the transmitter is currently full.
    ///
    /// Returns `true` if full, `false` otherwise.
    // ss[related actor.run-dispatcher]
    fn is_full<T: TxCore>(&self, this: &mut T) -> bool;

    /// Returns the number of vacant units in the transmitter.
    // ss[related actor.run-dispatcher]
    fn vacant_units<T: TxCore>(&self, this: &mut T) -> T::MsgSize;

    /// Asynchronously waits until the transmitter is empty.
    // ss[related actor.run-dispatcher]
    #[must_use = "wake result: true = condition met, false = interrupted (shutdown) — a dirty wake must drain, not assume readiness"]
    // ss[related philosophy.structural-hierarchy]
    async fn wait_empty<T: TxCore>(&self, this: &mut T) -> bool;

    /// Takes all available messages from the receiver into an iterator.
    // ss[related actor.run-dispatcher]
    fn take_into_iter<'a, T: Sync + Send>(
        &mut self,
        this: &'a mut Rx<T>,
    ) -> impl Iterator<Item = T> + 'a;

    /// Calls an asynchronous function and monitors its execution for telemetry.
    ///
    /// Returns the output of the function, or `None` if interrupted.
    // ss[related actor.run-dispatcher]
    async fn call_async<F>(&self, operation: F) -> Option<F::Output>
    where
        F: Future;

    ///
    // ss[related actor.run-dispatcher]
    fn call_blocking<F, T>(&self, f: F) -> BlockingCallFuture<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static;

    /// Sends a message to the transmitter asynchronously, waiting if necessary for space.
    ///
    /// Returns a `SendOutcome` indicating success or blockage.
    // ss[related actor.run-dispatcher]
    async fn send_async<T: TxCore>(
        &mut self,
        this: &mut T,
        a: T::MsgIn<'_>,
        saturation: SendSaturation,
    ) -> SendOutcome<T::MsgOut>;

    /// Asynchronously takes a message from the receiver when available.
    ///
    /// Returns `Some(T)` if a message is available, or `None` if empty or shutdown.
    // ss[related actor.run-dispatcher]
    async fn take_async<T>(&mut self, this: &mut Rx<T>) -> Option<T>;

    /// Asynchronously takes a message from the receiver, with a timeout.
    ///
    /// Returns `Some(T)` if a message is available, or `None` if empty, timed out, or shutdown.
    // ss[related actor.run-dispatcher]
    async fn take_async_with_timeout<T>(
        &mut self,
        this: &mut Rx<T>,
        timeout: Duration,
    ) -> Option<T>;

    /// Yields execution to allow other actors to run.
    ///
    /// Returns immediately if there is nothing scheduled.
    // ss[related actor.run-dispatcher]
    async fn yield_now(&self);

    /// Returns a side channel responder if one is available.
    // ss[related actor.run-dispatcher]
    fn sidechannel_responder(&self) -> Option<SideChannelResponder>;

    /// Checks if the actor is running, using a custom accept function.
    ///
    /// Returns `true` if running, `false` otherwise.
    // ss[related actor.run-dispatcher]
    fn is_running<F: FnMut() -> bool>(&mut self, accept_fn: F) -> bool;

    /// Requests a shutdown for the actor, awaiting any required barriers.
    // ss[related actor.run-dispatcher]
    async fn request_shutdown(&mut self);

    /// Retrieves the actor's arguments, cast to the specified type.
    ///
    /// Returns `Some(&A)` if available and of the correct type, or `None`.
    // ss[related actor.run-dispatcher]
    fn args<A: Any>(&self) -> Option<&A>;

    /// Retrieves the actor's identity.
    // ss[related actor.run-dispatcher]
    fn identity(&self) -> ActorIdentity;

    /// Checks if the current message in the receiver is a showstopper (peeked too many times).
    ///
    /// Returns `true` if the message has been peeked at least `threshold` times.
    // ss[related actor.run-dispatcher]
    fn is_showstopper<T>(&self, rx: &mut Rx<T>, threshold: usize) -> bool;
    /// Sets or clears an optional single-line subtitle in the **Graphviz DOT** node label only,
    /// rendered directly under the actor name (before rolling stats). Pass `None` to remove the
    /// line. Text is copied for cross-thread telemetry; newlines are collapsed to spaces and the
    /// stored length is capped (see `DOT_SUBTITLE_MAX_CHARS` in the crate sources).
    ///
    /// No-op if telemetry was not initialized (for example when the graph has no telemetry server
    /// features or `frame_rate_ms` is zero).
    // ss[related actor.run-dispatcher]
    fn set_dot_display_text(&mut self, text: Option<&str>);
}
