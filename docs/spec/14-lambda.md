# Lambda warm graph

**Who should read this:** Anyone running Steady State inside an AWS Lambda sandbox (or similar freeze/thaw execution environments).

**See also:** [graph](05-graph-and-shutdown.md), [state](07-state.md), [troupe packing](13-troupe-packing.md), [platform](11-dependencies-and-platform.md), ADR [005-lambda-warm-graph](../arch/005-lambda-warm-graph.md), ADR [007-lambda-tokio-runtime](../arch/007-lambda-tokio-runtime.md).

**Honesty:** Freeze/thaw is the whole VM. Idle MUST be event-driven (`wait_avail` / `wait_vacant`). `/tmp` JSON does **not** survive a new sandbox. Shutdown on SIGKILL is best-effort. Extra pack slots help **width**, not a sequential pipeline. Cargo-lambda is a **packager**; it MUST NOT be the actor executor.

---

## Glossary

| Term | Meaning |
|------|---------|
| **Warm graph** | One graph per Lambda sandbox; stays `Running` across invokes |
| **Host bridge** | Inject / wait-output between the Runtime API host and graph edges (blocking wait_output, or async recv_output) |
| **Recommended Lambda path** | lambda_runtime host + steady_state with features = ["tokio"]; see examples/lambda_tokio |
| **Persist-before-park** | Actor calls `StateGuard::persist()` on every path back to the wait |
| **Strict persist** | Dirty-at-park is a defect under `for_lambda` / `with_strict_persist` |

---

ss[graph.for-lambda+2]

`GraphBuilder::for_lambda` MUST configure graphs for Lambda-style sandboxes. It MUST turn telemetry metric features off, disable process exit on actor panic, and omit the test StageManager backplane. It MUST detect pack slots from cgroup or `SS_PACK_SLOTS` unless pinned. It MUST set the default actor stack to `LAMBDA_DEFAULT_STACK_SIZE` (256 KiB) and enable strict persist. It MUST NOT inherit host core counts for packing blindly. See [13-troupe-packing](13-troupe-packing.md).

**Tier:** 0

---

ss[graph.lambda.warm-graph]

A lambda-mode graph MUST live for the sandbox lifetime. Invoke handling MUST NOT call `request_shutdown` per request. The host ingress path MUST remain open between invokes so actors can park on `wait_avail` and resume on the next inject.

**Tier:** 0

---

ss[graph.lambda.host-not-executor+2]

The Lambda Runtime API host (the blocking runtime client or a `lambda_runtime` Tokio handler) MUST NOT drive actor futures. Actor futures MUST stay on SOLO/TROUP OS threads. The optional no-Tokio `lambda` feature MUST perform Runtime API I/O with blocking calls (`call_blocking` or a dedicated host thread). An async `lambda_runtime` handler MUST await graph replies with `LambdaHost::recv_output`, or move blocking bridge calls off its Tokio runtime, without blocking that runtime.

**Tier:** 0

---

ss[platform.lambda-no-tokio+3]

The recommended Lambda path (ADR 007, `examples/lambda_tokio`) is an application that hosts the warm graph with the standard `lambda_runtime` crate and enables the Steady `tokio` feature. The application MUST add `lambda_runtime` as its own dependency. The no-Tokio `lambda` Cargo feature MAY be used as an optional minimal path.

The default build and the optional `lambda` Cargo feature MUST NOT add Tokio to `steady_state`. `steady_state` MUST NOT depend on `lambda_runtime`. The `lambda` feature MUST add only blocking HTTP (`ureq` and its rustls TLS stack) and `libc` for the SIGTERM handler.

**Tier:** 0

---

ss[graph.lambda.host-bridge]

The framework MUST provide a first-class host bridge for inject / await-output that is **not** `testing_send_all` and **not** StageManager. The host MUST inject on the host thread; actors MUST establish application channels on their packed OS thread.

**Tier:** 0

---

ss[graph.lambda.event-driven]

Lambda-mode graphs MUST NOT rely on `wait_periodic` or telemetry production ticks for progress. Wall clocks and monotonic timers lie across freeze/thaw. Progress MUST be driven by host inject and channel waits.

