//! Tests for `core/src/distributed/aeron_subscribe_bundle.rs` (module `aeron_subscribe_bundle_graph_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `aeron_subscribe_bundle_graph_tests`; `super` is the parent module.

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
use crate::distributed::aqueduct_stream::StreamIngress;
// ss[related distributed.subscribe-publish]
use crate::{AqueTech, GraphBuilder, SoloAct};

/// Simulated Aeron subscribe bundle: graph starts and stops without a live driver.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_subscribe_bundle_simulated_graph_stops_cleanly() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        const GIRTH: usize = 1;
        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(256);
        let (lazy_tx, _rx) = cb.build_stream_bundle::<StreamIngress, GIRTH>(64);
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        lazy_tx.build_aqueduct(
            AqueTech::Aeron(channel, 48),
            &graph
                .actor_builder()
                .with_name("AeronSubscribeBundleSim")
                .never_simulate(false),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(15)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(20)).is_ok());
    });
}

/// Internal subscribe bundle path: shutdown during driver wait when no media driver is attached.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_subscribe_bundle_stops_during_driver_wait_without_driver() {
    crate::core_exec::block_on(async {
        let mut graph = GraphBuilder::for_testing().build(());
        if graph.aeron_media_driver().is_some() {
            eprintln!("SKIP: media driver present — driver-wait stop test needs isolated graph");
            return;
        }
        // ss[related distributed.subscribe-publish]
        const GIRTH: usize = 1;
        let cb = graph.channel_builder().with_capacity(256);
        let (lazy_tx, _rx) = cb.build_stream_bundle::<StreamIngress, GIRTH>(64);
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        lazy_tx.build_aqueduct(
            AqueTech::Aeron(channel, 49),
            &graph
                .actor_builder()
                .with_name("AeronSubscribeBundleStop")
                .never_simulate(true),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(100)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(25)).is_ok());
    });
}

/// Internal subscribe bundle path with closed ingress bundle.
#[test]
// ss[verify distributed.subscribe-publish]
fn test_subscribe_bundle_internal_closed_ingress_stops_without_driver() {
    crate::core_exec::block_on(async {
        // ss[related distributed.subscribe-publish]
        const GIRTH: usize = 1;
        let mut graph = GraphBuilder::for_testing().build(());
        let cb = graph.channel_builder().with_capacity(256);
        let (lazy_tx, _rx) = cb.build_stream_bundle::<StreamIngress, GIRTH>(64);
        for lane in lazy_tx.iter() {
            lane.testing_close();
        }
        let channel = AeronConfig::new()
            .with_media_type(MediaType::Ipc)
            .use_ipc()
            .build();
        lazy_tx.build_aqueduct(
            AqueTech::Aeron(channel, 53),
            &graph
                .actor_builder()
                .with_name("AeronSubscribeBundleClosed")
                .never_simulate(true),
            SoloAct,
        );
        assert!(graph.start_with_timeout(Duration::from_secs(10)));
        Delay::new(Duration::from_millis(50)).await;
        graph.request_shutdown();
        assert!(graph.block_until_stopped(Duration::from_secs(25)).is_ok());
    });
}
