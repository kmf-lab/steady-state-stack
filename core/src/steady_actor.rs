//! Actor support: `SendOutcome`, the move into a monitor (`into_spotlight`), index waits, and blocking calls.

// ss[related actor.run-dispatcher]
use futures::FutureExt;
// ss[related philosophy.structural-hierarchy]
use std::future::Future;
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related actor.run-dispatcher]
use futures_util::future::{FusedFuture};
// ss[related philosophy.structural-hierarchy]
use std::any::Any;
// ss[related philosophy.structural-hierarchy]
use std::error::Error;
// ss[related actor.run-dispatcher]
use std::pin::Pin;
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use std::task::{Context, Poll};
// ss[related actor.run-dispatcher]
use aeron::aeron::Aeron;
// ss[related philosophy.structural-hierarchy]
use futures_util::select;
// ss[related philosophy.structural-hierarchy]
use log::*;
// ss[related actor.run-dispatcher]
use crate::{steady_config, ActorIdentity, GraphLivelinessState, Rx, RxCoreBundle, SendSaturation, Tx, TxCoreBundle};
// ss[related philosophy.structural-hierarchy]
use crate::graph_testing::SideChannelResponder;
// ss[related philosophy.structural-hierarchy]
use crate::monitor::{RxMetaData, TxMetaData};
// ss[related actor.run-dispatcher]
use crate::monitor_telemetry::SteadyTelemetry;
// ss[related philosophy.structural-hierarchy]
use crate::steady_rx::{RxDone, RxMetaDataProvider};
// ss[related philosophy.structural-hierarchy]
use crate::steady_tx::{TxDone, TxMetaDataProvider};
// ss[related actor.run-dispatcher]
use crate::telemetry::setup;
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_shadow::SteadyActorShadow;
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_spotlight::SteadyActorSpotlight;
// ss[related actor.run-dispatcher]
use crate::core_rx::RxCore;
// ss[related philosophy.structural-hierarchy]
use crate::core_tx::TxCore;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{Defrag, StreamControlItem};
// ss[related actor.run-dispatcher]
use crate::loop_driver::pin_mut;
// ss[related philosophy.structural-hierarchy]
use crate::simulate_edge::IntoSimRunner;
// ss[related philosophy.structural-hierarchy]
use futures_util::lock::Mutex;
// ss[related actor.run-dispatcher]
use std::sync::atomic::AtomicBool;

/// Next scan start for round-robin index waits. `last_stored` is the last returned lane index,
/// or `usize::MAX` before any successful return.
// ss[impl actor.index-wait-round-robin]
pub(crate) fn next_index_wait_start(last_stored: usize, len: usize) -> usize {
    if len == 0 || last_stored >= len {
        0
    } else {
        (last_stored + 1) % len
    }
}

/// If `candidate` equals the last returned lane index, prefer another lane `j != candidate` that
/// is already ready (`is_ready(j)`), scanned in RR order from `start`.
// ss[impl actor.index-wait-repeat-bypass]
// ss[impl bundle.index-wait-repeat-bypass]
pub(crate) fn index_wait_avoid_repeat_lane<F>(len: usize, start: usize, last_stored: usize, candidate: usize, mut is_ready: F) -> usize
where
    F: FnMut(usize) -> bool,
{
    if len <= 1 || last_stored >= len || last_stored == usize::MAX {
        return candidate;
    }
    if candidate != last_stored {
        return candidate;
    }
    let len_start = len - start;
    for step in 0..len {
        let j = if step < len_start {
            start + step
        } else {
            step - len_start
        };
        if j != candidate && is_ready(j) {
            return j;
        }
    }
    candidate
}

/// Awaits until `shared_avail_items_count() >= required` or the channel closes without enough data.
// ss[impl philosophy.pull-reactor+2]
// ss[impl actor.wait-avail-vacant]
pub(crate) async fn wait_rx_until_avail_items_ready<R: RxCore>(rx: &mut R, required: usize) -> bool {
    if required == 0 {
        return true;
    }
    while rx.shared_avail_items_count() < required {
        if !rx.shared_wait_closed_or_avail_units(required).await {
            return rx.shared_avail_items_count() >= required;
        }
    }
    true
}

