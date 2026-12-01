//! Tests for `core/src/telemetry/metrics_collector.rs` (module `extra_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `extra_tests`; `super` is the parent module.

// ss[impl telemetry.prometheus-metrics]
use super::*;

#[test]
// ss[verify telemetry.prometheus-metrics]
fn test_collect_channel_data_empty() {
    let all_telemetry_rx = Arc::new(RwLock::new(Vec::new()));
    let mut graph = GraphBuilder::for_testing().build(());
    let (tx, _rx) = graph.channel_builder().build_channel::<DiagramData>();
    let targets = Arc::new([tx.clone()]);
    let _collector = MetricsCollector::new(all_telemetry_rx, targets, 40);
}
