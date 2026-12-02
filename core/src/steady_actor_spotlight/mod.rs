//! THE `commander_monitor` module provides the `LocalMonitor` type and its implementation
//! of the `SteadyCommander` trait, enabling telemetry collection, profiling, and controlled
//! execution monitoring for actors and channels within the Steady framework.

// ss[related actor.shadow-spotlight]
use ringbuf::traits::Raw as _; // ringbuf 0.6: advance_read_index/advance_write_index live on Raw
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
// ss[related philosophy.structural-hierarchy]
use log::*;
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related actor.shadow-spotlight]
use std::sync::{Arc, OnceLock};
// ss[related philosophy.structural-hierarchy]
use async_lock::Barrier;
// ss[related philosophy.structural-hierarchy]
use parking_lot::RwLock;
// ss[related actor.shadow-spotlight]
use futures_util::lock::{Mutex};
// ss[related philosophy.structural-hierarchy]
use futures::channel::oneshot;
// ss[related philosophy.structural-hierarchy]
use std::any::Any;
// ss[related actor.shadow-spotlight]
use std::error::Error;
// ss[related philosophy.structural-hierarchy]
use futures_util::future::{FusedFuture, Shared};
// ss[related philosophy.structural-hierarchy]
use futures_timer::Delay;
// ss[related actor.shadow-spotlight]
use futures_util::{select, FutureExt};
// ss[related philosophy.structural-hierarchy]
use std::future::Future;
// ss[related philosophy.structural-hierarchy]
use num_traits::Zero;
// ss[related actor.shadow-spotlight]
use std::task::Poll;
// ss[related philosophy.structural-hierarchy]
use aeron::aeron::Aeron;
// ss[related actor.shadow-spotlight]
use ringbuf::traits::Observer;
// ss[related philosophy.structural-hierarchy]
use ringbuf::consumer::Consumer;
// ss[related philosophy.structural-hierarchy]
use ringbuf::producer::Producer;
// ss[related actor.shadow-spotlight]
use crate::monitor::{DriftCountIterator, FinallyRollupProfileGuard, CALL_BATCH_READ, CALL_BATCH_WRITE, CALL_OTHER, CALL_SINGLE_READ, CALL_SINGLE_WRITE, CALL_WAIT};
// ss[related philosophy.structural-hierarchy]
use crate::{simulate_edge, yield_now, ActorIdentity, Graph, GraphLiveliness, GraphLivelinessState, Rx, RxCoreBundle, SendSaturation, SteadyActor, Tx, TxCoreBundle, MONITOR_NOT};
// ss[related philosophy.structural-hierarchy]
use crate::actor_builder::NodeTxRx;
// ss[related actor.shadow-spotlight]
use crate::steady_actor::{
    wait_paired_lane_ready, wait_rx_until_avail_items_ready,
    wait_tx_until_vacant_satisfied, BlockingCallFuture, SendOutcome,
};
// ss[related actor.shadow-spotlight]
use crate::core_rx::RxCore;
// ss[related philosophy.structural-hierarchy]
use crate::core_tx::TxCore;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{Defrag, StreamControlItem};
// ss[related actor.shadow-spotlight]
use crate::graph_testing::SideChannelResponder;
// ss[related philosophy.structural-hierarchy]
use crate::monitor_telemetry::SteadyTelemetry;
// ss[related philosophy.structural-hierarchy]
use crate::simulate_edge::IntoSimRunner;
// ss[related actor.shadow-spotlight]
use crate::steady_config::{TELEMETRY_SAMPLES_PER_FRAME};
// ss[related philosophy.structural-hierarchy]
use crate::steady_rx::RxDone;
// ss[related philosophy.structural-hierarchy]
use crate::steady_tx::TxDone;
// ss[related actor.shadow-spotlight]
use crate::telemetry::setup;
// ss[related philosophy.structural-hierarchy]
use crate::telemetry::setup::send_all_local_telemetry_async;
// ss[related philosophy.structural-hierarchy]
use crate::logging_util::steady_logger;
// ss[related actor.shadow-spotlight]
use crate::core_exec;

// Debug constant to enable verbose telemetry debugging
// ss[related actor.shadow-spotlight]
const ENABLE_TELEMETRY_DEBUG: bool = false;

// Threshold multiplier for detecting telemetry transmission issues
// ss[related actor.shadow-spotlight]
const TELEMETRY_DELAY_THRESHOLD_MULTIPLIER: u64 = 2; // e.g., 2 times the frame rate

/// Automatically sends the last telemetry data when a `LocalMonitor` instance is dropped.
// ss[related actor.shadow-spotlight]
impl<const RXL: usize, const TXL: usize> Drop for SteadyActorSpotlight<RXL, TXL> {
    // ss[related philosophy.structural-hierarchy]
    fn drop(&mut self) {
        if self.is_in_graph {
            let tel = &mut self.telemetry;
            if tel.state.is_some() || tel.send_tx.is_some() || tel.send_rx.is_some() {
                send_all_local_telemetry_async(
                    self.ident,
                    self.is_running_iteration_count,
                    tel.state.take(),
                    tel.send_tx.take(),
                    tel.send_rx.take(),
                );
            }
        }
    }
}

// ss[related actor.wait-avail-vacant]
mod wait;