/// Awaits until `shared_vacant_units_for(required)` holds or the tx wait reports failure.
// ss[impl actor.wait-avail-vacant]
pub(crate) async fn wait_tx_until_vacant_satisfied<T: TxCore>(tx: &mut T, required: T::MsgSize) -> bool {
    while !tx.shared_vacant_units_for(required) {
        if !tx.shared_wait_shutdown_or_vacant_units(required).await {
            return tx.shared_vacant_units_for(required);
        }
    }
    true
}

/// Waits until both RX availability and TX vacancy hold for this lane (same index on both sides).
// ss[impl actor.index-wait-paired]
pub(crate) async fn wait_paired_lane_ready<R: RxCore, T: TxCore>(
    rx: &mut R,
    tx: &mut T,
    required_avail: usize,
    required_vacant: T::MsgSize,
) -> bool {
    loop {
        let rx_ok = required_avail == 0 || rx.shared_avail_items_count() >= required_avail;
        let tx_ok = tx.shared_vacant_units_for(required_vacant);
        if rx_ok && tx_ok {
            return true;
        }
        let need_rx = required_avail > 0 && rx.shared_avail_items_count() < required_avail;
        let need_tx = !tx.shared_vacant_units_for(required_vacant);
        match (need_rx, need_tx) {
            (true, true) => {
                select! {
                    _ = rx.shared_wait_closed_or_avail_units(required_avail).fuse() => {}
                    _ = tx.shared_wait_shutdown_or_vacant_units(required_vacant).fuse() => {}
                }
            }
            (true, false) => {
                if !rx.shared_wait_closed_or_avail_units(required_avail).await {
                    return rx.shared_avail_items_count() >= required_avail
                        && tx.shared_vacant_units_for(required_vacant);
                }
            }
            (false, true) => {
                if !tx.shared_wait_shutdown_or_vacant_units(required_vacant).await {
                    return (required_avail == 0 || rx.shared_avail_items_count() >= required_avail)
                        && tx.shared_vacant_units_for(required_vacant);
                }
            }
            (false, false) => {
                return (required_avail == 0 || rx.shared_avail_items_count() >= required_avail)
                    && tx.shared_vacant_units_for(required_vacant);
            }
        }
    }
}

/// Builds a `Vec<usize>` of length `len` filled with `per_lane` for [`SteadyActor::wait_avail_index`]
/// and [`SteadyActor::wait_vacant_index`] when `MsgSize` is `usize`.
/// If `len == 0`, returns an empty vector (matches an empty bundle).
// ss[impl bundle.uniform-counts-helper]
pub fn index_wait_counts_uniform_usize(per_lane: usize, len: usize) -> Vec<usize> {
    vec![per_lane; len]
}

// ss[related actor.run-dispatcher]
impl SteadyActorShadow {
    /// Converts this actor shadow into a local monitor (spotlight) instance.
    ///
    /// # Parameters
    /// - `rx_mons`: Array of receiver monitor trait objects.
    /// - `tx_mons`: Array of transmitter monitor trait objects.
    ///
    /// # Returns
    /// A new `SteadyActorSpotlight` instance with the provided metadata.
    // ss[impl actor.run-dispatcher]
    // ss[impl actor.shadow-spotlight]
    pub fn into_spotlight<const RX_LEN: usize, const TX_LEN: usize>(
        self,
        rx_mons: [&dyn RxMetaDataProvider; RX_LEN],
        tx_mons: [&dyn TxMetaDataProvider; TX_LEN],
    ) -> SteadyActorSpotlight<RX_LEN, TX_LEN> {
        let rx_meta = rx_mons
            .iter()
            .map(|rx| rx.meta_data())
            .collect::<Vec<_>>()
            .try_into()
            .expect("Length mismatch should never occur");

        let tx_meta = tx_mons
            .iter()
            .map(|tx| tx.meta_data())
            .collect::<Vec<_>>()
            .try_into()
            .expect("Length mismatch should never occur");

        self.into_spotlight_internal(rx_meta, tx_meta)
    }

