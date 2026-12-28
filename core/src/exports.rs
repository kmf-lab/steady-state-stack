//! Crate-root public re-exports split out of lib.rs to keep the crate root concise.

use crate::*;

// Public re-exports for convenience
// ss[related philosophy.structural-hierarchy]
pub use clap::*;
// ss[related philosophy.structural-hierarchy]
pub use steady_actor::SendOutcome;
// ss[related philosophy.structural-hierarchy]
pub use steady_actor::index_wait_counts_uniform_usize;
// ss[related philosophy.structural-hierarchy]
pub use simulate_edge::SimRunner;
// ss[related philosophy.structural-hierarchy]
pub use steady_actor_shadow::*;
// ss[related philosophy.structural-hierarchy]
pub use futures_timer::Delay; // for easy use
// ss[related philosophy.structural-hierarchy]
pub use graph_testing::GraphTestResult;
// ss[related philosophy.structural-hierarchy]
pub use monitor::{RxMetaDataHolder, TxMetaDataHolder};
// ss[related philosophy.structural-hierarchy]
pub use channel_builder_units::Rate;
// ss[related philosophy.structural-hierarchy]
pub use channel_builder_units::Filled;
// ss[related philosophy.structural-hierarchy]
pub use actor_builder_units::MCPU;
// ss[related philosophy.structural-hierarchy]
pub use actor_builder_units::Work;
// ss[related philosophy.structural-hierarchy]
pub use actor_builder_units::Percentile;
// ss[related philosophy.structural-hierarchy]
pub use actor_builder::Troupe;
// ss[related philosophy.structural-hierarchy]
pub use actor_builder::ScheduleAs;
// ss[related philosophy.structural-hierarchy]
pub use actor_builder::ScheduleAs::*;
// ss[related philosophy.structural-hierarchy]
pub use graph_liveliness::*;
// ss[related philosophy.structural-hierarchy]
pub use install::serviced::*;
// ss[related philosophy.structural-hierarchy]
pub use steady_rx::Rx;
// ss[related philosophy.structural-hierarchy]
pub use steady_tx::Tx;
// ss[related philosophy.structural-hierarchy]
pub use steady_rx::SteadyRxBundleTrait;
// ss[related philosophy.structural-hierarchy]
pub use steady_tx::SteadyTxBundleTrait;
// ss[related philosophy.structural-hierarchy]
pub use steady_rx::RxBundleTrait;
// ss[related philosophy.structural-hierarchy]
pub use steady_tx::TxBundleTrait;
// ss[related philosophy.structural-hierarchy]
pub use steady_rx::RxDone;
// ss[related philosophy.structural-hierarchy]
pub use steady_tx::TxDone;
// ss[related philosophy.structural-hierarchy]
pub use crate::distributed::aqueduct_builder::AqueductBuilder;
// ss[related philosophy.structural-hierarchy]
pub use steady_actor::SteadyActor;
// ss[related philosophy.structural-hierarchy]
pub use distributed::aeron_channel_structs::{
    media_driver_probe, media_driver_probe_default, media_driver_probe_with_reason,
    Channel, Endpoint, MediaType, MediaDriverProbeError,
};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aeron_channel_builder::{AeronConfig, AqueTech};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{StreamEgress, StreamIngress};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{LazySteadyStreamRxBundle, LazySteadyStreamTxBundle};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{SteadyStreamRxBundle, SteadyStreamTxBundle};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{LazyStreamRx, LazyStreamTx};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{SteadyStreamRxBundleTrait, StreamRxBundleTrait};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{SteadyStreamTxBundleTrait, StreamTxBundleTrait};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{LazySteadyStreamRxBundleClone, LazySteadyStreamTxBundleClone};
// ss[related philosophy.structural-hierarchy]
pub use distributed::aqueduct_stream::{SteadyStreamRx, SteadyStreamTx, StreamRx, StreamTx};
// ss[related philosophy.structural-hierarchy]
pub use log::{debug, error, info, trace, warn};
// ss[related philosophy.structural-hierarchy]
pub use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
pub use std::error::Error;

