//! Tests for `cargo-steady-state/src/main.rs` (module `more_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `more_tests`; `super` is the parent module.

use super::*;
use crate::templates::{Actor, ActorDriver, Channel};
// ss[related tooling.cargo-driver-strings]
use crate::extract_percent;
use std::cell::RefCell;
use std::time::Duration;

// ss[verify tooling.cargo-percent-parse]
#[test]
fn test_extract_percent() {
    assert_eq!(extract_percent("50%".to_string()), Some(0.5));
    assert_eq!(extract_percent("100%".to_string()), Some(1.0));
    assert_eq!(extract_percent("0%".to_string()), Some(0.0));
    assert_eq!(extract_percent("75.5%".to_string()), Some(0.755));
    assert_eq!(extract_percent("0.25".to_string()), Some(0.25));
    assert_eq!(extract_percent("1.0".to_string()), Some(1.0));
    assert_eq!(extract_percent("2.0".to_string()), None);
    assert_eq!(extract_percent("invalid".to_string()), None);
    assert_eq!(extract_percent("".to_string()), None);
    assert_eq!(extract_percent("110%".to_string()), Some(1.1));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-capacity-driven]
#[test]
fn test_build_driver_block_with_at_least_every() {
    let actor = Actor {
        display_name: "TestActor".to_string(),
        display_suffix: None,
        mod_name: "test_actor".to_string(),
        rx_channels: vec![],
        tx_channels: vec![],
        driver: vec![ActorDriver::AtLeastEvery(Duration::from_secs(5))],
    };

    let result = build_driver_block(&actor);
    let expected = "actor.wait_periodic(Duration::from_millis(5000))";
    assert!(result.contains(expected));
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_build_driver_block_with_event_driven() {
    let actor = Actor {
        display_name: "TestActor".to_string(),
        display_suffix: None,
        mod_name: "test_actor".to_string(),
        rx_channels: vec![vec![Channel {
            name: "input".to_string(),
            from_mod: "source_mod".to_string(),
            to_mod: "test_actor".to_string(),
            batch_read: 1,
            batch_write: 1,
            message_type: "InputMessage".to_string(),
            peek: false,
            copy: false,
            capacity: 10,
            bundle_index: -1,
            rebundle_index: -1,
            bundle_struct_mod: "".to_string(),
            to_node: "TestActor".to_string(),
            from_node: "SourceActor".to_string(),
            bundle_on_from: RefCell::new(true),
            is_unbundled: true,
        }]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "input".to_string(),
            "1".to_string(),
        ]])],
    };

    let result = build_driver_block(&actor);
    let expected = "actor.wait_avail(&mut input_rx,1)";
    assert!(result.contains(expected));
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_build_driver_block_event_driven_rx_bundle_emits_wait_avail_bundle() {
    let ch = |bundle_index: isize| Channel {
        name: "mux_in".to_string(),
        from_mod: "src".to_string(),
        to_mod: "test_actor".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "Msg".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "TestActor".to_string(),
        from_node: "Src".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let actor = Actor {
        display_name: "TestActor".to_string(),
        display_suffix: None,
        mod_name: "test_actor".to_string(),
        rx_channels: vec![vec![ch(0), ch(1)]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "mux_in".to_string(),
            "4".to_string(),
        ]])],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("wait_for_index!"));
    assert!(result.contains(
        "wait_avail_index(&mut mux_in_rx, &index_wait_counts_uniform_usize(4, MUX_IN_RX_GIRTH))"
    ));
    assert!(result.contains("mux_in_idx"));
    assert!(!result.contains("wait_avail_bundle"));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-bundle-codegen]
