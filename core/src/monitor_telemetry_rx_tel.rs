//! RxTel implementation for SteadyTelemetryRx, collecting and sending actor telemetry.

#[allow(unused_imports)]
use super::*;

// ss[impl telemetry.prometheus-metrics]
impl<const RXL: usize, const TXL: usize> RxTel for SteadyTelemetryRx<RXL, TXL> {
    // ss[related philosophy.structural-hierarchy]
    fn is_empty_and_closed(&self) -> bool {
        let s = if let Some(send) = &self.send {
            if let Some(mut rx) = send.rx.try_lock() {
                rx.is_empty() && rx.is_closed()
            } else {
                false
            }
        } else {
            true
        };

        let a = if let Some(actor) = &self.actor {
            if let Some(mut rx) = actor.try_lock() {
                rx.is_empty() && rx.is_closed()
            } else {
                false
            }
        } else {
            true
        };

        let t = if let Some(take) = &self.take {
            if let Some(mut rx) = take.rx.try_lock() {
                rx.is_empty() && rx.is_closed()
            } else {
                false
            }
        } else {
            true
        };

        s & a & t
    }

    // ss[impl telemetry.prometheus-metrics]
    fn is_empty(&self) -> bool {
        let s = if let Some(send) = &self.send {
            if let Some(rx) = send.rx.try_lock() {
                rx.is_empty()
            } else {
                false
            }
        } else {
            true
        };

        let a = if let Some(actor) = &self.actor {
            if let Some(rx) = actor.try_lock() {
                rx.is_empty()
            } else {
                false
            }
        } else {
            true
        };

        let t = if let Some(take) = &self.take {
            if let Some(rx) = take.rx.try_lock() {
                rx.is_empty()
            } else {
                false
            }
        } else {
            true
        };

        s & a & t
    }

    // ss[impl telemetry.prometheus-metrics]
    fn actor_metadata(&self) -> Arc<ActorMetaData> {
        self.actor_metadata.clone()
    }

    #[inline]
    // ss[impl telemetry.prometheus-metrics]
    fn tx_channel_id_vec(&self) -> Vec<Arc<ChannelMetaData>> {
        if let Some(send) = &self.send {
            send.details.to_vec()
        } else {
            vec![]
        }
    }

    #[inline]
    // ss[impl telemetry.prometheus-metrics]
    fn rx_channel_id_vec(&self) -> Vec<Arc<ChannelMetaData>> {
        if let Some(take) = &self.take {
            take.details.to_vec()
        } else {
            vec![]
        }
    }

    // ss[impl telemetry.prometheus-metrics]
    fn actor_rx(&self, version: u32) -> Option<Box<SteadyRx<ActorStatus>>> {
        if let Some(act) = &self.actor {
            if let Some(mut act) = act.try_lock() {
                act.deref_mut().rx_version.store(version, Ordering::SeqCst);
            } else {
                error!("Internal error, unable to store rx version");
            }
            Some(Box::new(act.clone()))
        } else {
            None
        }
    }

    // ss[impl telemetry.prometheus-metrics]
    fn consume_actor(&self) -> Option<ActorStatus> {
        if let Some(act) = &self.actor {
            let mut buffer =
                vec![ActorStatus::default(); steady_config::TELEMETRY_COLLECTOR_SLICE_MAX + 1];
            let count_of_actor_status_events = {
                if let Some(mut actor_status_rx) = act.try_lock() {
                    //TODO: if we have no messages then we also do not get any status on graph.dot.
                    actor_status_rx
                        .deref_mut()
                        .shared_take_slice_counting_messages(&mut buffer)
                } else {
                    error!(
                        "Internal error, unable to lock the actor!!!! {:?} ",
                        &self.actor
                    );
                    0
                }
            };

            // Each `ActorStatus` is a disjoint slice since the last `status_reset` after a successful send.
            // Summing `await_total_ns` / `unit_total_ns` yields the combined busy ratio across backlog drained this wake.
            let mut await_total_ns: u64 = 0;
            let mut unit_total_ns: u64 = 0;

            let mut calls = [0u16; 6];
            let mut iteration_sum = 0;
            let mut thread_info: Option<ThreadInfo> = None;
            for status in buffer.iter().take(count_of_actor_status_events) {
                assert!(
                    status.unit_total_ns >= status.await_total_ns,
                    "{} {}",
                    status.unit_total_ns,
                    status.await_total_ns
                );

                iteration_sum += status.iteration_sum;
                await_total_ns += status.await_total_ns;
                assert!(status.unit_total_ns > 0);

                unit_total_ns += status.unit_total_ns;
                if status.thread_info.is_some() {
                    thread_info = status.thread_info;
                }

                for (i, call) in status.calls.iter().enumerate() {
                    calls[i] = calls[i].saturating_add(*call);
                }
            }

            if unit_total_ns == 0 {
                None
            } else {
                // unit_total_ns grows only inside the take loop, and each event
                // asserts unit_total_ns > 0, so a positive sum means count > 0.
                assert!(count_of_actor_status_events > 0);
                Some(ActorStatus {
                    ident: buffer[0].ident,
                    iteration_start: buffer[0].iteration_start, //always the starting iterator count
                    iteration_sum,
                    //we just use the last event for these two, no need to check the others.
                    total_count_restarts: buffer[count_of_actor_status_events - 1]
                        .total_count_restarts,
                    bool_stop: buffer[count_of_actor_status_events - 1].bool_stop,
                    is_quiet: buffer[count_of_actor_status_events - 1].is_quiet,
                    bool_blocking: buffer[count_of_actor_status_events - 1].bool_blocking,
                    await_total_ns,
                    unit_total_ns,
                    thread_info,
                    calls,
                })
            }
        } else {
            None
        }
    }

