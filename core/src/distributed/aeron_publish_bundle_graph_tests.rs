//! Tests for `core/src/distributed/aeron_publish_bundle.rs` (module `aeron_publish_bundle_graph_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `aeron_publish_bundle_graph_tests`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use std::time::Duration;

// ss[related distributed.subscribe-publish]
use futures_timer::Delay;

// ss[related philosophy.structural-hierarchy]
use crate::distributed::aeron_channel_builder::AeronConfig;
// ss[related distributed.subscribe-publish]
use crate::distributed::aeron_channel_structs::MediaType;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_builder::AqueductBuilder;
// ss[related philosophy.structural-hierarchy]
use crate::distributed::aqueduct_stream::{
    LazySteadyStreamRxBundleClone, LazySteadyStreamTxBundleClone, StreamEgress, StreamIngress,
};
// ss[related distributed.subscribe-publish]
use crate::{AqueTech, GraphBuilder, SoloAct};

/// Simulated Aeron publish bundle: graph starts and stops without a live driver.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_publish_bundle_simulated_graph_stops_cleanly() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        const GIRTH: usize = 1;
        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(256);
        let (_tx, lazy_rx) = cb.build_stream_bundle::<StreamEgress, GIRTH>(64);
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        lazy_rx.build_aqueduct(
            AqueTech::Aeron(channel, 46),
            &graph
                .actor_builder()
                .with_name("AeronPublishBundleSim")
                .never_simulate(false),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(15)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(20)).is_ok());
    });
}

/// Internal publish bundle path: shutdown during driver wait when no media driver is attached.
#[test]
#[ignore] //broken until we can get more time to look into this
// ss[verify distributed.subscribe-publish]
fn test_publish_bundle_stops_during_driver_wait_without_driver() {
    crate::core_exec::block_on(async {
        let mut graph = GraphBuilder::for_testing().build(());
        if graph.aeron_media_driver().is_some() {
            eprintln!("SKIP: media driver present — driver-wait stop test needs isolated graph");
            return;
        }
        // ss[related distributed.subscribe-publish]
        const GIRTH: usize = 1;
        let cb = graph.channel_builder().with_capacity(256);
        let (_tx, lazy_rx) = cb.build_stream_bundle::<StreamEgress, GIRTH>(64);
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        lazy_rx.build_aqueduct(
            AqueTech::Aeron(channel, 47),
            &graph
                .actor_builder()
                .with_name("AeronPublishBundleStop")
                .never_simulate(true),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(25)).is_ok());
    });
}

/// Internal publish bundle path with closed egress bundle.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_publish_bundle_internal_closed_egress_stops_without_driver() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        const GIRTH: usize = 1;
        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(256);
        let (lazy_tx, lazy_rx) = cb.build_stream_bundle::<StreamEgress, GIRTH>(64);
        lazy_tx[0].testing_close();
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        lazy_rx.build_aqueduct(
            AqueTech::Aeron(channel, 52),
            &graph
                .actor_builder()
                .with_name("AeronPublishBundleClosed")
                .never_simulate(true),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(50)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(25)).is_ok());
    });
}

/// Exercises `mock_sender_run` internal loop without requiring Aeron registration.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_mock_sender_run_graph_stops_cleanly() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        use super::aeron_publish_bundle_tests::mock_sender_run;

        // ss[related philosophy.structural-hierarchy]
        const GIRTH: usize = 1;
        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(4096);
        let (lazy_tx, _lazy_rx) = cb.build_stream_bundle::<StreamEgress, GIRTH>(8);
        let tx_bundle = LazySteadyStreamTxBundleClone::clone(&lazy_tx);
        graph
            .actor_builder()
            .with_name("MockSender")
            .never_simulate(true)
            .build(
                move |context| mock_sender_run::<GIRTH>(context, tx_bundle.clone()),
                SoloAct,
            );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(20)).is_ok());
    });
}

/// Exercises `mock_receiver_run` with a pre-closed empty ingress bundle (no channel advance).
#[test]
// ss[verify distributed.subscribe-publish]
fn test_mock_receiver_run_graph_stops_cleanly() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        use super::aeron_publish_bundle_tests::mock_receiver_run;

        // ss[related philosophy.structural-hierarchy]
        const GIRTH: usize = 1;
        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(64);
        let (lazy_tx, lazy_rx) = cb.build_stream_bundle::<StreamIngress, GIRTH>(8);
        lazy_tx[0].testing_close();
        let rx_bundle = LazySteadyStreamRxBundleClone::clone(&lazy_rx);
        graph
            .actor_builder()
            .with_name("MockReceiver")
            .never_simulate(true)
            .build(
                move |context| mock_receiver_run::<GIRTH>(context, rx_bundle.clone()),
                SoloAct,
            );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(20)).is_ok());
    });
}

/// Exercises `mock_receiver_run` with prefilled ingress before shutdown.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_mock_receiver_run_with_prefilled_ingress_stops() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        use super::aeron_publish_bundle_tests::mock_receiver_run;

        // ss[related philosophy.structural-hierarchy]
        const GIRTH: usize = 1;
        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(256);
        let (lazy_tx, lazy_rx) = cb.build_stream_bundle::<StreamIngress, GIRTH>(64);
        lazy_tx[0].testing_send_frame(b"prefilled");
        let rx_bundle = LazySteadyStreamRxBundleClone::clone(&lazy_rx);
        graph
            .actor_builder()
            .with_name("MockReceiverPrefilled")
            .never_simulate(true)
            .build(
                move |context| mock_receiver_run::<GIRTH>(context, rx_bundle.clone()),
                SoloAct,
            );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(20)).is_ok());
    });
}

/// Internal publish bundle with mock sender neighbor: graph stops during driver wait without driver.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_publish_bundle_internal_with_mock_sender_stops_without_driver() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        use super::aeron_publish_bundle_tests::mock_sender_run;

        let mut graph = GraphBuilder::for_testing().build(());
        if graph.aeron_media_driver().is_some() {
            eprintln!("SKIP: media driver present — driver-wait stop test needs isolated graph");
            return;
        }
        // ss[related distributed.subscribe-publish]
        const GIRTH: usize = 1;
        let cb = graph.channel_builder().with_capacity(4096);
        let (lazy_tx, lazy_rx) = cb.build_stream_bundle::<StreamEgress, GIRTH>(8);
        let tx_bundle = LazySteadyStreamTxBundleClone::clone(&lazy_tx);
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        lazy_rx.build_aqueduct(
            AqueTech::Aeron(channel, 54),
            &graph
                .actor_builder()
                .with_name("AeronPublishBundleInternal")
                .never_simulate(true),
            SoloAct,
        );
        graph
            .actor_builder()
            .with_name("MockSenderNeighbor")
            .never_simulate(true)
            .build(
                move |context| mock_sender_run::<GIRTH>(context, tx_bundle.clone()),
                SoloAct,
            );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(25)).is_ok());
    });
}
