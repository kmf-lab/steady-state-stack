//! `SteadyActorShadow`: the actor handle before it becomes a monitor (`SteadyContext`).

// ss[related actor.shadow-spotlight]
use ringbuf::traits::Raw as _; // ringbuf 0.6: advance_read_index/advance_write_index live on Raw
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
// ss[related philosophy.structural-hierarchy]
use std::sync::{Arc, OnceLock};
// ss[related actor.shadow-spotlight]
use async_lock::Barrier;
// ss[related philosophy.structural-hierarchy]
use parking_lot::RwLock;
// ss[related philosophy.structural-hierarchy]
use std::any::Any;
// ss[related actor.shadow-spotlight]
use std::error::Error;
// ss[related philosophy.structural-hierarchy]
use futures_util::lock::{Mutex};
// ss[related philosophy.structural-hierarchy]
use futures::channel::oneshot;
// ss[related actor.shadow-spotlight]
use futures_util::stream::FuturesUnordered;
// ss[related philosophy.structural-hierarchy]
use std::future::Future;
// ss[related philosophy.structural-hierarchy]
use futures_util::{select, FutureExt, StreamExt};
// ss[related actor.shadow-spotlight]
use futures_timer::Delay;
// ss[related philosophy.structural-hierarchy]
use futures_util::future::{FusedFuture, Shared};
// ss[related philosophy.structural-hierarchy]
use aeron::aeron::Aeron;
// ss[related actor.shadow-spotlight]
use log::warn;
// ss[related philosophy.structural-hierarchy]
use ringbuf::traits::Observer;
// ss[related philosophy.structural-hierarchy]
use ringbuf::consumer::Consumer;
// ss[related actor.shadow-spotlight]
use ringbuf::producer::Producer;
// ss[related philosophy.structural-hierarchy]
use crate::{simulate_edge, ActorIdentity, Graph, GraphLiveliness, GraphLivelinessState, Rx, RxCoreBundle, SendSaturation, SteadyActor, Tx, TxCoreBundle};
// ss[related philosophy.structural-hierarchy]
use crate::actor_builder::NodeTxRx;
// ss[related actor.shadow-spotlight]
use crate::steady_actor::{
    index_wait_avoid_repeat_lane, next_index_wait_start, wait_paired_lane_ready, wait_rx_until_avail_items_ready,
    wait_tx_until_vacant_satisfied, BlockingCallFuture, SendOutcome,
};
// ss[related actor.shadow-spotlight]
use crate::core_rx::RxCore;
// ss[related philosophy.structural-hierarchy]
use crate::core_tx::TxCore;
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_core::SteadyActorCore;
// ss[related actor.shadow-spotlight]
use crate::distributed::aqueduct_stream::{Defrag, StreamControlItem};
// ss[related philosophy.structural-hierarchy]
use crate::graph_testing::SideChannelResponder;
// ss[related philosophy.structural-hierarchy]
use crate::monitor::{ActorMetaData};
// ss[related actor.shadow-spotlight]
use crate::simulate_edge::{IntoSimRunner};
// ss[related philosophy.structural-hierarchy]
use crate::steady_rx::RxDone;
// ss[related philosophy.structural-hierarchy]
use crate::steady_tx::TxDone;
// ss[related actor.shadow-spotlight]
use crate::telemetry::metrics_collector::CollectorDetail;
// ss[related philosophy.structural-hierarchy]
use crate::logging_util::steady_logger;
// ss[related philosophy.structural-hierarchy]
use crate::core_exec;

/// Context for managing actor state and interactions within the Steady framework.
// ss[related actor.shadow-spotlight]
pub struct SteadyActorShadow {
    // ss[related philosophy.structural-hierarchy]
    pub(crate) ident: ActorIdentity,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) regeneration: u32,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) is_in_graph: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) channel_count: Arc<AtomicUsize>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) all_telemetry_rx: Arc<RwLock<Vec<CollectorDetail>>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) runtime_state: Arc<RwLock<GraphLiveliness>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) args: Arc<Box<dyn Any + Send + Sync>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) actor_metadata: Arc<ActorMetaData>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) oneshot_shutdown_vec: Arc<Mutex<Vec<oneshot::Sender<()>>>>,
    /// A shared future that resolves when a shutdown is requested.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) oneshot_shutdown: Shared<oneshot::Receiver<()>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) last_periodic_wait: AtomicU64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) actor_start_time: Instant,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) node_tx_rx: Option<Arc<NodeTxRx>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) frame_rate_ms: u64,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) team_id: usize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) show_thread_info: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) aeron_meda_driver: OnceLock<Option<Arc<Mutex<Aeron>>>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) aeron_init_for_tests: bool,
    // ss[impl actor.internal-behavior-logic]
    /// When true, run real actor logic (e.g. Aeron I/O); when false, use simulation.
    pub use_internal_behavior: bool,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) shutdown_barrier: Option<Arc<Barrier>>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) index_wait_last_avail: AtomicUsize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) index_wait_last_vacant: AtomicUsize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) index_wait_last_avail_vacant: AtomicUsize,
    /// Pack ports declared at build for this actor (spotlight mismatch check).
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) expected_pack_ports: Option<crate::graph_liveliness::PackPorts>,
    /// Dirty-at-park enforcement for persistent state.
    // ss[impl state.dirty-at-park+2]
    // ss[impl graph.for-lambda+2]
    pub(crate) strict_persist: bool,
}

// ss[related actor.shadow-spotlight]
impl Clone for SteadyActorShadow {
    // ss[related philosophy.structural-hierarchy]
    fn clone(&self) -> Self {
        SteadyActorShadow {
            ident: self.ident,
            regeneration: self.regeneration,
            is_in_graph: self.is_in_graph,
            channel_count: self.channel_count.clone(),
            all_telemetry_rx: self.all_telemetry_rx.clone(),
            runtime_state: self.runtime_state.clone(),
            args: self.args.clone(),
            actor_metadata: self.actor_metadata.clone(),
            oneshot_shutdown_vec: self.oneshot_shutdown_vec.clone(),
            oneshot_shutdown: self.oneshot_shutdown.clone(),
            last_periodic_wait: Default::default(),
            actor_start_time: Instant::now(),
            node_tx_rx: self.node_tx_rx.clone(),
            frame_rate_ms: self.frame_rate_ms,
            team_id: self.team_id,
            show_thread_info: self.show_thread_info,
            aeron_meda_driver: self.aeron_meda_driver.clone(),
            aeron_init_for_tests: self.aeron_init_for_tests,
            use_internal_behavior: self.use_internal_behavior,
            shutdown_barrier: self.shutdown_barrier.clone(),
            index_wait_last_avail: AtomicUsize::new(usize::MAX),
            index_wait_last_vacant: AtomicUsize::new(usize::MAX),
            index_wait_last_avail_vacant: AtomicUsize::new(usize::MAX),
            expected_pack_ports: self.expected_pack_ports.clone(),
            strict_persist: self.strict_persist,
        }
    }
}


#[cfg(test)]
// ss[related actor.shadow-spotlight]
#[path = "steady_actor_shadow_embedded_tests.rs"]
mod steady_actor_shadow_embedded_tests;

#[path = "steady_actor_shadow_wait.rs"]
mod steady_actor_shadow_wait;

#[path = "steady_actor_shadow_impl.rs"]
mod steady_actor_shadow_impl;
#[allow(unused_imports)]
pub(crate) use steady_actor_shadow_impl::*;