#[test]
fn test_build_driver_block_capacity_driven_tx_bundle_emits_wait_vacant_bundle() {
    let ch = |bundle_index: isize| Channel {
        name: "mux_out".to_string(),
        from_mod: "test_actor".to_string(),
        to_mod: "sink".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "Msg".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "Sink".to_string(),
        from_node: "TestActor".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let actor = Actor {
        display_name: "TestActor".to_string(),
        display_suffix: None,
        mod_name: "test_actor".to_string(),
        rx_channels: vec![],
        tx_channels: vec![vec![ch(0), ch(1)]],
        driver: vec![ActorDriver::CapacityDriven(vec![vec![
            "mux_out".to_string(),
            "2".to_string(),
        ]])],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("wait_vacant_bundle(&mut mux_out_tx,2,2)"));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-capacity-driven]
#[test]
fn test_build_driver_block_at_most_every_only_wraps_await_for_all() {
    let actor = Actor {
        display_name: "Rep".to_string(),
        display_suffix: None,
        mod_name: "rep".to_string(),
        rx_channels: vec![],
        tx_channels: vec![],
        driver: vec![ActorDriver::AtMostEvery(Duration::from_millis(3))],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("await_for_all!("));
    assert!(result.contains("wait_periodic(Duration::from_millis(3))"));
    assert!(!result.contains("await_for_all_or_proceed_upon!("));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-capacity-driven]
#[test]
fn test_build_driver_block_other_driver_emits_call_async() {
    let actor = Actor {
        display_name: "PollActor".to_string(),
        display_suffix: None,
        mod_name: "poll_actor".to_string(),
        rx_channels: vec![],
        tx_channels: vec![],
        driver: vec![ActorDriver::Other(vec![
            "poll_sensors".to_string(),
            "drain_io".to_string(),
        ])],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("actor.call_async(poll_sensors())"));
    assert!(result.contains("actor.call_async(drain_io())"));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-capacity-driven]
#[test]
fn test_build_driver_block_at_least_every_plus_event_uses_or_proceed_upon() {
    let actor = Actor {
        display_name: "Mix".to_string(),
        display_suffix: None,
        mod_name: "mix".to_string(),
        rx_channels: vec![vec![Channel {
            name: "in_a".to_string(),
            from_mod: "src".to_string(),
            to_mod: "mix".to_string(),
            batch_read: 1,
            batch_write: 1,
            message_type: "Msg".to_string(),
            peek: false,
            copy: false,
            capacity: 8,
            bundle_index: -1,
            rebundle_index: -1,
            bundle_struct_mod: "".to_string(),
            to_node: "Mix".to_string(),
            from_node: "Src".to_string(),
            bundle_on_from: RefCell::new(true),
            is_unbundled: true,
        }]],
        tx_channels: vec![],
        driver: vec![
            ActorDriver::AtLeastEvery(Duration::from_millis(7)),
            ActorDriver::EventDriven(vec![vec!["in_a".to_string(), "2".to_string()]]),
        ],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("await_for_all_or_proceed_upon!("));
    assert!(result.contains("wait_periodic(Duration::from_millis(7))"));
    assert!(result.contains("wait_avail(&mut in_a_rx,2)"));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-percent-parse]
#[test]
fn test_build_driver_block_event_driven_percent_of_bundle_girth() {
    let ch = |bundle_index: isize| Channel {
        name: "mux_in".to_string(),
        from_mod: "src".to_string(),
        to_mod: "test_actor".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "Msg".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "TestActor".to_string(),
        from_node: "Src".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let actor = Actor {
        display_name: "TestActor".to_string(),
        display_suffix: None,
        mod_name: "test_actor".to_string(),
        rx_channels: vec![vec![ch(0), ch(1), ch(2), ch(3)]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "mux_in".to_string(),
            "1".to_string(),
            "50%".to_string(),
        ]])],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("wait_avail_bundle(&mut mux_in_rx,1,2)"));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-percent-parse]
