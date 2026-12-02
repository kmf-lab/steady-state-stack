//! Sets up telemetry channels for each actor and starts the metrics collector and the HTTP server.

#![cfg_attr(
    not(any(
        feature = "telemetry_server_builtin",
        feature = "telemetry_server_cdn",
        feature = "prometheus_metrics"
    )),
    allow(dead_code, unused_imports, unused_variables)
)]

// ss[impl telemetry.builtin-server+2]
use std::collections::VecDeque;
// ss[related philosophy.structural-hierarchy]
use std::ops::{Deref, DerefMut, Sub};
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;
// ss[impl telemetry.builtin-server+2]
use std::sync::{atomic::{AtomicU16, AtomicU64}, Mutex};
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use async_ringbuf::traits::Observer;
#[allow(unused_imports)]
// ss[impl telemetry.builtin-server+2]
use log::*;
// ss[related philosophy.structural-hierarchy]
use num_traits::Zero;
// ss[related philosophy.structural-hierarchy]
use crate::{ActorIdentity, Graph, GraphLivelinessState, ScheduleAs, SendSaturation, MONITOR_NOT, MONITOR_UNKNOWN};
// ss[impl telemetry.builtin-server+2]
use crate::channel_builder::ChannelBuilder;
// ss[related philosophy.structural-hierarchy]
use crate::steady_config::*;
// ss[related philosophy.structural-hierarchy]
use crate::monitor::{find_my_index, ChannelMetaData, RxTel};
// ss[impl telemetry.builtin-server+2]
use crate::monitor_telemetry::{
    DotSubtitleMailbox, SteadyTelemetryActorSend, SteadyTelemetryRx, SteadyTelemetrySend,
    SteadyTelemetryTake,
};
// ss[impl telemetry.builtin-server+2]
use crate::telemetry::{metrics_collector, metrics_server};
// ss[related philosophy.structural-hierarchy]
use crate::telemetry::metrics_collector::CollectorDetail;
// ss[related philosophy.structural-hierarchy]
use crate::core_exec;
// ss[impl telemetry.builtin-server+2]
use crate::steady_actor_shadow::SteadyActorShadow;
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_spotlight::SteadyActorSpotlight;
// ss[related philosophy.structural-hierarchy]
use crate::core_tx::TxCore;

/// Serializes env mutation for ephemeral test telemetry HTTP binds (`127.0.0.1:0`).
// ss[impl telemetry.builtin-server+2]
static TEST_TELEMETRY_SERVER_ENV_LOCK: Mutex<()> = Mutex::new(());

