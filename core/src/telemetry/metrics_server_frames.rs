//! Part of `core/src/telemetry/metrics_server.rs`: accept new connections, apply each telemetry frame, and build the DOT and history reports.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

// ss[impl telemetry.builtin-server+2]
pub(super) async fn handle_new_requests(
    tcp_receiver_tx_oneshot_shutdown: Arc<Mutex<Receiver<Option<Duration>>>>,
    state: Arc<RwLock<MetricState>>,
    listener: &Box<dyn AsyncListener + Send + Sync>,
) {
    //NOTE: this server is fast but only does 1 request/response at a time. This is good enough
    //      for per/second metrics and many telemetry observers with slower refresh rates
    let shutdown_wait; // = None;
    loop {
        let mut shutdown = tcp_receiver_tx_oneshot_shutdown.lock().await;
        select! {
            timeout = shutdown.deref_mut() => {

                     let margin = Duration::from_millis(10);
                     let adjusted_timeout:Duration = if let Ok(Some(timeout)) = timeout {
                                    if timeout>margin {
                                         timeout-margin
                                    } else {
                                         Duration::ZERO
                                    }
                          } else {
                              Duration::ZERO
                         };
                     shutdown_wait = Some(adjusted_timeout);
                     break;
                 },
             result = listener.accept().fuse() => {
                 match result {
                    Ok((stream, _peer_addr)) => {
                        let state_clone = state.clone();
                        // SPAWN detached to prevent slow clients from blocking telemetry updates
                        core_exec::spawn_detached(async move {
                            let _ = handle_request(stream, state_clone).await;
                        });
                    }
                    Err(e) => {
                        //this may happen on shutdown. TODO: should not report during shutdown.
                        trace!("Error accepting connection: {}, check network configuration.",e);
                    }
                }
        } }
    }
    if let Some(duration) = shutdown_wait {
        if duration > Duration::ZERO {
            select! {
                // Wait for the duration to expire
                _ = Delay::new(duration).fuse() => {
                    // Duration expired, exit
                }
                // Accept and handle one more connection if it arrives
                result = listener.accept().fuse() => {
                    match result {
                        Ok((stream, _peer_addr)) => {
                            let state_clone = state.clone();
                            core_exec::spawn_detached(async move {
                                let _ = handle_request(stream, state_clone).await;
                            });
                        }
                        Err(e) => {
                            error!("Error accepting connection: {}", e);
                        }
                    }
                }
            }
        }
        // If duration is zero, skip the select and exit immediately
    }
}

/// Processes a single telemetry message to update the internal `DotState`.
/// This function is designed to be called rapidly in a loop to consume bursts.
// ss[impl telemetry.builtin-server+2]
pub(crate) async fn process_msg(
    msg: DiagramData,
    metrics_state: &mut DotState,
    history: &mut FrameHistory,
    frame_rate_ms: u64,
) {
    match msg {
        DiagramData::NodeDef(seq, defs) => {
            if steady_config::TELEMETRY_HISTORY {
                let id = defs.0.ident.id;
                let name = defs.0.ident.label.name;
                history.apply_node(name, id, &defs.1, &defs.2);
            }
            apply_node_def(metrics_state, defs.0, &defs.1, &defs.2, frame_rate_ms);
            metrics_state.seq = seq;
        }
        DiagramData::NodeProcessData(_seq, actor_status) => {
            let mut touched = Vec::with_capacity(actor_status.len());
            for status in actor_status.iter() {
                assert!(
                    status.unit_total_ns >= status.await_total_ns,
                    "unit_total_ns:{:?} await_total_ns:{:?}",
                    status.unit_total_ns,
                    status.await_total_ns
                );
                let ident = status.ident;

                if let Some(node) = metrics_state.nodes.get_mut(ident.id) {
                    node.apply_local_mcpu(*status);
                    touched.push(ident.id);
                }
            }
            if !touched.is_empty() {
                metrics_state.refresh_actor_loads(&touched);
            }
        }
        DiagramData::NodeDotSubtitle(_seq, pairs) => {
            for (id, opt) in pairs.iter() {
                if let Some(node) = metrics_state.nodes.get_mut(*id) {
                    node.dot_subtitle = opt.clone();
                }
            }
        }
        DiagramData::ChannelVolumeData(seq, sparse_data) => {
            sparse_data.iter().for_each(|(id, t, s)| {
                if let Some(edge) = metrics_state.edges.get_mut(*id) {
                    edge.compute_and_refresh(*s, *t);
                }
            });
            metrics_state.seq = seq;

            if steady_config::TELEMETRY_HISTORY {
                let dense_data: Vec<(i64, i64)> = metrics_state
                    .edges
                    .iter()
                    .map(|e| (e.stats_computer.last_take, e.stats_computer.last_send))
                    .collect();
                history.apply_edge(&dense_data, frame_rate_ms);
            }
        }
    }
}

// ss[impl telemetry.builtin-server+2]
pub(crate) async fn generate_reports(
    metrics_state: &mut DotState,
    history: &mut FrameHistory,
    frames: &mut DotGraphFrames,
    flush_all: bool,
    state: Arc<RwLock<MetricState>>,
    flush_frame: bool,
) {
    if steady_config::TELEMETRY_HISTORY {
        history.update(flush_all).await;
        history.mark_position();
    }

    if flush_frame {
        build_dot(metrics_state, frames);
        let cap_g = frames.active_graph.capacity();
        let built_graph =
            std::mem::replace(&mut frames.active_graph, BytesMut::with_capacity(cap_g));
        let graph_bytes = built_graph.freeze();

        build_metric(metrics_state, &mut frames.active_metric);
        let cap_m = frames.active_metric.capacity();
        let built_metric =
            std::mem::replace(&mut frames.active_metric, BytesMut::with_capacity(cap_m));
        let metric_bytes = built_metric.freeze();

        let cap_cfg = frames.config_line.capacity();
        frames.config_line.clear();
        let _ = write!(frames.config_line, "{{");
        if let Some((ref c1, ref c2)) = metrics_state.telemetry_colors {
            let _ = write!(
                frames.config_line,
                "\"telemetry_colors\": [\"{}\", \"{}\"],",
                c1, c2
            );
        } else {
            let _ = write!(
                frames.config_line,
                "\"telemetry_colors\": [\"#00a900\", \"#008000\"],"
            );
        }
        let _ = write!(
            frames.config_line,
            "\"refresh_rate_ms\": {}",
            metrics_state.refresh_rate_ms
        );
        frames.config_line.push('}');
        let config_bytes = Bytes::from(
            std::mem::replace(&mut frames.config_line, String::with_capacity(cap_cfg)).into_bytes(),
        );

        // SWAP: Hold the write lock only for the duration of pointer updates
        // This ensures that readers (HTTP handlers) are never blocked by the heavy DOT generation.
        {
            let mut state_guard = state.write();
            state_guard.doc = graph_bytes;
            state_guard.metric = metric_bytes;
            state_guard.config = config_bytes;
        }
        frames.last_generated_graph = Instant::now();
    }
}
