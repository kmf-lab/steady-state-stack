//! `PartneredEdge`: one joined edge that stands for a group of partnered channels in the DOT output.

// ss[related telemetry.dot-export+2]
use crate::ActorName;

// ss[impl telemetry.dot-export+2]
pub(crate) struct PartneredEdge {
    // ss[impl telemetry.dot-export+2]
    pub(crate) from: Option<ActorName>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) to: Option<ActorName>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) lane_rgbs: Vec<(u32, u32, u32)>,
    /// Resolved edge colors (after triggers), one per lane — for tooltip histograms.
    // ss[impl telemetry.dot-export+2]
    pub(crate) lane_colors: Vec<&'static str>,
    /// Whole-percent avg fill per lane (`None` if disabled or no window sample).
    // ss[impl telemetry.dot-export+2]
    pub(crate) avg_fill_per_lane: Vec<Option<u8>>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) show_avg_filled_any: bool,
    // ss[impl telemetry.dot-export+2]
    pub(crate) summary_label: String,
    // ss[impl telemetry.dot-export+2]
    pub(crate) combined_type: String,
    // ss[impl telemetry.dot-export+2]
    pub(crate) partner_name: Option<&'static str>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) sub_capacities: Vec<usize>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) sidecar: bool,
    // ss[impl telemetry.dot-export+2]
    pub(crate) saturation_score: f64,
    // ss[impl telemetry.dot-export+2]
    pub(crate) tooltip: String,
    // ss[impl telemetry.dot-export+2]
    pub(crate) sub_totals: Vec<u128>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) ids: Vec<usize>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) ctl_labels: Vec<&'static str>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) pen_width: String,
    // ss[impl telemetry.dot-export+2]
    pub(crate) ring_memory_footprint: usize,
    // ss[impl telemetry.dot-export+2]
    pub(crate) dynamic_memory_footprint: usize,
    // ss[impl telemetry.dot-export+2]
    pub(crate) show_memory: bool,
    // ss[impl telemetry.dot-export+2]
    pub(crate) show_total: bool,
}