/// Constructs telemetry channels for the given context and metadata.
///
/// # Parameters
/// - `that`: The steady context.
/// - `rx_meta_data`: Metadata for RX channels.
/// - `rx_inverse_local_idx`: Inverse local index for RX.
/// - `tx_meta_data`: Metadata for TX channels.
/// - `tx_inverse_local_idx`: Inverse local index for TX.
///
/// # Returns
/// A tuple containing optional TX send, RX send, and actor send telemetry.
// ss[impl telemetry.builtin-server+2]
pub(crate) fn construct_telemetry_channels<const RX_LEN: usize, const TX_LEN: usize>(
    that: &SteadyActorShadow,
    rx_meta_data: Vec<Arc<ChannelMetaData>>,
    rx_inverse_local_idx: [usize; RX_LEN],
    tx_meta_data: Vec<Arc<ChannelMetaData>>,
    tx_inverse_local_idx: [usize; TX_LEN],
) -> (
    Option<SteadyTelemetrySend<RX_LEN>>,
    Option<SteadyTelemetrySend<TX_LEN>>,
    Option<SteadyTelemetryActorSend>,
) {
    let start_now = Instant::now().sub(Duration::from_secs(1 + MAX_TELEMETRY_ERROR_RATE_SECONDS as u64));

    let channel_builder = ChannelBuilder::new(
        that.channel_count.clone(),
        that.oneshot_shutdown_vec.clone(),
        that.frame_rate_ms,
    )
        .with_labels(&["steady_state-telemetry"], false)
        .with_no_refresh_window()
        .with_capacity(REAL_CHANNEL_LENGTH_TO_COLLECTOR);

    let rx_tuple: (Option<SteadyTelemetrySend<RX_LEN>>, Option<SteadyTelemetryTake<RX_LEN>>) =
        if 0usize == RX_LEN {
            (None, None)
        } else {
            let (telemetry_send_rx, telemetry_take_rx) = channel_builder.build_channel();
            (
                //TODO: perhaps we should have LazySend...
                Some(SteadyTelemetrySend::new(telemetry_send_rx.clone(), [0; RX_LEN], rx_inverse_local_idx, start_now)),
                Some(SteadyTelemetryTake { rx: telemetry_take_rx.clone(), details: rx_meta_data }),
            )
        };

    let tx_tuple: (Option<SteadyTelemetrySend<TX_LEN>>, Option<SteadyTelemetryTake<TX_LEN>>) =
        if 0usize == TX_LEN {
            (None, None)
        } else {
            let (telemetry_send_tx, telemetry_take_tx) = channel_builder.build_channel();
            (  
                //TODO: may need LazySend..
                Some(SteadyTelemetrySend::new(telemetry_send_tx.clone(), [0; TX_LEN], tx_inverse_local_idx, start_now)),
                Some(SteadyTelemetryTake { rx: telemetry_take_tx.clone(), details: tx_meta_data }),
            )
        };

    let act_tuple = channel_builder.build_channel();
    let dot_subtitle_mailbox = Arc::new(DotSubtitleMailbox::new());
    let det = SteadyTelemetryRx {
        send: tx_tuple.1,
        take: rx_tuple.1,
        actor: Some(act_tuple.1.clone()), //TODO: may need LazySend...
        actor_metadata: that.actor_metadata.clone(),
        dot_subtitle_mailbox: Some(dot_subtitle_mailbox.clone()),
    };

    let idx: Option<usize> = {
            let guard = that.all_telemetry_rx.read();
            let shared_vec = guard.deref();
            shared_vec.iter().enumerate().find(|(_, x)| x.ident == that.ident).map(|(idx, _)| idx)
        };

    {
        let mut guard = that.all_telemetry_rx.write();
        let shared_vec = guard.deref_mut();
        if let Some(idx) = idx {
            shared_vec[idx].telemetry_take.push_back(Box::new(det));
        } else {
            let mut telemetry_take: VecDeque<Box<dyn RxTel>> = VecDeque::new();
            telemetry_take.push_back(Box::new(det));
            shared_vec.push(CollectorDetail {
                ident: that.ident,
                telemetry_take,
            });
        }
    }
    

    let calls: [AtomicU16; 6] = Default::default();
    let telemetry_actor = Some(SteadyTelemetryActorSend {
        tx: act_tuple.0.clone(), //TODO: may need LazySend...
        ident: that.ident,
        last_telemetry_error: start_now,
        instant_start: Instant::now(),
        iteration_index_start: 0,
        hot_profile_await_ns_unit: AtomicU64::new(0),
        hot_profile: AtomicU64::new(0),
        hot_profile_unit_origin: AtomicU64::new(0),
        hot_profile_concurrent: Default::default(),
        calls,
        regeneration: that.regeneration,
        bool_stop: false,
        bool_blocking: false, //TODO: thread this in from with_blocking?
        show_thread_info: that.show_thread_info,
        dot_subtitle_mailbox: Some(dot_subtitle_mailbox),
    });

    (rx_tuple.0, tx_tuple.0, telemetry_actor)
}

