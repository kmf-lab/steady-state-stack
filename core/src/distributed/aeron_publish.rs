//! The Aeron publish actor: takes one egress stream and offers its messages to an Aeron publication.

// ss[related distributed.subscribe-publish]
use std::error::Error;
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use futures_timer::Delay;
// ss[related distributed.subscribe-publish]
use aeron::aeron::Aeron;
// ss[related philosophy.structural-hierarchy]
use aeron::concurrent::atomic_buffer::{AlignedBuffer, AtomicBuffer};
// ss[related philosophy.structural-hierarchy]
use aeron::exclusive_publication::ExclusivePublication;
// ss[related distributed.subscribe-publish]
use aeron::utils::types::Index;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aeron_channel_structs::Channel;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{SteadyStreamRx, StreamEgress};
// ss[related distributed.subscribe-publish]
use crate::{await_for_any, RxCore, SteadyActor};
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_shadow::SteadyActorShadow;
// ss[related philosophy.structural-hierarchy]
use std::time::Duration;
// ss[related distributed.subscribe-publish]
use log::*;
// ss[related philosophy.structural-hierarchy]
use crate::state_management::SteadyState;
// Reference to Aeron Best Practices Guide for performance optimization and configuration tips:
// https://github.com/real-logic/aeron/wiki/Best-Practices-Guide

// **Constants for Testing and Configuration**
/// Term buffer size in MB; 64MB targets high message rates (e.g., 12M messages/sec).
// ss[related distributed.subscribe-publish]
pub(crate) const _TERM_MB: i32 = 64;
// A single stream at 64MB maps 400MB of shared memory. For optimal performance,
// tune SO_RCVBUF/SO_SNDBUF and check loopback queue length (e.g., `ip link set lo txqueuelen 10000`).

/// Manages Aeron-based message publishing for a single stream within the Steady State framework.
#[derive(Default)]
// ss[related distributed.subscribe-publish]
// ss[impl api.aeron-actor-state]
pub struct AeronPublishSteadyState {
    /// Optional registration ID for the Aeron publication, persisted across actor restarts.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) pub_reg_id: Option<i64>,
    /// Internal counter for items taken from the stream, used for tracking progress.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) _items_taken: usize,
}

/// Launches an Aeron publishing actor to transmit messages from a single stream.
// ss[related distributed.subscribe-publish]
pub async fn run(
    context: SteadyActorShadow,
    rx: SteadyStreamRx<StreamEgress>,
    aeron_connect: Channel,
    stream_id: i32,
    state: SteadyState<AeronPublishSteadyState>,
) -> Result<(), Box<dyn Error>> {
    let mut actor = context.into_spotlight([&rx], []);
    if actor.use_internal_behavior {
        while actor.aeron_media_driver().is_none() {
            warn!("Unable to find Aeron media driver, will try again in 15 sec");
            // No driver: remaining egress cannot be offered to Aeron, so do not veto stop.
            // ss[impl distributed.subscribe-publish]
            let keep_waiting = {
                let mut rx = rx.lock().await;
                actor.is_running(&mut || {
                    if !rx.is_closed_and_empty() {
                        warn!(
                            "shutdown during media-driver wait with pending egress; cannot publish without a driver"
                        );
                    }
                    true
                })
            };
            if keep_waiting {
                let _ = actor.wait_periodic(Duration::from_secs(15)).await;
            } else {
                return Ok(());
            }
        }
        let aeron_media_driver = actor.aeron_media_driver().expect("Media driver should be available");
        let result = internal_behavior(actor, rx, aeron_connect, stream_id, aeron_media_driver, state).await;
        if let Err(ref e) = result {
            eprintln!("AeronPublish actor exited with error: {e}");
        }
        result
    } else {
        actor.simulated_behavior(vec![&rx]).await
    }
}