**Tier:** 0

---

ss[graph.lambda.runtime-api]

When the optional `lambda` feature is enabled, the crate MUST expose a blocking Runtime API client for `GET /runtime/invocation/next`, `POST …/response`, and `POST …/error`. It MUST NOT depend on the `lambda_runtime` crate.

**Tier:** 0

---

ss[state.persist-before-park+2]

When `on_persist` is configured, every path that returns to the actor wait point after mutating state MUST call `StateGuard::persist()`. Drop-on-exit MUST NOT stand in for `persist()` while the guard is still held.

**Tier:** 0

---

ss[state.dirty-at-park+2]

`StateGuard` MUST track a dirty bit (set on `DerefMut`, cleared on successful `persist()`). Under `for_lambda` or `with_strict_persist`, a watched persistent guard that is dirty at the single wake point MUST be a defect. The defect MUST be a debug panic or a test failure.

**Tier:** 0

---

ss[state.persist-hooks+2]

The framework MUST provide `new_persistent_state_with` (or the same hook API) that accepts user load and persist callbacks. File-backed `new_persistent_state` MUST remain available. Lambda graphs MUST NOT assume process-local files such as `/tmp` outlive the sandbox.

**Tier:** 0

---

ss[graph.lambda.shutdown-hook+2]

`GraphBuilder::build` MUST install a Ctrl-C handler that calls `request_shutdown`. When no shutdown timeout is set, that handler MUST use a drain bound of 1 second.

**Tier:** 1

---

ss[graph.lambda.sigterm-shutdown]

When the `lambda` feature is enabled, `GraphBuilder::for_lambda` MUST install a Unix SIGTERM handler. On SIGTERM the graph MUST call `request_shutdown`. The drain bound MUST be `LAMBDA_SIGTERM_DRAIN` (500 milliseconds). That bound matches the AWS Lambda function window before SIGKILL. If the graph already has a shorter shutdown timeout, that shorter bound MUST apply.

**Tier:** 0

---

## Recommended path: lambda_runtime + Steady tokio (ADR 007)

These notes describe the recommended path. They do not add tracey requirement ids.

- The lambda_runtime dependency belongs to the application or example crate, never to steady_state.
- The async handler injects with LambdaHost::inject and awaits LambdaHost::recv_output, so it never blocks the Tokio runtime that lambda_runtime runs on. The wait is bounded by the invocation deadline (Context::deadline) minus a safety margin.
- Replies carry the request id of the invoke they answer. A reply that arrives after its invoke timed out is discarded and is never returned to the next invoke.
- Before freeze: actors persist dirty state before the reply is sent. If a persist fails, the actor rolls the change back and persists the rolled-back snapshot so it does not park dirty.
- On thaw: the first invoke after a wall-clock gap refreshes stale connections or credentials and resets telemetry windows. Frozen time must not count as an actor stall.
- On shutdown: SIGTERM closes the bridge, requests graph shutdown, runs a final persist, and drains within 500 ms.
- examples/lambda_tokio is a workspace member with publish = false and is part of the regular nextest suite.

## Requirement index

| ID | Summary | Tier |
|----|---------|------|
| `graph.for-lambda` | Lambda GraphBuilder preset | 0 |
| `graph.lambda.warm-graph` | One graph per sandbox | 0 |
| `graph.lambda.host-not-executor` | Host ≠ actor executor | 0 |
| `platform.lambda-no-tokio` | Recommended lambda_runtime path; default core stays Tokio-free | 0 |
| `graph.lambda.host-bridge` | Inject / wait-output bridge | 0 |
| `graph.lambda.event-driven` | No periodic progress | 0 |
| `graph.lambda.runtime-api` | Blocking Runtime API client | 0 |
| `state.persist-before-park` | Persist before await | 0 |
| `state.dirty-at-park` | Dirty bit + strict check | 0 |
| `state.persist-hooks` | User persist callbacks | 0 |
| `graph.lambda.shutdown-hook` | Ctrl-C 1s drain | 1 |
| `graph.lambda.sigterm-shutdown` | SIGTERM 500ms drain | 0 |
