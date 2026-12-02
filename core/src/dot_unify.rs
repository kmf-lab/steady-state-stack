//! Unified edge slots for telemetry [`DotState`](crate::dot::DotState), keyed by
//! [`ChannelMetaData::id`](crate::monitor::ChannelMetaData).
//!
//! # Invariant
//!
//! For each channel telemetry id there must be **at most one** actor setting [`Edge::to`](crate::dot_edge::Edge)
//! ([`ChannelEdgeRole::SetsEdgeTo`], from payload **receive** / `channels_in`) and **at most one** setting
//! [`Edge::from`](crate::dot_edge::Edge) ([`ChannelEdgeRole::SetsEdgeFrom`], from **send** / `channels_out`).
//!
//! If you see `steady_state::telemetry::dot` warnings about endpoint conflicts:
//! - Ensure every channel is allocated from [`Graph::channel_builder()`](crate::Graph::channel_builder) on the **same**
//!   [`Graph`](crate::Graph) (one shared `channel_count` namespace).
//! - In [`SteadyActorShadow::into_spotlight`](crate::steady_actor_shadow::SteadyActorShadow::into_spotlight), list each wire on
//!   the **receiver** side in rx metadata and on the **sender** side in tx metadata only—never both on the same side
//!   for two different actors sharing one id.

// ss[related telemetry.dot-export+2]
use std::sync::Arc;
#[cfg(test)]
// ss[related philosophy.structural-hierarchy]
use std::sync::atomic::{AtomicUsize, Ordering};

// ss[related telemetry.dot-export+2]
use log::trace;
#[cfg(not(test))]
// ss[related telemetry.dot-export+2]
use log::warn;
#[cfg(test)]
// ss[related philosophy.structural-hierarchy]
use log::debug;

// ss[related telemetry.dot-export+2]
use crate::ActorName;
// ss[related philosophy.structural-hierarchy]
use crate::dot::DotState;
// ss[related philosophy.structural-hierarchy]
use crate::dot::EDGE_PEN_WIDTH;
// ss[related telemetry.dot-export+2]
use crate::dot_edge::Edge;
// ss[related philosophy.structural-hierarchy]
use crate::monitor::ChannelMetaData;
// ss[related philosophy.structural-hierarchy]
use crate::graph_liveliness::ActorIdentity;

/// Declares which endpoint of a unified edge this actor is registering (see module docs).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
// ss[related telemetry.dot-export+2]
pub(crate) enum ChannelEdgeRole {
    /// `channels_in`: this actor receives on the channel; sets `DotState.edges[id].to`.
    SetsEdgeTo,
    /// `channels_out`: this actor sends on the channel; sets `DotState.edges[id].from`.
    SetsEdgeFrom,
}

// ss[related telemetry.dot-export+2]
impl ChannelEdgeRole {
    #[inline]
    // ss[related philosophy.structural-hierarchy]
    fn as_endpoint_str(self) -> &'static str {
        match self {
            ChannelEdgeRole::SetsEdgeTo => "to",
            ChannelEdgeRole::SetsEdgeFrom => "from",
        }
    }
}

/// Describes a second actor claiming the same directional endpoint for one channel id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
// ss[related telemetry.dot-export+2]
pub(crate) struct EdgeEndpointConflict {
    /// [`ChannelMetaData::id`](crate::monitor::ChannelMetaData) telemetry key.
    pub channel_id: usize,
    /// `"to"` for receive-side registration, `"from"` for send-side.
    pub endpoint: &'static str,
    /// Actor that first claimed this endpoint.
    pub existing: ActorName,
    pub existing_actor_numeric_id: Option<usize>,
    pub existing_claim_meta_arc: Option<usize>,
    pub new_claimant: ActorName,
    pub new_claimant_actor_numeric_id: usize,
    /// `Arc::as_ptr(meta)` for the conflicting (second) claimant’s metadata snapshot.
    pub new_claim_arc_ptr: usize,
}

#[inline]
// ss[related telemetry.dot-export+2]
fn placeholder_edge_slot() -> Edge {
    // Only fields that differ from `Edge::default()`: id is a sentinel, color/pen_width
    // must stay visible on a black telemetry background. Listing Default-equal fields
    // here creates equivalent cargo-mutants (delete field → still Default).
    Edge {
        id: usize::MAX,
        color: "grey",
        pen_width: EDGE_PEN_WIDTH.to_string(),
        ..Default::default()
    }
}

