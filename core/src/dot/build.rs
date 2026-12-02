//! Builds the DOT text of the live graph from the current node and edge state for each telemetry frame.

// ss[related telemetry.dot-export+2]
use std::collections::{BTreeMap, HashMap};
// ss[impl telemetry.dot-export+2]
use std::fmt::Write;

// ss[impl platform.ringbuf-pin]
use bytes::{BufMut, BytesMut};

// ss[impl telemetry.dot-export+2]
use crate::channel_stats::FilledVisualMode;
// ss[impl platform.ringbuf-pin]
use crate::dot_edge::Edge;
// ss[impl telemetry.dot-export+2]
use crate::ActorName;

// ss[impl platform.ringbuf-pin]
use super::colors::{actor_fillcolor_hex_into, color_to_rgb};
// ss[impl telemetry.dot-export+2]
use super::escape::escape_node_tooltip_text;
// ss[impl telemetry.dot-export+2]
use super::format::{
    append_channel_fill_tooltip, format_avg_fill_rollup_line_into, format_lane_color_histogram_into,
    hex_color_average_into, mean_avg_fill_percent,
};
// ss[impl platform.ringbuf-pin]
use super::frames::DotGraphFrames;
// ss[impl telemetry.dot-export+2]
use super::keys::{PartnerKey, PrimaryGroupKey};
// ss[impl telemetry.dot-export+2]
use super::partnered::PartneredEdge;
// ss[impl platform.ringbuf-pin]
use super::render::render_edge_internal;
// ss[impl telemetry.dot-export+2]
use super::{
    BUNDLE_PEN_WIDTH, DOT_NODESEP, DOT_RANKSEP, DotState, MAX_INLINE_AVG_FILL_LANES,
    PARTNER_BUNDLE_PEN_WIDTH,
};

