//! Part of `core/src/steady_actor_spotlight/mod.rs`: channel send, take, peek and defrag-flush bodies for the spotlight actor.
//!
//! Why: ADR 000 keeps each source file small. The trait impl keeps one-line delegates; the bodies live here.
//! Invariant: each `*_impl` method has the same signature and behavior as the trait method that calls it.

#[allow(unused_imports)]
use super::*;

impl<const RX_LEN: usize, const TX_LEN: usize> SteadyActorSpotlight<RX_LEN, TX_LEN> {
    pub(super) fn flush_defrag_messages_impl<S: StreamControlItem>(
        &mut self,
        out_item: &mut Tx<S>,
        out_data: &mut Tx<u8>,
        defrag: &mut Defrag<S>,
    ) -> (u32, u32, Option<i32>) {
        if let Some(ref mut st) = self.telemetry.state {
            let _ = st.calls[CALL_BATCH_WRITE].fetch_update(
                Ordering::Relaxed,
                Ordering::Relaxed,
                |f| Some(f.saturating_add(1)),
            );
        }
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
        assert_eq!(
            pushed_bytes, total_bytes,
            "Failed to push all payload bytes"
        );
        unsafe {
            defrag.ringbuffer_bytes.1.advance_read_index(pushed_bytes);
        }

        let items_len_a = msg_count.min(items_a.len());
        let items_len_b = msg_count - items_len_a;
        out_item.tx.push_slice(&items_a[0..items_len_a]);
        if items_len_b > 0 {
            out_item.tx.push_slice(&items_b[0..items_len_b]);
        }
        unsafe {
            defrag.ringbuffer_items.1.advance_read_index(msg_count);
        }

        if msg_count > 0 {
            if let Some(ref mut tel) = self.telemetry.send_tx {
                self.telemetry.dirty.store(true, Ordering::Relaxed);
                out_item.local_monitor_index = tel.process_event(
                    out_item.local_monitor_index,
                    out_item.channel_meta_data.meta_data.id,
                    msg_count as isize,
                );
                out_data.local_monitor_index = tel.process_event(
                    out_data.local_monitor_index,
                    out_data.channel_meta_data.meta_data.id,
                    total_bytes as isize,
                );
            } else {
                out_item.local_monitor_index = MONITOR_NOT;
                out_data.local_monitor_index = MONITOR_NOT;
            }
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

    pub(super) async fn send_async_impl<T: TxCore>(
        &mut self,
        this: &mut T,
        a: T::MsgIn<'_>,
        saturation: SendSaturation,
    ) -> SendOutcome<T::MsgOut> {
        let guard = self.start_profile(CALL_SINGLE_WRITE);
        let timeout = if self.telemetry.is_dirty() {
            //we add one more frame just to let the natural processing take care of this in more cases
            let remaining_micros = self.telemetry_remaining_micros();
            if remaining_micros <= 0 {
                Some(Duration::from_millis(self.frame_rate_ms))
            } else {
                Some(
                    Duration::from_micros(remaining_micros as u64)
                        + Duration::from_millis(self.frame_rate_ms),
                )
            }
        } else {
            None
        };
        let done_one = this.done_one(&a);
        let result = this
            .shared_send_async_timeout(a, self.ident, saturation, timeout)
            .await;
        drop(guard);
        match result {
            SendOutcome::Success => {
                if let Some(ref mut tel) = self.telemetry.send_tx {
                    this.telemetry_inc(done_one, tel);
                    self.telemetry.dirty.store(true, Ordering::Relaxed);
                } else {
                    this.monitor_not();
                }
                SendOutcome::Success
            }
            SendOutcome::Blocked(sensitive) => SendOutcome::Blocked(sensitive),
            SendOutcome::Timeout(sensitive) => SendOutcome::Timeout(sensitive),
            SendOutcome::Closed(sensitive) => SendOutcome::Closed(sensitive),
        }
    }

    pub(super) async fn take_async_with_timeout_impl<T>(
        &mut self,
        this: &mut Rx<T>,
        user_timeout: Duration,
    ) -> Option<T> {
        let guard = self.start_profile(CALL_SINGLE_READ);
        let shutdown_timeout = if self.telemetry.is_dirty() {
            let remaining_micros = self.telemetry_remaining_micros();
            if remaining_micros <= 0 {
                Some(Duration::from_micros(0))
            } else {
                Some(Duration::from_micros(remaining_micros as u64))
            }
        } else {
            None
        };
        let timeout = if let Some(st) = shutdown_timeout {
            st.min(user_timeout)
        } else {
            user_timeout
        };
        let result = this.shared_take_async_timeout(Some(timeout)).await;
        drop(guard);
        match result {
            Some(result) => {
                if let Some(ref mut tel) = self.telemetry.send_rx {
                    this.telemetry_inc(RxDone::Normal(1), tel);
                    self.telemetry.dirty.store(true, Ordering::Relaxed);
                } else {
                    this.monitor_not();
                }
                Some(result)
            }
            None => None,
        }
    }

    pub(super) async fn take_async_impl<T>(&mut self, this: &mut Rx<T>) -> Option<T> {
        let guard = self.start_profile(CALL_SINGLE_READ);
        let shutdown_timeout = if self.telemetry.is_dirty() {
            let remaining_micros = self.telemetry_remaining_micros();
            if remaining_micros <= 0 {
                Some(Duration::from_micros(0))
            } else {
                Some(Duration::from_micros(remaining_micros as u64))
            }
        } else {
            None
        };
        let result = this.shared_take_async_timeout(shutdown_timeout).await;
        drop(guard);
        match result {
            Some(result) => {
                if let Some(ref mut tel) = self.telemetry.send_rx {
                    this.telemetry_inc(RxDone::Normal(1), tel);
                    self.telemetry.dirty.store(true, Ordering::Relaxed);
                } else {
                    this.monitor_not();
                }
                Some(result)
            }
            None => None,
        }
    }

    pub(super) fn take_into_iter_impl<'a, T: Sync + Send>(
        &mut self,
        this: &'a mut Rx<T>,
    ) -> impl Iterator<Item = T> + 'a {
        if let Some(ref st) = self.telemetry.state {
            let _ =
                st.calls[CALL_BATCH_READ].fetch_update(Ordering::Relaxed, Ordering::Relaxed, |f| {
                    Some(f.saturating_add(1))
                });
        }
        let units = this.shared_avail_units();
        if let Some(ref mut tel) = self.telemetry.send_rx {
            self.telemetry.dirty.store(true, Ordering::Relaxed);
            let drift = this.iterator_count_drift.load(Ordering::Relaxed);
            this.iterator_count_drift.store(0, Ordering::Relaxed);
            let done_count = RxDone::Normal((units as isize + drift) as usize);
            this.telemetry_inc(done_count, tel);
        } else {
            this.monitor_not();
        }
        let iterator_count_drift = this.iterator_count_drift.clone();
        DriftCountIterator::new(units, this.shared_take_into_iter(), iterator_count_drift)
    }