/// Test-only: incremented whenever [`log_endpoint_conflict`] runs—so cargo-mutants cannot replace
/// that helper with `()` without breaking tests (guarded by [`EDGE_DIAG_MUTEX`] in assertions).
#[cfg(test)]
// ss[related telemetry.dot-export+2]
pub(crate) static EDGE_CONFLICT_DIAG_COUNT: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
// ss[related telemetry.dot-export+2]
static EDGE_DIAG_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[inline]
// ss[related telemetry.dot-export+2]
fn log_endpoint_conflict(details: &EdgeEndpointConflict, meta: &Arc<ChannelMetaData>) {
    #[cfg(test)]
    EDGE_CONFLICT_DIAG_COUNT.fetch_add(1, Ordering::Relaxed);
    #[cfg(not(test))]
    warn!(
        target: "steady_state::telemetry::dot",
        concat!(
            "dot edge endpoint conflict ",
            "channel_id={} endpoint={} existing_actor={:?} existing_actor_id={:?} existing_first_arc_ptr={:?} ",
            "new_actor={:?} new_actor_id={} new_claim_arc_ptr={:#x} ",
            "partner={:?} bundle_index={:?} ",
            "label_len={} first_label={:?} connects_sidecar={}",
        ),
        details.channel_id,
        details.endpoint,
        details.existing,
        details.existing_actor_numeric_id,
        details.existing_claim_meta_arc,
        details.new_claimant,
        details.new_claimant_actor_numeric_id,
        details.new_claim_arc_ptr,
        meta.partner,
        meta.bundle_index,
        meta.labels.len(),
        meta.labels.first().copied(),
        meta.connects_sidecar,
    );
    #[cfg(test)]
    debug!(
        target: "steady_state::telemetry::dot",
        concat!(
            "dot edge endpoint conflict ",
            "channel_id={} endpoint={} existing_actor={:?} existing_actor_id={:?} existing_first_arc_ptr={:?} ",
            "new_actor={:?} new_actor_id={} new_claim_arc_ptr={:#x} ",
            "partner={:?} bundle_index={:?} ",
            "label_len={} first_label={:?} connects_sidecar={}",
        ),
        details.channel_id,
        details.endpoint,
        details.existing,
        details.existing_actor_numeric_id,
        details.existing_claim_meta_arc,
        details.new_claimant,
        details.new_claimant_actor_numeric_id,
        details.new_claim_arc_ptr,
        meta.partner,
        meta.bundle_index,
        meta.labels.len(),
        meta.labels.first().copied(),
        meta.connects_sidecar,
    );
    trace!(
        target: "steady_state::telemetry::dot",
        "dot edge endpoint conflict meta.labels={:?}",
        meta.labels,
    );
}

