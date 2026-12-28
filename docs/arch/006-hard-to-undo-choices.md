# ADR 006: Hard-to-undo choices and heavy choices

- **Date:** 2026-12-01
- **Status:** Accepted (signed by Nathan Tippy, 2026-12-27).

## Context

V2V 2.3 SystemsDesign asks for one decision record for each choice that is hard to undo. Each record must name a rejected choice and the reason. It also asks for a measured need for each heavy choice. Steady State is a library. It has no storage engine, no deploy target and no third-party service. This record covers the hard-to-undo choices that the code has.

## Decisions

### 1. Language: Rust

- **Choice:** Rust for the library, the CLI (`cargo-steady-state`) and the generated projects.
- **Rejected:** Erlang/BEAM and JVM actor systems (for example Akka).
- **Reason:** BEAM moves actors across schedulers all the time. Steady State places each actor on an OS thread once at `Graph::start`, then keeps that mapping, so cache locality and `!Send` thread identity stay stable (ADR 004). A garbage-collected runtime adds pauses that the telemetry latency numbers would show. Rust gives this control with no runtime.

### 2. Executor: own OS-thread executor, no Tokio in the default tree

- **Choice:** SoloAct and troupe actors run on OS threads with the internal `core_exec` executor. Tokio is an optional feature (current-thread reactor only).
- **Rejected:** Tokio work-stealing runtime as the actor executor.
- **Reason:** See ADR 004 and ADR 005. A work-stealing pool moves tasks between threads, which breaks fixed placement, and it pulls a large dependency tree. Lambda freeze and thaw work better with threads that park on `wait_avail`. Check: `cargo tree -p steady_state -e normal | grep -c ' tokio '` gives 0.

### 3. Transport between processes: Aeron

- **Choice:** The `distributed` actors use Aeron (crate `steady_state_aeron` `0.2.1`, imported as `aeron`) through a media driver for IPC and UDP streams.
- **Rejected:** Plain TCP sockets per channel, and a broker (for example Kafka or NATS).
- **Reason:** Aeron gives reliable, ordered, low-latency streams with flow control in the media driver. Plain TCP needs our own framing, flow control and reconnect logic. A broker adds a separate service to deploy and an extra hop on each message.

### 4. Wire format: FAST-style variable-length integers in raw byte streams

- **Choice:** `StreamEgress` / `StreamIngress` carry raw byte payloads. `core/src/serialize/fast_protocol_packed.rs` packs integers with FIX FAST variable-length encoding.
- **Rejected:** A schema framework (for example protobuf) or serde with bincode as the required wire format.
- **Reason:** Raw bytes let each application pick its own payload format. The FAST integer encoding is small, has no schema step, and has property tests for round-trip of all `u64` and `i64` values.

### 5. Public interface shape: builder graph plus the `SteadyActor` trait

- **Choice:** Users build a graph with `GraphBuilder`, `ActorBuilder` and `ChannelBuilder`. Actor code takes `impl SteadyActor`, so the same code runs live (`SteadyActorSpotlight`) and in simulation (`SteadyActorShadow`).
- **Rejected:** One concrete actor context type for wiring and for running.
- **Reason:** See ADR 001. One type mixed orchestration with domain logic and broke simulation.

## Heavy choices found by the V2V commands

| Heavy id | Measured fact (2026-12-01) | State |
|----------|----------------------------|-------|
| `no_local_run` | README had no `cargo run` line. | Fixed: README now has `cargo run -p steady_state --example simple_widgets -- --duration 30`. |
| `other_language:py` | Was 3 tracked `.py` files in `scripts/`. On 2026-12-01 (owner decision) all Python was removed: `annotate_tracey_cargo.py` had no caller and was deleted; `tracey_map_unmapped.py` and `annotate_tracey_tests.py` became `scripts/tracey-annotate.sh` (Bash and awk); the inline Python in `check-coverage-gate.sh` and `snapshot-mutants-score.sh` became awk and jq. The V2V `find` command now finds no file. | Resolved: the project uses no Python. |
| `many_dependencies` | `core/Cargo.toml` has 30 active direct `[dependencies]` (5 of them optional). The V2V `awk` count was 48 only because it also matched 18 commented-out dependency lines. On 2026-12-27 those 18 stale commented-out lines were removed. | Resolved: the rubric command now counts 30, which is not above 40, so `many_dependencies` is no longer a heavy choice. The measured need is recorded below in case the count grows again. |

Heavy choice: many_dependencies

Measured need: 30 active direct dependencies in `core/Cargo.toml` `[dependencies]` on 2026-12-27 (5 optional: `tokio`, `ureq`, `rustls`, `rustls-webpki`, `webpki-roots`), below the limit of 40. Before 2026-12-27 the rubric `awk '/^\[dependencies\]/{f=1;next} /^\[/{f=0} f&&/=/' core/Cargo.toml | wc -l` reported 48 because 18 commented-out lines contain `=`; those stale lines are removed. `cargo tree -p steady_state -e normal --depth 1` shows 27 direct crates in the default Linux build. Each active dependency serves one part of the runtime (ring buffers, executor, telemetry, serialization, Aeron transport); none is unused.

The `Measured need:` line above records the count after the stale commented-out lines were removed (owner sign-off: Nathan Tippy, 2026-12-27).

## Policy: no Python

Python is forbidden in this repository, always (owner decision, 2026-12-01). Use Bash, Rust, Julia (math), or TypeScript only when the owner approves one case. `scripts/check-no-python.sh` enforces the rule in `pre-publish.sh`. See also `AGENTS.md`.
