//! Builtin HTTP telemetry server actor (DOT/Prometheus).
//!
//! Invariant: diagram updates apply local mCPU first, then refresh graph-share Avg load for all
//! nodes (see `docs/arch/002-telemetry-graph-share-load.md`). Keep this file under the 1,200-line budget;
//! HTTP/bind tests live in `metrics_server_tests.rs`.

#![cfg_attr(
    not(any(
        feature = "telemetry_server_builtin",
        feature = "telemetry_server_cdn",
        feature = "prometheus_metrics"
    )),
    allow(dead_code, unused_imports, unused_variables)
)]

// ss[impl telemetry.builtin-server+2]
use async_io::Async;
// ss[related philosophy.structural-hierarchy]
use std::error::Error;
// ss[related philosophy.structural-hierarchy]
use std::net::{SocketAddr, TcpListener};
// ss[impl telemetry.builtin-server+2]
use std::pin::Pin;
// ss[related philosophy.structural-hierarchy]
use std::time::{Duration, Instant};
// ss[related philosophy.structural-hierarchy]
use bytes::{Bytes, BytesMut};
#[allow(unused_imports)]
// ss[impl telemetry.builtin-server+2]
use log::*;
// ss[related philosophy.structural-hierarchy]
use crate::*;
// ss[related philosophy.structural-hierarchy]
use crate::dot::{apply_node_def, build_dot, build_metric, DotGraphFrames, FrameHistory, DotState};
// ss[impl telemetry.builtin-server+2]
use crate::telemetry::metrics_collector::*;
// ss[related philosophy.structural-hierarchy]
use futures::io;
// ss[related philosophy.structural-hierarchy]
use futures::channel::oneshot::Receiver;
// ss[impl telemetry.builtin-server+2]
use std::io::Write;
// ss[related philosophy.structural-hierarchy]
use std::fmt::Write as FmtWrite;
// ss[related philosophy.structural-hierarchy]
use futures_util::{AsyncReadExt, AsyncWriteExt, FutureExt};
// ss[impl telemetry.builtin-server+2]
use futures::select_biased;
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_shadow::SteadyActorShadow;
// ss[related philosophy.structural-hierarchy]
use parking_lot::RwLock;
// ss[impl telemetry.builtin-server+2]
use std::sync::atomic::{AtomicU64, Ordering};

// The name of the metrics server actor
// ss[impl telemetry.builtin-server+2]
pub const NAME: &str = "metrics_server";

/// Minimum seconds between writing `logs/graph.dot` when serving `/graph.dot` (logging); shutdown always writes once.
// ss[impl telemetry.builtin-server+2]
const GRAPH_DOT_DISK_WRITE_INTERVAL_SECS: u64 = 10;

#[derive(Clone)]
// ss[impl telemetry.builtin-server+2]
pub(crate) struct MetricState {
    doc: Bytes,
    metric: Bytes,
    config: Bytes,
    /// Elapsed whole seconds at last `logs/graph.dot` disk write (throttle HTTP path).
    last_disk_write: Arc<AtomicU64>,
    start_time: Instant,
}




/// Runs the metrics server, which listens for incoming telemetry data and serves it via HTTP.
///
/// # Parameters
/// - `context`: The SteadyContext instance providing execution context.
/// - `rx`: The SteadyRx instance to receive DiagramData messages.
/// - `telemetry_colors`: Optional hex colors for the telemetry top bars (primary and secondary).
/// - `bundle_floor_size`: Threshold for bundling edges in DOT output.
///
/// # Returns
/// A Result indicating success or failure.
///
/// # Errors
/// This function returns an error if the server fails to start or encounters a runtime error.
// ss[impl telemetry.builtin-server+2]
pub(crate) async fn run(context: SteadyActorShadow, rx: SteadyRx<DiagramData>, telemetry_colors: Option<(String, String)>, bundle_floor_size: usize) -> Result<(), Box<dyn Error>> {
    
    //NOTE: we could use this to turn off the server if desired.
    let addr = Some(format!("{}:{}"
                            , steady_config::telemetry_server_ip()
                            , steady_config::telemetry_server_port()));

    let frame_rate_ms = context.frame_rate_ms;
    let ctrl = context;
    #[cfg(feature = "telemetry_on_telemetry")]
    let ctrl = ctrl.into_spotlight([&rx], []);

    internal_behavior(ctrl, frame_rate_ms, rx, addr, telemetry_colors, bundle_floor_size).await
}

