//! Part of `core/src/simulate_edge.rs`: the SteadyActor impl for the scripted TestActor used by simulated edges.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

// ss[related testing.sim-producer-close]
impl SteadyActor for TestActor {
    // ss[related philosophy.structural-hierarchy]
    fn frame_rate_ms(&self) -> u64 {
        100
    }
    // ss[related philosophy.structural-hierarchy]
    fn regeneration(&self) -> u32 {
        0
    }
    // ss[related testing.sim-producer-close]
    fn aeron_media_driver(&self) -> Option<Arc<Mutex<Aeron>>> {
        None
    }
    // ss[related philosophy.structural-hierarchy]
    async fn simulated_behavior(
        self,
        _sims: Vec<&dyn IntoSimRunner<Self>>,
    ) -> Result<(), Box<dyn Error>> {
        Ok(())
    }
    // ss[related philosophy.structural-hierarchy]
    fn loglevel(&self, _loglevel: crate::LogLevel) {}
    // ss[related testing.sim-producer-close]
    fn relay_stats_smartly(&mut self) -> bool {
        false
    }
    // ss[related philosophy.structural-hierarchy]
    fn relay_stats(&mut self) {}
    // ss[related philosophy.structural-hierarchy]
    async fn relay_stats_periodic(&mut self, _duration_rate: Duration) -> bool {
        true
    }
    // ss[related testing.sim-producer-close]
    fn is_liveliness_in(&self, _target: &[GraphLivelinessState]) -> bool {
        false
    }
    // ss[related philosophy.structural-hierarchy]
    fn is_liveliness_building(&self) -> bool {
        false
    }
    // ss[related philosophy.structural-hierarchy]
    fn is_liveliness_running(&self) -> bool {
        false
    }
    // ss[related testing.sim-producer-close]
    fn is_liveliness_stop_requested(&self) -> bool {
        false
    }
    // ss[related philosophy.structural-hierarchy]
    fn is_liveliness_shutdown_timeout(&self) -> Option<Duration> {
        None
    }
    // ss[related philosophy.structural-hierarchy]
    fn flush_defrag_messages<S: StreamControlItem>(
        &mut self,
        _item: &mut Tx<S>,
        _data: &mut Tx<u8>,
        _defrag: &mut Defrag<S>,
    ) -> (u32, u32, Option<i32>) {
        (0, 0, None)
    }
    // ss[related testing.sim-producer-close]
    async fn wait_periodic(&self, _duration_rate: Duration) -> bool {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait_timeout(&self, _timeout: Duration) -> bool {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait(&self, _duration: Duration) {}
    // ss[related testing.sim-producer-close]
    async fn wait_avail<T: RxCore>(&self, _this: &mut T, _size: usize) -> bool {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait_avail_bundle<T: RxCore>(
        &self,
        _this: &mut RxCoreBundle<'_, T>,
        _size: usize,
        _ready_channels: usize,
    ) -> bool {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait_avail_index<T: RxCore>(
        &self,
        _this: &mut RxCoreBundle<'_, T>,
        _counts: &[usize],
    ) -> Option<usize> {
        None
    }
    // ss[related testing.sim-producer-close]
    async fn wait_future_void<F>(&self, _fut: F) -> bool
    where
        F: FusedFuture<Output = ()> + 'static + Send + Sync,
    {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait_vacant<T: TxCore>(&self, _this: &mut T, _count: T::MsgSize) -> bool {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait_vacant_bundle<T: TxCore>(
        &self,
        _this: &mut TxCoreBundle<'_, T>,
        _count: T::MsgSize,
        _ready_channels: usize,
    ) -> bool {
        true
    }
    // ss[related testing.sim-producer-close]
    async fn wait_vacant_index<T: TxCore>(
        &self,
        _this: &mut TxCoreBundle<'_, T>,
        _counts: &[T::MsgSize],
    ) -> Option<usize> {
        None
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait_avail_vacant_index<R: RxCore, T: TxCore>(
        &self,
        _rx: &mut RxCoreBundle<'_, R>,
        _tx: &mut TxCoreBundle<'_, T>,
        _avail_counts: &[usize],
        _vacant_counts: &[T::MsgSize],
    ) -> Option<usize> {
        None
    }
    // ss[related testing.sim-producer-close]
    async fn wait_shutdown(&self) -> bool {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    fn peek_slice<'b, T>(&self, _this: &'b mut T) -> T::SliceSource<'b>
    where
        T: RxCore,
    {
        unimplemented!()
    }
    // ss[related philosophy.structural-hierarchy]
    fn advance_take_index<T: RxCore>(&mut self, _this: &mut T, _count: T::MsgSize) -> RxDone {
        unimplemented!()
    }
    // ss[related testing.sim-producer-close]
    fn take_slice<T: RxCore>(&mut self, _this: &mut T, _target: T::SliceTarget<'_>) -> RxDone
    where
        T::MsgItem: Copy,
    {
        unimplemented!()
    }
    // ss[related philosophy.structural-hierarchy]
    fn send_slice<T: TxCore>(&mut self, _this: &mut T, _source: T::SliceSource<'_>) -> TxDone
    where
        T::MsgOut: Copy,
    {
        unimplemented!()
    }
    // ss[related philosophy.structural-hierarchy]
    fn poke_slice<'b, T>(&self, _this: &'b mut T) -> T::SliceTarget<'b>
    where
        T: TxCore,
    {
        unimplemented!()
    }
    // ss[related testing.sim-producer-close]
    fn advance_send_index<T: TxCore>(&mut self, _this: &mut T, _count: T::MsgSize) -> TxDone {
        unimplemented!()
    }
    // ss[related philosophy.structural-hierarchy]
    fn try_peek<'a, T>(&'a self, _this: &'a mut Rx<T>) -> Option<&'a T> {
        None
    }
    // ss[related philosophy.structural-hierarchy]
    fn try_peek_iter<'a, T>(&'a self, _this: &'a mut Rx<T>) -> impl Iterator<Item = &'a T> + 'a {
        std::iter::empty()
    }
    // ss[related testing.sim-producer-close]
    fn is_empty<T: RxCore>(&self, _this: &mut T) -> bool {
        true
    }
    // ss[related philosophy.structural-hierarchy]
    fn avail_units<T: RxCore>(&self, _this: &mut T) -> T::MsgSize {
        unimplemented!()
    }
    // ss[related philosophy.structural-hierarchy]
    async fn peek_async<'a, T: RxCore>(&'a self, _this: &'a mut T) -> Option<T::MsgPeek<'a>> {
        None
    }
    // ss[related testing.sim-producer-close]
    fn send_iter_until_full<T, I: Iterator<Item = T>>(
        &mut self,
        _this: &mut Tx<T>,
        _iter: I,
    ) -> usize {
        0
    }
    // ss[related philosophy.structural-hierarchy]
    fn try_send<T: TxCore>(&mut self, this: &mut T, msg: T::MsgIn<'_>) -> SendOutcome<T::MsgOut> {
        SteadyActorCore::try_send(this, msg)
    }
    // ss[related testing.sim-producer-close]
    fn try_take<T: RxCore>(&mut self, this: &mut T) -> Option<T::MsgOut> {
        SteadyActorCore::try_take(this)
    }
    // ss[related testing.sim-producer-close]
    fn is_full<T: TxCore>(&self, _this: &mut T) -> bool {
        false
    }
    // ss[related philosophy.structural-hierarchy]
    fn vacant_units<T: TxCore>(&self, _this: &mut T) -> T::MsgSize {
        unimplemented!()
    }
    // ss[related philosophy.structural-hierarchy]
    async fn wait_empty<T: TxCore>(&self, _this: &mut T) -> bool {
        true
    }
    // ss[related testing.sim-producer-close]
    fn take_into_iter<'a, T: Sync + Send>(
        &mut self,
        _this: &'a mut Rx<T>,
    ) -> impl Iterator<Item = T> + 'a {
        std::iter::empty()
    }
    // ss[related philosophy.structural-hierarchy]
    async fn call_async<F>(&self, _operation: F) -> Option<F::Output>
    where
        F: Future,
    {
        None
    }
    // ss[related philosophy.structural-hierarchy]
    fn call_blocking<F, T>(&self, f: F) -> BlockingCallFuture<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        BlockingCallFuture(core_exec::spawn_blocking(f))
    }
    // ss[related testing.sim-producer-close]
    async fn send_async<T: TxCore>(
        &mut self,
        _this: &mut T,
        _a: T::MsgIn<'_>,
        _saturation: SendSaturation,
    ) -> SendOutcome<T::MsgOut> {
        SendOutcome::Success
    }
    // ss[related philosophy.structural-hierarchy]
    async fn take_async<T>(&mut self, _this: &mut Rx<T>) -> Option<T> {
        None
    }
    // ss[related philosophy.structural-hierarchy]
    async fn take_async_with_timeout<T>(
        &mut self,
        _this: &mut Rx<T>,
        _timeout: Duration,
    ) -> Option<T> {
        None
    }
    // ss[related testing.sim-producer-close]
    async fn yield_now(&self) {
        yield_now().await;
    }
    // ss[related philosophy.structural-hierarchy]
    fn sidechannel_responder(&self) -> Option<SideChannelResponder> {
        self.sidechannel.clone()
    }
    // ss[related philosophy.structural-hierarchy]
    fn is_running<F: FnMut() -> bool>(&mut self, _accept_fn: F) -> bool {
        self.is_running
    }
    // ss[related testing.sim-producer-close]
    async fn request_shutdown(&mut self) {
        self.is_running = false;
    }
    // ss[related philosophy.structural-hierarchy]
    fn args<A: Any>(&self) -> Option<&A> {
        None
    }
    // ss[related philosophy.structural-hierarchy]
    fn identity(&self) -> ActorIdentity {
        ActorIdentity::new(0, "test", None)
    }
    // ss[related testing.sim-producer-close]
    fn is_showstopper<T>(&self, _rx: &mut Rx<T>, _threshold: usize) -> bool {
        false
    }
    // ss[related philosophy.structural-hierarchy]
    fn set_dot_display_text(&mut self, _text: Option<&str>) {}
}
