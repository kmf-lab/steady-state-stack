//! Tests for `cargo-steady-state/src/extract_details.rs` (module `additional_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `additional_tests`; `super` is the parent module.

use super::*;
use crate::templates::{ActorDriver, Channel, ConsumePattern};

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_to_snake_case() {
    assert_eq!(to_snake_case("CamelCase"), "camel_case");
    assert_eq!(to_snake_case("camelCase"), "camel_case");
    assert_eq!(
        to_snake_case("CamelCaseWithMultipleWords"),
        "camel_case_with_multiple_words"
    );
    assert_eq!(to_snake_case("already_snake_case"), "already_snake_case");
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_find_start_position() {
    let label = "AtLeastEvery(100ms) && OnEvent(C1//10||B2//10)";
    assert_eq!(find_start_position(label), 0);

    let label = "Some text before AtMostEvery(500ms) && OnEvent(C1//10||B2//10)";
    assert_eq!(find_start_position(label), 17);

    let label = "No matching keywords";
    assert_eq!(find_start_position(label), label.len());
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_channel_name() {
    let label = "name::MyChannelName";
    assert_eq!(
        extract_channel_name(label, "NodeA", "NodeB"),
        "MyChannelName"
    );

    let label = "No name here";
    assert_eq!(
        extract_channel_name(label, "NodeA", "NodeB"),
        "node_a_to_node_b"
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_capacity_from_edge_label_edge_cases() {
    let label = "Capacity #1024extra";
    assert_eq!(extract_capacity_from_edge_label(label, 512), 1024);

    let label = "Capacity #invalid";
    assert_eq!(extract_capacity_from_edge_label(label, 512), 512);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_type_name_from_edge_label() {
    assert_eq!(
        extract_type_name_from_edge_label("<TypeName>", "from_node", "to_node"),
        "TypeName"
    );
    //    assert_eq!(extract_type_name_from_edge_label("label text", "from_node", "to_node"), "Fromfrom_nodeTo_to_node");
    //    assert_eq!(extract_type_name_from_edge_label("", "from_node", "to_node"), "Fromfrom_nodeTo_to_node");
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_capacity_from_edge_label() {
    assert_eq!(extract_capacity_from_edge_label("#10", 8), 10);
    assert_eq!(extract_capacity_from_edge_label("label text", 8), 8);
    assert_eq!(extract_capacity_from_edge_label("", 8), 8);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_module_name() {
    assert_eq!(
        extract_module_name("node_id", "mod::module_name"),
        "module_name"
    );
    assert_eq!(extract_module_name("node_id", "label text"), "mod_node_id");
    assert_eq!(extract_module_name("node_id", ""), "mod_node_id");
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_consume_pattern_from_label() {
    assert_eq!(
        extract_consume_pattern_from_label(">>PeekCopy"),
        ConsumePattern::PeekCopy
    );
    assert_eq!(
        extract_consume_pattern_from_label(">>TakeCopy"),
        ConsumePattern::TakeCopy
    );
    assert_eq!(
        extract_consume_pattern_from_label(">>Take"),
        ConsumePattern::Take
    );
    assert_eq!(extract_consume_pattern_from_label(""), ConsumePattern::Take);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_actor_driver_from_label() {
    assert_eq!(
        extract_actor_driver_from_label("AtMostEvery(10ms)"),
        vec![ActorDriver::AtMostEvery(Duration::from_millis(10))]
    );
    assert_eq!(
        extract_actor_driver_from_label("AtLeastEvery(10ms)"),
        vec![ActorDriver::AtLeastEvery(Duration::from_millis(10))]
    );
    assert_eq!(
        extract_actor_driver_from_label("OnEvent(event:1)"),
        vec![ActorDriver::EventDriven(vec![vec![
            "event".to_string(),
            "1".to_string()
        ]])]
    );
    assert_eq!(
        extract_actor_driver_from_label("OnCapacity(capacity:1)"),
        vec![ActorDriver::CapacityDriven(vec![vec![
            "capacity".to_string(),
            "1".to_string()
        ]])]
    );
    assert_eq!(
        extract_actor_driver_from_label("Other(item1,item2)"),
        vec![ActorDriver::Other(vec![
            "item1".to_string(),
            "item2".to_string()
        ])]
    );
    assert_eq!(
        extract_actor_driver_from_label(""),
        vec![ActorDriver::AtMostEvery(Duration::from_secs(1))]
    );
}

// ss[verify tooling.cargo-percent-parse]
// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_parse_parts() {
    assert_eq!(
        parse_parts("Event(event:1||event2:2)", "Event"),
        Some(vec![
            vec!["event".to_string(), "1".to_string()],
            vec!["event2".to_string(), "2".to_string()]
        ])
    );
    assert_eq!(
        parse_parts("Capacity(capacity:1||capacity2:2)", "Capacity"),
        Some(vec![
            vec!["capacity".to_string(), "1".to_string()],
            vec!["capacity2".to_string(), "2".to_string()]
        ])
    );
    assert_eq!(
        parse_parts("Event(event:1)", "Event"),
        Some(vec![vec!["event".to_string(), "1".to_string()]])
    );
    assert_eq!(parse_parts("", "Event"), None);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_build_pm() {
    let pm = ProjectModel::default();
    let nodes = vec![("node", Some(1), "label1"), ("node", Some(2), "label2")];
    let edges = vec![("node", Some(1), "node", Some(2), "edge_label")];

    let result = build_pm(pm, nodes, edges).unwrap();
    assert_eq!(result.actors.len(), 2);
    assert_eq!(result.channels.len(), 1);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_build_pm_empty_edges() {
    let pm = ProjectModel::default();
    let nodes = vec![("node", Some(1), "label"), ("node2", Some(2), "label2")];
    let edges = vec![];

    let result = build_pm(pm, nodes, edges).unwrap();
    assert_eq!(result.actors.len(), 2);
    assert_eq!(result.channels.len(), 0);
}

// ss[verify tooling.cargo-bundle-codegen]
#[test]
fn test_roll_up_bundle() {
    let mut channels = vec![];
    let channel = Channel {
        name: "channel_name".to_string(),
        from_mod: "from_mod".to_string(),
        to_mod: "to_mod".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "message_type".to_string(),
        peek: false,
        copy: false,
        capacity: 10,
        bundle_index: -1,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(), //only for bundles
        to_node: "to_node".to_string(),
        from_node: "from_node".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };

    roll_up_bundle(&mut channels, channel, false, |_t, _v| true);
    assert_eq!(channels.len(), 1);
}

// ss[verify tooling.cargo-bundle-codegen]
#[test]
fn test_roll_up_bundle_empty_channels() {
    let mut channels = vec![];
    let channel = Channel {
        name: "channel_name".to_string(),
        from_mod: "from_mod".to_string(),
        to_mod: "to_mod".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "message_type".to_string(),
        peek: false,
        copy: false,
        capacity: 10,
        bundle_index: -1,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(), //only for bundles
        to_node: "to_node".to_string(),
        from_node: "from_node".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };

    roll_up_bundle(&mut channels, channel, false, |_t, _v| true);
    assert_eq!(channels.len(), 1);
}
