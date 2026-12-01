//! Part of `core/src/steady_actor_shadow.rs`: bundle and index wait bodies, periodic wait and defrag flush for the shadow actor.
//!
//! Why: ADR 000 keeps each source file small. The trait impl keeps one-line delegates; the bodies live here.
//! Invariant: each `*_impl` method has the same signature and behavior as the trait method that calls it.

#[allow(unused_imports)]
use super::*;

impl SteadyActorShadow {
    pub(super) async fn wait_avail_vacant_index_impl<R: RxCore, T: TxCore>(
        &self,
        rx: &mut RxCoreBundle<'_, R>,
        tx: &mut TxCoreBundle<'_, T>,
        avail_counts: &[usize],
        vacant_counts: &[T::MsgSize],
    ) -> Option<usize> {
        debug_assert_eq!(
            rx.len(),
            tx.len(),
            "wait_avail_vacant_index: rx and tx bundle length mismatch"
        );
        debug_assert_eq!(
            rx.len(),
            avail_counts.len(),
            "wait_avail_vacant_index: rx bundle and avail_counts length mismatch"
        );
        debug_assert_eq!(
            rx.len(),
            vacant_counts.len(),
            "wait_avail_vacant_index: rx bundle and vacant_counts length mismatch"
        );

        let len = rx.len();
        if len == 0 {
            return None;
        }

        let last_stored = self.index_wait_last_avail_vacant.load(Ordering::Relaxed);
        let start = next_index_wait_start(last_stored, len);
        let len_start = len - start;

        let (rx_head, rx_tail) = rx.split_at_mut(start);
        let (tx_head, tx_tail) = tx.split_at_mut(start);
        for (step, (rx_i, tx_i)) in rx_tail
            .iter_mut()
            .chain(rx_head.iter_mut())
            .zip(tx_tail.iter_mut().chain(tx_head.iter_mut()))
            .enumerate()
        {
            let i = if step < len_start {
                start + step
            } else {
                step - len_start
            };
            let rx_ok = avail_counts[i] == 0 || rx_i.shared_avail_items_count() >= avail_counts[i];
            let tx_ok = tx_i.shared_vacant_units_for(vacant_counts[i]);
            if rx_ok && tx_ok {
                let picked = index_wait_avoid_repeat_lane(len, start, last_stored, i, |j| {
                    let rx_ok_j =
                        avail_counts[j] == 0 || rx[j].shared_avail_items_count() >= avail_counts[j];
                    let tx_ok_j = tx[j].shared_vacant_units_for(vacant_counts[j]);
                    rx_ok_j && tx_ok_j
                });
                self.index_wait_last_avail_vacant
                    .store(picked, Ordering::Relaxed);
                return Some(picked);
            }
        }

        let mut futures = FuturesUnordered::new();
        let (rx_head, rx_tail) = rx.split_at_mut(start);
        let (tx_head, tx_tail) = tx.split_at_mut(start);
        for (step, (rx_i, tx_i)) in rx_tail
            .iter_mut()
            .chain(rx_head.iter_mut())
            .zip(tx_tail.iter_mut().chain(tx_head.iter_mut()))
            .enumerate()
        {
            let i = if step < len_start {
                start + step
            } else {
                step - len_start
            };
            let rx_ok = avail_counts[i] == 0 || rx_i.shared_avail_items_count() >= avail_counts[i];
            let tx_ok = tx_i.shared_vacant_units_for(vacant_counts[i]);
            if rx_ok && tx_ok {
                continue;
            }

            let required_avail = avail_counts[i];
            let required_vacant = vacant_counts[i];
            futures.push(async move {
                if wait_paired_lane_ready(rx_i, tx_i, required_avail, required_vacant).await {
                    Some(i)
                } else {
                    None
                }
            });
        }

        if futures.is_empty() {
            return None;
        }

        loop {
            select! {
                _ = self.oneshot_shutdown.clone().fuse() => return None,
                next = futures.next() => {
                    match next {
                        Some(Some(i)) => {
                            drop(futures);
                            let picked = index_wait_avoid_repeat_lane(len, start, last_stored, i, |j| {
                                let rx_ok_j = avail_counts[j] == 0 || rx[j].shared_avail_items_count() >= avail_counts[j];
                                let tx_ok_j = tx[j].shared_vacant_units_for(vacant_counts[j]);
                                rx_ok_j && tx_ok_j
                            });
                            self.index_wait_last_avail_vacant.store(picked, Ordering::Relaxed);
                            return Some(picked);
                        }
                        Some(None) => {}
                        None => return None,
                    }
                }
            }
        }
    }

