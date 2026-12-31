# `lambda_tokio` — Warm Steady State Graph on `lambda_runtime` + Tokio

This example is the **recommended starting template** for running a warm [Steady State](../../core/README.md) actor graph inside AWS Lambda.

It combines:
- AWS's standard **`lambda_runtime`** crate (full `cargo lambda watch` / `cargo lambda invoke` / response streaming / deadline / error compatibility), and
- Steady State's **`tokio`** feature (`features = ["tokio"]`), which gives each SOLO/TROUP OS actor thread its own **current-thread Tokio reactor with zero work stealing**.

> **Dependency hygiene:** `lambda_runtime` lives only in this example crate (`publish = false`). `steady_state` itself stays Tokio-free unless a caller opts into `features = ["tokio"]`. The minimal no-Tokio `lambda` feature (`core/examples/lambda_warm`) remains available if you want the smallest dependency tree without Tokio.

## Architecture

```text
  AWS Lambda Runtime API (lambda_runtime on Tokio)
       │  LambdaHost::inject() + async LambdaHost::recv_output()
       │  (wrapped in tokio::time::timeout from Context::deadline)
       ▼
 ┌───────────────┐   fan-out    ┌──────────────┐
 │ IngressRouter │─────────────▶│ AsyncWorker0 │──┐
 │ (validate +   │              └──────────────┘  │  fan-in   ┌─────────────────┐
 │  ThawDetector)│─────────────▶┌──────────────┐  ├──────────▶│ StateAggregator │──▶ LambdaEgress
 └───────┬───────┘              │ AsyncWorker1 │──┘           │ (strict persist │
         │                      └──────────────┘              │  before park)   │
         └────────────────────── meta ───────────────────────▶└─────────────────┘
```

## The Three Lambda Lifecycle Moments

1. **Moment 1 — Before Freeze (Strict Persist):**
   AWS Lambda freezes the sandbox immediately after you return a response, with no warning. `StateAggregator` holds a `SteadyState<SandboxState>` backed by `new_persistent_state_with` and calls `state.persist()` **before** sending the response on `LambdaEgress` and parking. Because `GraphBuilder::for_lambda()` enables `strict_persist`, returning to park with dirty state is caught as a defect.
2. **Moment 2 — On Thaw (Gap Detection & Refresh):**
   When the sandbox wakes after a freeze, wall-clock time has jumped. `IngressRouter` tracks the gap via `ThawDetector`. On thaw, `AsyncWorker0` refreshes stale connections/credentials (`AsyncBackend::refresh_credentials`) and `StateAggregator` resets per-window telemetry (`window_invokes`). Steady State's liveliness checks and supervision do **not** treat frozen time as an actor stall or trigger restarts (`actor_starts` remains 4).
3. **Moment 3 — On Shutdown (Graceful SIGTERM):**
   When Lambda sends `SIGTERM` before terminating the sandbox (with an extension or graceful shutdown), `main.rs` catches it via `tokio::signal::unix::signal(SignalKind::terminate())`, closes `LambdaHost`, calls `graph.request_shutdown()`, lets `StateAggregator` run a final `state.persist()`, and waits up to 500 ms (`SIGTERM_DRAIN`) for `block_until_stopped`.

## Run Locally with `cargo lambda watch`

Start the local Lambda Runtime emulator in one terminal:

```bash
cargo lambda watch --package lambda_tokio
```

Invoke it from another terminal:

```bash
cargo lambda invoke lambda_tokio --data-ascii '{"items":[{"id":"a","value":10},{"id":"b","value":20}]}'
```

The handler accepts both deadline formats: AWS Lambda sends an absolute Unix timestamp in milliseconds, while `cargo lambda watch` (cargo-lambda 1.9.1) sends a relative duration.

Or run the self-contained local demo (no `cargo-lambda` required):

```bash
cargo run -p lambda_tokio -- --demo
```

## Run Tests

`lambda_tokio` is a workspace member and runs as part of the regular test suite:

```bash
cargo nextest run -p lambda_tokio --profile ci-unit
```

## Deploy to AWS Lambda

```bash
cargo lambda build --release --arm64 --package lambda_tokio
cargo lambda deploy lambda_tokio
```

> **Production state note:** `main.rs` uses `FileStateStore` at `/tmp/steady_lambda_tokio_state.json` for local demos. `/tmp` is sandbox-local and does **not** survive a fresh sandbox cold start. Implement `StateStore` over DynamoDB, S3, or EFS in production.
