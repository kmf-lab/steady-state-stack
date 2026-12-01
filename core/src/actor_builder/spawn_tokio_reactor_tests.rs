//! Tests for `core/src/actor_builder/spawn.rs` (module `tokio_reactor_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `tokio_reactor_tests`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::*;
// ss[related philosophy.structural-hierarchy]
use crate::SteadyRunner;
// ss[related actor.regeneration-survives]
use proptest::prelude::*;
// ss[related philosophy.structural-hierarchy]
use std::rc::Rc;
// ss[related philosophy.structural-hierarchy]
use std::thread::sleep;
// ss[related actor.regeneration-survives]
use std::time::Duration;

#[test]
// ss[verify platform.executor-features]
fn tokio_net_loopback_on_current_thread_reactor() {
    crate::core_exec::block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");
        crate::core_exec::spawn_detached(async move {
            let _ = tokio::net::TcpStream::connect(addr).await;
        });
        let _accepted = listener.accept().await.expect("accept");
    });
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 4,
        .. ProptestConfig::default()
    })]

    #[test]
    // ss[verify platform.executor-features]
    // ss[verify verify.process.proptest]
    fn proptest_tokio_solo_nonsend_sleep(timeout_ms in 400u64..1_500) {
        SteadyRunner::test_build()
            .run((), move |mut graph| {
                graph.actor_builder().with_name("TOKIO_SOLO").build(
                    |ctx| async move {
                        let local = Rc::new(7u8);
                        tokio::time::sleep(Duration::from_millis(5)).await;
                        let _ = *local;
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
            .expect("tokio solo");
    }

    #[test]
    // ss[verify platform.executor-features]
    // ss[verify graph.troupes]
    // ss[verify verify.process.proptest]
    fn proptest_tokio_troupe_nonsend_sleep(timeout_ms in 400u64..1_500) {
        SteadyRunner::test_build()
            .run((), move |mut graph| {
                let mut troupe = graph.actor_troupe().with_name("TokioTroupe");
                graph.actor_builder().with_name("TOKIO_TROUPE").build(
                    |ctx| async move {
                        let local = Rc::new(3u8);
                        tokio::time::sleep(Duration::from_millis(5)).await;
                        let _ = *local;
                        let mut actor = ctx.into_spotlight([], []);
                        while actor.is_running(|| true) {
                            actor.wait_periodic(Duration::from_millis(5)).await;
                        }
                        Ok(())
                    },
                    ScheduleAs::MemberOf(&mut troupe),
                );
                drop(troupe);
                assert!(graph.start_with_timeout(Duration::from_secs(10)));
                sleep(Duration::from_millis(80));
                graph.request_shutdown();
                graph.block_until_stopped(Duration::from_millis(timeout_ms))
            })
            .expect("tokio troupe");
    }

    #[test]
    // ss[verify platform.executor-features]
    // ss[verify actor.regeneration-survives]
    // ss[verify verify.process.proptest]
    fn proptest_tokio_solo_panic_restarts(timeout_ms in 800u64..2_500) {
        // ss[related philosophy.structural-hierarchy]
        use std::sync::atomic::{AtomicU32, Ordering};
        // ss[related philosophy.structural-hierarchy]
        use std::sync::Arc;
        // ss[related actor.regeneration-survives]
        use std::time::Instant;

        let gens = Arc::new(AtomicU32::new(0));
        let gens_actor = gens.clone();
        let gens_check = gens.clone();
        SteadyRunner::test_build()
            .run((), move |mut graph| {
                graph.actor_builder().with_name("TOKIO_PANIC").build(
                    move |ctx| {
                        let gens_actor = gens_actor.clone();
                        async move {
                            gens_actor.store(ctx.regeneration, Ordering::SeqCst);
                            if ctx.regeneration == 0 {
                                panic!("tokio first-generation panic");
                            }
                            tokio::time::sleep(Duration::from_millis(1)).await;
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
            .expect("tokio panic restart");
        prop_assert!(gens_check.load(Ordering::SeqCst) >= 1);
    }

    #[test]
    // ss[verify platform.executor-features]
    // ss[verify verify.process.proptest]
    fn proptest_tokio_mixed_graph_shuts_down(timeout_ms in 400u64..1_500) {
        SteadyRunner::test_build()
            .run((), move |mut graph| {
                graph.actor_builder().with_name("PLAIN").build(
                    |ctx| async move {
                        let mut actor = ctx.into_spotlight([], []);
                        while actor.is_running(|| true) {
                            actor.wait_periodic(Duration::from_millis(5)).await;
                        }
                        Ok(())
                    },
                    ScheduleAs::SoloAct,
                );
                graph.actor_builder().with_name("TOKIO_MIX").build(
                    |ctx| async move {
                        tokio::time::sleep(Duration::from_millis(5)).await;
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
            .expect("mixed tokio graph");
    }
}