    pub(super) async fn wait_avail_index_impl<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        counts: &[usize],
    ) -> Option<usize> {
        debug_assert_eq!(
            this.len(),
            counts.len(),
            "wait_avail_index: bundle and counts length mismatch"
        );

        let len = this.len();
        if len == 0 {
            return None;
        }
        let last_stored = self.index_wait_last_avail.load(Ordering::Relaxed);
        let start = next_index_wait_start(last_stored, len);
        let len_start = len - start;

        let (head, tail) = this.split_at_mut(start);
        for (step, rx) in tail.iter_mut().chain(head.iter_mut()).enumerate() {
            let i = if step < len_start {
                start + step
            } else {
                step - len_start
            };
            if counts[i] > 0 && rx.shared_avail_items_count() >= counts[i] {
                let picked = index_wait_avoid_repeat_lane(len, start, last_stored, i, |j| {
                    counts[j] > 0 && this[j].shared_avail_items_count() >= counts[j]
                });
                self.index_wait_last_avail.store(picked, Ordering::Relaxed);
                return Some(picked);
            }
        }

        let mut futures = FuturesUnordered::new();
        let (head, tail) = this.split_at_mut(start);
        for (step, rx) in tail.iter_mut().chain(head.iter_mut()).enumerate() {
            let i = if step < len_start {
                start + step
            } else {
                step - len_start
            };
            if counts[i] == 0 {
                continue;
            }
            let required = counts[i];
            futures.push(async move {
                if wait_rx_until_avail_items_ready(rx, required).await {
                    Some(i)
                } else {
                    None
                }
            });
        }

        if futures.is_empty() {
            return None;
        }
        loop {
            select! {
                _ = self.oneshot_shutdown.clone().fuse() => return None,
                next = futures.next() => {
                    match next {
                        Some(Some(i)) => {
                            drop(futures);
                            let picked = index_wait_avoid_repeat_lane(len, start, last_stored, i, |j| {
                                counts[j] > 0 && this[j].shared_avail_items_count() >= counts[j]
                            });
                            self.index_wait_last_avail.store(picked, Ordering::Relaxed);
                            return Some(picked);
                        }
                        Some(None) => {}
                        None => return None,
                    }
                }
            }
        }
    }

    pub(super) fn flush_defrag_messages_impl<S: StreamControlItem>(
        &mut self,
        out_item: &mut Tx<S>,
        out_data: &mut Tx<u8>,
        defrag: &mut Defrag<S>,
    ) -> (u32, u32, Option<i32>) {
        debug_assert!(
            out_data.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        debug_assert!(
            out_item.make_closed.is_some(),
            "Send called after channel marked closed"
        );

        let (items_a, items_b) = defrag.ringbuffer_items.1.as_slices();
        let total_items = items_a.len() + items_b.len();
        if total_items == 0 {
            return (0, 0, None);
        }

        let vacant_items = out_item.tx.vacant_len();
        let vacant_bytes = out_data.tx.vacant_len();
        let mut msg_count = 0;
        let mut total_bytes = 0;

        for item in items_a.iter().chain(items_b.iter()) {
            let item_bytes = item.length() as usize;
            if msg_count < vacant_items && total_bytes + item_bytes <= vacant_bytes {
                msg_count += 1;
                total_bytes += item_bytes;
            } else {
                break;
            }
        }

        if msg_count == 0 {
            return (0, 0, Some(defrag.session_id));
        }

        // Push payload bytes
        let (payload_a, payload_b) = defrag.ringbuffer_bytes.1.as_slices();
        let len_a = total_bytes.min(payload_a.len());
        let pushed_a = out_data.tx.push_slice(&payload_a[0..len_a]);
        let len_b = (total_bytes - pushed_a).min(payload_b.len());
        let pushed_b = if len_b > 0 {
            out_data.tx.push_slice(&payload_b[0..len_b])
        } else {
            0
        };
        let pushed_bytes = pushed_a + pushed_b;
        debug_assert_eq!(
            pushed_bytes, total_bytes,
            "Failed to push all payload bytes"
        );
        unsafe {
            defrag.ringbuffer_bytes.1.advance_read_index(pushed_bytes);
        }

        // Push items
        let items_len_a = msg_count.min(items_a.len());
        let items_len_b = msg_count - items_len_a;
        out_item.tx.push_slice(&items_a[0..items_len_a]);
        if items_len_b > 0 {
            out_item.tx.push_slice(&items_b[0..items_len_b]);
        }
        unsafe {
            defrag.ringbuffer_items.1.advance_read_index(msg_count);
        }

        if msg_count == total_items {
            (msg_count as u32, total_bytes as u32, None)
        } else {
            (
                msg_count as u32,
                total_bytes as u32,
                Some(defrag.session_id),
            )
        }
    }

    pub(super) async fn wait_vacant_index_impl<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        counts: &[T::MsgSize],
    ) -> Option<usize> {
        debug_assert_eq!(
            this.len(),
            counts.len(),
            "wait_vacant_index: bundle and counts length mismatch"
        );

        let len = this.len();
        if len == 0 {
            return None;
        }
        let last_stored = self.index_wait_last_vacant.load(Ordering::Relaxed);
        let start = next_index_wait_start(last_stored, len);

        let len_start = len - start;

        let (head, tail) = this.split_at_mut(start);
        for (step, tx) in tail.iter_mut().chain(head.iter_mut()).enumerate() {
            let i = if step < len_start {
                start + step
            } else {
                step - len_start
            };
            if tx.shared_vacant_units_for(counts[i]) {
                let picked = index_wait_avoid_repeat_lane(len, start, last_stored, i, |j| {
                    this[j].shared_vacant_units_for(counts[j])
                });
                self.index_wait_last_vacant.store(picked, Ordering::Relaxed);
                return Some(picked);
            }
        }

        let mut futures = FuturesUnordered::new();
        let (head, tail) = this.split_at_mut(start);
        for (step, tx) in tail.iter_mut().chain(head.iter_mut()).enumerate() {
            let i = if step < len_start {
                start + step
            } else {
                step - len_start
            };
            let required = counts[i];
            futures.push(async move {
                if wait_tx_until_vacant_satisfied(tx, required).await {
                    Some(i)
                } else {
                    None
                }
            });
        }

        loop {
            select! {
                _ = self.oneshot_shutdown.clone().fuse() => return None,
                next = futures.next() => {
                    match next {
                        Some(Some(i)) => {
                            drop(futures);
                            let picked = index_wait_avoid_repeat_lane(len, start, last_stored, i, |j| {
                                this[j].shared_vacant_units_for(counts[j])
                            });
                            self.index_wait_last_vacant.store(picked, Ordering::Relaxed);
                            return Some(picked);
                        }
                        Some(None) => {}
                        None => return None,
                    }
                }
            }
        }
    }

    #[allow(deprecated)]
    pub(super) async fn wait_vacant_bundle_impl<T: TxCore>(
        &self,
        this: &mut TxCoreBundle<'_, T>,
        count: T::MsgSize,
        ready_channels: usize,
    ) -> bool {
        let count_down = ready_channels.min(this.len());
        let result = Arc::new(AtomicBool::new(true));
        let mut futures = FuturesUnordered::new();
        for tx in this.iter_mut().take(count_down) {
            let local_r = result.clone();
            futures.push(async move {
                let bool_result = tx.shared_wait_shutdown_or_vacant_units(count).await;
                if !bool_result {
                    local_r.store(false, Ordering::Relaxed);
                }
            });
        }
        let mut completed = 0;
        loop {
            if completed >= count_down {
                break;
            }
            select! {
                _ = self.oneshot_shutdown.clone().fuse() => {
                    result.store(false, Ordering::Relaxed);
                    break;
                }
                next = futures.next() => {
                    if next.is_some() {
                        completed += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        result.load(Ordering::Relaxed)
    }

    #[allow(deprecated)]
    pub(super) async fn wait_avail_bundle_impl<T: RxCore>(
        &self,
        this: &mut RxCoreBundle<'_, T>,
        count: usize,
        ready_channels: usize,
    ) -> bool {
        let count_down = ready_channels.min(this.len());
        let result = Arc::new(AtomicBool::new(true));
        let mut futures = FuturesUnordered::new();
        for rx in this.iter_mut().take(count_down) {
            let local_r = result.clone();
            futures.push(async move {
                let bool_result = rx.shared_wait_closed_or_avail_units(count).await;
                if !bool_result {
                    local_r.store(false, Ordering::Relaxed);
                }
            });
        }
        let mut completed = 0;
        loop {
            if completed >= count_down {
                break;
            }
            select! {
                _ = self.oneshot_shutdown.clone().fuse() => {
                    result.store(false, Ordering::Relaxed);
                    break;
                }
                next = futures.next() => {
                    if next.is_some() {
                        completed += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        result.load(Ordering::Relaxed)
    }

    pub(super) async fn wait_periodic_impl(&self, duration_rate: Duration) -> bool {
        let now_nanos = self.actor_start_time.elapsed().as_nanos() as u64;
        let last = self.last_periodic_wait.load(Ordering::SeqCst);
        let remaining_duration = if last <= now_nanos {
            duration_rate.saturating_sub(Duration::from_nanos(now_nanos - last))
        } else {
            if Duration::from_nanos(last - now_nanos).gt(&duration_rate) {
                warn!(
                    "the actor {:?} loop took {:?} which is longer than the required periodic time of: {:?}, consider doing less work OR increating the wait_periodic duration.",
                    self.ident,
                    Duration::from_nanos(last - now_nanos),
                    duration_rate
                );
            }
            Duration::ZERO
        };
        self.last_periodic_wait.store(
            remaining_duration.as_nanos() as u64 + now_nanos,
            Ordering::Relaxed,
        );
        let delay = Delay::new(remaining_duration);
        select! {
            _= self.oneshot_shutdown.clone().fuse() => false,
            _= &mut delay.fuse() => true,
        }
    }
}