    /// Warn when declared pack ports disagree with spotlight channel ids.
    // ss[impl graph.pack.incidence-before-start+2]
    fn warn_pack_ports_mismatch(&self, rx_ids: &[usize], tx_ids: &[usize]) {
        let Some(ports) = &self.expected_pack_ports else {
            return;
        };
        if ports.rx_channel_ids != rx_ids {
            warn!(
                "actor {:?} pack RX ports {:?} disagree with into_spotlight RX ids {:?}",
                self.ident, ports.rx_channel_ids, rx_ids
            );
        }
        if ports.tx_channel_ids != tx_ids {
            warn!(
                "actor {:?} pack TX ports {:?} disagree with into_spotlight TX ids {:?}",
                self.ident, ports.tx_channel_ids, tx_ids
            );
        }
    }

    /// Internal conversion to a local monitor using explicit metadata arrays.
    ///
    /// # Parameters
    /// - `rx_mons`: Array of receiver metadata.
    /// - `tx_mons`: Array of transmitter metadata.
    ///
    /// # Returns
    /// A new `SteadyActorSpotlight` instance.
    // ss[related actor.run-dispatcher]
    pub fn into_spotlight_internal<const RX_LEN: usize, const TX_LEN: usize>(
        self,
        rx_mons: [RxMetaData; RX_LEN],
        tx_mons: [TxMetaData; TX_LEN],
    ) -> SteadyActorSpotlight<RX_LEN, TX_LEN> {
        {
            let rx_ids: Vec<usize> = rx_mons.iter().map(|m| m.id).collect();
            let tx_ids: Vec<usize> = tx_mons.iter().map(|m| m.id).collect();
            self.warn_pack_ports_mismatch(&rx_ids, &tx_ids);
        }
        let (send_rx, send_tx, state) = if (self.frame_rate_ms > 0)
            && (steady_config::TELEMETRY_HISTORY || steady_config::TELEMETRY_SERVER) {
            let mut rx_meta_data = Vec::new();
            let mut rx_inverse_local_idx = [0; RX_LEN];
            rx_mons.iter().enumerate().for_each(|(c, md)| {
                assert!(md.id < usize::MAX);
                trace!("register rx {}", md.id);

                rx_inverse_local_idx[c] = md.id;
                rx_meta_data.push(md.clone());
            });

            let mut tx_meta_data = Vec::new();
            let mut tx_inverse_local_idx = [0; TX_LEN];
            tx_mons.iter().enumerate().for_each(|(c, md)| {
                assert!(md.id < usize::MAX);
                trace!("register tx {}", md.id);
                tx_inverse_local_idx[c] = md.id;
                tx_meta_data.push(md.clone());
            });

            setup::construct_telemetry_channels(
                &self,
                rx_meta_data,
                rx_inverse_local_idx,
                tx_meta_data,
                tx_inverse_local_idx,
            )
        } else {
            (None, None, None)
        };

        SteadyActorSpotlight::<RX_LEN, TX_LEN> {
            telemetry: SteadyTelemetry {
                send_rx,
                send_tx,
                state,
                dirty: AtomicBool::new(false),
            },
            last_telemetry_send: Instant::now(),
            ident: self.ident,
            is_in_graph: self.is_in_graph,
            runtime_state: self.runtime_state,
            oneshot_shutdown: self.oneshot_shutdown,
            last_periodic_wait: Default::default(),
            actor_start_time: self.actor_start_time,
            node_tx_rx: self.node_tx_rx.clone(),
            frame_rate_ms: self.frame_rate_ms,
            args: self.args,
            _team_id: self.team_id,
            is_running_iteration_count: 0,
            regeneration: self.regeneration,
            aeron_meda_driver: self.aeron_meda_driver.clone(),
            aeron_init_for_tests: self.aeron_init_for_tests,
            use_internal_behavior: self.use_internal_behavior,
            shutdown_barrier: self.shutdown_barrier.clone(),
            index_wait_last_avail: self.index_wait_last_avail,
            index_wait_last_vacant: self.index_wait_last_vacant,
            index_wait_last_avail_vacant: self.index_wait_last_avail_vacant,
            strict_persist: self.strict_persist,
        }
    }
}

