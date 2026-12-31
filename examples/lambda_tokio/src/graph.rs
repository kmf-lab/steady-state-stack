//! Warm multi-actor Steady State graph for AWS Lambda.
//!
//! Topology (4 actors in a dynamic troupe):
//!
//! ```text
//!   lambda_runtime (Tokio)
//!        │  LambdaHost::inject / recv_output() (async, non-blocking)
//!        ▼
//!  ┌───────────────┐   fan-out    ┌──────────────┐
//!  │ IngressRouter │─────────────▶│ AsyncWorker0 │──┐
//!  │ (validate +   │              └──────────────┘  │  fan-in   ┌─────────────────┐
//!  │  ThawDetector)│─────────────▶┌──────────────┐  ├──────────▶│ StateAggregator │──▶ LambdaEgress
//!  └───────┬───────┘              │ AsyncWorker1 │──┘           │ (strict persist │
//!          │                      └──────────────┘              │  before park)   │
//!          └────────────────────── meta ───────────────────────▶└─────────────────┘
//! ```

use crate::lifecycle::{AsyncBackend, Clock, StateStore, ThawDetector, ThawEvent};
use crate::types::{
    ItemResult, LambdaGraphError, LambdaRequest, LambdaResponse, SandboxState, WorkItem,
};
use log::{debug, info, warn};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use steady_state::*;

/// Configuration for building a [`WarmLambdaGraph`].
#[derive(Debug, Clone)]
pub struct GraphConfig {
    /// Optional explicit troupe pack slots (None uses cgroup / `SS_PACK_SLOTS` in `for_lambda`).
    pub pack_slots: Option<usize>,
    /// Wall-clock gap in milliseconds that triggers Moment 2 thaw handling.
    pub thaw_threshold_ms: u64,
    /// Safety margin subtracted from AWS Lambda's `Context::deadline` so we return a clean
    /// timeout error before Lambda hard-kills the sandbox.
    pub deadline_safety_margin_ms: u64,
    /// Fallback timeout when no invocation deadline is supplied.
    pub default_timeout_ms: u64,
    /// Use `GraphBuilder::for_testing().with_strict_persist()` (for unit tests) instead of `for_lambda()`.
    pub use_testing_builder: bool,
}

impl Default for GraphConfig {
    fn default() -> Self {
        Self {
            pack_slots: Some(2),
            thaw_threshold_ms: 5_000,
            deadline_safety_margin_ms: 150,
            default_timeout_ms: 25_000,
            use_testing_builder: false,
        }
    }
}

/// Envelope injected from the Lambda handler into `IngressRouter`.
#[derive(Debug, Clone)]
pub struct BridgeEnvelope {
    pub request_id: String,
    pub request: LambdaRequest,
}

/// Internal work item dispatched from `IngressRouter` to an async worker actor.
#[derive(Debug, Clone)]
struct WorkerTask {
    index: usize,
    item: WorkItem,
    thaw_event: ThawEvent,
    should_refresh_credentials: bool,
}

/// Internal per-item output sent from an async worker actor to `StateAggregator`.
#[derive(Debug, Clone)]
struct WorkerOutput {
    index: usize,
    result: Result<ItemResult, String>,
    credential_epoch: u64,
}

/// Internal per-request metadata sent from `IngressRouter` to `StateAggregator`.
#[derive(Debug, Clone)]
struct RequestMeta {
    request_id: String,
    expected_items: usize,
    thaw_event: ThawEvent,
}

/// One reply from the graph, tagged with the request id it answers.
///
/// The tag lets the host discard a reply that belongs to an earlier invoke whose
/// deadline already expired, so a late reply is never delivered to the next invoke.
#[derive(Debug, Clone)]
pub struct BridgeReply {
    /// Request id of the invoke this reply answers.
    pub request_id: String,
    /// Success payload or structured error.
    pub result: Result<LambdaResponse, LambdaGraphError>,
}

impl BridgeReply {
    fn ok(request_id: String, response: LambdaResponse) -> Self {
        Self { request_id, result: Ok(response) }
    }

    fn err(request_id: String, error: LambdaGraphError) -> Self {
        Self { request_id, result: Err(error) }
    }
}

/// A warm Steady State actor graph living for the full lifetime of one AWS Lambda sandbox.
pub struct WarmLambdaGraph {
    graph: Graph,
    host: LambdaHost<BridgeEnvelope, BridgeReply>,
    clock: Arc<dyn Clock>,
    store: Arc<dyn StateStore>,
    actor_starts: Arc<AtomicUsize>,
    config: GraphConfig,
}

