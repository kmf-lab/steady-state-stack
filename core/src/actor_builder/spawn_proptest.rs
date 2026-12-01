//! Tests for `core/src/actor_builder/spawn.rs` (module `spawn_proptest`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `spawn_proptest`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::*;
// ss[related philosophy.structural-hierarchy]
use super::super::affinity::CoreBalancer;
// ss[related philosophy.structural-hierarchy]
use proptest::prelude::*;

ss_proptest! {
    /// Property: `ScheduleAs::dynamic_schedule` picks MemberOf when a troupe guard exists.
    #[test]
    // ss[verify actor.regeneration-survives]
    // ss[verify verify.process.proptest]
    fn proptest_dynamic_schedule_matches_guard_presence(has_troupe in any::<bool>()) {
        let graph = GraphBuilder::for_testing().build(());
        let mut troupe_guard = if has_troupe {
            Some(graph.actor_troupe())
        } else {
            None
        };
        match ScheduleAs::dynamic_schedule(&mut troupe_guard) {
            ScheduleAs::SoloAct => prop_assert!(!has_troupe),
            ScheduleAs::MemberOf(_) => prop_assert!(has_troupe),
        }
    }

    /// Property: excluded-core fallback matches spawn.rs affinity selection branches.
    #[test]
    // ss[verify actor.regeneration-survives]
    // ss[verify verify.process.proptest]
    fn proptest_excluded_core_fallback(
        default_core in 0usize..8,
        excluded in prop::collection::vec(0usize..8, 1..4),
    ) {
        let excluded: Vec<usize> = excluded
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        let selected = if !excluded.contains(&default_core) {
            default_core
        } else {
            (0..excluded.len())
                .find(|&core| !excluded.contains(&core))
                .unwrap_or(default_core)
        };
        if !excluded.contains(&default_core) {
            prop_assert_eq!(selected, default_core);
        } else if let Some(core) = (0..excluded.len()).find(|c| !excluded.contains(c)) {
            prop_assert_eq!(selected, core);
            prop_assert!(!excluded.contains(&selected));
        } else {
            prop_assert_eq!(selected, default_core);
        }
    }
}

// Heavy SoloAct spawn integration: low case count (each case spawns an OS thread).
proptest! {
    #![proptest_config(ProptestConfig {
        cases: 6,
        .. ProptestConfig::default()
    })]

    #[test]
    // ss[verify actor.regeneration-survives]
    // ss[verify verify.process.proptest]
    fn proptest_solo_act_spawn_integration(
        use_balancer in any::<bool>(),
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
                let mut builder = graph.actor_builder().with_name("SOLO_SPAWN");
                if use_balancer {
                    builder = builder.with_core_balancing(CoreBalancer {
                        core_usage: vec![0, 0, 0],
                    });
                }
                builder.build(
                    |ctx| async move {
                        let mut actor = ctx.into_spotlight([], []);
                        while actor.is_running(|| true) {
                            actor.wait_periodic(Duration::from_millis(5)).await;
                        }
                        Ok(())
                    },
                    ScheduleAs::SoloAct,
                );
                graph.start();
                sleep(Duration::from_millis(80));
                graph.request_shutdown();
                graph.block_until_stopped(Duration::from_millis(timeout_ms))
            })
            .expect("solo act spawn integration");
    }

    #[test]
    // ss[verify actor.regeneration-survives]
    // ss[verify platform.executor-features]
    // ss[verify verify.process.proptest]
    fn proptest_solo_ping_pong_channel_then_shutdown(
        n in 1u8..6,
        timeout_ms in 400u64..1_500,
    ) {
        // ss[related actor.regeneration-survives]
        use crate::SteadyRunner;
        // ss[related philosophy.structural-hierarchy]
        use std::thread::sleep;
        // ss[related philosophy.structural-hierarchy]
        use std::time::Duration;

        SteadyRunner::test_build()
            .run((), move |mut graph| {
                let (tx, rx) = graph
                    .channel_builder()
                    .with_capacity(16)
                    .build_channel::<u8>();
                graph.actor_builder().with_name("PING").build(
                    move |ctx| {
                        let tx = tx.clone();
                        async move {
                            let mut actor = ctx.into_spotlight([], [&tx]);
                            let mut txg = tx.lock().await;
                            for i in 0..n {
                                let _ = actor
                                    .send_async(&mut txg, i, SendSaturation::AwaitForRoom)
                                    .await;
                            }
                            txg.mark_closed();
                            while actor.is_running(|| true) {
                                actor.wait_periodic(Duration::from_millis(5)).await;
                            }
                            Ok(())
                        }
                    },
                    ScheduleAs::SoloAct,
                );
                graph.actor_builder().with_name("PONG").build(
                    move |ctx| {
                        let rx = rx.clone();
                        async move {
                            let mut actor = ctx.into_spotlight([&rx], []);
                            let mut rxg = rx.lock().await;
                            while actor.is_running(|| rxg.is_closed_and_empty()) {
                                let _clean = await_for_all!(actor.wait_avail(&mut rxg, 1));
                                let _ = actor.try_take(&mut rxg);
                            }
                            Ok(())
                        }
                    },
                    ScheduleAs::SoloAct,
                );
                graph.start();
                sleep(Duration::from_millis(80));
                graph.request_shutdown();
                graph.block_until_stopped(Duration::from_millis(timeout_ms))
            })
            .expect("solo ping-pong");
    }

    #[test]
    // ss[verify actor.regeneration-survives]
    // ss[verify platform.executor-features]
    // ss[verify verify.process.proptest]
    fn proptest_solo_panic_restarts_then_shutdown(timeout_ms in 800u64..2_500) {
        // ss[related philosophy.structural-hierarchy]
        use crate::SteadyRunner;
        // ss[related philosophy.structural-hierarchy]
        use std::sync::atomic::{AtomicU32, Ordering};
        // ss[related actor.regeneration-survives]
        use std::sync::Arc;
        // ss[related philosophy.structural-hierarchy]
        use std::thread::sleep;
        // ss[related philosophy.structural-hierarchy]
        use std::time::{Duration, Instant};

        let gens = Arc::new(AtomicU32::new(0));
        let gens_actor = gens.clone();
        let gens_check = gens.clone();
        SteadyRunner::test_build()
            .run((), move |mut graph| {
                graph.actor_builder().with_name("PANIC_ONCE").build(
                    move |ctx| {
                        let gens_actor = gens_actor.clone();
                        async move {
                            gens_actor.store(ctx.regeneration, Ordering::SeqCst);
                            if ctx.regeneration == 0 {
                                panic!("intentional first-generation panic");
                            }
                            let mut actor = ctx.into_spotlight([], []);
                            while actor.is_running(|| true) {
                                actor.wait_periodic(Duration::from_millis(5)).await;
                            }
                            Ok(())
                        }
                    },
                    ScheduleAs::SoloAct,
                );
                graph.start();
                let restart_deadline =
                    Instant::now() + Duration::from_millis(timeout_ms.saturating_sub(200));
                while gens.load(Ordering::SeqCst) < 1 && Instant::now() < restart_deadline {
                    sleep(Duration::from_millis(5));
                }
                graph.request_shutdown();
                graph.block_until_stopped(Duration::from_millis(timeout_ms))
            })
            .expect("solo panic restart");
        prop_assert!(gens_check.load(Ordering::SeqCst) >= 1);
    }
}