/// Wakeup source for [`internal_behavior`]. Timer is listed first in [`select_biased!`] so frame
/// boundaries are not starved when the telemetry RX stays non-empty.
#[derive(Clone, Copy, Debug)]
// ss[impl telemetry.builtin-server+2]
enum MetricsWake {
    /// Timelord tick completed (`wait_periodic` returned `true`).
    TimelordTick,
    /// At least one `DiagramData` is available; apply only unless shutdown forces publish.
    Data,
    /// `wait_periodic` returned `false` (shutdown interrupted the wait).
    PeriodicInterrupted,
}

// ss[impl telemetry.builtin-server+2]
async fn internal_behavior<C : SteadyActor>(mut ctrl: C, frame_rate_ms: u64, rx: SteadyRx<DiagramData>, addr: Option<String>, telemetry_colors: Option<(String, String)>, bundle_floor_size: usize) -> Result<(), Box<dyn Error>> {
    let effective_frame_rate_ms = frame_rate_ms.max(1);
    let frame_duration = Duration::from_millis(effective_frame_rate_ms);

    let mut initial_config = String::from("{");
    if let Some((ref c1, ref c2)) = telemetry_colors {
        let _ = write!(initial_config, "\"telemetry_colors\": [\"{}\", \"{}\"],", c1, c2);
    }
    let _ = write!(initial_config, "\"refresh_rate_ms\": {}", effective_frame_rate_ms);
    initial_config.push('}');

    // Define a new instance of the state using Arc for zero-copy handoff to readers
    let state = Arc::new(RwLock::new(MetricState {
        doc: Bytes::new(),
        metric: Bytes::new(),
        config: Bytes::from(initial_config.into_bytes()),
        last_disk_write: Arc::new(AtomicU64::new(0)),
        start_time: Instant::now(),
    }));


    let (tcp_sender_tx, tcp_receiver_tx) = oneshot::channel::<Option<Duration>>();

    //Only spin up server if addr is provided, this allows for unit testing where we cannot open that port.
    if let Some(ref addr) = addr {

        let state2 = state.clone();

        let bind_result = bind_to_port(addr);
        let opt_tcp = bind_result.listener;
        if let Some(ref listener_new) = *opt_tcp {
            let bound_addr = listener_new.local_addr().expect("Unable to get local address");
            if bound_addr.port() != bind_result.requested_port {
                warn!(
                    "Default telemetry port {} in use; using port {} for this run",
                    bind_result.requested_port,
                    bound_addr.port()
                );
            }
            #[cfg(any(feature = "telemetry_server_builtin", feature = "telemetry_server_cdn"))]
            {
                let display_addr = if bound_addr.ip().is_unspecified() { &*"127.0.0.1".to_string()
                                                                    } else { &*bound_addr.ip().to_string() };
                info!("Telemetry on http://{}:{}", display_addr, bound_addr.port());
            }
            #[cfg(feature = "prometheus_metrics")]
            {
                let display_addr = if bound_addr.ip().is_unspecified() { &*"127.0.0.1".to_string()
                                                                      } else { &*bound_addr.ip().to_string() };
                info!("Prometheus can scrape on http://{}:{}/metrics", display_addr, bound_addr.port());
            }
        } else {
            warn!("skipping telemetry due to binding issues")
        }
        //TODO: NOTE: this is probably a mistake this loop should be its own actor.
        let tcp_receiver_tx_oneshot_shutdown = Arc::new(Mutex::new(tcp_receiver_tx));
        core_exec::spawn_detached(async move {
            if let Some(ref listener_new) = *opt_tcp {
                handle_new_requests(tcp_receiver_tx_oneshot_shutdown, state2, listener_new).await;
            }
        });
    }
    let mut metrics_state = DotState::default();
    metrics_state.bundle_floor_size = bundle_floor_size;
    metrics_state.telemetry_colors = telemetry_colors;
    metrics_state.refresh_rate_ms = effective_frame_rate_ms;
    let mut history = FrameHistory::new(effective_frame_rate_ms);

    let mut frames = DotGraphFrames {
        active_metric: BytesMut::new(),
        active_graph: BytesMut::new(),
        config_line: String::with_capacity(160),
        dot_scratch: String::with_capacity(512),
        hex_line: String::with_capacity(16),
        lane_color_counts: std::collections::BTreeMap::new(),
        last_generated_graph: Instant::now(),
    };
    
    // CRITICAL: Track whether we've completed the initial full drain of the channel
    // This ensures we don't generate partial graphs during startup
    let mut initial_drain_complete = false;
    
    //generate the first empty chart (but don't flush yet)
    generate_reports(&mut metrics_state, &mut history, &mut frames, false, state.clone(), false).await;


    // CRITICAL: We must call is_running BEFORE we block on any resource (like the channel lock).
    // This ensures the actor always identifies itself and registers its shutdown vote, 
    // even if the channel is contested or the system is deadlocked.
    while ctrl.is_running(&mut || {
        // Use try_lock to avoid blocking the shutdown vote if the channel is contested.
        if let Some(mut rxg) = rx.try_lock() {
            i!(rxg.is_closed_and_empty())
        } else {
            false // Veto if we can't check, but we've identified ourselves
        }
    }) {
        // Now that we've voted to keep running, we can safely block on the lock.
        let mut rxg = rx.lock().await;

        // 1) Race timelord frame tick (publish cadence) vs data arrival (apply cadence).
        //    Timer branch is first so a due tick is not starved when the RX stays ready.
        let wake = select_biased! {
            tick_done = ctrl.wait_periodic(frame_duration).fuse() => {
                if tick_done {
                    MetricsWake::TimelordTick
                } else {
                    MetricsWake::PeriodicInterrupted
                }
            },
            _data_ready = ctrl.wait_avail(&mut rxg, 1).fuse() => MetricsWake::Data,
        };

        // 2) Apply: drain all pending telemetry (catch up; may use significant CPU if backlogged).
        while let Some(msg) = ctrl.try_take(&mut rxg) {
            process_msg(msg, &mut metrics_state, &mut history, effective_frame_rate_ms).await;
        }

        // Mark initial drain complete after the first full pass (startup had no early break).
        if !initial_drain_complete {
            initial_drain_complete = true;
        }

        let flush_all = ctrl.is_liveliness_in(&[GraphLivelinessState::StopRequested, GraphLivelinessState::Stopped]);

        // 3) Publish: DOT + Prometheus only on timelord ticks or shutdown—never solely because we applied messages.
        let should_publish =
            flush_all || matches!(wake, MetricsWake::TimelordTick);

        if should_publish {
            generate_reports(
                &mut metrics_state,
                &mut history,
                &mut frames,
                flush_all,
                state.clone(),
                true
            ).await;
        }

    }
    //force all the data we may be holding to be written to history and telemetry before we exit
    generate_reports(&mut metrics_state, &mut history, &mut frames, true, state.clone(), true).await;
    {
        let doc = state.read().doc.clone();
        let _ = write_graph_dot_to_logs(&doc).await;
    }
    let timeout = ctrl.is_liveliness_shutdown_timeout();
    let _ = tcp_sender_tx.send(timeout);
    Ok(())
}