impl WarmLambdaGraph {
    /// Build and start the warm graph once during sandbox cold start.
    pub fn start(
        config: GraphConfig,
        clock: Arc<dyn Clock>,
        store: Arc<dyn StateStore>,
        backend: Arc<dyn AsyncBackend>,
    ) -> Self {
        let mut builder = if config.use_testing_builder {
            GraphBuilder::for_testing().with_strict_persist()
        } else {
            GraphBuilder::for_lambda()
        };
        if let Some(slots) = config.pack_slots {
            builder = builder.with_pack_slots(slots);
        }

        let mut graph = builder.build(());
        let (host, ingress, egress) =
            graph.lambda_bridge::<BridgeEnvelope, BridgeReply>();

        let (w0_tx, w0_rx) = graph.channel_builder().with_capacity(64).build_channel::<WorkerTask>();
        let (w1_tx, w1_rx) = graph.channel_builder().with_capacity(64).build_channel::<WorkerTask>();
        let (agg0_tx, agg0_rx) = graph
            .channel_builder()
            .with_capacity(64)
            .build_channel::<WorkerOutput>();
        let (agg1_tx, agg1_rx) = graph
            .channel_builder()
            .with_capacity(64)
            .build_channel::<WorkerOutput>();
        let (meta_tx, meta_rx) = graph
            .channel_builder()
            .with_capacity(16)
            .build_channel::<RequestMeta>();

        let actor_starts = Arc::new(AtomicUsize::new(0));

        // Durable state wired to the pluggable StateStore (Moment 1).
        let load_store = store.clone();
        let save_store = store.clone();
        let persistent_state: SteadyState<SandboxState> = new_persistent_state_with(
            move || load_store.load(),
            move |state| save_store.save(state),
        );

        let mut dyn_bag = graph.dynamic_troupe().with_name("LambdaTokioPack");

        // Actor 1: IngressRouter (validation, Moment 2 ThawDetector, fan-out across 2 workers).
        {
            let ingress = ingress.clone();
            let egress = egress.clone();
            let clock = clock.clone();
            let starts = actor_starts.clone();
            let thaw_threshold_ms = config.thaw_threshold_ms;
            let w0_tx = w0_tx.clone();
            let w1_tx = w1_tx.clone();
            let meta_tx = meta_tx.clone();

            graph.actor_builder().with_name("IngressRouter").build(
                move |ctx| {
                    let ingress = ingress.clone();
                    let egress = egress.clone();
                    let clock = clock.clone();
                    let starts = starts.clone();
                    let w0_tx = w0_tx.clone();
                    let w1_tx = w1_tx.clone();
                    let meta_tx = meta_tx.clone();
                    async move {
                        starts.fetch_add(1, Ordering::SeqCst);
                        let mut actor = ctx.into_spotlight([], [&w0_tx, &w1_tx, &meta_tx]);
                        let mut w0_tx = w0_tx.lock().await;
                        let mut w1_tx = w1_tx.lock().await;
                        let mut meta_tx = meta_tx.lock().await;
                        let mut detector = ThawDetector::new(thaw_threshold_ms);

                        while actor.is_running(|| true) {
                            let Some(env) = ingress.wait().await else {
                                break;
                            };
                            let rid = env.request_id.clone();

                            if env.request.fail_request {
                                egress.send(BridgeReply::err(rid.clone(), LambdaGraphError::InvalidInput(
                                    "fail_request flag set by caller".to_string(),
                                )));
                                continue;
                            }
                            if env.request.items.is_empty() {
                                egress.send(BridgeReply::err(rid.clone(), LambdaGraphError::InvalidInput(
                                    "items batch must not be empty".to_string(),
                                )));
                                continue;
                            }
                            if env.request.items.len() > 64 {
                                egress.send(BridgeReply::err(rid.clone(), LambdaGraphError::InvalidInput(format!(
                                    "batch size {} exceeds maximum 64",
                                    env.request.items.len()
                                ))));
                                continue;
                            }

                            let thaw_event = detector.observe(clock.now_ms());
                            if thaw_event.thawed {
                                info!(
                                    "Moment 2 thaw detected after {} ms gap (request_id={})",
                                    thaw_event.frozen_ms, env.request_id
                                );
                            }

                            let expected_items = env.request.items.len();
                            let meta = RequestMeta {
                                request_id: env.request_id,
                                expected_items,
                                thaw_event,
                            };

                            let _ = actor.wait_vacant(&mut meta_tx, 1).await;
                            if !actor.try_send(&mut meta_tx, meta).is_sent() {
                                egress.send(BridgeReply::err(rid.clone(), LambdaGraphError::BridgeClosed));
                                break;
                            }

                            for (index, item) in env.request.items.into_iter().enumerate() {
                                let task = WorkerTask {
                                    index,
                                    item,
                                    thaw_event,
                                    should_refresh_credentials: thaw_event.thawed && index == 0,
                                };
                                if index % 2 == 0 {
                                    let _ = actor.wait_vacant(&mut w0_tx, 1).await;
                                    let _ = actor.try_send(&mut w0_tx, task);
                                } else {
                                    let _ = actor.wait_vacant(&mut w1_tx, 1).await;
                                    let _ = actor.try_send(&mut w1_tx, task);
                                }
                            }
                        }
                        w0_tx.mark_closed();
                        w1_tx.mark_closed();
                        meta_tx.mark_closed();
                        Ok(())
                    }
                },
                ScheduleAs::MemberOf(&mut dyn_bag),
            );
        }

        // Actors 2 & 3: AsyncWorker0 and AsyncWorker1 (Tokio async I/O on Steady OS threads).
        // Each worker owns its own SPSC ring-buffer channel into StateAggregator (true SPSC fan-in).
        for (slot, rx, agg_tx) in [(0u8, w0_rx, agg0_tx), (1u8, w1_rx, agg1_tx)] {
            let backend = backend.clone();
            let starts = actor_starts.clone();
            let name = if slot == 0 { "AsyncWorker0" } else { "AsyncWorker1" };

            graph.actor_builder().with_name(name).build(
                move |ctx| {
                    let rx = rx.clone();
                    let agg_tx = agg_tx.clone();
                    let backend = backend.clone();
                    let starts = starts.clone();
                    async move {
                        starts.fetch_add(1, Ordering::SeqCst);
                        let mut actor = ctx.into_spotlight([&rx], [&agg_tx]);
                        let mut rx = rx.lock().await;
                        let mut agg_tx = agg_tx.lock().await;

                        while actor.is_running(|| rx.is_closed_and_empty()) {
                            let _ = actor.wait_avail(&mut rx, 1).await;
                            while let Some(task) = actor.try_take(&mut rx) {
                                let epoch = if task.should_refresh_credentials {
                                    let new_epoch = backend.refresh_credentials().await;
                                    debug!(
                                        "worker {slot} refreshed credentials to epoch {new_epoch} after {} ms freeze",
                                        task.thaw_event.frozen_ms
                                    );
                                    new_epoch
                                } else {
                                    backend.credential_epoch()
                                };

                                let outcome = backend.process_item(&task.item, epoch).await;
                                let output = match outcome {
                                    Ok(enriched_value) => WorkerOutput {
                                        index: task.index,
                                        result: Ok(ItemResult {
                                            id: task.item.id,
                                            enriched_value,
                                            worker_slot: slot,
                                        }),
                                        credential_epoch: epoch,
                                    },
                                    Err(err) => WorkerOutput {
                                        index: task.index,
                                        result: Err(err),
                                        credential_epoch: epoch,
                                    },
                                };

                                let _ = actor.wait_vacant(&mut agg_tx, 1).await;
                                let _ = actor.try_send(&mut agg_tx, output);
                            }
                        }
                        agg_tx.mark_closed();
                        Ok(())
                    }
                },
                ScheduleAs::MemberOf(&mut dyn_bag),
            );
        }

        // Actor 4: StateAggregator (fan-in, Moment 1 strict persist before reply, Moment 3 final persist).
        {
            let egress = egress.clone();
            let starts = actor_starts.clone();
            let persistent_state = persistent_state.clone();

            graph.actor_builder().with_name("StateAggregator").build(
                move |ctx| {
                    let meta_rx = meta_rx.clone();
                    let agg0_rx = agg0_rx.clone();
                    let agg1_rx = agg1_rx.clone();
                    let egress = egress.clone();
                    let starts = starts.clone();
                    let persistent_state = persistent_state.clone();
                    async move {
                        starts.fetch_add(1, Ordering::SeqCst);
                        let mut actor = ctx.into_spotlight([&meta_rx, &agg0_rx, &agg1_rx], []);
                        let mut meta_rx = meta_rx.lock().await;
                        let mut agg0_rx = agg0_rx.lock().await;
                        let mut agg1_rx = agg1_rx.lock().await;
                        let mut state = persistent_state.lock(SandboxState::default).await;
                        let mut window_invokes: u64 = 0;

                        while actor.is_running(|| meta_rx.is_closed_and_empty()) {
                            let _ = actor.wait_avail(&mut meta_rx, 1).await;
                            let Some(meta) = actor.try_take(&mut meta_rx) else {
                                continue;
                            };

                            let expected_0 = meta.expected_items.div_ceil(2);
                            let expected_1 = meta.expected_items / 2;
                            let mut got_0 = 0usize;
                            let mut got_1 = 0usize;
                            let mut collected: Vec<WorkerOutput> =
                                Vec::with_capacity(meta.expected_items);

                            while collected.len() < meta.expected_items {
                                // Drain any immediately available outputs from both SPSC fan-in channels.
                                while got_0 < expected_0 {
                                    match actor.try_take(&mut agg0_rx) {
                                        Some(out) => {
                                            got_0 += 1;
                                            collected.push(out);
                                        }
                                        None => break,
                                    }
                                }
                                while got_1 < expected_1 {
                                    match actor.try_take(&mut agg1_rx) {
                                        Some(out) => {
                                            got_1 += 1;
                                            collected.push(out);
                                        }
                                        None => break,
                                    }
                                }
                                if collected.len() >= meta.expected_items {
                                    break;
                                }
                                if !actor.is_running(|| {
                                    agg0_rx.is_closed_and_empty() && agg1_rx.is_closed_and_empty()
                                }) && agg0_rx.is_empty()
                                    && agg1_rx.is_empty()
                                {
                                    break;
                                }
                                // Wait on whichever worker channel(s) still have pending items.
                                if got_0 < expected_0 && got_1 < expected_1 {
                                    tokio::select! {
                                        _ = actor.wait_avail(&mut agg0_rx, 1) => {}
                                        _ = actor.wait_avail(&mut agg1_rx, 1) => {}
                                    }
                                } else if got_0 < expected_0 {
                                    let _ = actor.wait_avail(&mut agg0_rx, 1).await;
                                } else {
                                    let _ = actor.wait_avail(&mut agg1_rx, 1).await;
                                }
                            }

                            if collected.len() < meta.expected_items {
                                egress.send(BridgeReply::err(meta.request_id.clone(), LambdaGraphError::BridgeClosed));
                                break;
                            }

                            collected.sort_by_key(|o| o.index);
                            let mut max_epoch = 1u64;
                            let mut first_err: Option<String> = None;
                            let mut results = Vec::with_capacity(meta.expected_items);
                            let mut batch_sum = 0i64;

                            for out in collected {
                                max_epoch = max_epoch.max(out.credential_epoch);
                                match out.result {
                                    Ok(item_res) => {
                                        batch_sum =
                                            batch_sum.saturating_add(item_res.enriched_value);
                                        results.push(item_res);
                                    }
                                    Err(e) => {
                                        if first_err.is_none() {
                                            first_err = Some(e);
                                        }
                                    }
                                }
                            }

                            if let Some(err_msg) = first_err {
                                egress.send(BridgeReply::err(meta.request_id.clone(), LambdaGraphError::BackendFailure(err_msg)));
                                continue;
                            }

                            // Moment 2: reset telemetry window counter on thaw.
                            if meta.thaw_event.thawed {
                                window_invokes = 0;
                            }
                            window_invokes += 1;

                            // Moment 1: mutate durable state and persist BEFORE replying.
                            let before: SandboxState = state.clone();
                            state.total_invokes += 1;
                            state.total_items += results.len() as u64;
                            state.last_request_id = Some(meta.request_id.clone());

                            if let Err(io_err) = state.persist().await {
                                warn!("Moment 1 persist failed: {io_err}");
                                // Roll back the in-memory change, then persist the rolled-back
                                // snapshot so the guard is clean before the next park
                                // (strict persist treats dirty-at-park as a defect).
                                *state = before;
                                let mut cleaned = false;
                                for _ in 0..3 {
                                    if state.persist().await.is_ok() {
                                        cleaned = true;
                                        break;
                                    }
                                }
                                if !cleaned {
                                    warn!("could not persist rolled-back state after persist failure");
                                }
                                egress.send(BridgeReply::err(
                                    meta.request_id.clone(),
                                    LambdaGraphError::BackendFailure(format!(
                                        "state persist failed: {io_err}"
                                    )),
                                ));
                                continue;
                            }

                            let response = LambdaResponse {
                                request_id: meta.request_id,
                                results,
                                batch_sum,
                                sandbox_invokes: state.total_invokes,
                                sandbox_total_items: state.total_items,
                                window_invokes,
                                thaw_detected: meta.thaw_event.thawed,
                                frozen_ms: meta.thaw_event.frozen_ms,
                                credential_epoch: max_epoch,
                                actor_starts: starts.load(Ordering::SeqCst),
                            };
                            egress.send(BridgeReply::ok(response.request_id.clone(), response));
                        }

                        // Moment 3: final persist on graceful shutdown before exiting.
                        state.final_shutdown_persists += 1;
                        if let Err(io_err) = state.persist().await {
                            warn!("Moment 3 final shutdown persist failed: {io_err}");
                        }
                        Ok(())
                    }
                },
                ScheduleAs::MemberOf(&mut dyn_bag),
            );
        }

        drop(dyn_bag);
        graph.start();

        Self {
            graph,
            host,
            clock,
            store,
            actor_starts,
            config,
        }
    }

