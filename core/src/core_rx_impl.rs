//! Part of `core/src/core_rx.rs`: the RxCore impl for `Rx<T>` (take, peek, wait and telemetry paths).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Implementation of `RxCore` for standard channels (`Rx<T>`).
///
/// This implementation provides the reception functionality for a standard channel, supporting
/// synchronous and asynchronous message receiving, zero-copy operations, and telemetry integration.
// ss[related philosophy.zero-copy-discipline]
impl<T> RxCore for Rx<T> {
    // ss[related philosophy.structural-hierarchy]
    type MsgItem = T;
    // ss[related philosophy.structural-hierarchy]
    type MsgOut = T;
    // ss[related philosophy.zero-copy-discipline]
    type MsgPeek<'a>
        = &'a T
    where
        T: 'a;
    // ss[related philosophy.structural-hierarchy]
    type MsgSize = usize;
    // ss[related philosophy.structural-hierarchy]
    type SliceSource<'a>
        = (&'a [T], &'a [T])
    where
        Self: 'a;
    // ss[related philosophy.zero-copy-discipline]
    type SliceTarget<'b>
        = &'b mut [T]
    where
        T: 'b;

    // ss[related philosophy.structural-hierarchy]
    fn is_closed_and_empty(&mut self) -> bool {
        if self.is_closed.is_terminated() {
            self.shared_is_empty()
        } else if self.shared_is_empty() {
            let waker = task::noop_waker();
            let mut context = task::Context::from_waker(&waker);
            // The sender pushes all data before it closes. Check empty again after the
            // close is seen, or data pushed between the two checks is lost at shutdown.
            self.is_closed.poll_unpin(&mut context).is_ready() && self.shared_is_empty()
        } else {
            false
        }
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_advance_index(&mut self, request: Self::MsgSize) -> RxDone {
        let avail = self.rx.occupied_len();
        let idx = if request > avail { avail } else { request };
        unsafe {
            self.rx.advance_read_index(idx);
        }
        if idx > 0 {
            self.take_count.fetch_add(idx as u32, Ordering::Relaxed);
        }
        RxDone::Normal(idx)
    }

    // ss[related philosophy.zero-copy-discipline]
    async fn shared_peek_async_timeout(
        &mut self,
        timeout: Option<Duration>,
    ) -> Option<Self::MsgPeek<'_>> {
        let mut one_down = &mut self.oneshot_shutdown;
        if !one_down.is_terminated() {
            let mut operation = &mut self.rx.wait_occupied(1);
            if let Some(timeout) = timeout {
                let mut timeout = Delay::new(timeout).fuse();
                select! { _ = one_down => {}, _ = operation => {}, _ = timeout => {} };
            } else {
                select! { _ = one_down => {}, _ = operation => {} };
            }
        }
        let result = self.rx.first();
        note_peek_repeat(
            &self.peek_repeats,
            &self.take_count,
            &self.cached_take_count,
            result.is_some(),
        );
        result
    }

    // ss[related philosophy.zero-copy-discipline]
    fn log_periodic(&mut self) -> bool {
        if self.last_error_send.elapsed().as_secs()
            < steady_config::MAX_TELEMETRY_ERROR_RATE_SECONDS as u64
        {
            false
        } else {
            self.last_error_send = Instant::now();
            true
        }
    }

    #[inline]
    // ss[related philosophy.zero-copy-discipline]
    fn telemetry_inc<const LEN: usize>(
        &mut self,
        done_count: RxDone,
        tel: &mut SteadyTelemetrySend<LEN>,
    ) {
        self.local_monitor_index = match done_count {
            RxDone::Normal(d) => tel.process_event(
                self.local_monitor_index,
                self.channel_meta_data.meta_data.id,
                d as isize,
            ),
            RxDone::Stream(i, _p) => {
                warn!("internal error should have gotten Normal");
                tel.process_event(
                    self.local_monitor_index,
                    self.channel_meta_data.meta_data.id,
                    i as isize,
                )
            }
        }
    }

