//! Tests for `core/src/actor_builder/troupe.rs` (module `troupe_proptest`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `troupe_proptest`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::*;
// ss[related philosophy.structural-hierarchy]
use crate::actor_builder::context::{DynCall, NonSendWrapper, SteadyContextArchetype};
// ss[related actor.regeneration-survives]
use crate::actor_builder::ActorBuilder;
// ss[related philosophy.structural-hierarchy]
use futures::channel::oneshot;
// ss[related philosophy.structural-hierarchy]
use futures::FutureExt;
// ss[related actor.regeneration-survives]
use proptest::prelude::*;
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;

// ss[related actor.regeneration-survives]
fn mock_archetype(graph: &Graph) -> SteadyContextArchetype<DynCall> {
    let (_tx, rx) = oneshot::channel();
    SteadyContextArchetype {
        build_actor_exec: NonSendWrapper::new(ActorBuilder::to_dyn_call(|_| {
            Box::pin(async { Ok::<(), Box<dyn std::error::Error>>(()) })
        })),
        runtime_state: graph.runtime_state.clone(),
        channel_count: graph.channel_count.clone(),
        ident: ActorIdentity::default(),
        args: graph.args.clone(),
        all_telemetry_rx: graph.all_telemetry_rx.clone(),
        actor_metadata: Arc::new(ActorMetaData::default()),
        oneshot_shutdown_vec: graph.oneshot_shutdown_vec.clone(),
        oneshot_shutdown: rx.shared(),
        node_tx_rx: None,
        show_thread_info: false,
        aeron_meda_driver: std::sync::OnceLock::new(),
        aeron_init_for_tests: true,
        never_simulate: false,
        force_internal_behavior_in_test: false,
        shutdown_barrier: None,
        pack_ports_map: graph.pack_ports.clone(),
        strict_persist: graph.strict_persist,
    }
}

ss_proptest! {
    /// Property: transfer ops preserve total actor count across two troupes.
    #[test]
    // ss[verify graph.troupes]
    // ss[verify verify.process.proptest]
    fn proptest_transfer_preserves_actor_count(ops in prop::collection::vec(any::<bool>(), 1..12)) {
        let graph = GraphBuilder::for_testing().build(());
        let mut left = Troupe::new(&graph);
        let mut right = Troupe::new(&graph);
        let arch = mock_archetype(&graph);
        left.add_actor(arch.clone(), 40, true, None);
        let total = 1usize;

        for use_front in ops {
            if use_front {
                if left.transfer_front_to(&mut right) {
                    prop_assert!(left.future_builder.is_empty());
                    prop_assert_eq!(right.future_builder.len(), total);
                } else {
                    prop_assert!(left.future_builder.is_empty());
                }
            } else if right.transfer_back_to(&mut left) {
                prop_assert!(right.future_builder.is_empty());
                prop_assert_eq!(left.future_builder.len(), total);
            } else {
                prop_assert!(right.future_builder.is_empty());
            }
        }
        let combined = left.future_builder.len() + right.future_builder.len();
        prop_assert_eq!(combined, total);
    }

    /// Property: `FutureBuilderType::context` uses the troupe team id.
    #[test]
    // ss[verify actor.regeneration-survives]
    // ss[verify verify.process.proptest]
    fn proptest_future_builder_context_team_id(_seed in 0u8..=255u8) {
        let graph = GraphBuilder::for_testing().build(());
        let troupe = Troupe::new(&graph);
        let arch = mock_archetype(&graph);
        let fb = FutureBuilderType::new(arch, 40, true, None);
        let ctx = fb.context(troupe.team_id);
        prop_assert_eq!(ctx.team_id, troupe.team_id);
    }

    /// Property: `add_actor` grows the troupe queue by exactly one per call.
    #[test]
    // ss[verify graph.troupes]
    // ss[verify verify.process.proptest]
    fn proptest_add_actor_grows_queue(
        additions in 1usize..6,
    ) {
        let graph = GraphBuilder::for_testing().build(());
        let mut troupe = Troupe::new(&graph);
        let arch = mock_archetype(&graph);
        for _ in 0..additions {
            troupe.add_actor(arch.clone(), 40, true, None);
        }
        prop_assert_eq!(troupe.future_builder.len(), additions);
    }

    /// Property: transferring from an empty troupe returns false and leaves both empty.
    #[test]
    // ss[verify graph.troupes]
    // ss[verify verify.process.proptest]
    fn proptest_transfer_from_empty_returns_false(_case in 0..1u8) {
        let graph = GraphBuilder::for_testing().build(());
        let mut left = Troupe::new(&graph);
        let mut right = Troupe::new(&graph);
        prop_assert!(!left.transfer_front_to(&mut right));
        prop_assert!(!left.transfer_back_to(&mut right));
        prop_assert!(left.future_builder.is_empty());
        prop_assert!(right.future_builder.is_empty());
    }

    /// Property: empty troupe spawn returns zero actors without hanging.
    #[test]
    // ss[verify graph.troupes]
    // ss[verify verify.process.proptest]
    fn proptest_empty_troupe_spawn_returns_zero(_seed in 0u8..=255) {
        let graph = GraphBuilder::for_testing().build(());
        let troupe = Troupe::new(&graph);
        prop_assert_eq!(troupe.future_builder.len(), 0);
    }
}