    pub(super) fn try_send_impl<T: TxCore>(
        &mut self,
        this: &mut T,
        msg: T::MsgIn<'_>,
    ) -> SendOutcome<T::MsgOut> {
        if let Some(ref mut st) = self.telemetry.state {
            let _ = st.calls[CALL_SINGLE_WRITE].fetch_update(
                Ordering::Relaxed,
                Ordering::Relaxed,
                |f| Some(f.saturating_add(1)),
            );
        }
        match this.shared_try_send(msg) {
            Ok(done_count) => {
                if let Some(ref mut tel) = self.telemetry.send_tx {
                    this.telemetry_inc(done_count, tel);
                    self.telemetry.dirty.store(true, Ordering::Relaxed);
                } else {
                    this.monitor_not();
                }
                SendOutcome::Success
            }
            Err(sensitive) => SendOutcome::Blocked(sensitive),
        }
    }

    pub(super) fn try_take_impl<T: RxCore>(&mut self, this: &mut T) -> Option<T::MsgOut> {
        if let Some(ref st) = self.telemetry.state {
            let _ = st.calls[CALL_SINGLE_READ].fetch_update(
                Ordering::Relaxed,
                Ordering::Relaxed,
                |f| Some(f.saturating_add(1)),
            );
        }
        match this.shared_try_take() {
            Some((done_count, msg)) => {
                if let Some(ref mut tel) = self.telemetry.send_rx {
                    this.telemetry_inc(done_count, tel);
                    self.telemetry.dirty.store(true, Ordering::Relaxed);
                } else {
                    this.monitor_not();
                }
                Some(msg)
            }
            None => None,
        }
    }

