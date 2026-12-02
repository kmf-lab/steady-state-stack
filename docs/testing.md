# Testing Steady State Actors

> **Normative requirements:** [docs/spec/06-testing-and-simulation.md](spec/06-testing-and-simulation.md) · [Specification index](spec/README.md)

Steady State provides a comprehensive testing framework that lets you verify actor logic without starting the full graph, and integration tests that exercise the whole pipeline. This guide explains both approaches.

---

## Why Testing Matters

- **Unit tests** call `internal_behavior` directly, giving you full control over input and output channels.
- **Integration tests** use the `StageManager` to drive actors from the outside, validating end‑to‑end flows.
- Both approaches are **fast** and **deterministic** – no sleeping or polling for timeouts.

---

## Unit Testing Actors

### Rule: Never call `run()` in unit tests

When you use `GraphBuilder::for_testing()`, all actors are configured with `use_internal_behavior = false`. Calling `run()` enters `simulated_behavior`, which **hangs forever** because there is no `StageManager` driving it.

**Always call `internal_behavior` directly in your unit tests.**

### Example: Testing a simple greeter

```rust
use steady_state::*;

// The internal behavior we want to test
async fn greeter_behavior<C: SteadyActor>(
    mut actor: C,
    rx: SteadyRx<Greeting>,
    tx: SteadyTx<Greeting>,
) -> Result<(), Box<dyn Error>> {
    let mut rx = rx.lock().await;
    let mut tx = tx.lock().await;

    while actor.is_running(|| rx.is_closed_and_empty() && tx.mark_closed()) {
        let _clean = await_for_all!(
            actor.wait_avail(&mut rx, 1),
            actor.wait_vacant(&mut tx, 1)
        );

        if let Some(msg) = actor.try_take(&mut rx) {
            let reply = Greeting(msg.0.to_uppercase());
            let _ = actor.try_send(&mut tx, reply);
        }
    }
    Ok(())
}

#[test]
fn test_greeter() -> Result<(), Box<dyn Error>> {
    let mut graph = GraphBuilder::for_testing().build(());
    let (tx_in, rx_in) = graph.channel_builder()
        .with_capacity(10)
        .build_channel::<Greeting>();
    let (tx_out, rx_out) = graph.channel_builder()
        .with_capacity(10)
        .build_channel::<Greeting>();

    // Register the actor with internal_behavior directly
    graph.actor_builder()
        .with_name("greeter")
        .build(move |context| greeter_behavior(context, rx_in.clone(), tx_out.clone()),
               SoloAct);

    graph.start();

    // Inject test data
    tx_in.testing_send_all(vec![Greeting("hello".into())], true);

    // Wait for shutdown
    graph.request_shutdown();
    graph.block_until_stopped(Duration::from_secs(5))?;

    // Verify output
    assert_steady_rx_eq_count!(&rx_out, 1);
    assert_steady_rx_eq_take!(&rx_out, vec![Greeting("HELLO".into())]);

    Ok(())
}
```

### Key Methods for Unit Tests

| Method | Purpose |
|--------|---------|
| `testing_send_all(data, close)` | Sends all items and optionally closes the channel. |
| `testing_take_all()` | Takes all available items from a channel. |
| `testing_close()` | Closes the channel without sending anything. |
| `assert_steady_rx_eq_count!(rx, expected)` | Asserts available item count. |
| `assert_steady_rx_eq_take!(rx, expected_vec)` | Asserts the exact sequence of values. |

---

## Integration Testing with StageManager

The `StageManager` lets you send side‑channel commands to an actor while the graph is running. This is useful for testing distributed or complex workflows.

### How Side Channels Work

When you call `GraphBuilder::for_testing()` with a `StageManager`:

1. A **backplane** is created – a set of side channels (one per actor).
2. Each actor’s `run()` function detects `use_internal_behavior == false` and enters **simulated behavior**, which **services the side channel** each simulation cycle (so `StageManager` commands are not left unanswered).
3. The `StageManager` can **send commands** to an actor via its side channel, and the actor responds automatically (echoing, waiting, etc.).

