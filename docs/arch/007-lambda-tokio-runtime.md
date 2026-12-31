# ADR 007: Lambda on `lambda_runtime` + Steady `tokio` (recommended path)

- **Date:** 2026-12-30
- **Status:** Accepted
- **Supersedes in part:** [ADR 005](005-lambda-warm-graph.md) decision 5 and its rejection of `lambda_runtime` (the core crate itself still never depends on `lambda_runtime` or Tokio by default)

## Context

ADR 005 built a blocking Runtime API client behind the optional `lambda` feature so Tokio would stay out of the `steady_state` core dependency graph. Since then Steady gained an opt-in `tokio` feature: a current-thread Tokio reactor on each SOLO/TROUP OS thread, with no work stealing. Actors still run on Steady's own threads; the reactor only lets an actor `.await` Tokio-based futures such as AWS SDK calls.

AWS maintains `lambda_runtime`, and the `cargo lambda` tooling (`cargo lambda watch`, `cargo lambda invoke`, `cargo lambda build`) targets it. Lambda delivers one invoke at a time, so the extra hop through Tokio in the handler is microseconds against milliseconds of platform overhead. A hand-written Runtime API client is not measurably faster, and it makes us own error formats, headers, deadlines, and future Runtime API changes.

## Decision

1. **Recommended path:** run the standard `lambda_runtime` crate as the Lambda host, with `steady_state` built with `features = ["tokio"]`. The reference is `examples/lambda_tokio` (workspace member, `publish = false`).
2. **Dependency placement:** `lambda_runtime` is a dependency of the example crate only. `cargo tree -p steady_state` stays Tokio-free and `lambda_runtime`-free, and `cargo add steady_state` users stay Tokio-free unless they opt into `tokio`. `cargo publish` packaging of `steady_state` is unchanged.
3. **Bridge:** the async handler never blocks its Tokio runtime. It calls `LambdaHost::inject` and awaits `LambdaHost::recv_output` (new, no new dependencies), wrapped in `tokio::time::timeout` derived from `Context::deadline`. Actor futures stay on SOLO/TROUP OS threads.
4. **Optional minimal path:** the no-Tokio `lambda` feature and `core/examples/lambda_warm` remain supported for users who want the smallest dependency tree.
5. **Lifecycle moments** shown by the example:
   - Before freeze: strict persist before the reply is sent.
   - On thaw: detect the wall-clock gap, refresh stale credentials/connections, reset telemetry windows; frozen time is not an actor stall.
   - Shutdown: catch SIGTERM, close the bridge, `request_shutdown`, final persist, drain within 500 ms.

## Consequences

- Users get `cargo lambda watch` / `invoke` and AWS-maintained runtime behavior.
- Two execution models share one process: the handler on Tokio, actors on Steady threads. The bridge keeps them decoupled.
- The example tags each reply with its request id so a reply that arrives after its invoke timed out is discarded instead of being returned to the next invoke.
- A failed persist is rolled back and the rolled-back snapshot is persisted, so the aggregator never parks dirty under strict persist.

## Core changes

- `LambdaHost::recv_output` returns a future that resolves when an actor sends a reply or the bridge closes.
- `LambdaHost` is `Clone`; `LambdaHost::is_closed`.
- No liveliness or timeout defect was found for freeze/thaw: the example's thaw test shows the actor start count stays at 4 across a simulated 10-minute freeze.
