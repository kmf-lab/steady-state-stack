//! Part of `core/src/dot/build.rs`: stage 3 of build_dot: emit each primary edge group (single edges or one bundle edge) into the DOT text.
//!
//! Why: ADR 000 keeps each source file small. `build_dot` calls this stage; the logic is unchanged.
//! Invariant: output bytes and order are the same as when the stage was inline in `build_dot`.

#[allow(unused_imports)]
use super::*;

// ss[impl telemetry.dot-export+2]
pub(super) fn emit_primary_groups(
    state: &DotState,
    primary_groups: &HashMap<PrimaryGroupKey, Vec<PartneredEdge>>,
    frames: &mut DotGraphFrames,
) {
    let dot_graph = &mut frames.active_graph;
    // Sort keys to ensure deterministic DOT output
    let mut sorted_primary: Vec<_> = primary_groups.keys().collect();
    sorted_primary.sort();

    for p_key in sorted_primary {
        let edges = &primary_groups[p_key];

        if edges.len() < state.bundle_floor_size {
            for pe in edges {
                hex_color_average_into(&mut frames.hex_line, &pe.lane_rgbs);

                render_edge_internal(
                    dot_graph,
                    p_key.from_name.unwrap_or("unknown"),
                    p_key.from_suffix,
                    p_key.to_name.unwrap_or("unknown"),
                    p_key.to_suffix,
                    &pe.summary_label,
                    &frames.hex_line,
                    &pe.pen_width,
                    "",
                    p_key.sidecar,
                    "",
                    "",
                    &pe.tooltip,
                    &mut frames.dot_scratch,
                );
            }
        } else {
            // Render as Bundle
            let n = edges.len();
            let total_channels: usize = edges.iter().map(|e| e.ids.len()).sum();
            let sum_traffic: f64 = edges
                .iter()
                .map(|e| e.saturation_score * e.sub_capacities.iter().sum::<usize>() as f64)
                .sum();
            let bundle_capacity = (n as f64) * p_key.sub_capacities.iter().sum::<usize>() as f64;
            let _bundle_util = if bundle_capacity > 0.0 {
                (sum_traffic / bundle_capacity).clamp(0.0, 1.0)
            } else {
                0.0
            };

            // S-Tier: Element-wise summation of index-aligned totals
            let mut bundle_totals = vec![0u128; edges[0].sub_totals.len()];
            let mut total_ring_memory = 0usize;
            let mut total_dynamic_memory = 0usize;
            let mut show_mem = false;
            let mut bundle_memory_line = String::new();

            for pe in edges {
                for (i, val) in pe.sub_totals.iter().enumerate() {
                    bundle_totals[i] += val;
                }
                total_ring_memory += pe.ring_memory_footprint;
                total_dynamic_memory += pe.dynamic_memory_footprint;
                show_mem |= pe.show_memory;
            }

            let mut all_labels: Vec<&'static str> = edges
                .iter()
                .flat_map(|e| e.ctl_labels.iter().cloned())
                .collect();
            all_labels.sort();
            all_labels.dedup();

            let label_prefix = p_key.partner.unwrap_or("Bundle");
            let mut header = format!("{}: {}x", label_prefix, n);

            if show_mem {
                header.push(' ');
                crate::channel_stats_labels::format_memory_ring_dyn(
                    total_ring_memory as u128,
                    total_dynamic_memory as u128,
                    &mut header,
                );
                bundle_memory_line = String::from("Memory: ");
                crate::channel_stats_labels::format_memory_ring_dyn_prefixed(
                    "",
                    total_ring_memory as u128,
                    total_dynamic_memory as u128,
                    &mut bundle_memory_line,
                );
            }
            // FIX: Show comma-separated totals for each partner type in the bundle, not a single aggregated total
            if edges[0].show_total {
                header.push_str("\nTotals: ");
                for (i, total) in bundle_totals.iter().enumerate() {
                    if i > 0 {
                        header.push_str(", ");
                    }
                    crate::channel_stats_labels::format_compressed_u128(*total, &mut header);
                }
            }
            if edges.iter().any(|pe| pe.show_avg_filled_any) {
                frames.dot_scratch.clear();
                if total_channels > MAX_INLINE_AVG_FILL_LANES {
                    if let Some(m) = mean_avg_fill_percent(
                        edges.iter().flat_map(|pe| pe.avg_fill_per_lane.iter()),
                    ) {
                        let _ = write!(frames.dot_scratch, "{}% (mean, {} ch)", m, total_channels);
                    }
                } else {
                    let mut started = false;
                    for o in edges.iter().flat_map(|pe| pe.avg_fill_per_lane.iter()) {
                        if let Some(n) = o {
                            if *n == 0 {
                                continue; // skip idle/cold lanes (0% fill)
                            }
                            if !started {
                                started = true;
                            } else {
                                frames.dot_scratch.push_str(", ");
                            }
                            let _ = write!(frames.dot_scratch, "{}%", n);
                        }
                    }
                }
                if !frames.dot_scratch.is_empty() {
                    header.push_str("\nAvg fill: ");
                    header.push_str(&frames.dot_scratch);
                }
            }
            if !p_key.type_name.is_empty() {
                header.push_str("\n");
                header.push_str(&p_key.type_name);
            }
            all_labels.iter().for_each(|l| {
                header.push(' ');
                header.push_str(l);
            });

            let mut bundle_tooltip = format!("Bundle ({} chans in {} groups):", total_channels, n);
            // Add Window info to the top of the bundle tooltip
            if !edges[0].tooltip.is_empty() && edges[0].tooltip.starts_with("Window:") {
                if let Some(first_line) = edges[0].tooltip.split("\\n").next() {
                    bundle_tooltip.push_str("\\n");
                    bundle_tooltip.push_str(first_line);
                }
            }
            // Surface the summed memory footprint in the tooltip as well as the header
            if !bundle_memory_line.is_empty() {
                bundle_tooltip.push_str("\\n");
                bundle_tooltip.push_str(&bundle_memory_line);
            }

            if total_channels > MAX_INLINE_AVG_FILL_LANES {
                // Large bundle tooltip - show summary, but no total volume or avg saturation
                let _ = write!(bundle_tooltip, "\\nSummary: {} channels", total_channels);
            } else {
                if p_key.sub_capacities.len() > 1 {
                    bundle_tooltip.push_str("\\n Capacities: (");
                    for (i, cap) in p_key.sub_capacities.iter().enumerate() {
                        if i > 0 {
                            bundle_tooltip.push_str(", ");
                        }
                        crate::channel_stats_labels::format_compressed_u128(
                            *cap as u128,
                            &mut bundle_tooltip,
                        );
                    }
                    bundle_tooltip.push_str(")");
                }
                for e in edges.iter() {
                    // Skip the Window line if it was already added to the bundle header
                    let entry_tooltip = if e.tooltip.starts_with("Window:") {
                        e.tooltip.splitn(2, "\\n").nth(1).unwrap_or(&e.tooltip)
                    } else {
                        &e.tooltip
                    };
                    bundle_tooltip.push_str("\\n");
                    bundle_tooltip.push_str(entry_tooltip);
                }
            }

            let flat_lane_colors: Vec<&'static str> = edges
                .iter()
                .flat_map(|pe| pe.lane_colors.iter().copied())
                .collect();
            if !flat_lane_colors.is_empty() {
                format_lane_color_histogram_into(
                    &mut frames.lane_color_counts,
                    &mut frames.dot_scratch,
                    &flat_lane_colors,
                );
                let _ = write!(bundle_tooltip, "\\n{}", frames.dot_scratch);
            }

            let is_partnered = p_key.partner.is_some();
            let pen_width = if is_partnered {
                PARTNER_BUNDLE_PEN_WIDTH
            } else {
                BUNDLE_PEN_WIDTH
            };

            let all_rgbs: Vec<(u32, u32, u32)> = edges
                .iter()
                .flat_map(|pe| pe.lane_rgbs.iter().cloned())
                .collect();
            hex_color_average_into(&mut frames.hex_line, &all_rgbs);

            render_edge_internal(
                dot_graph,
                p_key.from_name.unwrap_or("unknown"),
                p_key.from_suffix,
                p_key.to_name.unwrap_or("unknown"),
                p_key.to_suffix,
                &header,
                &frames.hex_line,
                pen_width,
                ", style=\"bold,dashed\"",
                p_key.sidecar,
                "",
                "",
                &bundle_tooltip,
                &mut frames.dot_scratch,
            );
        }
    }
}