**`SimRx` / `SimTx` stepping** pulls or pushes staged channel traffic. A **middle** actor that only simulates cannot reliably **forward** data from upstream to downstream. For pipeline processors in tests, either set `never_simulate(true)` on that actor, or add its **base name** to the graph allowlist with [`GraphBuilder::with_test_pipeline_internal_behavior_names`]. [`SteadyRunner::test_build`] prepopulates that set with **`WORKER`** (lessons use that name for the pipeline node). Disable that default with [`SteadyRunner::without_default_test_pipeline_worker`]; add more base names with [`SteadyRunner::with_test_pipeline_internal_behavior_names`].

When an actor has a registered side channel, simulation runs **only** the stage pass on each runner (plain `step()` auto‑traffic is disabled) so default `SimTx` / `SimRx` behavior cannot race stage commands.

### Simulated producers and clean shutdown

When a **simulated** actor (StageManager / `GraphBuilder::for_testing()`) exits `simulated_behavior` **normally**—after the graph requests shutdown and its `is_running` loop ends—the framework **marks all of that actor’s simulated transmitters closed** (`SimTx`, `SimTxBundle`, `SimStreamTx`). That matches “this producer is finished” in lesson-style pipelines so downstream actors that veto until `rx.is_closed_and_empty()` can shut down **without** manual `mark_closed()` on upstream lazy transmitters.

This hook runs only on the success path (after the simulation loop); an early `Err` from `step` / `stage_step` does not run it. Bundle simulated producers close **every** `SimTx` lane in the bundle the same way.

### Debugging unclean shutdown

If `block_until_stopped` reports an unclean shutdown, a **veto** is usually the cause: some actor’s `is_running` closure still returns false for “safe to stop”. Set `RUST_LOG=steady_state=debug` (or `RUST_LOG=debug`) so veto diagnostics from the graph can identify which condition blocked shutdown.

### Example: Testing a consumer with a StageManager

```rust
use steady_state::*;

#[test]
fn test_consumer_with_stage() -> Result<(), Box<dyn Error>> {
    let mut graph = GraphBuilder::for_testing().build(());
    let (tx, rx) = graph.channel_builder()
        .with_capacity(10)
        .build_channel::<Widget>();

    graph.actor_builder()
        .with_name("consumer")
        .build(move |context| consumer_behavior(context, rx.clone()), SoloAct);

    graph.start();

    let stage = graph.stage_manager();

    // Send a message via the backplane to be echoed to the output
    stage.actor_perform("consumer", StageDirection::Echo(Widget { id: 1 }))?;

    // Wait for a specific message to appear in the output
    stage.actor_perform("consumer", StageWaitFor::Message(Widget { id: 2 }, Duration::from_secs(2)))?;

    stage.final_bow(); // release the lock
    graph.block_until_stopped(Duration::from_secs(5))?;

    Ok(())
}
```

### StageManager API

| Method | Description |
|--------|-------------|
| `actor_perform(name, action)` | Send a `StageDirection` or `StageWaitFor` to an actor. |
| `actor_perform_with_suffix(name, suffix, action)` | Same but target a specific suffix instance. |
| `final_bow()` | Release the side‑channel lock (required after using the stage). |

### Supported Stage Actions

- **`StageDirection::Echo(value)`** – Send a message and expect it to be echoed back.
- **`StageDirection::EchoAt(index, value)`** – Echo to a specific bundle lane.
- **`StageWaitFor::Message(value, timeout)`** – Wait until the actor produces a matching message.
- **`StageWaitFor::MessageAt(index, value, timeout)`** – Wait on a specific lane of a bundle.

---

## Testing State Persistence

When using `SteadyState` to hold actor state across restarts, you can inspect the final state after the graph stops:

```rust
let state = my_state.try_lock_sync().expect("state should be available");
assert_eq!(state.counter, expected_value);
```

---

## Testing Common Patterns

### Testing Shutdown Voting

```rust
#[test]
fn test_actor_vetoes_shutdown() -> Result<(), Box<dyn Error>> {
    let mut graph = GraphBuilder::for_testing().build(());
    graph.actor_builder()
        .with_name("vetoer")
        .build(|mut actor| {
            Box::pin(async move {
                // Veto shutdown by returning false
                while actor.is_running(|| false) {
                    actor.wait(Duration::from_millis(10)).await;
                }
                Ok(())
            })
        }, SoloAct);

    graph.start();
    graph.request_shutdown();

    let result = graph.block_until_stopped(Duration::from_millis(100));
    assert!(result.is_err()); // unclean shutdown because of veto
    Ok(())
}
```

### Testing Backpressure

