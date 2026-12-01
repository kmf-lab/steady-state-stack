//! Tests for `cargo-steady-state/src/extract_details.rs` (module `tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `tests`; `super` is the parent module.

use crate::extract_details;
use crate::extract_details::*;

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_type_name_from_edge_label() {
    let label = "IMAP server details\nemail, password";
    let from = "ConfigLoader";
    let to = "IMAPClient";
    let result = extract_details::extract_type_name_from_edge_label(label, from, to);
    assert_eq!(result, "IMAPServerDetails".to_string());
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_type_name_from_edge_label2() {
    let label = "<Widget>#1024";
    assert_eq!(
        extract_type_name_from_edge_label(label, "NodeA", "NodeB"),
        "Widget".to_string()
    );

    let label_with_junk = "Some text <WidgetType>#512 more text";
    assert_eq!(
        extract_type_name_from_edge_label(label_with_junk, "NodeA", "NodeB"),
        "WidgetType".to_string()
    );

    // Test with missing type name
    let label_missing_type = "#1024";
    assert_eq!(
        extract_type_name_from_edge_label(label_missing_type, "NodeA", "NodeB"),
        "FromNodeAToNodeB".to_string()
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_capacity_from_edge_label() {
    let label = "Capacity #1024";
    assert_eq!(extract_capacity_from_edge_label(label, 512), 1024);

    // Test default capacity
    let label_missing_capacity = "No capacity here";
    assert_eq!(
        extract_capacity_from_edge_label(label_missing_capacity, 512),
        512
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_module_name() {
    let label = "mod::MyModule";
    assert_eq!(extract_module_name("NodeA", label), "MyModule");

    // Test default module name based on node ID
    let label_missing_module = "No module here";
    assert_eq!(
        extract_module_name("NodeA", label_missing_module),
        "mod_node_a"
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_consume_pattern_from_label() {
    let label_peek_copy = ">>PeekCopy something else";
    assert_eq!(
        extract_consume_pattern_from_label(label_peek_copy),
        ConsumePattern::PeekCopy
    );

    let label_take = ">>Take even more";
    assert_eq!(
        extract_consume_pattern_from_label(label_take),
        ConsumePattern::Take
    );

    // Test default consume pattern
    let label_missing_pattern = "No pattern here";
    assert_eq!(
        extract_consume_pattern_from_label(label_missing_pattern),
        ConsumePattern::Take
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_extract_actor_driver_from_label() {
    let label = "AtLeastEvery(5000ms) && OnEvent(C1//10||B2//10) && OnCapacity(C2//20||A1//20)";
    let drivers = extract_actor_driver_from_label(label);
    // This would check for the presence and correctness of each driver type
    // This example assumes you have PartialEq derived for your ActorDriver and other types for simplicity
    assert!(drivers.contains(&ActorDriver::AtLeastEvery(Duration::from_millis(5000))));
    assert!(
        drivers
            .iter()
            .any(|d| matches!(d, ActorDriver::EventDriven(_)))
    );
    assert!(
        drivers
            .iter()
            .any(|d| matches!(d, ActorDriver::CapacityDriven(_)))
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_correct_format() {
    let input = "Event(xx:1||y:1)";
    let expected = Some(vec![
        vec!["xx".to_string(), "1".to_string()],
        vec!["y".to_string(), "1".to_string()],
    ]);
    assert_eq!(parse_parts(input, "Event"), expected);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_multiple_parts() {
    let input = "Capacity(a:1:b:2||c:3:d:4)";
    let expected = Some(vec![
        vec![
            "a".to_string(),
            "1".to_string(),
            "b".to_string(),
            "2".to_string(),
        ],
        vec![
            "c".to_string(),
            "3".to_string(),
            "d".to_string(),
            "4".to_string(),
        ],
    ]);
    assert_eq!(parse_parts(input, "Capacity"), expected);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_incorrect_prefix() {
    let input = "Event(xx:1||y:1)";
    assert_eq!(parse_parts(input, "Capacity"), None);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_missing_closing_parenthesis() {
    let input = "Event(xx:1||y:1";
    assert_eq!(parse_parts(input, "Event"), None);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_empty_content() {
    let input = "Event()";
    assert_eq!(parse_parts(input, "Event"), None);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_no_delimiters() {
    let input = "Event(xxy1)";
    let expected = Some(vec![vec!["xxy1".to_string()]]);
    assert_eq!(parse_parts(input, "Event"), expected);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_example_1() {
    let input = "OnEvent(client_request:1||feedback:1)";
    let expected = Some(vec![
        vec!["client_request".to_string(), "1".to_string()],
        vec!["feedback".to_string(), "1".to_string()],
    ]);
    assert_eq!(parse_parts(input, "OnEvent"), expected);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_example_2() {
    let input = "OnEvent(pbft_message:1)";
    let expected = Some(vec![vec!["pbft_message".to_string(), "1".to_string()]]);
    assert_eq!(parse_parts(input, "OnEvent"), expected);
}
