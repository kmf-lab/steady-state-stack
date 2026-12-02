//! Part of `core/src/steady_actor_shadow.rs`: the SteadyActor trait impl for SteadyActorShadow (thin delegates plus small methods).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

// ss[related actor.shadow-spotlight]
impl SteadyActor for SteadyActorShadow {
    // ── Lifecycle ─────────────────────────────────────────────────────────

    // ss[related actor.shadow-spotlight]
    fn is_showstopper<T>(&self, rx: &mut Rx<T>, threshold: usize) -> bool {
        rx.is_showstopper(threshold)
    }

    // ss[related actor.shadow-spotlight]
    // ss[related distributed.subscribe-publish]
    // ss[related distributed.media-driver-testing]
    fn aeron_media_driver(&self) -> Option<Arc<Mutex<Aeron>>> {
        Graph::aeron_media_driver_internal(&self.aeron_meda_driver, self.aeron_init_for_tests)
    }

    // ss[related actor.shadow-spotlight]
    async fn simulated_behavior(
        mut self,
        sims: Vec<&dyn IntoSimRunner<SteadyActorShadow>>,
    ) -> Result<(), Box<dyn Error>> {
        simulate_edge::simulated_behavior::<SteadyActorShadow>(&mut self, sims).await
    }

    // ss[related actor.shadow-spotlight]
    fn loglevel(&self, loglevel: crate::LogLevel) {
        let _ = steady_logger::initialize_with_level(loglevel);
    }

    // ss[related actor.shadow-spotlight]
    fn relay_stats_smartly(&mut self) -> bool {
        false
    }

    // ss[related actor.shadow-spotlight]
    fn relay_stats(&mut self) {}

    // ss[related philosophy.structural-hierarchy]
    async fn relay_stats_periodic(&mut self, duration_rate: Duration) -> bool {
        self.wait_periodic(duration_rate).await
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

    // ── RxCore wrappers (delegate to SteadyActorCore) ─────────────────────

    // ss[related actor.shadow-spotlight]
    fn peek_slice<'b, T>(&self, this: &'b mut T) -> T::SliceSource<'b>
    where
        T: RxCore,
    {
        SteadyActorCore::peek_slice(this)
    }

    // ss[related actor.shadow-spotlight]
    fn take_slice<T: RxCore>(&mut self, this: &mut T, slice: T::SliceTarget<'_>) -> RxDone
    where
        T::MsgItem: Copy,
    {
        SteadyActorCore::take_slice(this, slice)
    }

    // ss[related actor.shadow-spotlight]
    fn advance_take_index<T: RxCore>(&mut self, this: &mut T, count: T::MsgSize) -> RxDone {
        SteadyActorCore::advance_take_index(this, count)
    }

    // ss[related actor.shadow-spotlight]
    fn try_peek<'a, T>(&'a self, this: &'a mut Rx<T>) -> Option<&'a T> {
        SteadyActorCore::try_peek(this)
    }

    // ss[related actor.shadow-spotlight]
    fn try_peek_iter<'a, T>(&'a self, this: &'a mut Rx<T>) -> impl Iterator<Item = &'a T> + 'a {
        SteadyActorCore::try_peek_iter(this)
    }

    // ss[related actor.shadow-spotlight]
    fn is_empty<T: RxCore>(&self, this: &mut T) -> bool {
        SteadyActorCore::is_empty(this)
    }

    // ss[related actor.shadow-spotlight]
    fn avail_units<T: RxCore>(&self, this: &mut T) -> T::MsgSize {
        SteadyActorCore::avail_units(this)
    }

    // ss[related actor.shadow-spotlight]
    async fn peek_async<'a, T: RxCore>(&'a self, this: &'a mut T) -> Option<T::MsgPeek<'a>> {
        this.shared_peek_async_timeout(None).await
    }

    // ss[related actor.shadow-spotlight]
    fn try_take<T: RxCore>(&mut self, this: &mut T) -> Option<T::MsgOut> {
        SteadyActorCore::try_take(this)
    }

    // ss[related actor.shadow-spotlight]
    async fn take_async<T>(&mut self, this: &mut Rx<T>) -> Option<T> {
        this.shared_take_async().await
    }

    // ss[related actor.shadow-spotlight]
    async fn take_async_with_timeout<T>(
        &mut self,
        this: &mut Rx<T>,
        timeout: Duration,
    ) -> Option<T> {
        this.shared_take_async_timeout(Some(timeout)).await
    }