/// Represents the outcome of a send operation on a channel.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
// ss[related actor.run-dispatcher]
pub enum SendOutcome<X> {
    /// The send operation was successful.
    #[default]
    Success,
    /// The channel is full (returned by non-blocking try_send).
    Blocked(X),
    /// The operation timed out (likely due to telemetry deadlines).
    Timeout(X),
    /// The channel is closed or a shutdown was signaled.
    Closed(X),
}

// ss[related actor.run-dispatcher]
impl<X> SendOutcome<X> {
    /// Returns `true` if the send operation succeeded.
    // ss[related philosophy.structural-hierarchy]
    pub fn is_sent(&self) -> bool {
        match self {
            SendOutcome::Success => true,
            _ => false,
        }
    }

    /// Panics with the provided message if the outcome is not `Success`.
    /// Returns `true` if the outcome is `Success`.
    // ss[related actor.run-dispatcher]
    pub fn expect(self, msg: &'static str) -> bool {
        match self {
            SendOutcome::Success => true,
            _ => panic!("{}", msg),
        }
    }
}

/// Struct returned for the monitoring and result fetching of the long running blocking call.
// ss[related actor.run-dispatcher]
// ss[impl api.actor-support]
pub struct BlockingCallFuture<T>(pub Pin<Box<dyn FusedFuture<Output = T> + Send>>);

// ss[related philosophy.structural-hierarchy]
impl<T> std::future::Future for BlockingCallFuture<T> {
    // ss[related actor.run-dispatcher]
    type Output = T;

    // ss[related philosophy.structural-hierarchy]
    fn poll(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Self::Output> {
        // Delegate `poll` to the inner future
        self.0.as_mut().poll(cx)
    }
}

// ss[related actor.run-dispatcher]
impl<T> FusedFuture for BlockingCallFuture<T> {
    // ss[related philosophy.structural-hierarchy]
    fn is_terminated(&self) -> bool {
        self.0.is_terminated()
    }
}


// ss[related actor.run-dispatcher]
impl<T> BlockingCallFuture<T> {
      
    /// Check if this long running blocking thread is done
    // ss[related actor.run-dispatcher]
    pub fn is_terminated(&self) -> bool {
        self.0.as_ref().is_terminated()
    }
    

    /// Races this future against a timeout, returning `Some(result)` if it completes first,
    /// or `None` if the timeout elapses.
    /// Keep calling this as needed to "wait" for the blocking call to complete.
    /// Does NOT stop early on shutdown so use caution in large durations
    // ss[related actor.run-dispatcher]
    pub async fn fetch(&mut self, timeout: Duration) -> Option<T> {
        let fut = &mut self.0;
        pin_mut!(fut); // Pin the mutable reference for polling in select!.

        // Assuming you're using something like tokio::time::sleep for the delay.
        // If using futures-timer or another crate, swap Delay::new with the equivalent.
        select! {
            _ = futures_timer::Delay::new(timeout).fuse() => None, // Timeout branch.
            result = fut => {
                // Your commented code had 'blocking_future = None;', but it's unclear what that refers to.
                // If it's external state, handle it here (e.g., set some atomic or mutex-guarded flag).
                Some(result)
            }
        }
    }


}


#[cfg(test)]
// ss[related actor.run-dispatcher]
#[path = "steady_actor_tests.rs"]
mod steady_actor_tests;

#[path = "steady_actor_trait.rs"]
mod steady_actor_trait;
#[allow(unused_imports)]
pub use steady_actor_trait::*;
