//! This module tests the capture of panics in actors within a graph in the SteadyState project.
//!
//! The test creates a minimal graph setup to verify that panics are correctly captured and handled,
//! ensuring that the graph can restart actors as intended.
//!
//! llvm-cov: exclude this module from coverage targets — `test_panic_graph` is `#[ignore]` and
//! exercises production restart behavior only when run manually.
//!
//! To run manually: `cargo test test_panic_graph -- --ignored`

// The only test is #[ignore], so Gate B (`cargo llvm-cov` / nextest) never executes it
// and this file stays at 0%. `// coverage:off` is not a marker cargo-llvm-cov 0.9 honors,
// and `#[coverage(off)]` is still experimental on stable (E0658), so the lines stay in the report.
// Run manually: `cargo test test_panic_graph -- --ignored`
#[cfg(test)]
// ss[related testing.never-run-in-unit]
mod simple_graph_test {
    // ss[related philosophy.structural-hierarchy]
    use std::sync::Arc;
    // ss[related philosophy.structural-hierarchy]
    use std::sync::atomic::{AtomicUsize, Ordering};
    // ss[related testing.never-run-in-unit]
    use std::time::Duration;
    // ss[related philosophy.structural-hierarchy]
    use crate::*;
    // ss[related philosophy.structural-hierarchy]
    use crate::actor_builder::ScheduleAs::SoloAct;

    /// Tests the capture of panics within the graph.
    ///
    /// This test sets up a minimal graph with a generator actor that panics when a specific condition
    /// is met, and a consumer actor that processes messages from the generator. The test verifies that
    /// the panic is captured and the graph handles it by restarting the actor.
    ///
    /// # Panics
    ///
    /// The generator actor is designed to panic when it generates the 5th message.
    #[test]
    #[ignore] //ONLY for advanced testing, NOT normal code coverage testing !! do not enable
    // ss[verify testing.never-run-in-unit]
    fn test_panic_graph() {
        // Smallest possible graph just to test the capture of panic.
        // It is not recommended to inline actors this way, but it is possible.
        let gen_count = Arc::new(AtomicUsize::new(0));

        // Special test graph which does NOT fail fast but instead shows the prod behavior of restarting actors.
        let mut graph = GraphBuilder::for_testing()
            .with_block_fail_fast()
            .with_telemetry_production_rate_ms(100)
            .with_telemetry_metric_features(true)
            .build(());


        let (tx, rx) = graph.channel_builder()
            .with_capacity(300)
            .build_channel();


        graph.actor_builder()
            .with_name("generator")
            .build(move |mut context| {
                let tx = tx.clone();
                let count = gen_count.clone();
                async move {
                    let mut tx = tx.lock().await;
                    while context.is_running(&mut || tx.mark_closed()) {
                        let x = count.fetch_add(1, Ordering::SeqCst);

                        if x >= 10 {
                            context.request_shutdown().await;
                            continue;
                        }
                        if 5 == x {
                            panic!("panic at 5");
                        }
                        let _ = context.send_async(&mut tx, x.to_string(), SendSaturation::AwaitForRoom).await;
                    }
                    Ok(())
                }
            }, SoloAct);

        let consume_count = Arc::new(AtomicUsize::new(0));
        let check_count = consume_count.clone();

        graph.actor_builder()
            .with_name("consumer")
            .build(move |mut context| {
                let rx = rx.clone();
                let count = consume_count.clone();
                async move {
                    let mut rx = rx.lock().await;
                    while context.is_running(&mut || rx.is_closed_and_empty()) {
                        if let Some(_packet) = rx.try_take() {
                            count.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                    Ok(())
                }
            }, SoloAct);

        graph.start();
        let _ = graph.block_until_stopped(Duration::from_secs(7));

        //is 10 if there is no panic but it is 9 if we have a panic at 5.
        assert_eq!(9, check_count.load(Ordering::SeqCst), "expected consume count 9 got {:?}", check_count.load(Ordering::SeqCst));
    }
}