/// Builds optional telemetry graph for the given graph.
///
/// # Parameters
/// - `graph`: The graph to build the telemetry for.
// ss[impl telemetry.builtin-server+2]
pub(crate) fn build_telemetry_metric_features(graph: &mut Graph) {
    #[cfg(any(
        feature = "telemetry_server_builtin",
        feature = "telemetry_server_cdn",
        feature = "prometheus_metrics"
    ))]
    {
        if graph.is_for_testing {
            // Parallel `cargo nextest` + default `0.0.0.0:9900` causes EADDRINUSE; ephemeral
            // binds get a unique port each time `metrics_server` starts.
            let _env_guard = TEST_TELEMETRY_SERVER_ENV_LOCK.lock().expect("telemetry env lock");
            // SAFETY: `set_var` is `unsafe` due to process-wide env races; we serialize with
            // `TEST_TELEMETRY_SERVER_ENV_LOCK` above and only apply for test graphs here.
            unsafe {
                std::env::set_var("TELEMETRY_SERVER_IP", "127.0.0.1");
                std::env::set_var("TELEMETRY_SERVER_PORT", "0");
            }
        }

        let base = graph.channel_builder().with_no_refresh_window();

        #[cfg(feature = "telemetry_on_telemetry")]
            let base = base
            .with_compute_refresh_window_floor(Duration::from_secs(1), Duration::from_secs(10))
            .with_type();

        let (tx, rx) = base
            .with_labels(&["steady_state-telemetry"], true)
            .with_capacity(REAL_CHANNEL_LENGTH_TO_FEATURE)
            .build_channel();

        let outgoing = [tx.clone()]; 
        let optional_servers = Arc::new(outgoing);

        ////////////////////////////////////
        //create collector first to get the lower id for flow debug later.
        ////////////////////////////////////
        let all_tel_rx = graph.all_telemetry_rx.clone();
        let bldr = graph.actor_builder();
        #[cfg(feature = "telemetry_on_telemetry")]
        let bldr = bldr
            .with_compute_refresh_window_floor(Duration::from_secs(1), Duration::from_secs(10))
            .with_mcpu_avg()
            .with_load_avg();
        bldr.with_name(metrics_collector::NAME).build(move |context| {
            let all_rx = all_tel_rx.clone();
            metrics_collector::run(context, all_rx, optional_servers.clone())
        }, ScheduleAs::SoloAct);
        
        
        ////////////////////////////////////
        let bldr = graph.actor_builder();
        #[cfg(feature = "telemetry_on_telemetry")]
            let bldr = bldr
            .with_compute_refresh_window_floor(Duration::from_secs(1), Duration::from_secs(10))
            .with_mcpu_avg()
            .with_load_avg();
        let tel_colors = graph.telemetry_colors.clone();
        let threshold = graph.bundle_floor_size;

        // CRITICAL: We must initialize the SteadyRx eagerly on the main thread.
        // LazySteadyRx::clone() calls block_on internally. If we call it inside 
        // the actor's spawn closure, it results in a nested block_on deadlock 
        // during actor restarts (common in the Robust example).
        let rx_initialized = rx.clone(); 

        bldr.with_name(metrics_server::NAME).build(move |context| {
            // Pass the already-initialized SteadyRx to the restart closure.
            // Cloning a SteadyRx is a simple Arc clone and does not block.
            metrics_server::run(context, rx_initialized.clone(), tel_colors.clone(), threshold)
        }, ScheduleAs::SoloAct);

        

    }
}

// No longer needed..
// pub(crate) fn is_empty_local_telemetry<const RX_LEN: usize, const TX_LEN: usize>(
//     this: &mut SteadyActorSpotlight<RX_LEN, TX_LEN>) -> bool {
//     if let Some(ref mut actor_status) = this.telemetry.state {
//
//
//         //TODO: seems very wrong !!
//         if let Some(ref mut lock_guard) = actor_status.tx.try_lock() {
//             lock_guard.deref_mut().is_empty()
//         } else {
//             false //if no lock then assume not empty
//         }
//     } else {
//         false //if no state then assume not empty
//     }
// }

#[cfg(feature = "core_display")]
// ss[impl telemetry.builtin-server+2]
pub(crate) fn get_current_cpu() -> i32 {
    #[cfg(unix)]
    unsafe {
        // This returns the CPU number the calling thread is running on
        libc::sched_getcpu()+1 // We add 1 to match one based display used by gnome et. all 
    }
    #[cfg(windows)]
    {
        unsafe { winapi::um::processthreadsapi::GetCurrentProcessorNumber() as usize as i32 }
    }

}