#[test]
fn test_build_driver_block_capacity_driven_percent_of_bundle_girth() {
    let ch = |bundle_index: isize| Channel {
        name: "mux_out".to_string(),
        from_mod: "test_actor".to_string(),
        to_mod: "sink".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "Msg".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "Sink".to_string(),
        from_node: "TestActor".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let actor = Actor {
        display_name: "TestActor".to_string(),
        display_suffix: None,
        mod_name: "test_actor".to_string(),
        rx_channels: vec![],
        tx_channels: vec![vec![ch(0), ch(1), ch(2), ch(3)]],
        driver: vec![ActorDriver::CapacityDriven(vec![vec![
            "mux_out".to_string(),
            "3".to_string(),
            "25%".to_string(),
        ]])],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("wait_vacant_bundle(&mut mux_out_tx,3,1)"));
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_monitor_defs_single_channel() {
    let channels = vec![vec![Channel {
        name: "test_channel".to_string(),
        from_mod: "from_mod".to_string(),
        to_mod: "to_mod".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "TestMessage".to_string(),
        peek: false,
        copy: false,
        capacity: 10,
        bundle_index: -1,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "ToNode".to_string(),
        from_node: "FromNode".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: true,
    }]];

    let result = monitor_defs("rx", &channels);
    assert_eq!(result, vec!["test_channel_rx".to_string()]);
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_monitor_defs_bundled_channels() {
    let channels = vec![vec![
        Channel {
            name: "test_channel".to_string(),
            from_mod: "from_mod".to_string(),
            to_mod: "to_mod".to_string(),
            batch_read: 1,
            batch_write: 1,
            message_type: "TestMessage".to_string(),
            peek: false,
            copy: false,
            capacity: 10,
            bundle_index: 0,
            rebundle_index: -1,
            bundle_struct_mod: "".to_string(),
            to_node: "ToNode".to_string(),
            from_node: "FromNode".to_string(),
            bundle_on_from: RefCell::new(true),
            is_unbundled: false,
        },
        Channel {
            name: "test_channel".to_string(),
            from_mod: "from_mod".to_string(),
            to_mod: "to_mod".to_string(),
            batch_read: 1,
            batch_write: 1,
            message_type: "TestMessage".to_string(),
            peek: false,
            copy: false,
            capacity: 10,
            bundle_index: 1,
            rebundle_index: -1,
            bundle_struct_mod: "".to_string(),
            to_node: "ToNode".to_string(),
            from_node: "FromNode".to_string(),
            bundle_on_from: RefCell::new(true),
            is_unbundled: false,
        },
    ]];

    let result = monitor_defs("tx", &channels);
    assert_eq!(
        result,
        vec![
            "test_channel_tx[0]".to_string(),
            "test_channel_tx[1]".to_string()
        ]
    );
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-index-wait]
#[test]
fn test_build_driver_block_index_wait_contract() {
    // 1) Single lane stays bool wait
    let single = Actor {
        display_name: "Idx".to_string(),
        display_suffix: None,
        mod_name: "idx".to_string(),
        rx_channels: vec![vec![Channel {
            name: "in_a".to_string(),
            from_mod: "src".to_string(),
            to_mod: "idx".to_string(),
            batch_read: 1,
            batch_write: 1,
            message_type: "Msg".to_string(),
            peek: false,
            copy: false,
            capacity: 8,
            bundle_index: -1,
            rebundle_index: -1,
            bundle_struct_mod: "".to_string(),
            to_node: "Idx".to_string(),
            from_node: "Src".to_string(),
            bundle_on_from: RefCell::new(true),
            is_unbundled: true,
        }]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "in_a".to_string(),
            "1".to_string(),
        ]])],
    };
    let single_result = build_driver_block(&single);
    assert!(single_result.contains("wait_avail(&mut in_a_rx,1)"));
    assert!(!single_result.contains("wait_avail_index"));
    assert!(!single_result.contains("wait_for_index!"));

    // 2) Event multi-lane (no third field) emits wait_for_index! + index_wait_counts_uniform_usize
    let ch = |bundle_index: isize| Channel {
        name: "mux_in".to_string(),
        from_mod: "src".to_string(),
        to_mod: "idx".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "Msg".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "Idx".to_string(),
        from_node: "Src".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let event_bundle = Actor {
        display_name: "Idx".to_string(),
        display_suffix: None,
        mod_name: "idx".to_string(),
        rx_channels: vec![vec![ch(0), ch(1)]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "mux_in".to_string(),
            "1".to_string(),
        ]])],
    };
    let event_result = build_driver_block(&event_bundle);
    assert!(event_result.contains("wait_for_index!"));
    assert!(event_result.contains("index_wait_counts_uniform_usize"));
    assert!(event_result.contains("wait_avail_index"));
    assert!(!event_result.contains("wait_avail_bundle"));

    // 3) Capacity multi-lane (no third) and percent stay wait_*_bundle
    let tx = |bundle_index: isize| Channel {
        name: "mux_out".to_string(),
        from_mod: "idx".to_string(),
        to_mod: "sink".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "Msg".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "Sink".to_string(),
        from_node: "Idx".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let capacity_bundle = Actor {
        display_name: "Idx".to_string(),
        display_suffix: None,
        mod_name: "idx".to_string(),
        rx_channels: vec![],
        tx_channels: vec![vec![tx(0), tx(1)]],
        driver: vec![ActorDriver::CapacityDriven(vec![vec![
            "mux_out".to_string(),
            "2".to_string(),
        ]])],
    };
    let capacity_result = build_driver_block(&capacity_bundle);
    assert!(capacity_result.contains("wait_vacant_bundle(&mut mux_out_tx,2,2)"));
    assert!(!capacity_result.contains("wait_vacant_index"));

    let percent = Actor {
        display_name: "Idx".to_string(),
        display_suffix: None,
        mod_name: "idx".to_string(),
        rx_channels: vec![vec![ch(0), ch(1), ch(2), ch(3)]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "mux_in".to_string(),
            "1".to_string(),
            "50%".to_string(),
        ]])],
    };
    let percent_result = build_driver_block(&percent);
    assert!(percent_result.contains("wait_avail_bundle(&mut mux_in_rx,1,2)"));
    assert!(!percent_result.contains("wait_for_index!"));
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_build_driver_block_event_plus_at_most_every_emits_both() {
    let ch = |bundle_index: isize| Channel {
        name: "pbft_message".to_string(),
        from_mod: "primary".to_string(),
        to_mod: "replica".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "PbftMessage".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "Replica1".to_string(),
        from_node: "Primary".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let actor = Actor {
        display_name: "Replica".to_string(),
        display_suffix: Some(1),
        mod_name: "replica".to_string(),
        rx_channels: vec![vec![ch(0), ch(1), ch(2)]],
        tx_channels: vec![],
        driver: vec![
            ActorDriver::EventDriven(vec![vec!["pbft_message".to_string(), "1".to_string()]]),
            ActorDriver::AtMostEvery(Duration::from_millis(1)),
        ],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("wait_for_index!"), "{result}");
    assert!(
        result.contains("wait_periodic(Duration::from_millis(1))"),
        "{result}"
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_build_driver_block_onevent_onlyname_does_not_panic() {
    let actor = Actor {
        display_name: "Solo".to_string(),
        display_suffix: None,
        mod_name: "solo".to_string(),
        rx_channels: vec![vec![Channel {
            name: "onlyname".to_string(),
            from_mod: "src".to_string(),
            to_mod: "solo".to_string(),
            batch_read: 1,
            batch_write: 1,
            message_type: "Msg".to_string(),
            peek: false,
            copy: false,
            capacity: 8,
            bundle_index: -1,
            rebundle_index: -1,
            bundle_struct_mod: "".to_string(),
            to_node: "Solo".to_string(),
            from_node: "Src".to_string(),
            bundle_on_from: RefCell::new(true),
            is_unbundled: true,
        }]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec!["onlyname".to_string()]])],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("wait_avail(&mut onlyname_rx,1)"));
}

// ss[verify tooling.cargo-driver-strings]
// ss[verify tooling.cargo-capacity-driven]
#[test]
fn test_build_driver_block_at_least_every_sec_suffix() {
    let actor = Actor {
        display_name: "Timer".to_string(),
        display_suffix: None,
        mod_name: "timer".to_string(),
        rx_channels: vec![],
        tx_channels: vec![],
        driver: vec![ActorDriver::AtLeastEvery(Duration::from_millis(10000))],
    };
    let result = build_driver_block(&actor);
    assert!(result.contains("wait_periodic(Duration::from_millis(10000))"));
    assert!(result.contains("await_for_all!("));
    assert!(!result.contains("await_for_all_or_proceed_upon!("));
}

// ss[verify tooling.cargo-percent-parse]
#[test]
fn test_build_driver_block_percent_ready_clamped() {
    let ch = |bundle_index: isize| Channel {
        name: "mux_in".to_string(),
        from_mod: "src".to_string(),
        to_mod: "idx".to_string(),
        batch_read: 1,
        batch_write: 1,
        message_type: "Msg".to_string(),
        peek: false,
        copy: false,
        capacity: 8,
        bundle_index,
        rebundle_index: -1,
        bundle_struct_mod: "".to_string(),
        to_node: "Idx".to_string(),
        from_node: "Src".to_string(),
        bundle_on_from: RefCell::new(true),
        is_unbundled: false,
    };
    let zero = Actor {
        display_name: "Idx".to_string(),
        display_suffix: None,
        mod_name: "idx".to_string(),
        rx_channels: vec![vec![ch(0), ch(1), ch(2), ch(3)]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "mux_in".to_string(),
            "1".to_string(),
            "0%".to_string(),
        ]])],
    };
    assert!(build_driver_block(&zero).contains("wait_avail_bundle(&mut mux_in_rx,1,1)"));
    let over = Actor {
        display_name: "Idx".to_string(),
        display_suffix: None,
        mod_name: "idx".to_string(),
        rx_channels: vec![vec![ch(0), ch(1), ch(2), ch(3)]],
        tx_channels: vec![],
        driver: vec![ActorDriver::EventDriven(vec![vec![
            "mux_in".to_string(),
            "1".to_string(),
            "110%".to_string(),
        ]])],
    };
    assert!(build_driver_block(&over).contains("wait_avail_bundle(&mut mux_in_rx,1,4)"));
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_derive_block() {
    let copy_true = derive_block(true);
    assert_eq!(
        copy_true,
        "#[derive(Default,Clone,Debug,Eq,PartialEq,Copy)]\n"
    );

    let copy_false = derive_block(false);
    assert_eq!(copy_false, "#[derive(Default,Clone,Debug,Eq,PartialEq)]\n");
}