/// Applies one channel's metadata into [`DotState::edges`] (grow slot, assign `from`/`to`, merge labels, maybe init stats).
///
/// Returns [`Some`] when a **different** actor already claimed the same endpoint for this channel id (a warning is emitted).
///
/// Behaviour matches the legacy `define_unified_edges` per-item loop—including continuing with label merge and stats refresh
/// after a conflict warning.
#[must_use]
// ss[impl telemetry.dot-export+2]
pub(crate) fn apply_channel_to_unified_edges(
    local_state: &mut DotState,
    actor_ident: ActorIdentity,
    meta: &Arc<ChannelMetaData>,
    role: ChannelEdgeRole,
    frame_rate_ms: u64,
) -> Option<EdgeEndpointConflict> {
    let idx = meta.id;

    if idx.ge(&local_state.edges.len()) {
        local_state.edges.resize_with(idx + 1, placeholder_edge_slot);
    }

    let edge = &mut local_state.edges[idx];
    assert!(edge.id == idx || edge.id == usize::MAX);
    edge.id = idx;

    let mut conflict = None;

    match role {
        ChannelEdgeRole::SetsEdgeTo => {
            if edge.to.is_none() {
                edge.to = Some(actor_ident.label);
                edge.diag_to_claim_actor_id = Some(actor_ident.id);
                edge.diag_to_claim_meta_arc = Some(Arc::as_ptr(meta) as usize);
            } else if !Some(actor_ident.label).eq(&edge.to) {
                let existing = edge.to.expect("internal error edge.to invariant");
                let details = EdgeEndpointConflict {
                    channel_id: idx,
                    endpoint: role.as_endpoint_str(),
                    existing,
                    existing_actor_numeric_id: edge.diag_to_claim_actor_id,
                    existing_claim_meta_arc: edge.diag_to_claim_meta_arc,
                    new_claimant: actor_ident.label,
                    new_claimant_actor_numeric_id: actor_ident.id,
                    new_claim_arc_ptr: Arc::as_ptr(meta) as usize,
                };
                log_endpoint_conflict(&details, meta);
                conflict = Some(details);
            }
        }
        ChannelEdgeRole::SetsEdgeFrom => {
            if edge.from.is_none() {
                edge.from = Some(actor_ident.label);
                edge.diag_from_claim_actor_id = Some(actor_ident.id);
                edge.diag_from_claim_meta_arc = Some(Arc::as_ptr(meta) as usize);
            } else if !Some(actor_ident.label).eq(&edge.from) {
                let existing = edge.from.expect("internal error edge.from invariant");
                let details = EdgeEndpointConflict {
                    channel_id: idx,
                    endpoint: role.as_endpoint_str(),
                    existing,
                    existing_actor_numeric_id: edge.diag_from_claim_actor_id,
                    existing_claim_meta_arc: edge.diag_from_claim_meta_arc,
                    new_claimant: actor_ident.label,
                    new_claimant_actor_numeric_id: actor_ident.id,
                    new_claim_arc_ptr: Arc::as_ptr(meta) as usize,
                };
                log_endpoint_conflict(&details, meta);
                conflict = Some(details);
            }
        }
    }

    let mut labels_to_add: Vec<&'static str> = Vec::new();
    for label in meta.labels.iter().copied() {
        if !edge.ctl_labels.contains(&label) && !labels_to_add.contains(&label) {
            labels_to_add.push(label);
        }
    }
    for label in labels_to_add {
        edge.ctl_labels.push(label);
    }

    if let Some(node_from) = edge.from {
        if let Some(node_to) = edge.to {
            if edge.stats_computer.capacity == 0 {
                edge.stats_computer
                    .init(meta, node_from, node_to, frame_rate_ms);
            }
            edge.sidecar = meta.connects_sidecar;
            edge.partner = meta.partner;
            edge.bundle_index = meta.bundle_index;
        }
    }

    conflict
}

#[cfg(test)]
// ss[related telemetry.dot-export+2]
mod unify_edge_tests {
    // ss[related philosophy.structural-hierarchy]
    use super::*;
    // ss[related philosophy.structural-hierarchy]
    use crate::ss_proptest;
    // ss[related telemetry.dot-export+2]
    use crate::graph_liveliness::ActorIdentity;

    // ss[related telemetry.dot-export+2]
    fn meta_with_id_labels(id: usize, labels: Vec<&'static str>) -> Arc<ChannelMetaData> {
        Arc::new(ChannelMetaData {
            id,
            labels,
            capacity: 8,
            display_labels: false,
            line_expansion: 0.0,
            show_type: None,
            refresh_rate_in_bits: 0,
            window_bucket_in_bits: 0,
            percentiles_filled: vec![],
            percentiles_rate: vec![],
            percentiles_latency: vec![],
            std_dev_inflight: vec![],
            std_dev_consumed: vec![],
            std_dev_latency: vec![],
            trigger_rate: vec![],
            trigger_filled: vec![],
            trigger_latency: vec![],
            avg_filled: false,
            avg_rate: false,
            avg_latency: false,
            min_filled: false,
            max_filled: false,
            min_rate: false,
            max_rate: false,
            min_latency: false,
            max_latency: false,
            connects_sidecar: false,
            partner: Some("partner_x"),
            bundle_index: Some(2),
            type_byte_count: 4,
            show_total: false,
            girth: 1,
            show_memory: false,
            ring_slot_byte_count: 4,
            dynamic_per_slot_estimate: None,
        })
    }

