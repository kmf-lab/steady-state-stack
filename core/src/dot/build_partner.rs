//! Part of `core/src/dot/build.rs`: stage 1 of build_dot: merge partner channels into one PartneredEdge each (labels, tooltips, colors).
//!
//! Why: ADR 000 keeps each source file small. `build_dot` calls this stage; the logic is unchanged.
//! Invariant: output bytes and order are the same as when the stage was inline in `build_dot`.

#[allow(unused_imports)]
use super::*;

// ss[impl telemetry.dot-export+2]
pub(super) fn partner_stage(
    state: &DotState,
    partner_groups: BTreeMap<PartnerKey, Vec<&Edge>>,
    frames: &mut DotGraphFrames,
) -> Vec<PartneredEdge> {
    let mut partnered_edges = Vec::new();
    for (_, mut edges) in partner_groups {
        // S-Tier: Sort edges by type name to ensure index-aligned vectors are stable across the bundle
        edges.sort_by_key(|e| e.stats_computer.show_type.unwrap_or(""));

        let first = edges[0];
        let is_partnered = first.partner.is_some();
        let mut lane_rgbs = Vec::new();
        let mut type_list = Vec::new();
        let mut ctl_labels = Vec::new();
        let mut ids = Vec::new();
        let mut tooltip = String::new();

        // Add Window info to the top of the tooltip if active
        if !first.stats_computer.time_label.is_empty() {
            let _ = write!(tooltip, "Window: {}\n", first.stats_computer.time_label);
        }

        let mut sum_saturation = 0.0;
        let mut sub_capacities = Vec::with_capacity(edges.len());
        let mut sub_totals = Vec::with_capacity(edges.len());
        let mut sum_total_consumed = 0u128;
        let mut ring_memory_footprint = 0;
        let mut dynamic_memory_footprint = 0;
        let mut show_memory = false;
        let mut lane_colors = Vec::with_capacity(edges.len());
        let mut avg_fill_per_lane = Vec::with_capacity(edges.len());

        let is_large_bundle = edges.len() > MAX_INLINE_AVG_FILL_LANES;

        for e in edges.iter() {
            lane_rgbs.push(color_to_rgb(e.color));
            lane_colors.push(e.color);
            avg_fill_per_lane.push(e.stats_computer.avg_filled_whole_percent());

            let short_type = e.stats_computer.show_type.unwrap_or("");
            if !short_type.is_empty() {
                type_list.push(short_type);
            }
            sub_capacities.push(e.stats_computer.capacity);
            sub_totals.push(e.stats_computer.total_consumed);
            ring_memory_footprint += e.stats_computer.ring_memory_footprint;
            dynamic_memory_footprint += e.stats_computer.dynamic_memory_footprint;
            show_memory |= e.stats_computer.show_memory;

            if !is_large_bundle {
                let _ = write!(
                    tooltip,
                    "CH#{}: {}\n",
                    e.id,
                    if short_type.is_empty() {
                        "Data"
                    } else {
                        short_type
                    }
                );
                tooltip.push_str(" Capacity: ");
                crate::channel_stats_labels::format_compressed_u128(
                    e.stats_computer.capacity as u128,
                    &mut tooltip,
                );
                // Per-lane memory footprint when the channel opted into memory display
                if e.stats_computer.show_memory {
                    tooltip.push_str("\n Ring: ");
                    crate::channel_stats_labels::format_memory_bytes_u128(
                        e.stats_computer.ring_memory_footprint as u128,
                        &mut tooltip,
                    );
                    tooltip.push_str(" ring");
                    if e.stats_computer.dynamic_memory_footprint > 0 {
                        tooltip.push_str("\n Dyn: ");
                        crate::channel_stats_labels::format_memory_bytes_u128(
                            e.stats_computer.dynamic_memory_footprint as u128,
                            &mut tooltip,
                        );
                        tooltip.push_str(" dyn");
                    }
                }
                // FIX: Show Total (cumulative) on tooltip to match edge label
                tooltip.push_str("\n Total: ");
                crate::channel_stats_labels::format_compressed_u128(
                    e.stats_computer.total_consumed,
                    &mut tooltip,
                );
                append_channel_fill_tooltip(&mut tooltip, &e.stats_computer, e.saturation_score);
            }

            ids.push(e.id);
            sum_saturation += e.saturation_score;
            sum_total_consumed += e.stats_computer.total_consumed;

            for &l in &e.ctl_labels {
                if !ctl_labels.contains(&l) {
                    ctl_labels.push(l);
                }
            }
        }

        // Only show avg fill if at least one lane has a non-zero value (skip idle/cold channels).
        let show_avg_filled_any = avg_fill_per_lane.iter().any(|o| o.map_or(false, |v| v > 0));

        if !is_large_bundle && !lane_colors.is_empty() {
            format_lane_color_histogram_into(
                &mut frames.lane_color_counts,
                &mut frames.dot_scratch,
                &lane_colors,
            );
            let _ = write!(tooltip, "{}\n", frames.dot_scratch);
        }

        if is_large_bundle {
            let _ = write!(tooltip, "Summary: {} channels\n", edges.len());

            // Total volume across all channels
            let _ = write!(tooltip, "Total: ");
            crate::channel_stats_labels::format_compressed_u128(sum_total_consumed, &mut tooltip);
            tooltip.push('\n');

            // Capacity range
            let cap_min = sub_capacities.iter().copied().min().unwrap_or(0);
            let cap_max = sub_capacities.iter().copied().max().unwrap_or(0);
            if cap_min == cap_max {
                let _ = write!(tooltip, "Capacity: ");
                crate::channel_stats_labels::format_compressed_u128(cap_min as u128, &mut tooltip);
                tooltip.push('\n');
            } else {
                let _ = write!(tooltip, "Capacity: ");
                crate::channel_stats_labels::format_compressed_u128(cap_min as u128, &mut tooltip);
                tooltip.push_str("–");
                crate::channel_stats_labels::format_compressed_u128(cap_max as u128, &mut tooltip);
                tooltip.push('\n');
            }

            // Mean avg fill
            if let Some(m) = mean_avg_fill_percent(avg_fill_per_lane.iter()) {
                let _ = write!(tooltip, "Avg fill: {}% (mean)\n", m);
            }

            // Mean saturation
            let mean_sat = (sum_saturation / edges.len() as f64 * 100.0) as usize;
            let _ = write!(tooltip, "Saturation: {}% (mean)\n", mean_sat);

            // Memory footprint
            if show_memory {
                tooltip.push_str("Ring: ");
                crate::channel_stats_labels::format_memory_bytes_u128(
                    ring_memory_footprint as u128,
                    &mut tooltip,
                );
                tooltip.push_str(" ring");
                if dynamic_memory_footprint > 0 {
                    tooltip.push_str("\nDyn: ");
                    crate::channel_stats_labels::format_memory_bytes_u128(
                        dynamic_memory_footprint as u128,
                        &mut tooltip,
                    );
                    tooltip.push_str(" dyn");
                }
                tooltip.push('\n');
            }

            // Lane color histogram
            if !lane_colors.is_empty() {
                format_lane_color_histogram_into(
                    &mut frames.lane_color_counts,
                    &mut frames.dot_scratch,
                    &lane_colors,
                );
                let _ = write!(tooltip, "{}\n", frames.dot_scratch);
            }
        }

        let combined_type = type_list.join("/");

        // Multi-lane avg fill: rebuild first lane's label without "Avg filled" line, then append comma rollup.
        // When all lanes are idle (0% fill / no sample), suppress the individual avg fill line too.
        let mut summary_label = if edges.len() > 1 {
            let mut body = String::new();
            let mut dummy_metric = String::new();
            first.stats_computer.append_visual_metric_lines(
                &mut body,
                &mut dummy_metric,
                FilledVisualMode::SuppressAvgOnly,
            );
            if show_avg_filled_any {
                format_avg_fill_rollup_line_into(&mut frames.dot_scratch, &edges);
                body.push_str(frames.dot_scratch.trim_end_matches('\n'));
            }
            body
        } else {
            first.display_label.clone()
        };

        // CRITICAL: For partnered edges, we must preserve the display_label which contains the
        // rate/filled metrics computed by ChannelStatsComputer. The partner info is prepended
        // to the existing label rather than replacing it entirely.
        if is_partnered {
            // Prepend partner identifier to the existing label, don't replace it
            let partner_header = format!(
                "{} [{}]",
                first.partner.unwrap(),
                first.bundle_index.unwrap_or(0)
            );

            // Build partner info line with memory if needed
            let mut partner_info = partner_header;
            if show_memory {
                partner_info.push(' ');
                crate::channel_stats_labels::format_memory_ring_dyn(
                    ring_memory_footprint as u128,
                    dynamic_memory_footprint as u128,
                    &mut partner_info,
                );
            }

            // Combine: Partner info first, then original label (which contains rate/fill from ChannelStatsComputer)
            // This ensures avg_rate and other dynamic metrics are preserved on the label
            summary_label = format!("{}\n{}", partner_info, summary_label.trim_end_matches('\n'));
        } else if edges.len() == 1 && show_memory {
            // Single, non-partnered channel opted into memory display: append its
            // reserved buffer footprint to the edge label, matching the partnered
            // header format `(N B)`.
            let mut mem_info = String::from("Memory: ");
            crate::channel_stats_labels::format_memory_ring_dyn_prefixed(
                "",
                first.stats_computer.ring_memory_footprint as u128,
                first.stats_computer.dynamic_memory_footprint as u128,
                &mut mem_info,
            );
            summary_label = format!("{}\n{}", summary_label.trim_end_matches('\n'), mem_info);
        }

        // FIX: Always show the total(s) on the edge label itself, not just in the tooltip.
        // For bundled edges that will be rendered individually (len < bundle_floor_size),
        // show all totals separated by commas. For single edges, show the total directly.
        // For large bundles (len >= bundle_floor_size), totals are handled in the bundle rendering section below.
        if first.stats_computer.show_total {
            let mut total_label = String::new();
            if edges.len() == 1 {
                // Single edge: show total directly
                total_label.push_str("Total: ");
                crate::channel_stats_labels::format_compressed_u128(
                    first.stats_computer.total_consumed,
                    &mut total_label,
                );
            } else if edges.len() < state.bundle_floor_size {
                // Bundled edges (but not large enough to be rendered as bundle): show all totals separated by commas
                total_label.push_str("Totals: ");
                for (i, total) in sub_totals.iter().enumerate() {
                    if i > 0 {
                        total_label.push_str(", ");
                    }
                    crate::channel_stats_labels::format_compressed_u128(*total, &mut total_label);
                }
            }
            // For large bundles (len >= bundle_floor_size), the totals are handled in the bundle rendering section below
            if !total_label.is_empty() {
                summary_label =
                    format!("{}{}\n", summary_label.trim_end_matches('\n'), total_label);
            }
        }

        partnered_edges.push(PartneredEdge {
            from: first.from,
            to: first.to,
            lane_rgbs,
            lane_colors,
            avg_fill_per_lane,
            show_avg_filled_any,
            summary_label,
            combined_type,
            partner_name: first.partner,
            sub_capacities,
            sidecar: first.sidecar,
            saturation_score: sum_saturation / edges.len() as f64,
            tooltip,
            sub_totals,
            ids,
            ctl_labels,
            pen_width: if is_partnered {
                PARTNER_BUNDLE_PEN_WIDTH.to_string()
            } else {
                first.pen_width.clone()
            },
            ring_memory_footprint,
            dynamic_memory_footprint,
            show_memory,
            show_total: first.stats_computer.show_total,
        });
    }
    partnered_edges
}