/// Represents a local monitor that handles telemetry for an actor or channel.
///
/// # Type Parameters
/// - `RX_LEN`: THE length of the receiver array.
/// - `TX_LEN`: THE length of the transmitter array.
// ss[related actor.shadow-spotlight]
pub struct SteadyActorSpotlight<const RX_LEN: usize, const TX_LEN: usize> {
    // ss[related philosophy.structural-hierarchy]
    pub(crate) ident: ActorIdentity,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) is_in_graph: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) telemetry: SteadyTelemetry<RX_LEN, TX_LEN>,

    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_telemetry_send: Instant,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_periodic_wait: AtomicU64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) runtime_state: Arc<RwLock<GraphLiveliness>>,
    /// A shared future that resolves when a shutdown is requested.
    /// Using `Shared` allows multiple generations of an actor (after restarts)
    /// to await the same signal without consuming it.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) oneshot_shutdown: Shared<oneshot::Receiver<()>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) actor_start_time: Instant,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) node_tx_rx: Option<Arc<NodeTxRx>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) frame_rate_ms: u64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) args: Arc<Box<dyn Any + Send + Sync>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) is_running_iteration_count: u64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) _team_id: usize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) aeron_meda_driver: OnceLock<Option<Arc<Mutex<Aeron>>>>,
    /// When true, Aeron client init uses a short retry budget (see [`Graph::aeron_init_timeouts`]).
    // ss[related philosophy.structural-hierarchy]
    pub(crate) aeron_init_for_tests: bool,
    /// If true, the monitor uses its internal simulation behavior for events.
    pub use_internal_behavior: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) regeneration: u32,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) shutdown_barrier: Option<Arc<Barrier>>,
    /// Last lane index returned by [`SteadyActor::wait_avail_index`] (round-robin).
    // ss[related philosophy.structural-hierarchy]
    pub(crate) index_wait_last_avail: AtomicUsize,
    /// Last lane index returned by [`SteadyActor::wait_vacant_index`] (round-robin).
    // ss[related philosophy.structural-hierarchy]
    pub(crate) index_wait_last_vacant: AtomicUsize,
    /// Last lane index returned by [`SteadyActor::wait_avail_vacant_index`] (round-robin).
    // ss[related philosophy.structural-hierarchy]
    pub(crate) index_wait_last_avail_vacant: AtomicUsize,
    /// Dirty-at-park enforcement for persistent state.
    // ss[impl state.dirty-at-park+2]
    // ss[impl graph.for-lambda+2]
    pub(crate) strict_persist: bool,
}

// ss[related actor.shadow-spotlight]
impl<const RXL: usize, const TXL: usize> SteadyActorSpotlight<RXL, TXL> {
    /// Checks if telemetry data has not been sent for longer than the threshold and logs a warning.
    // ss[related philosophy.structural-hierarchy]
    fn check_telemetry_delay(&self) {
        let elapsed_since_last_send = self.last_telemetry_send.elapsed();
        let threshold_duration_ms = self.frame_rate_ms * TELEMETRY_DELAY_THRESHOLD_MULTIPLIER;
        if elapsed_since_last_send.as_millis() > threshold_duration_ms as u128 {
            // not an error but it might be
            trace!(
                "Telemetry data not sent for actor {:?} in {} ms (threshold: {} ms). Possible causes: \
                - Telemetry relay logic stalled (check `relay_stats_smartly` calls). \
                - Collector overwhelmed (verify `REAL_CHANNEL_LENGTH_TO_COLLECTOR`). \
                - Actor blocked (review actor state and logs).",
                self.ident,
                elapsed_since_last_send.as_millis(),
                threshold_duration_ms
            );
        }
    }

    #[allow(async_fn_in_trait)]
    /// Runs simulation runners within the context of this local monitor.
    // ss[related actor.shadow-spotlight]
    pub async fn simulated_behavior(
        &mut self,
        sims: Vec<&dyn IntoSimRunner<Self>>
    ) -> Result<(), Box<dyn Error>> {
        simulate_edge::simulated_behavior::<Self>(self, sims).await
    }


    /// Marks the start of a high-activity profile period for telemetry monitoring.
    // ss[related actor.shadow-spotlight]
    pub(crate) fn start_profile(&self, x: usize) -> Option<FinallyRollupProfileGuard<'_>> {
        if let Some(ref st) = self.telemetry.state {
            let _ = st.calls[x].try_update(Ordering::Relaxed, Ordering::Relaxed, |f| Some(f.saturating_add(1)));
            self.telemetry.dirty.store(true, Ordering::Relaxed);
            if st.hot_profile_concurrent.fetch_add(1, Ordering::SeqCst).is_zero() {
                st.hot_profile.store(self.actor_start_time.elapsed().as_nanos() as u64, Ordering::Relaxed);
                // ss[impl telemetry.dot-export+2]
                st.hot_profile_unit_origin.store(
                    st.instant_start.elapsed().as_nanos() as u64,
                    Ordering::Relaxed,
                );
            }
            Some(FinallyRollupProfileGuard { st, start: self.actor_start_time })
        } else {
            None
        }
    }

    // ss[related actor.shadow-spotlight]
    pub(crate) async fn internal_wait_shutdown(&self) -> bool {
        let _ = self.oneshot_shutdown.clone().await;
        true
    }

    // ss[related actor.shadow-spotlight]
    fn telemetry_remaining_micros(&self) -> i64 {
        ((1000i64 * self.frame_rate_ms as i64) / (TELEMETRY_SAMPLES_PER_FRAME as i64))
            - (self.last_telemetry_send.elapsed().as_micros() as i64)
    }

}


#[cfg(test)]
// ss[related philosophy.structural-hierarchy]
mod tests;

#[cfg(test)]
// ss[related philosophy.structural-hierarchy]
mod spotlight_proptest;

#[cfg(test)]
// ss[related philosophy.structural-hierarchy]
mod wait_proptest;

#[path = "spotlight_channel_ops.rs"]
mod spotlight_channel_ops;

#[path = "spotlight_lifecycle.rs"]
mod spotlight_lifecycle;

#[path = "spotlight_actor_impl.rs"]
mod spotlight_actor_impl;
#[allow(unused_imports)]
pub(crate) use spotlight_actor_impl::*;