    // ss[related telemetry.dot-export+2]
    use proptest::prelude::*;

    ss_proptest! {

        /// Property: conflict endpoint labels are the DOT `to` / `from` strings, not empty placeholders.
        #[test]
        // ss[verify telemetry.dot-export+2]
        // ss[verify verify.process.proptest]
        // ss[verify verify.process.mutants]
        fn proptest_channel_edge_role_endpoint_str(is_to in prop::bool::ANY) {
            let role = if is_to {
                ChannelEdgeRole::SetsEdgeTo
            } else {
                ChannelEdgeRole::SetsEdgeFrom
            };
            let expected = if is_to { "to" } else { "from" };
            prop_assert_eq!(role.as_endpoint_str(), expected);
        }

        /// Property: placeholder slots are unused sentinels with visible grey ink (not Edge::default).
        #[test]
        // ss[verify telemetry.dot-export+2]
        // ss[verify verify.process.proptest]
        // ss[verify verify.process.mutants]
        fn proptest_placeholder_edge_slot_is_unused_grey(_unit in Just(())) {
            let e = placeholder_edge_slot();
            prop_assert_eq!(e.id, usize::MAX);
            prop_assert_eq!(e.from, None);
            prop_assert_eq!(e.to, None);
            prop_assert!(!e.sidecar);
            prop_assert_eq!(e.color, "grey");
            prop_assert_eq!(e.pen_width, EDGE_PEN_WIDTH.to_string());
            prop_assert_eq!(e.saturation_score, 0.0);
            prop_assert!(e.display_label.is_empty());
            prop_assert!(e.metric_text.is_empty());
            prop_assert_eq!(e.partner, None);
            prop_assert_eq!(e.bundle_index, None);
        }

        /// Property: stats init runs once both endpoints exist (`capacity == 0` is the uninitialized sentinel).
        #[test]
        // ss[verify telemetry.dot-export+2]
        // ss[verify verify.process.proptest]
        // ss[verify verify.process.mutants]
        fn proptest_stats_init_when_both_endpoints_exist(channel_id in 0usize..8) {
            let _lock = EDGE_DIAG_MUTEX.lock().expect("edge diag mutex poisoned");
            let mut st = DotState::default();
            let tx = ActorIdentity::new(11, "tx", None);
            let rx = ActorIdentity::new(12, "rx", None);
            let meta = meta_with_id_labels(channel_id, vec!["wire"]);
            let _ = apply_channel_to_unified_edges(&mut st, tx, &meta, ChannelEdgeRole::SetsEdgeFrom, 1000);
            let _ = apply_channel_to_unified_edges(&mut st, rx, &meta, ChannelEdgeRole::SetsEdgeTo, 1000);
            let edge = &st.edges[channel_id];
            prop_assert_eq!(edge.stats_computer.capacity, 8);
            prop_assert_eq!(edge.from, Some(tx.label));
            prop_assert_eq!(edge.to, Some(rx.label));
            prop_assert_eq!(edge.partner, Some("partner_x"));
            prop_assert_eq!(edge.bundle_index, Some(2));
        }

        /// Property: channel labels merge by first-seen identity; the `!contains` filter must keep new tags.
        #[test]
        // ss[verify telemetry.dot-export+2]
        // ss[verify verify.process.proptest]
        // ss[verify verify.process.mutants]
        fn proptest_ctl_labels_merged_uniquely(
            first_idx in prop::collection::vec(0usize..4, 0..6),
            second_idx in prop::collection::vec(0usize..4, 0..6),
        ) {
            const POOL: [&'static str; 4] = ["alpha", "beta", "gamma", "delta"];
            let first: Vec<&'static str> = first_idx.iter().map(|&i| POOL[i]).collect();
            let second: Vec<&'static str> = second_idx.iter().map(|&i| POOL[i]).collect();
            let _lock = EDGE_DIAG_MUTEX.lock().expect("edge diag mutex poisoned");
            let mut st = DotState::default();
            let actor = ActorIdentity::new(1, "labeller", None);
            let m1 = meta_with_id_labels(3, first.clone());
            let m2 = meta_with_id_labels(3, second.clone());
            let _ = apply_channel_to_unified_edges(&mut st, actor, &m1, ChannelEdgeRole::SetsEdgeTo, 1000);
            let _ = apply_channel_to_unified_edges(&mut st, actor, &m2, ChannelEdgeRole::SetsEdgeTo, 1000);
            let edge = &st.edges[3];
            let mut seen = std::collections::HashSet::new();
            for lab in &edge.ctl_labels {
                prop_assert!(seen.insert(*lab), "duplicate ctl_label {}", lab);
            }
            for lab in first.iter().chain(second.iter()) {
                prop_assert!(edge.ctl_labels.contains(lab));
            }
        }

        /// Property: at most one SetsEdgeTo and one SetsEdgeFrom claimant per channel id.
        #[test]
        // ss[verify telemetry.dot-export+2]
        // ss[verify verify.process.proptest]
        fn proptest_at_most_one_endpoint_per_channel(
            claims in prop::collection::vec(
                (0usize..32, 1usize..500, prop::bool::ANY),
                1..24,
            ),
        ) {
            let _lock = EDGE_DIAG_MUTEX.lock().expect("edge diag mutex poisoned");
            EDGE_CONFLICT_DIAG_COUNT.store(0, Ordering::Relaxed);
            let mut st = DotState::default();
            let mut to_owner: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
            let mut from_owner: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();

            for (channel_id, actor_id, is_to) in claims {
                let role = if is_to { ChannelEdgeRole::SetsEdgeTo } else { ChannelEdgeRole::SetsEdgeFrom };
                let actor = ActorIdentity::new(actor_id, "actor", Some(actor_id));
                let meta = meta_with_id_labels(channel_id, vec![]);
                let conflict = apply_channel_to_unified_edges(&mut st, actor, &meta, role, 1000);

                match role {
                    ChannelEdgeRole::SetsEdgeTo => {
                        if let Some(&existing) = to_owner.get(&channel_id) {
                            if existing != actor_id {
                                prop_assert!(conflict.is_some());
                            } else {
                                prop_assert!(conflict.is_none());
                            }
                        } else {
                            prop_assert!(conflict.is_none());
                            to_owner.insert(channel_id, actor_id);
                        }
                    }
                    ChannelEdgeRole::SetsEdgeFrom => {
                        if let Some(&existing) = from_owner.get(&channel_id) {
                            if existing != actor_id {
                                prop_assert!(conflict.is_some());
                            } else {
                                prop_assert!(conflict.is_none());
                            }
                        } else {
                            prop_assert!(conflict.is_none());
                            from_owner.insert(channel_id, actor_id);
                        }
                    }
                }
            }

            for (id, edge) in st.edges.iter().enumerate() {
                if edge.id == usize::MAX {
                    continue;
                }
                if edge.to.is_some() && edge.from.is_some() {
                    prop_assert_eq!(edge.id, id);
                }
            }
        }
    }

    // ss[verify telemetry.dot-export+2]
    #[test]
    // ss[related philosophy.structural-hierarchy]
    fn default_channel_meta_id_zero_collides_by_design() {
        let _lock = EDGE_DIAG_MUTEX.lock().expect("edge diag mutex poisoned");
        EDGE_CONFLICT_DIAG_COUNT.store(0, Ordering::Relaxed);
        let mut st = DotState::default();
        let m1 = Arc::new(ChannelMetaData::default());
        let m2 = Arc::new(ChannelMetaData::default());
        let alice = ActorIdentity::new(801, "alice", None);
        let bob = ActorIdentity::new(802, "bob", None);
        assert!(
            apply_channel_to_unified_edges(&mut st, alice, &m1, ChannelEdgeRole::SetsEdgeTo, 1).is_none()
        );
        let c = apply_channel_to_unified_edges(&mut st, bob, &m2, ChannelEdgeRole::SetsEdgeTo, 1);
        assert!(c.is_some());
        assert_eq!(EDGE_CONFLICT_DIAG_COUNT.load(Ordering::Relaxed), 1);
        let c = c.unwrap();
        assert_eq!(c.channel_id, 0);
        assert_eq!(c.endpoint, "to");
    }
}
