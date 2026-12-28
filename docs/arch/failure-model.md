# Failure model

- **Date:** 2026-12-01
- **Status:** Accepted (signed by Nathan Tippy, 2026-12-27). Written from the code at commit `eb61ea8` and later.

This page lists each dependency outside the actor code, how it can fail, how you see the failure, and what Steady State does next. Each row names the code that does the work. If the code changes, change this page.

## External dependencies

| Dependency | How it fails | How you see it | What the system does next | Code |
|------------|--------------|----------------|---------------------------|------|
| OS threads (one per SoloAct actor or troupe) | `std::thread::Builder::spawn` returns an error (thread limit, memory). | `error!("Failed to spawn OS thread for actor: …")`. `Graph::start_with_timeout` returns `false` and logs `timeout on startup, graph is not in the running state`. | The actor does not run. The graph does not go to `Running`. The caller decides what to do with the `false` result. | `core/src/actor_builder/spawn.rs`, `core/src/graph/graph_lifecycle.rs` |
| Aeron media driver (`distributed` actors only) | The driver is not running, or the CNC file is not ready. | `warn!("Unable to find Aeron media driver, will try again in 15 sec")`. `Graph::aeron_media_driver()` returns `None`. | Driver connect retries for 60 s (2 s under `GraphBuilder::for_testing()` unless `SS_AERON_GATE_C=1`). The publish actor then waits 15 s and tries again. On a stop request, the publish actor does not veto. It logs a warning if egress data is still pending; that data is lost. | `core/src/graph/graph.rs` (`aeron_init_timeouts`), `core/src/distributed/aeron_publish.rs` |
| TCP port for telemetry and Prometheus (default `0.0.0.0:9900`) | The port is in use, or the address is not valid. | `warn!("Default telemetry port … in use; using port … for this run")`, or `warn!("skipping telemetry due to binding issues")`. | For the default port only, the server tries the next port, up to 256 ports and below port 32768. For a port set by `TELEMETRY_SERVER_PORT`, it does not scan. If no port binds, the graph runs without the telemetry server. Actors are not affected. | `core/src/telemetry/metrics_server.rs`, `core/src/steady_config.rs` |
| File system for the history log (`output_log_path`) | Directory create or file append fails (disk full, permission). | `error!("Error writing to file: …")` and `error!("Due to the above error some history has been lost")`. | The history frames of that write are dropped. Telemetry and actors continue. | `core/src/dot/history.rs` |
| AWS Lambda Runtime API (`lambda` feature only) | `AWS_LAMBDA_RUNTIME_API` is not set; connect fails (2 s timeout); the long poll fails (900 s timeout); the API returns an HTTP error. | `LambdaRuntimeApi` returns `Err(String)`, for example `GET next: …` or `POST response: …`. | The error goes back to the host loop. The warm graph stays up. The host decides to retry, post an invocation error, or exit. | `core/src/lambda_runtime_api.rs` |

## Failures inside the graph

These are not external dependencies, but they set what the system does when one of the rows above causes a fault.

| Failure | How you see it | What the system does next | Code |
|---------|----------------|---------------------------|------|
| An actor panics, or (in a troupe) returns `Err`. | `error!("PANIC in actor …")` (SoloAct), `error!("PANIC in troupe actor …")` or `error!("Actor … error: …")` (troupe). The regeneration count goes up by one. | The actor runs again with the same channels, on the same thread or in the same troupe. If the graph is in `StopRequested`, `Stopped` or `StoppedUncleanly`, it does not restart. With the `disable_actor_restart_on_failure` feature, a panic hook exits the process with code -1. | `core/src/actor_builder/spawn.rs`, `core/src/actor_builder/troupe_impl.rs`, `core/src/graph/graph_lifecycle.rs` (`apply_fail_fast`) |
| A consumer is slow, so a channel is full (backpressure). | Telemetry shows the channel fill level. With `SendSaturation::WarnThenAwait` (the default) the sender logs a warning. | `AwaitForRoom`, `WarnThenAwait` and `DebugWarnThenAwait` (warns only in debug builds) wait for room. The wait ends with `SendOutcome::Success` when room is free, `SendOutcome::Closed(msg)` when shutdown is requested, or `SendOutcome::Timeout(msg)` when the send timeout passes (default 7 days). The deprecated `ReturnBlockedMsg` returns `SendOutcome::Blocked(msg)` at once. In each case the caller gets the message back; the channel does not drop it. | `core/src/core_tx_impl.rs`, `core/src/core_tx_stream_egress_send.rs`, `core/src/core_tx_stream_ingress_send.rs` |
| An actor does not agree to stop (shutdown veto or hang). | `warn!` with the veto expression and backtrace of each actor that did not vote in favor. | `Graph::block_until_stopped` waits for the clean-shutdown timeout. Then it sets `StoppedUncleanly` and returns `Err("graph stopped uncleanly …")`. | `core/src/graph/shutdown.rs`, `core/src/graph/graph_lifecycle.rs` |