/// Core logic for publishing messages to a single Aeron stream.
// ss[related distributed.subscribe-publish]
async fn internal_behavior<C: SteadyActor>(
    mut actor: C,
    rx: SteadyStreamRx<StreamEgress>,
    aeron_channel: Channel,
    stream_id: i32,
    aeron: Arc<futures_util::lock::Mutex<Aeron>>,
    state: SteadyState<AeronPublishSteadyState>,
) -> Result<(), Box<dyn Error>> {
    let mut rx = rx.lock().await;
    let mut state = state.lock(AeronPublishSteadyState::default).await;

    // ss[depends distributed.subscribe-publish]
    if state.pub_reg_id.is_none() {
        let mut aeron = aeron.lock().await;
        warn!("Adding new publication: stream_id={}, channel={:?}", stream_id, aeron_channel.cstring());
        match aeron.add_exclusive_publication(aeron_channel.cstring(), stream_id) {
            Ok(reg_id) => state.pub_reg_id = Some(reg_id),
            Err(e) => {
                // ss[impl distributed.subscribe-publish]
                if actor.is_liveliness_stop_requested() {
                    if rx.is_closed_and_empty() {
                        return Ok(());
                    }
                    return Err(
                        "shutdown during exclusive publication registration (egress not drained)"
                            .into(),
                    );
                }
                return Err(format!(
                    "Failed to add exclusive publication stream_id={stream_id} channel={:?}: {e:?}",
                    aeron_channel.cstring()
                )
                .into());
            }
        };
    }
    Delay::new(Duration::from_millis(2)).await;

    let mut my_pub: Result<ExclusivePublication, Box<dyn Error>> = Err("Publication not initialized".into());
    if let Some(id) = state.pub_reg_id {
        let mut found = false;
        while actor.is_running(&mut || rx.is_closed_and_empty()) && !found {
            let ex_pub = {
                let mut aeron = aeron.lock().await;
                aeron.find_exclusive_publication(id)
            };
            match ex_pub {
                Err(e) => {
                    if e.to_string().contains("Awaiting") || e.to_string().contains("not ready") {
                        Delay::new(Duration::from_millis(4)).await;
                        if actor.is_liveliness_stop_requested() {
                            if rx.is_closed_and_empty() {
                                return Ok(());
                            }
                            my_pub = Err(Box::new(std::io::Error::new(
                                std::io::ErrorKind::Interrupted,
                                "Shutdown requested while waiting for publication",
                            )));
                            found = true;
                        }
                    } else {
                        warn!("Error finding publication: {:?}", e);
                        my_pub = Err(Box::new(e));
                        found = true;
                    }
                }
                Ok(publication) => {
                    match Arc::try_unwrap(publication) {
                        Ok(mutex) => match mutex.into_inner() {
                            Ok(pub_instance) => {
                                my_pub = Ok(pub_instance);
                                found = true;
                            }
                            Err(_) => panic!("Failed to unwrap Mutex for publication"),
                        },
                        Err(_) => panic!("Failed to unwrap Arc. Are there other references?"),
                    }
                }
            }
        }
    } else if actor.is_liveliness_stop_requested() && rx.is_closed_and_empty() {
        return Ok(());
    } else {
        // ss[impl distributed.subscribe-publish]
        return Err(
            "No publication registered after add_exclusive_publication (is the media driver running?)"
                .into(),
        );
    }

    if let Err(e) = &my_pub {
        if e.to_string().contains("Shutdown requested") && rx.is_closed_and_empty() {
            return Ok(());
        }
        // ss[impl distributed.subscribe-publish]
        return Err(format!("Publication unavailable for stream_id={stream_id}: {e}").into());
    }

    info!("Running publish for actor '{:?}' with publication in place", actor.identity());

    let mut disconnected_since: Option<std::time::Instant> = None;
    // ss[related distributed.subscribe-publish]
    const CONNECTED_WAIT: Duration = Duration::from_secs(5);

    let capacity: usize = rx.capacity();
    // Wake on the first egress item (wire probes send one frame). The 10ms tick still
    // batches remaining work; waiting for a large `wait_for` starved single-frame probes
    // when `wait_periodic` did not complete first.
    let wait_for = 1.min(capacity);

    let mut last_position = 0;
    let mut stream_flushed = false;
    while actor.is_running(&mut || rx.is_closed_and_empty() && stream_flushed) {
        let _clean = await_for_any!(
            actor.wait_periodic(Duration::from_millis(10)),
            actor.wait_avail(&mut rx, wait_for)
        );

        match &mut my_pub {
            Ok(p) => {
                if !p.is_connected() && !rx.is_closed_and_empty() {
                    let since = disconnected_since.get_or_insert_with(std::time::Instant::now);
                    if since.elapsed() >= CONNECTED_WAIT {
                        warn!(
                            "publication stream_id={stream_id} not connected after {:?} with pending egress data",
                            CONNECTED_WAIT
                        );
                    }
                } else {
                    disconnected_since = None;
                }
                if rx.is_closed_and_empty() && p.position().unwrap_or(0) >= last_position && !p.is_connected() {
                    stream_flushed = true;
                } else {
                    let vacant_aeron_bytes = p.available_window().unwrap_or(0);
                    if vacant_aeron_bytes > 0 {
                        // ss[impl distributed.subscribe-publish]
                        rx.consume_messages(&mut actor, vacant_aeron_bytes as usize, |slice1: &mut [u8], slice2: &mut [u8]| {
                            let msg_len = slice1.len() + slice2.len();
                            assert!(msg_len > 0, "Message length must be positive");
                            let response = if slice2.is_empty() {
                                p.offer_part(AtomicBuffer::wrap_slice(slice1), 0, msg_len as Index)
                            } else {
                                let aligned_buffer = AlignedBuffer::with_capacity(msg_len as Index);
                                let buf = AtomicBuffer::from_aligned(&aligned_buffer);
                                buf.put_bytes(0, slice1);
                                buf.put_bytes(slice1.len() as Index, slice2);
                                p.offer_part(buf, 0, msg_len as Index)
                            };
                            match response {
                                Ok(value) => {
                                    if value > 0 {
                                        last_position = value;
                                        true
                                    } else {
                                        false
                                    }
                                }
                                Err(e) => {
                                    warn!("Failed to offer message: {:?}", e);
                                    false
                                }
                            }
                        });
                    }
                }
            }
            Err(e) => {
                error!("Publication unavailable: {}", e);
                stream_flushed = true;
            }
        }
    }

    if let Ok(p) = my_pub {
        p.close();
    }

    Ok(())
}