Create a channel with capacity `1`, fill it, then try to send again. The actor should block until space is freed:

```rust
#[test]
fn test_backpressure() -> Result<(), Box<dyn Error>> {
    let mut graph = GraphBuilder::for_testing().build(());
    let (tx, rx) = graph.channel_builder()
        .with_capacity(1)
        .build_channel::<u8>();

    graph.actor_builder()
        .with_name("producer")
        .build(|mut actor| {
            Box::pin(async move {
                let mut tx = tx.lock().await;
                let mut rx = rx.lock().await;
                // First send succeeds
                let _ = actor.send_async(&mut tx, 1, SendSaturation::AwaitForRoom).await;
                // Second send blocks; we must consume it to return
                if let Some(_) = actor.take_async(&mut rx).await {
                    // Room became available, now send second
                    let _ = actor.send_async(&mut tx, 2, SendSaturation::AwaitForRoom).await;
                }
                actor.request_shutdown().await;
                Ok(())
            })
        }, SoloAct);

    graph.start();
    graph.block_until_stopped(Duration::from_secs(5))?;
    assert_steady_rx_eq_take!(&rx, vec![1, 2]);
    Ok(())
}
```

---

## Common Pitfalls

| Issue | Cause | Fix |
|-------|-------|-----|
| Test hangs | Calling `run()` instead of `internal_behavior` | Always call `internal_behavior` in unit tests. |
| `actor_perform` hangs | Side channel never serviced | Use a test graph; keep `simulated_behavior` running; for pipeline **middle** actors use real `internal_behavior` (`never_simulate`, allowlist, or `SteadyRunner` `WORKER` default). |
| Test times out | Veto: downstream not closed or work left | Ensure real consumers drain inputs; simulated **producers** auto-close their `Tx` on simulated stop—avoid extra upstream `mark_closed` unless you intentionally keep a channel open. |
| Data appears incomplete | Channels not flushed before shutdown | Wait for `block_until_stopped` before reading output. |
| State not initialized | `SteadyState` lock not called | Use `state.lock(|| MyState::default()).await` before use. |

---

## Maintainer: downstream lesson checks

Merges that only run `cargo test` in **this** workspace can still break external lessons (for example the **standard** lesson’s full-graph `graph_test`). After changing `steady_state`, run that lesson’s tests with a **path** dependency pointing at this repo’s `core` crate (or publish a pre-release and bump the lesson). No submodule is required if you clone the lesson beside this tree and edit its `Cargo.toml` temporarily.

---

## Property-based testing (proptest)

Steady State uses [proptest](https://docs.rs/proptest) as the primary verification layer for Tier-0 invariants. Shared strategies and case counts live in `core/src/proptest_support/`.

### Conventions

- **Tag every property** with `// ss[verify verify.process.proptest]` plus a domain tag (`channel.*`, `actor.*`, `graph.*`, etc.).
- **Co-locate** `proptest!` blocks in `#[cfg(test)]` next to the code under test (same module or `tests/` sibling).
- **Case counts:** **2048** for all properties via `ss_proptest!` / `proptest_support::default_config()` (`SS_PROPCASES`). A property whose input space is much smaller than 2048, and whose success path logs at WARN (for example unclean shutdown or an injected simulation error), MAY use `ProptestConfig::with_cases(64)`.
- **On failure:** commit the shrunk input to `core/proptest-regressions/<module>.txt`.
- **Deletion rule:** remove a narrow `#[test]` when a property fully subsumes it. Keep at most one `#[test]` per module only when proptest cannot express the scenario (document why in a one-line comment).

### Harness pattern

Use `GraphBuilder::for_testing()` and call `internal_behavior` directly — **never `run()`** in unit or property tests. See `lesson_on_proptest.md` for full-graph shutdown properties.

---

## Next Steps

- Read the **[Telemetry Guide](telemetry.md)** (see also [spec/09-telemetry](spec/09-telemetry-and-observability.md)).
- Explore the **[Distributed Systems Guide](distributed.md)** (see [spec/08-distributed](spec/08-streams-and-distributed.md)).
- Check the **[Migration Guide](migration_guide.md)** when upgrading between versions.
- Review the **[Steady State specification](spec/README.md)** for traceable requirements and Tracey annotations.

---

**Reference**: [steady_state_tldr.md](../steady_state_tldr.md) (architecture summary) · [spec/README.md](spec/README.md) (full requirement catalog).
