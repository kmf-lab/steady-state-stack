//! Part of `core/src/steady_actor_spotlight/mod.rs`: liveliness, telemetry relay, periodic wait and call_async/call_blocking bodies for the spotlight actor.
//!
//! Why: ADR 000 keeps each source file small. The trait impl keeps one-line delegates; the bodies live here.
//! Invariant: each `*_impl` method has the same signature and behavior as the trait method that calls it.

#[allow(unused_imports)]
use super::*;

impl<const RX_LEN: usize, const TX_LEN: usize> SteadyActorSpotlight<RX_LEN, TX_LEN> {
    pub(super) async fn wait_periodic_impl(&self, duration_rate: Duration) -> bool {
        let now_nanos = self.actor_start_time.elapsed().as_nanos() as u64;
        let last = self.last_periodic_wait.load(Ordering::SeqCst);
        let remaining_duration = if last <= now_nanos {
            duration_rate.saturating_sub(Duration::from_nanos(now_nanos - last))
        } else {
            if Duration::from_nanos(last - now_nanos).gt(&duration_rate) {
                #[cfg(not(test))]
                warn!(
                    "the actor {:?} loop took {:?} which is longer than the required periodic time of: {:?}, consider doing less work OR increating the wait_periodic duration.",
                    self.ident,
                    Duration::from_nanos(last - now_nanos),
                    duration_rate
                );
                #[cfg(test)]
                debug!(
                    "the actor {:?} loop took {:?} which is longer than the required periodic time of: {:?}",
                    self.ident,
                    Duration::from_nanos(last - now_nanos),
                    duration_rate
                );
            }
            Duration::ZERO //SHOULD NEVER HAPPEN BECAUSE last is in the future.
        };
        //must store now because this wait may be abandoned if data comes in
        self.last_periodic_wait.store(
            remaining_duration.as_nanos() as u64 + now_nanos,
            Ordering::Relaxed,
        );
        let delay = Delay::new(remaining_duration);

        let _guard = self.start_profile(CALL_WAIT);
        let result = select! {
           _= self.oneshot_shutdown.clone().fuse() => false,
           _= &mut delay.fuse() => true
        };
        result
    }

    pub(super) fn relay_stats_smartly_impl(&mut self) -> bool {
        let last_elapsed = self.last_telemetry_send.elapsed();
        let should_send = last_elapsed.as_micros() as u64 * (TELEMETRY_SAMPLES_PER_FRAME as u64)
            >= (1000u64 * self.frame_rate_ms);

        // if self.is_running_iteration_count%10000 == 0 {
        //     trace!("is running {:?} {:?} send? {:?} elapsed:{:?} last send:{:?}",self.is_running_iteration_count
        //         , self.ident, should_send, last_elapsed, self.last_telemetry_send);
        // }

        if should_send {
            setup::try_send_all_local_telemetry(self, Some(last_elapsed.as_micros() as u64));
            self.telemetry.dirty.store(false, Ordering::SeqCst);
            self.last_telemetry_send = Instant::now();
            if ENABLE_TELEMETRY_DEBUG {
                info!(
                    "Telemetry data sent for actor {:?} after {}µs  iteration {} ",
                    self.ident,
                    last_elapsed.as_micros(),
                    self.is_running_iteration_count
                );
            }
            true
        } else {
            if ENABLE_TELEMETRY_DEBUG {
                error!(
                    "Telemetry data not sent for actor {:?} (elapsed: {} µs < threshold)",
                    self.ident,
                    last_elapsed.as_micros()
                );
            }
            self.check_telemetry_delay();
            false
        }
    }

