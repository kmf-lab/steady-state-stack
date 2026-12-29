# Getting Started with Steady State

> **Specification:** [docs/spec/README.md](spec/README.md) — normative requirements and learning path.

Welcome to **Steady State**, a high‑performance, telemetry‑first actor framework for building resilient concurrent systems in Rust.

This guide walks you through your first actor graph — from installation to seeing live telemetry.

---

## Prerequisites

- Rust **1.95+** (stable)
- Cargo
- (Optional) An Aeron media driver if you plan to use distributed features.

---

## Installation

Add Steady State to your `Cargo.toml`:

```toml
[dependencies]
steady_state = "0.4.1"
```

The default build uses **OS threads** (SOLO / TROUP) and `futures::executor::block_on` on those threads. No Tokio, nuclei, or async-std is required.

To use Tokio I/O types inside an actor (`tokio::net`, `tokio::time`), enable the optional feature. That puts a **current-thread Tokio reactor on your actor OS thread**; it does not put actors on a Tokio pool. Do not wrap the graph in `#[tokio::main]`.

```toml
[dependencies]
steady_state = { version = "0.4.1", features = ["tokio"] }
tokio = { version = "1", features = ["net", "time", "io-util"] }
```

---

## Your First Actor

Create a new binary project with `cargo new first_actor`, add the dependency above to its `Cargo.toml`, and put the four steps below, in order, into `src/main.rs`.

### Step 1: Define a message type

`Default` is required because `sim_runners!` in Step 3 can create sample messages during simulation tests.

```rust
use steady_state::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Greeting(pub String);
```

### Step 2: Write the actor’s internal behavior

```rust
async fn internal_behavior<C: SteadyActor>(
    mut actor: C,
    rx: SteadyRx<Greeting>,
    tx: SteadyTx<Greeting>,
) -> Result<(), Box<dyn Error>> {
    let mut rx = rx.acquire_guard().await;
    let mut tx = tx.acquire_guard().await;

    while actor.is_running(&mut || rx.is_closed_and_empty() && tx.mark_closed()) {
        let _clean = await_for_all!(actor.wait_avail(&mut rx, 1), actor.wait_vacant(&mut tx, 1));

        if let Some(msg) = actor.try_take(&mut rx) {
            // Process: uppercase the greeting
            let reply = Greeting(msg.0.to_uppercase());
            let _ = actor.try_send(&mut tx, reply);
        }
    }
    Ok(())
}
```

### Step 3: Create the `run` function (the dispatcher)

```rust
pub async fn run(
    context: SteadyActorShadow,
    rx: SteadyRx<Greeting>,
    tx: SteadyTx<Greeting>,
) -> Result<(), Box<dyn Error>> {
    let actor = context.into_spotlight([&rx], [&tx]);

    if actor.use_internal_behavior {
        internal_behavior(actor, rx, tx).await
    } else {
        actor.simulated_behavior(sim_runners!(rx, tx)).await
    }
}
```

### Step 4: Wire it up in `main`

Use two channels: one carries messages into the actor and one carries its replies out.

```rust
fn main() -> Result<(), Box<dyn Error>> {
    init_logging(LogLevel::Info, None)?;

    let mut graph = GraphBuilder::for_production()
        .with_telemetry_metric_features(true) // enable the telemetry server
        .build(());

    let (input_tx, input_rx) = graph
        .channel_builder()
        .with_capacity(64)
        .build_channel::<Greeting>();
    let (output_tx, output_rx) = graph
        .channel_builder()
        .with_capacity(64)
        .build_channel::<Greeting>();

    graph.actor_builder().with_name("greeter").build(
        move |context| run(context, input_rx.clone(), output_tx.clone()),
        ScheduleAs::SoloAct,
    );

    graph.start();

    // Send a test message and close the input channel
    input_tx.testing_send_all(vec![Greeting("hello".into())], true);

    // Keep the graph running so you can open the telemetry dashboard
    std::thread::sleep(Duration::from_secs(30));

    graph.request_shutdown();
    graph.block_until_stopped(Duration::from_secs(5))?;

    println!("{:?}", output_rx.testing_take_all());
    Ok(())
}
```

---

## Running & Telemetry

1. **Build and run**:

```bash
cargo run
```

2. **Open the telemetry dashboard** (if `telemetry_metric_features` is enabled):

   The server logs a URL like `http://127.0.0.1:9900`. Open it in a browser while the graph is running to see live actor graphs, channel fill levels, and performance metrics.

3. **Check the result**: after 30 seconds the graph shuts down and the program prints `[Greeting("HELLO")]`.

---

## Next Steps

- Read the **[Actor Lifecycle Guide](actor_lifecycle.md)** (spec: [02-actor](spec/02-actor.md), [05-graph](spec/05-graph-and-shutdown.md)).
- Explore **[Channel Configuration](channels.md)** (spec: [03-channel](spec/03-channel.md), [04-bundle](spec/04-bundle-and-index.md)).
- Learn how to **[Test](testing.md)** your actors (spec: [06-testing](spec/06-testing-and-simulation.md)).
- Map actors onto this machine’s CPU budget with **[dynamic troupe packing](../lesson-on-dynamic-troupes.md)** (spec: [13-troupe-packing](spec/13-troupe-packing.md)) — startup schedule, not a work-stealing pool.

---

## Common Pitfalls

- **Forgot to acquire channel guards** – Always call `.acquire_guard().await` at the beginning of `internal_behavior`.
- **Used `run()` in unit tests** – Call `internal_behavior` directly instead (the `run` function enters simulated mode in test builds).
- **Missing `mark_closed()`** – Always include `tx.mark_closed()` in your veto closure; otherwise the downstream actor may hang.
- **Wrapped the graph in `#[tokio::main]`** – Steady owns OS threads. Enabling `features = ["tokio"]` only installs a current-thread reactor on those threads.

---

## Need Help?

- Read the full [TLDR](../steady_state_tldr.md) – the essential architecture document.
- Join the community: [GitHub Discussions](https://github.com/kmf-lab/steady-state-stack/discussions)
- Sponsor the project: [GitHub Sponsors](https://github.com/sponsors/kmf-lab)