/// Emit `{rank=same}` for each base actor name that has two or more instances.
///
/// Under `rankdir=LR`, Graphviz places same-rank nodes in one column. Actors created with
/// `with_name_and_suffix("Worker", i)` share a column without a new builder API.
///
/// `connects_sidecar()` also emits pairwise `{rank=same}` (same mechanism, intentional).
/// Graphviz ranks are **transitive**: if a sidecar edge ties one sibling into another actor,
/// that partner can join the shared-name column. Using code owns naming and which edges are
/// sidecar so the diagram stays readable — Steady State will not exclude sidecar endpoints
/// from same-name groups.
// ss[impl platform.ringbuf-pin]
fn emit_same_name_rank_columns(dot_graph: &mut BytesMut, state: &DotState) {
    let mut by_name: BTreeMap<&'static str, Vec<ActorName>> = BTreeMap::new();
    for node in state.nodes.iter().filter(|n| n.id.is_some()) {
        if let Some(id) = node.id {
            by_name.entry(id.name).or_default().push(id);
        }
    }
    for (_name, mut members) in by_name {
        if members.len() < 2 {
            continue;
        }
        // Stable order: Some(suffix) ascending, then suffix-less names.
        members.sort_by(|a, b| match (a.suffix, b.suffix) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
        // Deduplicate identical ActorName entries if the node list ever repeats an id.
        members.dedup();
        if members.len() < 2 {
            continue;
        }

        dot_graph.put_slice(b"{rank=same;");
        for m in &members {
            dot_graph.put_slice(b" \"");
            dot_graph.put_slice(m.name.as_bytes());
            if let Some(s) = m.suffix {
                dot_graph.put_slice(itoa::Buffer::new().format(s).as_bytes());
            }
            dot_graph.put_slice(b"\"");
        }
        dot_graph.put_slice(b"}\n");
    }
}

/// Builds the DOT graph from the current state.
///
/// # Arguments
///
/// * `state` - THE current metric state.
/// * `frames` - Working buffers including the DOT output (`active_graph`).
// ss[impl platform.ringbuf-pin]
pub(crate) fn build_dot(state: &DotState, frames: &mut DotGraphFrames) {
    frames.active_graph.clear(); // Clear the buffer for reuse
    let dot_graph = &mut frames.active_graph;

    dot_graph.put_slice(b"digraph G {\nrankdir=");
    dot_graph.put_slice("LR".as_bytes());
    dot_graph.put_slice(b";\n");

    // Graphviz `dot` has no gravity; these two attributes are the layout tightness.
    dot_graph.put_slice(b"graph [nodesep=");
    dot_graph.put_slice(DOT_NODESEP.as_bytes());
    dot_graph.put_slice(b", ranksep=");
    dot_graph.put_slice(DOT_RANKSEP.as_bytes());
    dot_graph.put_slice(b"];\n");
    dot_graph.put_slice(b"node [margin=0.1];\n"); // Gap around text inside the circle

    dot_graph.put_slice(b"node [style=filled, fillcolor=white, fontcolor=black, fontname=Helvetica, fontsize=14];\n");
    dot_graph.put_slice(b"edge [color=white, fontcolor=white, fontname=Helvetica, fontsize=12];\n");
    dot_graph.put_slice(b"graph [bgcolor=black];\n");

    state
        .nodes
        .iter()
        .filter(|n| {
            // Only fully defined nodes, some may be in the process of being defined
            n.id.is_some()
        })
        .for_each(|node| {
            dot_graph.put_slice(b"\"");

            if let Some(f) = node.id {
                dot_graph.put_slice(f.name.as_bytes());
                if let Some(s) = f.suffix {
                    dot_graph.put_slice(itoa::Buffer::new().format(s).as_bytes());
                }
            } else {
                dot_graph.put_slice(b"No Name");
            }

            dot_graph.put_slice(b"\" [label=\"");
            dot_graph.put_slice(node.display_label.as_bytes());
            if !node.tooltip.is_empty() {
                dot_graph.put_slice(b"\", tooltip=\"");
                escape_node_tooltip_text(&mut frames.dot_scratch, &node.tooltip);
                dot_graph.put_slice(frames.dot_scratch.as_bytes());
            }
            if !node.color.is_empty() {
                dot_graph.put_slice(b"\", color=\"");
                dot_graph.put_slice(node.color.as_bytes());
            }
            actor_fillcolor_hex_into(
                &mut frames.hex_line,
                if node.color.is_empty() {
                    ""
                } else {
                    node.color
                },
            );
            dot_graph.put_slice(b"\", fillcolor=\"");
            dot_graph.put_slice(frames.hex_line.as_bytes());
            dot_graph.put_slice(b"\", penwidth=");
            dot_graph.put_slice(node.pen_width.as_bytes());
            dot_graph.put_slice(b" ");

            if let Some(remote) = &node.remote_details {
                dot_graph.put_slice(b"/* remote_ips='");
                dot_graph.put_slice(remote.ips.as_bytes());
                dot_graph.put_slice(b"', match_on='");
                dot_graph.put_slice(remote.match_on.as_bytes());
                dot_graph.put_slice(b"', direction='");
                dot_graph.put_slice(remote.direction.as_bytes());
                dot_graph.put_slice(b"', tech='");
                dot_graph.put_slice(remote.tech.as_bytes());
                dot_graph.put_slice(b"' */");
            };
            dot_graph.put_slice(b"];\n");
        });

    // Same base name + distinct suffixes → one LR column (tighter packing).
    emit_same_name_rank_columns(dot_graph, state);

    // Stage 1: Partnering
    let mut partner_groups: BTreeMap<PartnerKey, Vec<&Edge>> = BTreeMap::new();
    for edge in state
        .edges
        .iter()
        .filter(|e| e.id != usize::MAX && e.from.is_some() && e.to.is_some())
    {
        let key = PartnerKey {
            from: edge.from.map(|n| (n.name, n.suffix)),
            to: edge.to.map(|n| (n.name, n.suffix)),
            partner: edge.partner,
            bundle_index: edge.bundle_index,
            edge_id: if edge.partner.is_none() {
                Some(edge.id)
            } else {
                None
            },
        };
        partner_groups.entry(key).or_default().push(edge);
    }

    let partnered_edges = partner_stage(state, partner_groups, frames);

    // Stage 2: Aggregation
    let mut primary_groups: HashMap<PrimaryGroupKey, Vec<PartneredEdge>> = HashMap::new();
    for pe in partnered_edges {
        let key = PrimaryGroupKey {
            from_name: pe.from.map(|f| f.name),
            from_suffix: pe.from.and_then(|f| f.suffix),
            to_name: pe.to.map(|f| f.name),
            to_suffix: pe.to.and_then(|f| f.suffix),
            sub_capacities: pe.sub_capacities.clone(),
            type_name: pe.combined_type.clone(),
            sidecar: pe.sidecar,
            partner: pe.partner_name,
        };
        primary_groups.entry(key).or_default().push(pe);
    }

    emit_primary_groups(state, &primary_groups, frames);
    frames.active_graph.put_slice(b"}\n");
}

#[path = "build_partner.rs"]
mod build_partner;
use build_partner::partner_stage;

#[path = "build_emit.rs"]
mod build_emit;
use build_emit::emit_primary_groups;
