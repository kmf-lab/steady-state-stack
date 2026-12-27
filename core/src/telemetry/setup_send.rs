//! Part of `core/src/telemetry/setup.rs`: push one actor's local telemetry (actor and channel counters) to the telemetry collector without blocking.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Tries to send all local telemetry for the given monitor.
///
/// # Parameters
/// - `this`: The local monitor to send telemetry for.
#[inline]
// ss[impl telemetry.builtin-server+2]
pub(crate) fn try_send_all_local_telemetry<const RX_LEN: usize, const TX_LEN: usize>(
    this: &mut SteadyActorSpotlight<RX_LEN, TX_LEN>,
    elapsed_micros: Option<u64>,
) {
    // trace!("try_send_all_local_telemetry for {:?} !!!!TOP TOP TOP!!!!!!!!!!!!!!!!!!!!!!!", this.ident);
    if let Some(ref mut actor_status) = this.telemetry.state {
        // trace!("!!! only sending actor since telemetry.state is supported !!!");

        let clear_status = 'actor_send: {
            if let Some(ref mut lock_guard) = actor_status.tx.try_lock() {
                let tx = lock_guard.deref_mut();
                let capacity = tx.capacity();
                let vacant_units = tx.vacant_units();

                //info!("lock send {:?} !!!!CRITIAL ACTOR SEND!!!!!!!!!!!!!!!!!!!!!!!!!!!{:?} vacant: {:?} last_send:{:?}", this.ident, tx, vacant_units, tx.last_error_send);

                if vacant_units >= (capacity >> 1) {
                } else {
                    let scale = calculate_exponential_channel_backoff(capacity, vacant_units);
                    if let Some(last_elapsed) = elapsed_micros {
                        let sample_interval_micros =
                            (1000u64 * this.frame_rate_ms) / (TELEMETRY_SAMPLES_PER_FRAME as u64);
                        if last_elapsed < scale as u64 * sample_interval_micros {
                            if scale >= 128 {
                                let guard = this.runtime_state.read();
                                let state = guard.deref();
                                if !state.is_in_state(&[
                                    GraphLivelinessState::StopRequested,
                                    GraphLivelinessState::Stopped,
                                    GraphLivelinessState::StoppedUncleanly,
                                ]) {
                                    // Simple progress check
                                    if tx.tx.read_index() == 0 {
                                        error!(
                                            "Actor '{:?}' telemetry overload: scale {} empty {} of {}\n\
                                                             DIAGNOSIS: metrics_collector is NOT consuming (read_index is 0). Telemetry feature likely not enabled or collector not started.",
                                            this.ident, scale, vacant_units, capacity
                                        );
                                    } else {
                                        error!(
                                            "Actor '{:?}' telemetry overload: scale {} empty {} of {}\n\
                                                             DIAGNOSIS: Actor is producing updates too fast for the metrics_collector. Check for high-frequency iteration loops.",
                                            this.ident, scale, vacant_units, capacity
                                        );
                                    }
                                }
                            }
                            break 'actor_send false;
                        }
                    }
                }

                let msg = actor_status.status_message(this.is_running_iteration_count);
                // trace!("message to send {:?} for {:?}",msg, this.ident);
                match tx.shared_try_send(msg) {
                    Ok(_) => {
                        //info!("message to send {:?} for {:?}",msg, this.ident);

                        if let Some(ref mut send_tx) = this.telemetry.send_tx {
                            if tx.local_monitor_index.lt(&MONITOR_NOT) {
                                //happy path
                                send_tx.count[tx.local_monitor_index] += 1;
                                if let Some(last_elapsed) = elapsed_micros {
                                    if last_elapsed >= 1000 * this.frame_rate_ms {
                                        let now = Instant::now();
                                        let dif =
                                            now.duration_since(actor_status.last_telemetry_error);
                                        if dif.as_secs() > MAX_TELEMETRY_ERROR_RATE_SECONDS as u64 {
                                            warn!(
                                                "{:?} consider shortening period of relay_stats_periodic or adding relay_stats_all() in your work loop,\n it is called too infrequently at {}ms which is larger than your frame rate of {}ms",
                                                this.ident,
                                                last_elapsed / 1000,
                                                this.frame_rate_ms
                                            );
                                            actor_status.last_telemetry_error = now;
                                        }
                                    }
                                }
                            } else if tx.local_monitor_index.eq(&MONITOR_UNKNOWN) {
                                //happy path
                                tx.local_monitor_index =
                                    find_my_index(send_tx, tx.channel_meta_data.meta_data.id);
                                if tx.local_monitor_index.lt(&MONITOR_NOT) {
                                    send_tx.count[tx.local_monitor_index] += 1;
                                } else {
                                    //we did not find our index, should not happen unless there is a code error in in shutdown
                                    if tx.local_monitor_index.eq(&MONITOR_UNKNOWN) {
                                        trace!(
                                            "MONITOR_UNKNOWN try send telemetry rx for  {:?} this {:?} with local index {}",
                                            this.ident, send_tx.count, tx.local_monitor_index
                                        );
                                    } else {
                                        trace!(
                                            "MONITOR_NOT try send telemetry rx for  {:?} this {:?} with local index {}",
                                            this.ident, send_tx.count, tx.local_monitor_index
                                        );
                                    }
                                }
                            }
                        }
                        true
                    }
                    Err(_a) => {
                        info!("message unable to send {:?} for {:?}", msg, this.ident);

                        let now = Instant::now();
                        let dif = now.duration_since(actor_status.last_telemetry_error);
                        if dif.as_secs() > MAX_TELEMETRY_ERROR_RATE_SECONDS as u64 {
                            let guard = this.runtime_state.read();

                            let state = guard.deref();
                            if !state.is_in_state(&[
                                GraphLivelinessState::StopRequested,
                                GraphLivelinessState::Stopped,
                                GraphLivelinessState::StoppedUncleanly,
                            ]) {
                                // trace!("full telemetry state channel detected from {:?} value:{:?} full:{:?} capacity: {:?}",
                                //             this.ident, a, tx.find_is_full(), tx.tx.capacity());
                                actor_status.last_telemetry_error = now;
                            }
                        }
                        false
                    }
                }
            } else {
                warn!("unable to get ACTOR DATA lock !!!!!!!!!!!!!!!!!");
                false
            }
        };
        if clear_status {
            actor_status.status_reset(this.is_running_iteration_count);
        }
    } else {
        trace!(
            "try_send_all_local_telemetry skipped actor for {:?}",
            this.ident
        );
    }
    if let Some(ref mut send_tx) = this.telemetry.send_tx {
        if let Some(ref mut lock_guard) = send_tx.tx.try_lock() {
            //trace!("lock send {:?} tx!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!{:?} ", this.ident,send_tx.count);

            if send_tx.count.iter().any(|x| !x.is_zero()) {
                let tx = lock_guard.deref_mut();
                //trace!("try send telemetry rx for  {:?} this {:?} with local index {}",this.ident,send_tx.count, tx.local_monitor_index);
                match tx.shared_try_send(send_tx.count) {
                    Ok(_) => {
                        send_tx.count.fill(0);
                        if tx.local_monitor_index.eq(&MONITOR_UNKNOWN) {
                            tx.local_monitor_index =
                                find_my_index(send_tx, tx.channel_meta_data.meta_data.id);
                            if tx.local_monitor_index.ge(&MONITOR_NOT) {
                                //we did not find our index, should not happen often unless we have code error
                                if tx.local_monitor_index.eq(&MONITOR_UNKNOWN) {
                                    trace!(
                                        "MONITOR_UNKNOWN try send telemetry tx for  {:?} this {:?} with local index {}",
                                        this.ident, send_tx.count, tx.local_monitor_index
                                    );
                                } else {
                                    trace!(
                                        "MONITOR_NOT try send telemetry tx for  {:?} this {:?} with local index {}",
                                        this.ident, send_tx.count, tx.local_monitor_index
                                    );
                                }
                            }
                        }
                    }
                    Err(a) => {
                        let now = Instant::now();
                        let dif = now.duration_since(send_tx.last_telemetry_error);
                        if dif.as_secs() > MAX_TELEMETRY_ERROR_RATE_SECONDS as u64 {
                            warn!(
                                "full telemetry tx channel detected from {:?} value:{:?} full:{:?} capacity: {:?}",
                                this.ident,
                                a,
                                tx.find_is_full(),
                                tx.tx.capacity()
                            );
                            send_tx.last_telemetry_error = now;
                        }
                    }
                }
            }
        } else {
            warn!("unable to get lock");
        }
    } else {
        trace!(
            "try_send_all_local_telemetry skipped tx for {:?}",
            this.ident
        );
    }

    if let Some(ref mut send_rx) = this.telemetry.send_rx {
        if let Some(ref mut lock_guard) = send_rx.tx.try_lock() {
            //trace!("lock send {:?} rx!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!{:?} ", this.ident,send_rx.count);

            if send_rx.count.iter().any(|x| !x.is_zero()) {
                let rx = lock_guard.deref_mut();
                match rx.shared_try_send(send_rx.count) {
                    Ok(_) => {
                        send_rx.count.fill(0);
                        if rx.local_monitor_index.eq(&MONITOR_UNKNOWN) {
                            rx.local_monitor_index =
                                find_my_index(send_rx, rx.channel_meta_data.meta_data.id);
                            if rx.local_monitor_index.ge(&MONITOR_NOT) {
                                //we did find our index, should not happen unless we have a code error.
                                if rx.local_monitor_index.eq(&MONITOR_UNKNOWN) {
                                    trace!(
                                        "MONITOR_UNKNOWN try send telemetry rx for  {:?} this {:?} with local index {}",
                                        this.ident, send_rx.count, rx.local_monitor_index
                                    );
                                } else {
                                    trace!(
                                        "MONITOR_NOT try send telemetry rx for  {:?} this {:?} with local index {}",
                                        this.ident, send_rx.count, rx.local_monitor_index
                                    );
                                }
                            }
                        }
                    }
                    Err(a) => {
                        let now = Instant::now();
                        let dif = now.duration_since(send_rx.last_telemetry_error);
                        if dif.as_secs() > MAX_TELEMETRY_ERROR_RATE_SECONDS as u64 {
                            warn!(
                                "full telemetry rx channel detected from {:?} value:{:?} full:{:?} capacity: {:?}",
                                this.ident,
                                a,
                                rx.find_is_full(),
                                rx.tx.capacity()
                            );
                            send_rx.last_telemetry_error = now;
                        }
                    }
                }
            }
        } else {
            warn!("unable to get lock");
        }
    } else {
        trace!(
            "try_send_all_local_telemetry skipped rx for {:?}",
            this.ident
        );
    }
}