/// A trait combining `AsyncRead` and `AsyncWrite` for types that support both.
// ss[impl telemetry.builtin-server+2]
pub trait AsyncReadWrite: AsyncRead + AsyncWrite {}

// ss[related philosophy.structural-hierarchy]
impl<T: AsyncRead + AsyncWrite> AsyncReadWrite for T {}

/// A trait for asynchronous listeners that can accept connections and provide their local address.
// ss[impl telemetry.builtin-server+2]
pub trait AsyncListener {
    /// Accepts a new connection asynchronously.
    ///
    /// Returns a future resolving to a stream implementing `AsyncReadWrite` and an optional socket address.
    #[allow(clippy::type_complexity)]
    // ss[impl telemetry.builtin-server+2]
    fn accept<'a>(&'a self) -> Pin<Box<dyn Future<Output =std::io::Result<(Box<dyn AsyncReadWrite + Send + Unpin + 'static>, Option<SocketAddr>)>> + Send + 'a>>;

    /// Returns the local address of the listener.
    // ss[impl telemetry.builtin-server+2]
    fn local_addr(&self) -> std::io::Result<SocketAddr>;
}

/// Implements `AsyncListener` for `Async<TcpListener>` to ensure true asynchronous acceptance.
// ss[impl telemetry.builtin-server+2]
impl AsyncListener for Async<TcpListener> {
    // ss[related philosophy.structural-hierarchy]
    fn accept<'a>(&'a self) -> Pin<Box<dyn Future<Output =std::io::Result<(Box<dyn AsyncReadWrite + Send + Unpin + 'static>, Option<SocketAddr>)>> + Send + 'a>> {
        Box::pin(async move {
            let (stream, addr) = self.accept().await?;
            Ok((Box::new(stream) as Box<dyn AsyncReadWrite + Send + Unpin + 'static>, Some(addr)))
        })
    }

    // ss[impl telemetry.builtin-server+2]
    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.get_ref().local_addr()
    }
}

// ## Utility Functions

/// Outcome of attempting to bind the telemetry HTTP listener.
// ss[impl telemetry.builtin-server+2]
pub(crate) struct BindToPortResult {
    pub listener: Arc<Option<Box<dyn AsyncListener + Send + Sync>>>,
    pub requested_port: u16,
}

// ss[impl telemetry.builtin-server+2]
pub(crate) fn parse_host_port(addr: &str) -> Option<(String, u16)> {
    let (host, port_str) = addr.rsplit_once(':')?;
    let port = port_str.parse::<u16>().ok()?;
    Some((host.to_string(), port))
}

// ss[impl telemetry.builtin-server+2]
fn try_bind_host_port(host: &str, port: u16) -> Result<Box<dyn AsyncListener + Send + Sync>, std::io::Error> {
    let addr = format!("{host}:{port}");
    let listener = TcpListener::bind(&addr)?;
    match Async::new(listener) {
        Ok(async_listener) => Ok(Box::new(async_listener) as Box<dyn AsyncListener + Send + Sync>),
        Err(e) => {
            warn!("Unable to create async listener for http://{}: {}", addr, e);
            Err(std::io::Error::other(e))
        }
    }
}

/// Binds a TCP listener to the specified address using `Async<TcpListener>`.
///
/// When the default telemetry port is in use (env unset), increments the port by one
/// and retries until a free port is found or scan limits are reached.
///
/// Returns an `Arc` containing the listener if successful, or `None` if binding fails.
// ss[impl telemetry.builtin-server+2]
pub fn bind_to_port(addr: &str) -> BindToPortResult {
    let (host, start_port) = match parse_host_port(addr) {
        Some(parsed) => parsed,
        None => {
            warn!("Unable to bind to http://{}: invalid address", addr);
            return BindToPortResult {
                listener: Arc::new(None),
                requested_port: 0,
            };
        }
    };

    let scan = steady_config::telemetry_port_scan_enabled(start_port);
    let mut port = start_port;
    let mut walked: u16 = 0;

    loop {
        if scan && port >= steady_config::TELEMETRY_PORT_SCAN_CEILING {
            break;
        }

        match try_bind_host_port(&host, port) {
            Ok(listener) => {
                return BindToPortResult {
                    listener: Arc::new(Some(listener)),
                    requested_port: start_port,
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                if !scan {
                    warn!("Unable to bind to http://{}:{}: {}", host, port, e);
                    return BindToPortResult {
                        listener: Arc::new(None),
                        requested_port: start_port,
                    };
                }
                if walked >= steady_config::TELEMETRY_PORT_SCAN_MAX_WALK {
                    break;
                }
                port = port.saturating_add(1);
                walked = walked.saturating_add(1);
            }
            Err(e) => {
                warn!("Unable to bind to http://{}:{}: {}", host, port, e);
                return BindToPortResult {
                    listener: Arc::new(None),
                    requested_port: start_port,
                };
            }
        }
    }

    warn!(
        "Unable to bind telemetry on ports {}-{} ({} ports tried): address already in use",
        start_port,
        port,
        walked.saturating_add(1)
    );

    BindToPortResult {
        listener: Arc::new(None),
        requested_port: start_port,
    }
}



//   pub trait AsyncWriteExt: AsyncWrite   for the .read
//   pub trait AsyncReadExt: AsyncRead     for the .write_all

/// Writes the current graph DOT bytes to `logs/graph.dot` (blocking I/O on the pool).
// ss[impl telemetry.builtin-server+2]
async fn write_graph_dot_to_logs(data: &[u8]) -> std::io::Result<()> {
    let _ = std::fs::create_dir_all("logs");
    if let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open("logs/graph.dot")
    {
        let data_buf = BytesMut::from(data);
        async_write_all(data_buf, true, file).await?;
    }
    Ok(())
}


#[cfg(not(windows))]

/// Asynchronously writes data to a file, optionally flushing it.
///
/// Uses `spawn_blocking` to perform blocking file I/O in a separate thread.
// ss[impl telemetry.builtin-server+2]
pub(crate) async fn async_write_all(data: BytesMut, flush: bool, mut file: std::fs::File) -> std::io::Result<()> {
    core_exec::spawn_blocking(move || {
        file.write_all(&data)?;
        if flush {
            file.flush()?;
        }
        Ok(())
    }).await
}

/// In-memory stream for the fuzz entry: reads the request, keeps the response.
#[cfg(any(feature = "fuzzing", test))]
struct FuzzStream {
    input: futures::io::Cursor<Vec<u8>>,
    output: Vec<u8>,
}

#[cfg(any(feature = "fuzzing", test))]
impl futures::io::AsyncRead for FuzzStream {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &mut [u8]) -> std::task::Poll<io::Result<usize>> {
        futures::io::AsyncRead::poll_read(Pin::new(&mut self.input), cx, buf)
    }
}

#[cfg(any(feature = "fuzzing", test))]
impl futures::io::AsyncWrite for FuzzStream {
    fn poll_write(mut self: Pin<&mut Self>, _cx: &mut std::task::Context<'_>, buf: &[u8]) -> std::task::Poll<io::Result<usize>> {
        self.output.extend_from_slice(buf);
        std::task::Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _cx: &mut std::task::Context<'_>) -> std::task::Poll<io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
    fn poll_close(self: Pin<&mut Self>, _cx: &mut std::task::Context<'_>) -> std::task::Poll<io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

/// Serves one raw request through the telemetry HTTP handler and returns the response bytes.
///
/// The disk write of `logs/graph.dot` is disabled, so a fuzz run does not write files.
// ss[impl verify.process.fuzz+4]
// ss[impl telemetry.builtin-server+2]
#[cfg(any(feature = "fuzzing", test))]
pub(crate) fn fuzz_serve_request(request: &[u8]) -> Vec<u8> {
    let state = Arc::new(RwLock::new(MetricState {
        doc: Bytes::from_static(b"digraph G {}"),
        metric: Bytes::from_static(b"# metrics\n"),
        config: Bytes::from_static(b"{}"),
        last_disk_write: Arc::new(AtomicU64::new(u64::MAX)),
        start_time: Instant::now(),
    }));
    let mut stream = FuzzStream { input: futures::io::Cursor::new(request.to_vec()), output: Vec::new() };
    futures::executor::block_on(handle_request(&mut stream, state)).expect("in-memory stream does not fail");
    stream.output
}

#[cfg(test)]
// ss[impl telemetry.builtin-server+2]
#[path = "metrics_server_tests.rs"]
mod metrics_server_tests;

#[path = "metrics_server_security_tests.rs"]
mod metrics_server_security_tests;

#[cfg(test)]
// ss[impl telemetry.builtin-server+2]
#[path = "metrics_server_proptest.rs"]
mod metrics_server_proptest;

#[path = "metrics_server_http.rs"]
mod metrics_server_http;
#[allow(unused_imports)]
use metrics_server_http::*;

#[path = "metrics_server_assets.rs"]
mod metrics_server_assets;
#[allow(unused_imports)]
use metrics_server_assets::*;

#[path = "metrics_server_frames.rs"]
mod metrics_server_frames;
#[allow(unused_imports)]
use metrics_server_frames::*;
