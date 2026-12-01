//! Part of `core/src/distributed/aeron_subscribe_bundle.rs`: the main poll loop of the Aeron subscribe bundle actor.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Manages the lifecycle and polling of Aeron subscriptions for the actor.
///
/// Registers subscriptions, waits for them to connect, and runs a dynamic polling loop
/// to process incoming data from all streams in the bundle.
///
/// # Arguments
/// - `actor`: The actor instance driving the process.
/// - `tx`: Bundle of stream transmitters for incoming data.
/// - `aeron_channel`: Configuration for Aeron subscriptions.
/// - `stream_id`: Base stream ID; each stream offsets from this.
/// - `state`: Shared state tracking subscription IDs.
///
/// # Returns
/// - `Ok(())` on normal shutdown.
/// - `Err` if initialization fails (e.g., media driver issues).
///
/// # Notes
/// - Uses a round-robin or dynamic scheduling approach, configurable via `ROUND_ROBIN`.
/// - Periodically rechecks connection status to handle network issues.
// ss[related distributed.subscribe-publish]
pub(super) async fn internal_behavior<const GIRTH: usize, C: SteadyActor>(
    mut actor: C,
    tx: SteadyStreamTxBundle<StreamIngress, GIRTH>,
    aeron_channel: Channel,
    stream_id: i32,
    state: SteadyState<AeronSubscribeSteadyState>,
) -> Result<(), Box<dyn Error>> {
    let tx_bundle = tx;
    let mut state = state.lock(AeronSubscribeSteadyState::default).await;
    let mut subs: [Result<Subscription, Box<dyn Error>>; GIRTH] =
        std::array::from_fn(|_| Err("Not Found".into()));

    // Ensure state has enough slots for all streams in the bundle.
    while state.sub_reg_id.len() < GIRTH {
        state.sub_reg_id.push(None);
    }
    info!("waiting on media driver");
    let aeron = actor.aeron_media_driver().expect("media driver available");
    info!("register subscriptions A");
    let mut lock: MutexGuard<'_, Aeron> = aeron.lock().await;
    info!("register subscriptions B");

    // Register subscriptions if not already present.
    for f in 0..GIRTH {
        if state.sub_reg_id[f].is_none() {
            let connection_string = aeron_channel.cstring();
            let stream_id = f as i32 + stream_id;

            match lock.add_subscription(connection_string, stream_id) {
                Ok(reg_id) => {
                    // ss[impl distributed.subscribe-publish]
                    trace!("got this id {} for channel idx {}", reg_id, f);
                    state.sub_reg_id[f] = Some(reg_id);
                }
                Err(e) => {
                    // ss[impl distributed.subscribe-publish]
                    if actor.is_liveliness_stop_requested() {
                        let mut tx_guards = tx_bundle.lock().await;
                        if !actor.is_running(&mut || tx_guards.mark_closed()) {
                            return Ok(());
                        }
                        return Err(format!(
                            "shutdown during bundle subscription registration lane={f}"
                        )
                        .into());
                    }
                    return Err(format!(
                        "Failed to add subscription lane={f} stream_id={stream_id}: {e:?}"
                    )
                    .into());
                }
            };
        }
    }
    drop(lock);

    // Wait for all subscriptions to be found and connected.
    actor.wait(Duration::from_millis(13)).await;
    info!("confirm subscriptions");
    let mut tx_guards = tx_bundle.lock().await;
    for f in 0..GIRTH {
        if let Some(id) = state.sub_reg_id[f] {
            let mut found = false;
            while actor.is_running(&mut || tx_guards.mark_closed()) && !found {
                trace!("looking for subscription {}", id);
                let sub = {
                    let mut lock: MutexGuard<'_, Aeron> = aeron.lock().await;
                    lock.find_subscription(id)
                };
                match sub {
                    Err(e) => {
                        if actor.is_liveliness_stop_requested() {
                            trace!("stop detected before finding subscription");
                            subs[f] = Err("Shutdown requested while waiting".into());
                            found = true;
                        }
                        if !e.to_string().contains("NotReady") {
                            error!("error {:?} while looking for subscription {}", e, id);
                        }
                        actor.wait(Duration::from_millis(13)).await;
                        actor.relay_stats();
                    }
                    Ok(subscription) => {
                        trace!("found subscription {}", id);
                        match Arc::<std::sync::Mutex<Subscription>>::try_unwrap(subscription) {
                            Ok(mutex) => match mutex.into_inner() {
                                Ok(subscription) => {
                                    subs[f] = Ok(subscription);
                                    found = true;
                                }
                                Err(_) => panic!("Failed to unwrap Mutex"),
                            },
                            Err(_) => panic!("Failed to unwrap Arc. Are there other references?"),
                        }
                    }
                }
            }
        } else {
            return Err("Check if Media Driver is running.".into());
        }
    }

    info!(
        "running: '{:?}' all subscriptions in place",
        actor.identity().label
    );
    let mut assume_connected = [false; GIRTH];

    // Log initial connection status for all subscriptions.
    for i in 0..GIRTH {
        match &subs[i] {
            Ok(subscription) => {
                let ref_images = subscription.images();
                assume_connected[i] = subscription.is_connected();
                trace!(
                    "{:?} connected: {:?} status: {:?} images: {:?}",
                    i,
                    assume_connected[i],
                    subscription.channel_status(),
                    ref_images.len()
                );
            }
            Err(e) => {
                warn!("{:?} {:?}", i, e);
            }
        }
    }

    // Bootstrap: poll all lanes until connected or deadline (IPC needs poll to establish images).
    // ss[related distributed.subscribe-publish]
    const BOOTSTRAP_DEADLINE: Duration = Duration::from_secs(10);
    let bootstrap_start = Instant::now();
    while actor.is_running(&mut || tx_guards.mark_closed())
        && bootstrap_start.elapsed() < BOOTSTRAP_DEADLINE
    {
        let mut all_connected = true;
        for i in 0..GIRTH {
            match &mut subs[i] {
                Ok(subscription) => {
                    if !subscription.is_connected() {
                        all_connected = false;
                        let tx_stream = &mut tx_guards[i];
                        let _ = poll_aeron_subscription(
                            tx_stream,
                            subscription,
                            &mut actor,
                            Instant::now(),
                        )
                        .await;
                        assume_connected[i] = subscription.is_connected();
                    }
                }
                Err(_) => all_connected = false,
            }
        }
        if all_connected {
            break;
        }
        actor.wait(Duration::from_millis(5)).await;
    }

    // Main polling loop: dynamically schedule and poll subscriptions.
    let mut now = Instant::now();
    let mut next_times = [now; GIRTH];
    let mut iteration = 0;

    while actor.is_running(&mut || tx_guards.mark_closed()) {
        // Find the subscription scheduled to poll next.
        let mut earliest_idx = 0;
        let mut earliest_time = next_times[0];
        for i in 1..GIRTH {
            if next_times[i] < earliest_time {
                earliest_time = next_times[i];
                earliest_idx = i;
            }
        }

        // Wait until the scheduled poll time.
        if earliest_time > now {
            let time_to_wait = earliest_time - now;
            let tx_stream = &mut tx_guards[earliest_idx];
            if time_to_wait > tx_stream.max_poll_latency {
                trace!("time to wait exceeds max latency {:?}", time_to_wait);
            }
            if time_to_wait > Duration::from_millis(5) {
                error!(
                    "long wait {:?} for subscription {:?}",
                    time_to_wait, earliest_idx
                );
            }
            actor.wait_periodic(time_to_wait).await;
        }
        now = Instant::now();

        // Poll the subscription and schedule the next poll.
        {
            let tx_stream = &mut tx_guards[earliest_idx];
            // Periodically recheck connection status
            if iteration & ((1 << 16) - 1) == 0 {
                for i in 0..GIRTH {
                    match &mut subs[i] {
                        Ok(subscription) => {
                            let do_periodic_check = iteration & ((1 << 18) - 1) == 0;
                            if !assume_connected[i] || do_periodic_check {
                                if !assume_connected[i] {
                                    warn!("not connected, rechecking for subscription {}", i);
                                }
                                assume_connected[i] = subscription.is_connected();
                            }
                        }
                        Err(e) => {
                            warn!("{:?} {:?}", i, e);
                        }
                    }
                }
            }

            // Poll even when not yet connected so IPC images can establish when publication offers.
            let dynamic = match &mut subs[earliest_idx] {
                Ok(subscription) => {
                    let delay =
                        poll_aeron_subscription(tx_stream, subscription, &mut actor, now).await;
                    if !assume_connected[earliest_idx] {
                        assume_connected[earliest_idx] = subscription.is_connected();
                    }
                    if assume_connected[earliest_idx] {
                        delay
                    } else {
                        Duration::from_millis(20)
                    }
                }
                Err(e) => {
                    error!("Internal error, subscription missing: {:?}", e);
                    Duration::from_secs(i32::MAX as u64) // Effectively halt polling.
                }
            };

            // Schedule the next poll using either fixed or dynamic interval.
            next_times[earliest_idx] = now
                + if let Some(fixed) = ROUND_ROBIN {
                    fixed
                } else {
                    dynamic
                };
        }
        iteration += 1;
    }
    info!("Subscribe shutting down.");
    Ok(())
}