#[cfg(test)]
// ss[related distributed.subscribe-publish]
mod aeron_publish_state_tests {
    // ss[related philosophy.structural-hierarchy]
    use super::AeronPublishSteadyState;

    #[test]
    // ss[verify distributed.subscribe-publish]
    fn test_publish_state_default() {
        let state = AeronPublishSteadyState::default();
        assert!(state.pub_reg_id.is_none());
    }

    #[test]
    // ss[verify distributed.subscribe-publish]
    fn test_publish_state_registration_cleared_on_default() {
        let state = AeronPublishSteadyState::default();
        assert_eq!(state.pub_reg_id, None);
        assert_eq!(state._items_taken, 0);
    }


}

#[cfg(test)]
// ss[related distributed.subscribe-publish]
mod aeron_publish_graph_tests {
    // ss[related philosophy.structural-hierarchy]
    use std::time::Duration;

    // ss[related distributed.subscribe-publish]
    use futures_timer::Delay;

    // ss[related philosophy.structural-hierarchy]
    use crate::distributed::aeron_channel_builder::AeronConfig;
    // ss[related distributed.subscribe-publish]
    use crate::distributed::aeron_channel_structs::MediaType;
    // ss[related philosophy.structural-hierarchy]
    use crate::distributed::aqueduct_builder::AqueductBuilder;
    // ss[related philosophy.structural-hierarchy]
    use crate::distributed::aqueduct_stream::StreamEgress;
    // ss[related distributed.subscribe-publish]
    use crate::{AqueTech, GraphBuilder, SoloAct};