    pub(super) fn is_running_impl<F: FnMut() -> bool>(&mut self, mut accept_fn: F) -> bool {
        // ss[impl state.dirty-at-park+2]
        // ss[impl state.persist-before-park+2]
        crate::state_management::set_thread_strict_persist(self.strict_persist);
        crate::state_management::check_dirty_at_park();

        let current_state = self.runtime_state.read().state.clone();
        if self.oneshot_shutdown.is_terminated() && current_state == GraphLivelinessState::Running {
            // This is the smoking gun of a mismatched Arc instance
            error!(
                "ARCHITECTURE ERROR: Shutdown oneshot fired but Arc state is still Running for {:?}",
                self.ident
            );
            error!("State pointer: {:p}", Arc::as_ptr(&self.runtime_state));
        }

        if current_state == GraphLivelinessState::Building {
            return true;
        }

        let running = crate::steady_actor_core::SteadyActorCore::is_running(
            &self.runtime_state,
            self.ident,
            &mut accept_fn,
        );
        if running && !self.is_running_iteration_count.is_zero() {
            self.relay_stats_smartly();
        } else {
            self.relay_stats();
        }
        self.is_running_iteration_count += 1;
        running
    }

    pub(super) async fn call_async_impl<F>(&self, operation: F) -> Option<F::Output>
    where
        F: Future,
    {
        let operation = operation.fuse();
        futures::pin_mut!(operation); // Pin the future on the stack

        let _guard = self.start_profile(CALL_OTHER);
        if self.oneshot_shutdown.is_terminated() {
            if let Some(duration) = self.is_liveliness_shutdown_timeout() {
                //in this case we know that the shutdown signal happened but we have duration
                //before it is a hard shutdown, so we will wait 4/1 of duration
                select! {
                    _ = Delay::new(duration.div_f32(4f32)).fuse() => None,
                    r = operation => Some(r)
                }
            } else {
                if let Poll::Ready(result) = futures::poll!(&mut operation) {
                    Some(result) // Return value if operation completed
                } else {
                    None
                }
            }
        } else {
            select! { _ = self.oneshot_shutdown.clone().fuse() => None, r = operation.fuse() => Some(r), }
        }
    }

    pub(super) async fn wait_empty_impl<T: TxCore>(&self, this: &mut T) -> bool {
        let _guard = self.start_profile(CALL_WAIT);
        if self.telemetry.is_dirty() {
            let remaining_micros = self.telemetry_remaining_micros();
            if remaining_micros <= 0 {
                this.shared_is_empty()
            } else {
                let dur = Delay::new(Duration::from_micros(remaining_micros as u64));
                let wat = this.shared_wait_empty();
                select! {
                    _ = self.oneshot_shutdown.clone().fuse() => false,
                    _ = dur.fuse() => false,
                    x = wat.fuse() => x
                }
            }
        } else {
            select! {
                _ = self.oneshot_shutdown.clone().fuse() => false,
                x = this.shared_wait_empty().fuse() => x,
            }
        }
    }

    pub(super) fn set_dot_display_text_impl(&mut self, text: Option<&str>) {
        if let Some(ref st) = self.telemetry.state {
            st.set_dot_display_text(text);
        }
    }

    pub(super) fn call_blocking_impl<F, T>(&self, f: F) -> BlockingCallFuture<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        warn!(
            "Blocking calls are not recommended but we do support them. You should however consider async options if possible."
        );
        info!(
            "For engineering help in updating your solution please reach out to support@kmf-lab.com "
        );
        let guard = self.start_profile(CALL_OTHER);
        //this is a blocking call so we drop to measure this as 100% used core
        drop(guard);
        BlockingCallFuture(core_exec::spawn_blocking(f))
    }

    pub(super) fn relay_stats_impl(&mut self) {
        let last_elapsed = self.last_telemetry_send.elapsed();
        setup::try_send_all_local_telemetry(self, Some(last_elapsed.as_micros() as u64));
        self.telemetry.dirty.store(false, Ordering::Relaxed);
        self.last_telemetry_send = Instant::now();
        if ENABLE_TELEMETRY_DEBUG {
            info!(
                "Telemetry data sent for actor {:?} via relay_stats after {} ms",
                self.ident,
                last_elapsed.as_millis()
            );
        }
    }
}
