# steady_state

[![Vote on roadmap](https://img.shields.io/badge/Vote_on_roadmap-kmf--lab-blue)](https://my.kmf-lab.com/leaderboard/kmf-lab/steady-state-stack)
[![Leaderboard](https://my.kmf-lab.com/leaderboard/static/badge/leaderboard/kmf-lab/steady-state-stack.svg)](https://my.kmf-lab.com/leaderboard/kmf-lab/steady-state-stack)

Deterministic, bounded-memory, observable actor framework for long-running, low-latency Rust services on Linux — isolated actors, bounded SPSC ring buffers, Erlang-style supervisors, and built-in zero-alloc live telemetry.

![Real-time telemetry](https://raw.githubusercontent.com/kmf-lab/steady-state-stack/main/core/simple-example.gif)

*Built-in live telemetry at `http://127.0.0.1:9900` — actor load, channel fill levels, and backpressure out of the box.*

## Why steady_state?

Unlike Tokio/mpsc actor wrappers, `steady_state` models your service as a **fixed factory floor**:

- **Bounded SPSC ring buffers** — lazy channel allocation, structural backpressure (work waits instead of dropping), and zero-copy `peek_slice` / `poke_slice`.
- **Explicit OS thread placement** — `SoloAct`, cooperative troupes, and startup-packed dynamic troupes eliminate work-stealing jitter and `Send`/`Sync` state friction.
- **Peek-before-take** — inspect messages before consuming them for poison-pill detection and safe retry without losing work.
- **Negotiated veto shutdown & in-place panic recovery** — `is_running(|| veto)` drains in-flight work cleanly; `SteadyState<S>` survives automatic actor restarts.
- **Zero-alloc live observability** — built-in SVG topology dashboard (`:9900`), Graphviz `/graph.dot`, and Prometheus `/metrics`.
- **Distributed pods over Aeron** — extend the same ring-buffer actor model across processes and hosts via Aeron IPC/UDP.

## Add the dependency

```bash
cargo add steady_state
```

```toml
[dependencies]
steady_state = "0.4.1"
```

**Default features:** `telemetry_server_builtin`, `prometheus_metrics`, `core_display`, `core_affinity`.

Optional `tokio` puts a current-thread Tokio reactor on SOLO/TROUP OS threads (not a work-stealing pool). Full API: [docs.rs/steady_state](https://docs.rs/steady_state/0.4.1/steady_state/).

## Try it in 2 minutes

Clone the monorepo and run `simple_widgets`, then open **<http://127.0.0.1:9900>**:

```bash
git clone https://github.com/kmf-lab/steady-state-stack.git
cd steady-state-stack
cargo run -p steady_state --example simple_widgets -- --duration 30
```

More starting points:

1. Follow **[Getting started](https://github.com/kmf-lab/steady-state-stack/blob/main/docs/getting_started.md)** — install, first actor, telemetry.
2. Clone and run **[steady-state-minimum](https://github.com/kmf-lab/steady-state-minimum)** for a single-actor heartbeat.
3. Skim the **[architecture TLDR](https://github.com/kmf-lab/steady-state-stack/blob/main/steady_state_tldr.md)** for the mental model (pull-reactor actors, veto shutdown, lazy channels).

## Lesson path

Each lesson is a full runnable project. Work them in order:

| Step | Lesson | What you learn |
|------|--------|----------------|
| 1 | [steady-state-minimum](https://github.com/kmf-lab/steady-state-minimum) | One actor, isolated state, timed shutdown |
| 2 | [steady-state-standard](https://github.com/kmf-lab/steady-state-standard) | Generator → worker → logger, batching, metrics |
| 3 | [steady-state-robust](https://github.com/kmf-lab/steady-state-robust) | Auto-restart, persistent state, peek-before-commit |
| 4 | [steady-state-performant](https://github.com/kmf-lab/steady-state-performant) | Large channels, double-buffering, zero-copy slices |
| 5 | [steady-state-distributed](https://github.com/kmf-lab/steady-state-distributed) | Publisher/subscriber pods over Aeron |

In-tree distributed example: [core/examples/steady-state-distributed](https://github.com/kmf-lab/steady-state-stack/tree/main/core/examples/steady-state-distributed).

**Startup packing:** [core/examples/dynamic_troupe](https://github.com/kmf-lab/steady-state-stack/tree/main/core/examples/dynamic_troupe) maps a fixed graph onto this process’s CPU slots at `Graph::start` (not a pool). See [lesson-on-dynamic-troupes.md](https://github.com/kmf-lab/steady-state-stack/blob/main/lesson-on-dynamic-troupes.md).

## Observability

With telemetry enabled, open:

- Dashboard: `http://127.0.0.1:9900`
- Prometheus: `http://127.0.0.1:9900/metrics`
- Graph DOT: `http://127.0.0.1:9900/graph.dot`

## Specification and verification

Normative requirements live in the monorepo:

- **[docs/spec/README.md](https://github.com/kmf-lab/steady-state-stack/blob/main/docs/spec/README.md)** — learning path (actors, channels, bundles, shutdown, testing, distributed)
- Code and tests link requirements with Tracey `ss[impl …]` / `ss[verify …]` comments

Deep dives in the stack repo: [bundles](https://github.com/kmf-lab/steady-state-stack/blob/main/lesson-on-bundles.md), [testing](https://github.com/kmf-lab/steady-state-stack/blob/main/lesson-on-testing.md), [proptest](https://github.com/kmf-lab/steady-state-stack/blob/main/lesson_on_proptest.md).

## Roadmap and Voting

Have an idea or found a bug? [File a GitHub issue](https://github.com/kmf-lab/steady-state-stack/issues/new). The [roadmap leaderboard](https://my.kmf-lab.com/leaderboard/kmf-lab/steady-state-stack) ranks open issues. Anyone can view it for free, and voting requires a [$1+/month GitHub sponsorship of kmf-lab](https://github.com/sponsors/kmf-lab). Supporters are recognized on the [honor roll](https://my.kmf-lab.com/leaderboard/honor/kmf-lab).

## Community

[![Dashboard](https://my.kmf-lab.com/leaderboard/static/badge/dashboard/kmf-lab.svg)](https://my.kmf-lab.com/leaderboard/dashboard?account=kmf-lab)
[![Honor board](https://my.kmf-lab.com/leaderboard/static/badge/honor/kmf-lab.svg)](https://my.kmf-lab.com/leaderboard/honor/kmf-lab)

- Monorepo: [kmf-lab/steady-state-stack](https://github.com/kmf-lab/steady-state-stack)
- [Discussions](https://github.com/kmf-lab/steady-state-stack/discussions)
- [Sponsor](https://github.com/sponsors/kmf-lab)

MIT licensed.