    // ss[impl telemetry.prometheus-metrics]
    fn consume_dot_subtitle(&self) -> Option<Option<String>> {
        self.dot_subtitle_mailbox
            .as_ref()
            .and_then(|m| m.take_pending())
    }

    #[inline]
    /// Consumes messages from a channel and updates telemetry state, ensuring a "sane" state by
    /// postponing takes when necessary. Returns true if messages were consumed, false otherwise.
    ///
    /// # Arguments
    /// * `channel_state` - Vector of (current_take, current_limit) pairs for each channel.
    /// * `pending_takes` - Vector of postponed take values for each channel.
    /// * `pending_sends` - Vector of postponed send values for each channel.
    // ss[impl telemetry.prometheus-metrics]
    fn consume_take_into(
        &self,
        take_send_source: &mut Vec<(i64, i64)>,
        future_take: &mut Vec<i64>,
        future_send: &mut Vec<i64>,
    ) -> bool {
        if let Some(take) = &self.take {
            let mut buffer = vec![[0usize; RXL]; steady_config::TELEMETRY_COLLECTOR_SLICE_MAX + 1];

            let count = {
                if let Some(mut rx_guard) = take.rx.try_lock() {
                    let rx = rx_guard.deref_mut();
                    rx.shared_take_slice_counting_messages(&mut buffer)
                } else {
                    0
                }
            };
            let populated_slice = &buffer[0..count];

            take.details.iter().for_each(|meta| {
                let max_takeable = take_send_source[meta.id].1 - take_send_source[meta.id].0;
                assert!(max_takeable.ge(&0), "internal error");
                let value_taken = max_takeable.min(future_take[meta.id]);
                take_send_source[meta.id].0 += value_taken;
                future_take[meta.id] -= value_taken;
            });

            populated_slice.iter().for_each(|msg| {
                take.details.iter().zip(msg.iter()).for_each(|(meta, val)| {
                    let limit = take_send_source[meta.id].1;
                    let val = *val as i64;
                    if i64::is_zero(&future_take[meta.id])
                        && val + take_send_source[meta.id].0 <= limit
                    {
                        take_send_source[meta.id].0 += val;
                    } else {
                        future_take[meta.id] += val;
                    }
                });
            });

            take.details.iter().for_each(|meta| {
                let dif = take_send_source[meta.id].1 - take_send_source[meta.id].0;
                if dif > (meta.capacity as i64) {
                    let extra = dif - (meta.capacity as i64);
                    future_send[meta.id] += extra;
                    take_send_source[meta.id].1 -= extra;
                }
            });

            count > 0
        } else {
            false
        }
    }

    #[inline]
    // ss[impl telemetry.prometheus-metrics]
    fn consume_send_into(
        &self,
        take_send_target: &mut Vec<(i64, i64)>,
        future_send: &mut Vec<i64>,
    ) -> bool {
        if let Some(send) = &self.send {
            let mut buffer = vec![[0usize; TXL]; steady_config::TELEMETRY_COLLECTOR_SLICE_MAX + 1];

            let count = {
                if let Some(mut tx_guard) = send.rx.try_lock() {
                    let tx = tx_guard.deref_mut();
                    tx.shared_take_slice_counting_messages(&mut buffer)
                } else {
                    0
                }
            };
            let populated_slice = &buffer[0..count];

            assert_eq!(future_send.len(), take_send_target.len());

            populated_slice.iter().for_each(|msg| {
                send.details.iter().zip(msg.iter()).for_each(|(meta, val)| {
                    take_send_target[meta.id].1 += future_send[meta.id];
                    future_send[meta.id] = 0;
                    take_send_target[meta.id].1 += *val as i64;
                });
            });
            count > 0
        } else {
            false
        }
    }
}

