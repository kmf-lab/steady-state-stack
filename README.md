# Steady State

[![Vote on roadmap](https://img.shields.io/badge/Vote_on_roadmap-kmf--lab-blue)](https://my.kmf-lab.com/leaderboard/kmf-lab/steady-state-stack)
[![Leaderboard](https://my.kmf-lab.com/leaderboard/static/badge/leaderboard/kmf-lab/steady-state-stack.svg)](https://my.kmf-lab.com/leaderboard/kmf-lab/steady-state-stack)
[![Dashboard](https://my.kmf-lab.com/leaderboard/static/badge/dashboard/kmf-lab.svg)](https://my.kmf-lab.com/leaderboard/dashboard)
[![Honor board](https://my.kmf-lab.com/leaderboard/static/badge/honor/kmf-lab.svg)](https://my.kmf-lab.com/leaderboard/honor/kmf-lab)

Deterministic, bounded-memory, observable actor framework for long-running, low-latency Rust services — built for robotics, edge/embedded Linux, telemetry pipelines, industrial automation, and SLA-bound backend systems.

**[Watch the intro](https://twitter.com/NathanTippy/status/1863433128674812398)**

![Real-time telemetry](core/simple-example.gif)

*Built-in live telemetry at `http://127.0.0.1:9900` — watch actor load, channel fill levels, and backpressure in real time.*

## Try it in 2 minutes

Run the `simple_widgets` example for 30 seconds and open **<http://127.0.0.1:9900>** (plus `/metrics` for Prometheus and `/graph.dot` for Graphviz DOT):

```bash
cargo run -p steady_state --example simple_widgets -- --duration 30
```

Or add it to your project:

```bash
cargo add steady_state
```

```toml
[dependencies]
steady_state = "0.4.1"
```

Default features include built-in telemetry and Prometheus metrics. See [getting started](docs/getting_started.md) for the optional `tokio` current-thread reactor.

## Why Steady State?

Most Rust actor crates wrap Tokio tasks and unbounded/dynamic `mpsc` mailboxes. Steady State takes a **factory-floor** approach designed for predictable tail latency, bounded memory, and live operational visibility:

- **Fixed topology over bounded SPSC ring buffers** — channels are lazily allocated close to the thread that uses them, with structural backpressure (work waits instead of dropping) and zero-copy slice access.
- **Explicit OS thread placement without work-stealing jitter** — run actors on `SoloAct` threads, cooperative troupes, or startup-packed dynamic troupes so private actor state avoids `Send`/`Sync` friction and cache thrashing.
- **Peek-before-take** — inspect head messages without consuming them for poison-pill ("show-stopper") detection, batching, and clean retry without losing work.
- **Negotiated veto shutdown & in-place panic recovery** — `is_running(|| veto)` lets every actor drain in-flight work cleanly before exit, while `SteadyState<S>` preserves state across automatic actor restarts.
- **Built-in, zero-alloc live telemetry** — every actor and edge automatically feeds the live SVG dashboard (`:9900`), `/graph.dot`, and Prometheus `/metrics` using fixed stack-array collectors.
- **Local-to-distributed jump via Aeron + DOT codegen** — extend the same ring-buffer actor model across processes and hosts over Aeron IPC/UDP, and scaffold whole actor graphs from Graphviz DOT with `cargo-steady-state`.

## This repository

Cargo workspace with:

| Path | What it is |
|------|------------|
| [`core/`](core/) | The [`steady_state`](https://crates.io/crates/steady_state) library (published to crates.io) |
| [`cargo-steady-state/`](cargo-steady-state/) | CLI / DOT-to-Rust codegen helper |
| [`vendor/aeron/`](vendor/aeron/) | Patched Aeron client fork (reference copy; not a dependency of steady_state, which uses mainline `aeron` 0.2.0) |
| [`docs/spec/`](docs/spec/README.md) | Normative requirements (Tracey / `ss[...]` traceability) |

## Learn by building

Work through the lessons in order — each builds on the last:

| Lesson | Repo | Focus |
|--------|------|-------|
| 1. Minimum | [steady-state-minimum](https://github.com/kmf-lab/steady-state-minimum) | Single actor, timing, shutdown |
| 2. Standard | [steady-state-standard](https://github.com/kmf-lab/steady-state-standard) | Multi-actor pipeline, batching, telemetry |
| 3. Robust | [steady-state-robust](https://github.com/kmf-lab/steady-state-robust) | Restarts, persistent state, peek-before-commit |
| 4. Performant | [steady-state-performant](https://github.com/kmf-lab/steady-state-performant) | Large channels, double-buffering, zero-copy |
| 5. Distributed | [steady-state-distributed](https://github.com/kmf-lab/steady-state-distributed) | Publisher/subscriber pods over Aeron |

In-tree distributed example: [`core/examples/steady-state-distributed`](core/examples/steady-state-distributed).

## Docs map

| Start here | Link |
|------------|------|
| Install & first actor | [docs/getting_started.md](docs/getting_started.md) |
| Architecture TLDR | [steady_state_tldr.md](steady_state_tldr.md) |
| Architecture decision records | [docs/arch](docs/arch) · [failure-model.md](docs/arch/failure-model.md) |
| Spec index | [docs/spec/README.md](docs/spec/README.md) |
| Testing actors | [lesson-on-testing.md](lesson-on-testing.md) · [lesson-on-actor-testing.md](lesson-on-actor-testing.md) |
| Bundles & index waits | [lesson-on-bundles.md](lesson-on-bundles.md) |
| Verification (proptest, fuzz, mutants) | [lesson_on_proptest.md](lesson_on_proptest.md) · [lesson-on-fuzz-testing.md](lesson-on-fuzz-testing.md) · [lesson-on-mutations-testing.md](lesson-on-mutations-testing.md) |

API docs: [docs.rs/steady_state](https://docs.rs/steady_state/0.4.1/steady_state/) · Crate: [crates.io/crates/steady_state](https://crates.io/crates/steady_state)

## Roadmap and Voting

Have an idea or found a bug? [File a GitHub issue](https://github.com/kmf-lab/steady-state-stack/issues/new). The [roadmap leaderboard](https://my.kmf-lab.com/leaderboard/kmf-lab/steady-state-stack) ranks open issues. Anyone can view it for free, and voting requires a [$1+/month GitHub sponsorship of kmf-lab](https://github.com/sponsors/kmf-lab). Supporters are recognized on the [honor roll](https://my.kmf-lab.com/leaderboard/honor/kmf-lab).

## Contribute

- [GitHub Discussions](https://github.com/kmf-lab/steady-state-stack/discussions)
- Issues and PRs welcome on this repo
- [Sponsor on GitHub](https://github.com/sponsors/kmf-lab)

[**Sponsor Steady State**](https://github.com/sponsors/kmf-lab) · [**Start with minimum**](https://github.com/kmf-lab/steady-state-minimum)