    // ss[related actor.shadow-spotlight]
    fn take_into_iter<'a, T: Sync + Send>(
        &mut self,
        this: &'a mut Rx<T>,
    ) -> impl Iterator<Item = T> + 'a {
        SteadyActorCore::take_into_iter(this)
    }

    // ── TxCore wrappers (delegate to SteadyActorCore) ─────────────────────

    // ss[related actor.shadow-spotlight]
    fn send_slice<T: TxCore>(&mut self, this: &mut T, slice: T::SliceSource<'_>) -> TxDone
    where
        T::MsgOut: Copy,
    {
        SteadyActorCore::send_slice(this, slice)
    }

    // ss[related actor.shadow-spotlight]
    fn poke_slice<'b, T>(&self, this: &'b mut T) -> T::SliceTarget<'b>
    where
        T: TxCore,
    {
        SteadyActorCore::poke_slice(this)
    }

    // ss[related actor.shadow-spotlight]
    fn advance_send_index<T: TxCore>(&mut self, this: &mut T, count: T::MsgSize) -> TxDone {
        SteadyActorCore::advance_send_index(this, count)
    }

    // ss[related actor.shadow-spotlight]
    fn send_iter_until_full<T, I: Iterator<Item = T>>(
        &mut self,
        this: &mut Tx<T>,
        iter: I,
    ) -> usize {
        SteadyActorCore::send_iter_until_full(this, iter)
    }

    // ss[related actor.shadow-spotlight]
    fn try_send<T: TxCore>(&mut self, this: &mut T, msg: T::MsgIn<'_>) -> SendOutcome<T::MsgOut> {
        SteadyActorCore::try_send(this, msg)
    }

    // ss[related actor.shadow-spotlight]
    fn is_full<T: TxCore>(&self, this: &mut T) -> bool {
        SteadyActorCore::is_full(this)
    }

    // ss[related actor.shadow-spotlight]
    fn vacant_units<T: TxCore>(&self, this: &mut T) -> T::MsgSize {
        SteadyActorCore::vacant_units(this)
    }

    // ss[related actor.shadow-spotlight]
    async fn send_async<T: TxCore>(
        &mut self,
        this: &mut T,
        a: T::MsgIn<'_>,
        saturation: SendSaturation,
    ) -> SendOutcome<T::MsgOut> {
        this.shared_send_async(a, self.ident, saturation).await
    }

    // ── Stream defrag (kept inline, not delegated to core) ────────────────

    // ss[related actor.shadow-spotlight]
    fn flush_defrag_messages<S: StreamControlItem>(
        &mut self,
        out_item: &mut Tx<S>,
        out_data: &mut Tx<u8>,
        defrag: &mut Defrag<S>,
    ) -> (u32, u32, Option<i32>) {
        self.flush_defrag_messages_impl(out_item, out_data, defrag)
    }

    // ── Wait helpers (delegate to SteadyActorCore) ────────────────────────

    // ss[related actor.shadow-spotlight]
    async fn wait_periodic(&self, duration_rate: Duration) -> bool {
        self.wait_periodic_impl(duration_rate).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_timeout(&self, timeout: Duration) -> bool {
        let delay = Delay::new(timeout);
        select! {
            _= self.oneshot_shutdown.clone().fuse() => false,
            _= &mut delay.fuse() => true,
        }
    }

    // ss[related actor.shadow-spotlight]
    async fn wait(&self, duration: Duration) {
        SteadyActorCore::wait(&self.oneshot_shutdown, duration).await
    }

    // ss[related actor.shadow-spotlight]
    async fn yield_now(&self) {
        SteadyActorCore::yield_now().await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_future_void<F>(&self, fut: F) -> bool
    where
        F: FusedFuture<Output = ()> + 'static + Send + Sync,
    {
        SteadyActorCore::wait_future_void(&self.oneshot_shutdown, fut).await
    }

    // ss[related actor.shadow-spotlight]
    async fn call_async<F>(&self, operation: F) -> Option<F::Output>
    where
        F: Future,
    {
        SteadyActorCore::call_async(
            &self.oneshot_shutdown,
            self.is_liveliness_shutdown_timeout(),
            operation,
        )
        .await
    }

    // ss[related actor.shadow-spotlight]
    fn call_blocking<F, T>(&self, f: F) -> BlockingCallFuture<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        BlockingCallFuture(core_exec::spawn_blocking(f))
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_vacant<T: TxCore>(&self, this: &mut T, size: T::MsgSize) -> bool {
        select! {
            _ = self.oneshot_shutdown.clone().fuse() => false,
            x = this.shared_wait_shutdown_or_vacant_units(size).fuse() => x,
        }
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_avail<T: RxCore>(&self, this: &mut T, size: usize) -> bool {
        select! {
            _ = self.oneshot_shutdown.clone().fuse() => false,
            x = this.shared_wait_closed_or_avail_units(size).fuse() => x,
        }
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_shutdown(&self) -> bool {
        SteadyActorCore::wait_shutdown(&self.oneshot_shutdown).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_empty<T: TxCore>(&self, this: &mut T) -> bool {
        select! {
            _ = self.oneshot_shutdown.clone().fuse() => false,
            x = this.shared_wait_empty().fuse() => x,
        }
    }

    // ── Bundle waits ──────────────────────────────────────────────────────

    #[allow(deprecated)]
    // ss[related actor.shadow-spotlight]
    async fn wait_vacant_bundle<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        count: T::MsgSize,
        ready_channels: usize,
    ) -> bool {
        self.wait_vacant_bundle_impl(this, count, ready_channels)
            .await
    }

    #[allow(deprecated)]
    // ss[related actor.shadow-spotlight]
    async fn wait_avail_bundle<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        count: usize,
        ready_channels: usize,
    ) -> bool {
        self.wait_avail_bundle_impl(this, count, ready_channels)
            .await
    }

    // ss[impl actor.index-wait-truthful]
    // ss[impl actor.index-wait-round-robin]
    // ss[impl actor.index-wait-repeat-bypass]
    async fn wait_avail_index<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        counts: &[usize],
    ) -> Option<usize> {
        self.wait_avail_index_impl(this, counts).await
    }

    // ss[related actor.shadow-spotlight]
    async fn wait_vacant_index<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        counts: &[T::MsgSize],
    ) -> Option<usize> {
        self.wait_vacant_index_impl(this, counts).await
    }

    // ss[impl actor.index-wait-paired]
    // ss[impl bundle.index-wait-shutdown-none]
    async fn wait_avail_vacant_index<R: RxCore, T: TxCore>(
        &self,
        rx: &mut RxCoreBundle<'_, R>,
        tx: &mut TxCoreBundle<'_, T>,
        avail_counts: &[usize],
        vacant_counts: &[T::MsgSize],
    ) -> Option<usize> {
        self.wait_avail_vacant_index_impl(rx, tx, avail_counts, vacant_counts)
            .await
    }

    // ── Misc ──────────────────────────────────────────────────────────────

    // ss[related actor.shadow-spotlight]
    fn sidechannel_responder(&self) -> Option<SideChannelResponder> {
        self.node_tx_rx
            .as_ref()
            .map(|tr| SideChannelResponder::new(tr.clone(), self.ident))
    }

    // ss[related actor.shadow-spotlight]
    fn is_running<F: FnMut() -> bool>(&mut self, accept_fn: F) -> bool {
        // ss[impl state.dirty-at-park+2]
        crate::state_management::set_thread_strict_persist(self.strict_persist);
        crate::state_management::check_dirty_at_park();
        crate::steady_actor_core::SteadyActorCore::is_running(
            &self.runtime_state,
            self.ident,
            accept_fn,
        )
    }

    // ss[related actor.shadow-spotlight]
    async fn request_shutdown(&mut self) {
        if let Some(barrier) = &self.shutdown_barrier {
            barrier.clone().wait().await;
        }
        SteadyActorCore::request_shutdown(&self.runtime_state).await
    }

    // ss[related actor.shadow-spotlight]
    fn args<A: Any>(&self) -> Option<&A> {
        self.args.downcast_ref::<A>()
    }

    // ss[related actor.shadow-spotlight]
    fn identity(&self) -> ActorIdentity {
        self.ident
    }

    // ss[related actor.shadow-spotlight]
    fn set_dot_display_text(&mut self, _text: Option<&str>) {}

    // ss[related philosophy.structural-hierarchy]
    fn frame_rate_ms(&self) -> u64 {
        self.frame_rate_ms
    }

    // ss[related actor.shadow-spotlight]
    fn regeneration(&self) -> u32 {
        self.regeneration
    }
}