    pub(super) fn send_iter_until_full_impl<T, I: Iterator<Item = T>>(
        &mut self,
        this: &mut Tx<T>,
        iter: I,
    ) -> usize {
        if let Some(ref mut st) = self.telemetry.state {
            let _ = st.calls[CALL_BATCH_WRITE].fetch_update(
                Ordering::Relaxed,
                Ordering::Relaxed,
                |f| Some(f.saturating_add(1)),
            );
        }
        let done = this.shared_send_iter_until_full(iter);
        this.local_monitor_index = if let Some(ref mut tel) = self.telemetry.send_tx {
            self.telemetry.dirty.store(true, Ordering::Relaxed);
            tel.process_event(
                this.local_monitor_index,
                this.channel_meta_data.meta_data.id,
                done as isize,
            )
        } else {
            MONITOR_NOT
        };
        done
    }

    pub(super) fn send_slice_impl<T: TxCore>(
        &mut self,
        this: &mut T,
        slice: T::SliceSource<'_>,
    ) -> TxDone
    where
        T::MsgOut: Copy,
    {
        if let Some(ref mut st) = self.telemetry.state {
            let _ = st.calls[CALL_BATCH_WRITE].fetch_update(
                Ordering::Relaxed,
                Ordering::Relaxed,
                |f| Some(f.saturating_add(1)),
            );
        }
        let done = this.shared_send_slice(slice);

        if let Some(ref mut tel) = self.telemetry.send_tx {
            this.telemetry_inc(done, tel);
            self.telemetry.dirty.store(true, Ordering::Relaxed);
        } else {
            this.monitor_not();
        }

        done
    }

    pub(super) fn take_slice_impl<T: RxCore>(
        &mut self,
        this: &mut T,
        slice: T::SliceTarget<'_>,
    ) -> RxDone
    where
        T::MsgItem: Copy,
    {
        if let Some(ref st) = self.telemetry.state {
            let _ =
                st.calls[CALL_BATCH_READ].fetch_update(Ordering::Relaxed, Ordering::Relaxed, |f| {
                    Some(f.saturating_add(1))
                });
        }
        let done = this.shared_take_slice(slice);
        if let Some(ref mut tel) = self.telemetry.send_rx {
            this.telemetry_inc(done, tel);
            self.telemetry.dirty.store(true, Ordering::Relaxed);
        } else {
            this.monitor_not();
        }
        done
    }

    pub(super) fn advance_send_index_impl<T: TxCore>(
        &mut self,
        this: &mut T,
        count: T::MsgSize,
    ) -> TxDone {
        if let Some(ref st) = self.telemetry.state {
            let _ = st.calls[CALL_BATCH_WRITE].fetch_update(
                Ordering::Relaxed,
                Ordering::Relaxed,
                |f| Some(f.saturating_add(1)),
            );
        }
        let done = this.shared_advance_index(count);
        if let Some(ref mut tel) = self.telemetry.send_tx {
            this.telemetry_inc(done, tel);
            self.telemetry.dirty.store(true, Ordering::Relaxed);
        } else {
            this.monitor_not();
        }

        done
    }

    pub(super) fn advance_take_index_impl<T: RxCore>(
        &mut self,
        this: &mut T,
        count: T::MsgSize,
    ) -> RxDone {
        if let Some(ref st) = self.telemetry.state {
            let _ =
                st.calls[CALL_BATCH_READ].fetch_update(Ordering::Relaxed, Ordering::Relaxed, |f| {
                    Some(f.saturating_add(1))
                });
        }
        let done = this.shared_advance_index(count);
        if let Some(ref mut tel) = self.telemetry.send_rx {
            this.telemetry_inc(done, tel);
            self.telemetry.dirty.store(true, Ordering::Relaxed);
        } else {
            this.monitor_not();
        }
        done
    }

    pub(super) async fn peek_async_impl<'a, T: RxCore>(
        &'a self,
        this: &'a mut T,
    ) -> Option<T::MsgPeek<'a>> {
        let _guard = self.start_profile(CALL_OTHER);
        let timeout = if self.telemetry.is_dirty() {
            let remaining_micros = self.telemetry_remaining_micros();
            if remaining_micros <= 0 {
                Some(Duration::from_millis(0))
            } else {
                Some(Duration::from_micros(remaining_micros as u64))
            }
        } else {
            None
        };
        this.shared_peek_async_timeout(timeout).await
    }
}