    /// Compute the effective timeout budget from an AWS Lambda epoch-millisecond deadline.
    pub fn compute_budget(&self, deadline_ms: Option<u64>) -> Result<Duration, LambdaGraphError> {
        let Some(dl) = deadline_ms else {
            return Ok(Duration::from_millis(self.config.default_timeout_ms));
        };
        let now = self.clock.now_ms();
        let remaining = dl.saturating_sub(now);
        let budget = remaining.saturating_sub(self.config.deadline_safety_margin_ms);
        if budget == 0 {
            return Err(LambdaGraphError::DeadlineExceeded { budget_ms: 0 });
        }
        Ok(Duration::from_millis(budget))
    }

    /// Send one Lambda invocation into the warm graph and await the response without
    /// blocking the caller's Tokio runtime.
    pub async fn invoke(
        &self,
        request: LambdaRequest,
        request_id: String,
        deadline_ms: Option<u64>,
    ) -> Result<LambdaResponse, LambdaGraphError> {
        if self.host.is_closed() {
            return Err(LambdaGraphError::BridgeClosed);
        }
        let budget = self.compute_budget(deadline_ms)?;
        let budget_ms = budget.as_millis() as u64;

        self.host.inject(BridgeEnvelope {
            request_id: request_id.clone(),
            request,
        });

        let started = std::time::Instant::now();
        loop {
            let remaining = budget.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(LambdaGraphError::DeadlineExceeded { budget_ms });
            }
            match tokio::time::timeout(remaining, self.host.recv_output()).await {
                Ok(Some(reply)) => {
                    if reply.request_id == request_id {
                        return reply.result;
                    }
                    // Late reply for an earlier invoke that already timed out: discard it.
                    debug!(
                        "discarding late reply for {} while waiting for {}",
                        reply.request_id, request_id
                    );
                }
                Ok(None) => return Err(LambdaGraphError::BridgeClosed),
                Err(_) => return Err(LambdaGraphError::DeadlineExceeded { budget_ms }),
            }
        }
    }

    /// Current time from this graph's clock, in milliseconds since the Unix epoch.
    pub(crate) fn now_ms(&self) -> u64 {
        self.clock.now_ms()
    }

    /// Number of actor startups recorded across the graph's lifetime.
    pub fn actor_starts(&self) -> usize {
        self.actor_starts.load(Ordering::SeqCst)
    }

    /// Access the durable state store.
    pub fn store(&self) -> &Arc<dyn StateStore> {
        &self.store
    }

    /// Moment 3: Close the host bridge, request graceful graph shutdown, and wait
    /// up to `drain` (e.g., `Duration::from_millis(500)` for Lambda's SIGTERM window).
    pub fn shutdown(mut self, drain: Duration) -> Result<(), String> {
        self.host.close();
        self.graph.request_shutdown();
        self.graph
            .block_until_stopped(drain)
            .map_err(|e| format!("graph did not stop cleanly within {drain:?}: {e:?}"))
    }
}
