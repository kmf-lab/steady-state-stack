//! `TxCore` for streams: writes the control item and its payload bytes as one message, with defragmentation.

// ss[related channel.stream-dual-buffer]
use ringbuf::traits::Raw as _; // ringbuf 0.6: advance_read_index/advance_write_index live on Raw
use log::{error, trace, warn};
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use futures_util::{select, FutureExt};
// ss[related channel.stream-dual-buffer]
use futures_util::future::{Either, FusedFuture};
// ss[related philosophy.structural-hierarchy]
use std::future::pending;
// ss[related philosophy.structural-hierarchy]
use ringbuf::traits::Observer;
// ss[related channel.stream-dual-buffer]
use ringbuf::producer::Producer;
// ss[related philosophy.structural-hierarchy]
use async_ringbuf::producer::AsyncProducer;
// ss[related philosophy.structural-hierarchy]
use crate::{steady_config, ActorIdentity, SendOutcome, SendSaturation, StreamControlItem, StreamEgress, StreamIngress, StreamTx, TxCore, TxDone, MONITOR_NOT};
// ss[related channel.stream-dual-buffer]
use crate::loop_driver::pin_mut;
// ss[related philosophy.structural-hierarchy]
use crate::monitor_telemetry::SteadyTelemetrySend;
// ss[related philosophy.structural-hierarchy]
use crate::yield_now::yield_now;
// ss[related channel.stream-dual-buffer]
use crate::core_exec;




#[cfg(test)]
// ss[related channel.stream-dual-buffer]
#[path = "core_tx_stream_tests.rs"]
mod core_tx_stream_tests;

#[cfg(test)]
// ss[related channel.stream-dual-buffer]
#[path = "core_tx_stream_defrag_tests.rs"]
mod core_tx_stream_defrag_tests;

#[path = "core_tx_stream_egress.rs"]
mod core_tx_stream_egress;
#[allow(unused_imports)]
pub(crate) use core_tx_stream_egress::*;

#[path = "core_tx_stream_ingress.rs"]
mod core_tx_stream_ingress;
#[allow(unused_imports)]
pub(crate) use core_tx_stream_ingress::*;