/// Calculates exponential backoff for telemetry channels.
///
/// # Parameters
/// - `capacity`: The capacity of the channel.
/// - `vacant_units`: The number of vacant units in the channel.
///
/// # Returns
/// THE calculated backoff value.
// ss[impl telemetry.builtin-server+2]
pub(crate) fn calculate_exponential_channel_backoff(capacity: usize, vacant_units: usize) -> u32 {
    let bits_count = (capacity as f64).log2().ceil() as u32;
    let bit_to_represent_vacant_count = 32 - (vacant_units as u32).leading_zeros();
    (1 + bits_count - bit_to_represent_vacant_count).pow(3)
}

/// Sends all local telemetry asynchronously.
///
/// # Parameters
/// - `ident`: The actor identity.
/// - `iteration_count`: The iteration count.
/// - `telemetry_state`: The telemetry state.
/// - `telemetry_send_tx`: The TX send telemetry.
/// - `telemetry_send_rx`: The RX send telemetry.
// ss[impl telemetry.builtin-server+2]
pub(crate) fn send_all_local_telemetry_async<const RX_LEN: usize, const TX_LEN: usize>(
    ident: ActorIdentity,
    iteration_count: u64,
    telemetry_state: Option<SteadyTelemetryActorSend>,
    telemetry_send_tx: Option<SteadyTelemetrySend<TX_LEN>>,
    telemetry_send_rx: Option<SteadyTelemetrySend<RX_LEN>>,
) {
    core_exec::block_on(async move {
        if let Some(actor_status) = telemetry_state {

            // let thread_info = if this.show_thread_info {
            //     let current_thread = thread::current(); //WARN: we trust this thread is ours.
            //     Some(ThreadInfo{
            //         thread_id: current_thread.id(),
            //         #[cfg(feature = "core_display")]
            //         core: get_current_cpu(),
            //     })
            // } else {
            //     error!("do not show thread info, strange we saw it once");
            //     None
            // };

            let mut status = actor_status.status_message(iteration_count);
            if let Some(mut tx) = actor_status.tx.try_lock() {
                let needs_to_be_closed = tx.make_closed.is_some();
                if needs_to_be_closed {
                    status.bool_stop = true;
                    let _ = tx.shared_send_async(status, ident, SendSaturation::DebugWarnThenAwait).await;
                    if let Some(c) = tx.make_closed.take() {
                        let _ = c.send(());
                        //ignore any failure since this may already be closed which is ok here
                    }; 
                    tx.wait_empty().await;
                }
            } else {
                error!("unable to get lock");
            }
        }

        if let Some(ref send_tx) = telemetry_send_tx {
            let mut tx = send_tx.tx.lock().await;
            if tx.make_closed.is_none() {
                if send_tx.count.iter().any(|x| !x.is_zero()) {
                    let _ = tx.shared_send_async(send_tx.count, ident, SendSaturation::DebugWarnThenAwait).await;
                }
                tx.mark_closed();
                tx.wait_empty().await;
            }
        }

        if let Some(ref send_rx) = telemetry_send_rx {
            let mut rx = send_rx.tx.lock().await;
            if rx.make_closed.is_none() {
                if send_rx.count.iter().any(|x| !x.is_zero()) {
                    let _ = rx.shared_send_async(send_rx.count, ident, SendSaturation::DebugWarnThenAwait).await;
                }
                rx.mark_closed();
                rx.wait_empty().await;
            }
        }
    });
}

#[cfg(test)]
// ss[impl telemetry.builtin-server+2]
#[path = "setup_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "setup_proptest.rs"]
// ss[impl telemetry.builtin-server+2]
mod setup_proptest;

#[path = "setup_send.rs"]
mod setup_send;
#[allow(unused_imports)]
pub(crate) use setup_send::*;
