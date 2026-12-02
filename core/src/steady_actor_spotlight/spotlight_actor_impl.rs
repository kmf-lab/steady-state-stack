//! Part of `core/src/steady_actor_spotlight/mod.rs`: the SteadyActor trait impl for SteadyActorSpotlight (thin delegates plus small methods).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

// ss[related actor.shadow-spotlight]
impl<const RX_LEN: usize, const TX_LEN: usize> SteadyActor
    for SteadyActorSpotlight<RX_LEN, TX_LEN>
{
    // ss[related philosophy.structural-hierarchy]
    fn aeron_media_driver(&self) -> Option<Arc<Mutex<Aeron>>> {
        Graph::aeron_media_driver_internal(&self.aeron_meda_driver, self.aeron_init_for_tests)
    }

    // ss[related actor.shadow-spotlight]
    fn is_showstopper<T>(&self, rx: &mut Rx<T>, threshold: usize) -> bool {
        rx.is_showstopper(threshold)
    }

    // ss[related actor.shadow-spotlight]
    async fn simulated_behavior(
        mut self,
        sims: Vec<&dyn IntoSimRunner<Self>>,
    ) -> Result<(), Box<dyn Error>> {
        simulate_edge::simulated_behavior::<SteadyActorSpotlight<RX_LEN, TX_LEN>>(&mut self, sims)
            .await
    }

    // ss[related actor.shadow-spotlight]
    fn loglevel(&self, loglevel: crate::LogLevel) {
        let _ = steady_logger::initialize_with_level(loglevel);
    }

    /// Triggers the transmission of all collected telemetry data to the configured telemetry endpoints.
    // ss[related actor.shadow-spotlight]
    fn relay_stats_smartly(&mut self) -> bool {
        self.relay_stats_smartly_impl()
    }

    /// Triggers the transmission of all collected telemetry data to the configured telemetry endpoints.
    // ss[related actor.shadow-spotlight]
    fn relay_stats(&mut self) {
        self.relay_stats_impl()
    }

    /// Periodically relays telemetry data at a specified rate.
    // ss[related actor.shadow-spotlight]
    async fn relay_stats_periodic(&mut self, duration_rate: Duration) -> bool {
        let result = self.wait_periodic(duration_rate).await;
        self.relay_stats_smartly();
        self.check_telemetry_delay();
        result
    }

    // ss[related actor.shadow-spotlight]
    fn is_liveliness_in(&self, target: &[GraphLivelinessState]) -> bool {
        let liveliness = self.runtime_state.read();
        liveliness.is_in_state(target)
    }

    // ss[related actor.shadow-spotlight]
    fn is_liveliness_building(&self) -> bool {
        self.is_liveliness_in(&[GraphLivelinessState::Building])
    }

    // ss[related actor.shadow-spotlight]
    fn is_liveliness_running(&self) -> bool {
        self.is_liveliness_in(&[GraphLivelinessState::Running])
    }

    // ss[related actor.shadow-spotlight]
    fn is_liveliness_stop_requested(&self) -> bool {
        self.is_liveliness_in(&[GraphLivelinessState::StopRequested])
    }

    // ss[related actor.shadow-spotlight]
    fn is_liveliness_shutdown_timeout(&self) -> Option<Duration> {
        let liveliness = self.runtime_state.read();
        liveliness.shutdown_timeout
    }

    // ss[related actor.shadow-spotlight]
    fn peek_slice<'b, T>(&self, this: &'b mut T) -> T::SliceSource<'b>
    where
        T: RxCore,
    {
        this.shared_peek_slice()
    }

    // ss[related actor.shadow-spotlight]
    fn take_slice<T: RxCore>(&mut self, this: &mut T, slice: T::SliceTarget<'_>) -> RxDone
    where
        T::MsgItem: Copy,
    {
        self.take_slice_impl(this, slice)
    }

    // ss[related actor.shadow-spotlight]
    fn advance_take_index<T: RxCore>(&mut self, this: &mut T, count: T::MsgSize) -> RxDone {
        self.advance_take_index_impl(this, count)
    }

    // ss[related actor.shadow-spotlight]
    fn advance_send_index<T: TxCore>(&mut self, this: &mut T, count: T::MsgSize) -> TxDone {
        self.advance_send_index_impl(this, count)
    }

    // ss[related actor.shadow-spotlight]
    fn try_peek<'a, T>(&'a self, this: &'a mut Rx<T>) -> Option<&'a T> {
        this.shared_try_peek()
    }

    // ss[related actor.shadow-spotlight]
    fn try_peek_iter<'a, T>(&'a self, this: &'a mut Rx<T>) -> impl Iterator<Item = &'a T> + 'a {
        this.shared_try_peek_iter()
    }

    // ss[related actor.shadow-spotlight]
    fn is_empty<T: RxCore>(&self, this: &mut T) -> bool {
        this.shared_is_empty()
    }

    // ss[related actor.shadow-spotlight]
    fn avail_units<T: RxCore>(&self, this: &mut T) -> T::MsgSize {
        this.shared_avail_units()
    }

    // ss[related actor.shadow-spotlight]
    async fn peek_async<'a, T: RxCore>(&'a self, this: &'a mut T) -> Option<T::MsgPeek<'a>> {
        self.peek_async_impl(this).await
    }

    // ss[related actor.shadow-spotlight]
    fn send_slice<T: TxCore>(&mut self, this: &mut T, slice: T::SliceSource<'_>) -> TxDone
    where
        T::MsgOut: Copy,
    {
        self.send_slice_impl(this, slice)
    }

    // ss[related actor.shadow-spotlight]
    fn poke_slice<'b, T>(&self, this: &'b mut T) -> T::SliceTarget<'b>
    where
        T: TxCore,
    {
        this.shared_poke_slice()
    }

    // ss[related actor.shadow-spotlight]
    fn send_iter_until_full<T, I: Iterator<Item = T>>(
        &mut self,
        this: &mut Tx<T>,
        iter: I,
    ) -> usize {
        self.send_iter_until_full_impl(this, iter)
    }

    // ss[related actor.shadow-spotlight]
    fn try_send<T: TxCore>(&mut self, this: &mut T, msg: T::MsgIn<'_>) -> SendOutcome<T::MsgOut> {
        self.try_send_impl(this, msg)
    }

    // ss[related actor.shadow-spotlight]
    fn flush_defrag_messages<S: StreamControlItem>(
        &mut self,
        out_item: &mut Tx<S>,
        out_data: &mut Tx<u8>,
        defrag: &mut Defrag<S>,
    ) -> (u32, u32, Option<i32>) {
        self.flush_defrag_messages_impl(out_item, out_data, defrag)
    }

    // ss[related actor.shadow-spotlight]
    fn is_full<T: TxCore>(&self, this: &mut T) -> bool {
        this.shared_is_full()
    }

    // ss[related actor.shadow-spotlight]
    fn vacant_units<T: TxCore>(&self, this: &mut T) -> T::MsgSize {
        this.shared_vacant_units()
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_empty<T: TxCore>(&self, this: &mut T) -> bool {
        self.wait_empty_impl(this).await
    }

    // ss[related actor.shadow-spotlight]
    fn take_into_iter<'a, T: Sync + Send>(
        &mut self,
        this: &'a mut Rx<T>,
    ) -> impl Iterator<Item = T> + 'a {
        self.take_into_iter_impl(this)
    }

    // ss[related actor.shadow-spotlight]
    async fn call_async<F>(&self, operation: F) -> Option<F::Output>
    where
        F: Future,
    {
        self.call_async_impl(operation).await
    }

    // ss[related actor.shadow-spotlight]
    fn call_blocking<F, T>(&self, f: F) -> BlockingCallFuture<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        self.call_blocking_impl(f)
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_periodic(&self, duration_rate: Duration) -> bool {
        self.wait_periodic_impl(duration_rate).await
    }
    // ss[related actor.shadow-spotlight]
    async fn wait_timeout(&self, timeout: Duration) -> bool {
        let delay = Delay::new(timeout);
        let _guard = self.start_profile(CALL_WAIT);
        let result = select! {
           _= self.oneshot_shutdown.clone().fuse() => false,
           _= &mut delay.fuse() => true
        };
        result
    }

    // ss[related actor.shadow-spotlight]
    async fn wait(&self, duration: Duration) {
        let _guard = self.start_profile(CALL_WAIT);
        if !self.oneshot_shutdown.is_terminated() {
            select! { _ = self.oneshot_shutdown.clone().fuse() => {}, _ = Delay::new(duration).fuse() => {} }
        }
    }

    // ss[related actor.shadow-spotlight]
    async fn yield_now(&self) {
        // ss[impl state.dirty-at-park+2]
        // ss[impl state.persist-before-park+2]
        crate::state_management::set_thread_strict_persist(self.strict_persist);
        crate::state_management::check_dirty_at_park();
        let _guard = self.start_profile(CALL_WAIT);
        yield_now().await;
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_future_void<F>(&self, fut: F) -> bool
    where
        F: FusedFuture<Output = ()> + 'static + Send + Sync,
    {
        let mut pinned_fut = Box::pin(fut);
        let _guard = self.start_profile(CALL_OTHER);
        if !self.oneshot_shutdown.is_terminated() {
            select! { _ = self.oneshot_shutdown.clone().fuse() => false, _ = pinned_fut => true, }
        } else {
            false
        }
    }

    // ss[related actor.shadow-spotlight]
    async fn send_async<T: TxCore>(
        &mut self,
        this: &mut T,
        a: T::MsgIn<'_>,
        saturation: SendSaturation,
    ) -> SendOutcome<T::MsgOut> {
        self.send_async_impl(this, a, saturation).await
    }

    // ss[related actor.shadow-spotlight]
    fn try_take<T: RxCore>(&mut self, this: &mut T) -> Option<T::MsgOut> {
        self.try_take_impl(this)
    }

    // ss[related actor.shadow-spotlight]
    async fn take_async<T>(&mut self, this: &mut Rx<T>) -> Option<T> {
        self.take_async_impl(this).await
    }

    // ss[related actor.shadow-spotlight]
    async fn take_async_with_timeout<T>(
        &mut self,
        this: &mut Rx<T>,
        user_timeout: Duration,
    ) -> Option<T> {
        self.take_async_with_timeout_impl(this, user_timeout).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_avail<T: RxCore>(&self, this: &mut T, count: usize) -> bool {
        wait::wait_avail(self, this, count).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_vacant<T: TxCore>(&self, this: &mut T, size: T::MsgSize) -> bool {
        wait::wait_vacant(self, this, size).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_shutdown(&self) -> bool {
        wait::wait_shutdown(self).await
    }

    // ss[related actor.shadow-spotlight]
    fn sidechannel_responder(&self) -> Option<SideChannelResponder> {
        self.node_tx_rx
            .as_ref()
            .map(|tr| SideChannelResponder::new(tr.clone(), self.ident))
    }

    #[inline]
    // ss[related actor.shadow-spotlight]
    fn is_running<F: FnMut() -> bool>(&mut self, accept_fn: F) -> bool {
        self.is_running_impl(accept_fn)
    }

    #[inline]
    // ss[related actor.shadow-spotlight]
    async fn request_shutdown(&mut self) {
        self.relay_stats();
        //if we have a shutdown barrier count we will await here until all are ready
        if let Some(barrier) = &self.shutdown_barrier {
            barrier.clone().wait().await;
        }
        GraphLiveliness::internal_request_shutdown(self.runtime_state.clone()).await;
    }

    // ss[related actor.shadow-spotlight]
    fn args<A: Any>(&self) -> Option<&A> {
        self.args.downcast_ref::<A>()
    }

    /// Sets or clears an optional single-line subtitle in the **Graphviz DOT** node label only,
    /// rendered directly under the actor name (before rolling stats). Pass `None` to remove the
    /// line. Text is copied for cross-thread telemetry; newlines are collapsed to spaces and the
    /// stored length is capped (see `DOT_SUBTITLE_MAX_CHARS` in the crate sources).
    ///
    /// No-op if telemetry was not initialized (for example when the graph has no telemetry server
    /// features or `frame_rate_ms` is zero).
    // ss[related actor.shadow-spotlight]
    fn set_dot_display_text(&mut self, text: Option<&str>) {
        self.set_dot_display_text_impl(text)
    }

    // ss[related actor.shadow-spotlight]
    fn identity(&self) -> ActorIdentity {
        self.ident
    }

    #[allow(deprecated)]
    // ss[related actor.shadow-spotlight]
    async fn wait_vacant_bundle<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        size: T::MsgSize,
        ready_channels: usize,
    ) -> bool {
        wait::wait_vacant_bundle(self, this, size, ready_channels).await
    }

    #[allow(deprecated)]
    // ss[related actor.shadow-spotlight]
    async fn wait_avail_bundle<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        item_count: usize,
        ready_channels: usize,
    ) -> bool {
        wait::wait_avail_bundle(self, this, item_count, ready_channels).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_avail_index<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        counts: &[usize],
    ) -> Option<usize> {
        wait::wait_avail_index(self, this, counts).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_vacant_index<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        counts: &[T::MsgSize],
    ) -> Option<usize> {
        wait::wait_vacant_index(self, this, counts).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_avail_vacant_index<R: RxCore, T: TxCore>(
        &self,
        rx: &mut RxCoreBundle<'_, R>,
        tx: &mut TxCoreBundle<'_, T>,
        avail_counts: &[usize],
        vacant_counts: &[T::MsgSize],
    ) -> Option<usize> {
        wait::wait_avail_vacant_index(self, rx, tx, avail_counts, vacant_counts).await
    }

    // ss[related actor.shadow-spotlight]
    fn frame_rate_ms(&self) -> u64 {
        self.frame_rate_ms
    }

    // ss[related actor.shadow-spotlight]
    fn regeneration(&self) -> u32 {
        self.regeneration
    }
}