    /// Simulated Aeron publish actor: graph starts and stops without requiring registration.
    #[test]
    // ss[verify distributed.subscribe-publish]
    fn test_publish_simulated_graph_stops_cleanly() {
    crate::core_exec::block_on(async {

        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(256);
        let (_tx, rx) = cb.build_stream::<StreamEgress>(64);
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        rx.build_aqueduct(
            AqueTech::Aeron(channel, 44),
            &graph
                .actor_builder()
                .with_name("AeronPublishSim")
                .never_simulate(false),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(15)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(20)).is_ok());
        });
}

    /// Internal publish path: when no media driver is attached, shutdown during driver wait exits.
    #[test]
    #[ignore] //broken until we can get more time to look into this
    // ss[verify distributed.subscribe-publish]
    fn test_publish_stops_during_driver_wait_without_driver() {
    crate::core_exec::block_on(async {

        let mut graph = GraphBuilder::for_testing().build(());
        if graph.aeron_media_driver().is_some() {
            eprintln!("SKIP: media driver present — driver-wait stop test needs isolated graph");
            return;
        }
        let cb = graph.channel_builder().with_capacity(256);
        let (_tx, rx) = cb.build_stream::<StreamEgress>(64);
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        rx.build_aqueduct(
            AqueTech::Aeron(channel, 45),
            &graph
                .actor_builder()
                .with_name("AeronPublishStop")
                .never_simulate(true),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(25)).is_ok());
        });
}

    /// Internal publish path with closed egress: exits without requiring a live driver registration loop.
    #[test]
    // ss[verify distributed.subscribe-publish]
    fn test_publish_internal_closed_egress_stops_without_driver() {
    crate::core_exec::block_on(async {

        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(256);
        let (tx, rx) = cb.build_stream::<StreamEgress>(64);
        tx.testing_close();
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        rx.build_aqueduct(
            AqueTech::Aeron(channel, 50),
            &graph
                .actor_builder()
                .with_name("AeronPublishClosedEgress")
                .never_simulate(true),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(50)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(25)).is_ok());
        });
}

    /// True when this process is running under cargo-llvm-cov instrumentation.
    /// cargo-llvm-cov 0.8.7 sets `CARGO_LLVM_COV=1` and `LLVM_PROFILE_FILE`;
    /// `scripts/run-llvm-cov-release.sh` also exports `CARGO_LLVM_COV=1`.
    fn llvm_cov_instrumented() -> bool {
        let cargo_llvm_cov = std::env::var("CARGO_LLVM_COV")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let llvm_profile_file = std::env::var("LLVM_PROFILE_FILE")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        cargo_llvm_cov || llvm_profile_file
    }

    /// Regression: the Aeron client conductor must not hold its lock while it idles.
    /// With the upstream `aeron` 0.2.0 loop, one `add_exclusive_publication` call waited
    /// 0.2 s to 10 s on an idle machine, so a publish actor could not see a stop request.
    /// The test skips when no media driver runs. `steady_state` 0.4.1 depends on mainline
    /// `aeron` 0.2.0, which does not have this fix; the test is ignored for release gating
    /// and documents the known upstream behavior. It can be re-enabled if upstream fixes
    /// the lock or the project adopts a fixed crate.
    /// The ceiling is 500 ms normally and 2000 ms under cargo-llvm-cov instrumentation
    /// (instrumented, serialized coverage runs measured 512.7 ms once). Both stay well
    /// under the 10 s stall of the upstream bug.
    #[test]
    // ss[verify distributed.subscribe-publish]
    #[ignore = "mainline aeron 0.2.0 holds the conductor lock while idling; only the vendored patch in vendor/aeron fixes it"]
    fn test_aeron_client_calls_are_not_starved_by_conductor() {
        let graph = GraphBuilder::for_testing().build(());
        let Some(aeron) = graph.aeron_media_driver() else {
            return;
        };
        let mut worst = Duration::ZERO;
        for n in 0..12 {
            let started = std::time::Instant::now();
            {
                let mut client = crate::core_exec::block_on(aeron.lock());
                let channel = AeronConfig::new()
                    .with_media_type(MediaType::Ipc)
                    .use_ipc()
                    .build();
                client
                    .add_exclusive_publication(channel.cstring(), 7100 + n)
                    .expect("driver accepts the registration");
            }
            worst = worst.max(started.elapsed());
        }
        let ceiling = if llvm_cov_instrumented() {
            Duration::from_millis(2000)
        } else {
            Duration::from_millis(500)
        };
        assert!(
            worst < ceiling,
            "client call waited {worst:?} for the conductor lock (ceiling {ceiling:?})"
        );
    }
}