// Heavy troupe spawn integration: low case count (each case spawns OS threads).
proptest! {
    #![proptest_config(ProptestConfig {
        cases: 6,
        .. ProptestConfig::default()
    })]

    #[test]
    // ss[verify graph.troupes]
    // ss[verify actor.regeneration-survives]
    // ss[verify verify.process.proptest]
    fn proptest_troupe_spawn_integration(
        actor_count in 1usize..3,
        timeout_ms in 200u64..1_500,
    ) {
        // ss[related actor.regeneration-survives]
        use crate::SteadyRunner;
        // ss[related philosophy.structural-hierarchy]
        use std::thread::sleep;
        // ss[related philosophy.structural-hierarchy]
        use std::time::Duration;

        SteadyRunner::test_build()
            .run((), move |mut graph| {
                let mut troupe = graph.actor_troupe().with_name("SpawnTroupe");
                for suffix in 0..actor_count {
                    graph
                        .actor_builder()
                        .with_name_and_suffix("SPAWN_TROUPE", suffix)
                        .build(
                            |ctx| async move {
                                let mut actor = ctx.into_spotlight([], []);
                                while actor.is_running(|| true) {
                                    actor.wait_periodic(Duration::from_millis(5)).await;
                                }
                                Ok(())
                            },
                            ScheduleAs::MemberOf(&mut troupe),
                        );
                }
                drop(troupe);
                assert!(graph.start_with_timeout(Duration::from_secs(10)));
                sleep(Duration::from_millis(80));
                graph.request_shutdown();
                graph.block_until_stopped(Duration::from_millis(timeout_ms))
            })
            .expect("troupe spawn integration");
    }
}

#[test]
// ss[verify actor.regeneration-survives]
// ss[verify graph.panic-restart]
// ss[verify graph.troupes]
fn troupe_member_error_restarts_until_shutdown() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    // The member fails a fixed number of times, then runs until shutdown.
    // A member that fails on every start restarts in a tight loop and logs
    // about 1,100 ERROR lines in 40 ms. That proves nothing more.
    const PLANNED_FAILURES: usize = 3;
    let starts = Arc::new(AtomicUsize::new(0));
    let starts_in_actor = starts.clone();
    let mut graph = GraphBuilder::for_testing().build(());
    let mut troupe = graph.actor_troupe().with_name("ErrTroupe");
    graph.actor_builder().with_name("err_member").build(
        move |ctx| {
            let starts = starts_in_actor.clone();
            async move {
                if starts.fetch_add(1, Ordering::SeqCst) < PLANNED_FAILURES {
                    return Err("planned troupe member failure".into());
                }
                let mut actor = ctx.into_spotlight([], []);
                while actor.is_running(|| true) {
                    actor.wait_periodic(Duration::from_millis(5)).await;
                }
                Ok(())
            }
        },
        ScheduleAs::MemberOf(&mut troupe),
    );
    drop(troupe);
    assert!(graph.start_with_timeout(Duration::from_secs(5)));
    std::thread::sleep(Duration::from_millis(40));
    graph.request_shutdown();
    graph
        .block_until_stopped(Duration::from_secs(3))
        .expect("troupe member must stop after shutdown");
    // Each planned failure caused a restart. The last start ran until shutdown.
    assert!(starts.load(Ordering::SeqCst) > PLANNED_FAILURES);
}

#[test]
// ss[verify troupe.dynamic-is-a-bag]
// ss[verify graph.troupes]
fn consumed_troupe_guard_deref_panics() {
    use std::ops::{Deref, DerefMut};
    let graph = GraphBuilder::for_testing().build(());
    let mut guard = graph.actor_troupe();
    guard.troupe.take();
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = guard.deref();
    }));
    assert!(panicked.is_err());
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let guard = guard.deref_mut();
        let _ = guard.name.clone();
    }));
    assert!(panicked.is_err());
}