    #[inline]
    // ss[related philosophy.zero-copy-discipline]
    fn monitor_not(&mut self) {
        self.local_monitor_index = MONITOR_NOT;
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_capacity(&self) -> usize {
        self.rx.capacity().get()
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_capacity_for(&self, size: Self::MsgSize) -> bool {
        let cap = self.shared_capacity();
        size <= cap
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_is_empty(&self) -> bool {
        self.rx.is_empty()
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_avail_units(&mut self) -> Self::MsgSize {
        let capacity = self.rx.capacity().get();
        let modulus = 2 * capacity;
        let write_idx = self.rx.write_index();
        let read_idx = self.rx.read_index();
        let result = (modulus + write_idx - read_idx) % modulus;
        assert!(result <= capacity);
        result
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_avail_units_for(&mut self, size: Self::MsgSize) -> bool {
        let avail = self.shared_avail_units();
        avail >= size
    }

    // ss[related philosophy.zero-copy-discipline]
    async fn shared_wait_shutdown_or_avail_units(&mut self, count: usize) -> bool {
        let mut one_down = &mut self.oneshot_shutdown;
        if !one_down.is_terminated() {
            let mut operation = &mut self.rx.wait_occupied(count);
            select! { _ = one_down => false, _ = operation => true }
        } else {
            self.rx.occupied_len() >= count
        }
    }

    // ss[related philosophy.zero-copy-discipline]
    async fn shared_wait_closed_or_avail_units(&mut self, count: usize) -> bool {
        if self.rx.occupied_len() >= count {
            true
        } else {
            let mut one_closed = &mut self.is_closed;
            if !one_closed.is_terminated() {
                let mut operation = &mut self.rx.wait_occupied(count);
                select! { _ = one_closed => self.rx.occupied_len() >= count, _ = operation => true }
            } else {
                yield_now::yield_now().await;
                self.rx.occupied_len() >= count
            }
        }
    }

    // ss[related philosophy.zero-copy-discipline]
    async fn shared_wait_avail_units(&mut self, count: usize) -> bool {
        let mut one_down = &mut self.oneshot_shutdown;
        if self.rx.occupied_len() >= count {
            true
        } else if !one_down.is_terminated() {
            let mut operation = &mut self.rx.wait_occupied(count);
            select! { _ = one_down => false, _ = operation => true }
        } else {
            false
        }
    }

    #[inline]
    // ss[related philosophy.zero-copy-discipline]
    fn shared_try_take(&mut self) -> Option<(RxDone, Self::MsgOut)> {
        match self.rx.try_pop() {
            Some(r) => {
                self.take_count.fetch_add(1, Ordering::Relaxed);
                Some((RxDone::Normal(1), r))
            }
            None => None,
        }
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_take_slice(&mut self, target: Self::SliceTarget<'_>) -> RxDone
    where
        Self::MsgItem: Copy,
    {
        let (a, b) = self.rx.as_slices();
        let mut copied = 0;
        let n = a.len().min(target.len());
        if n > 0 {
            let target = unsafe { &mut *(target as *const [T] as *mut [T]) };
            target[..n].copy_from_slice(&a[..n]);
            copied += n;
        }
        if copied < target.len() {
            let m = b.len().min(target.len() - copied);
            if m > 0 {
                let target = unsafe { &mut *(target as *const [T] as *mut [T]) };
                target[copied..copied + m].copy_from_slice(&b[..m]);
                copied += m;
            }
        }
        unsafe {
            self.rx.advance_read_index(copied);
        }
        if copied > 0 {
            self.take_count.fetch_add(1, Ordering::Relaxed);
        }
        RxDone::Normal(copied)
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_peek_slice(&mut self) -> Self::SliceSource<'_> {
        self.rx.as_slices()
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_validate_capacity_items(&self, items_count: usize) -> usize {
        self.shared_capacity().min(items_count)
    }

    // ss[related philosophy.zero-copy-discipline]
    fn shared_avail_items_count(&mut self) -> usize {
        self.shared_avail_units()
    }

    // ss[related philosophy.zero-copy-discipline]
    fn one(&self) -> Self::MsgSize {
        1
    }
}
