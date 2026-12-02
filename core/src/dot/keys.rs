//! Keys that group bundle edges by their actor pair so that the DOT output can join them.

// ss[related telemetry.dot-export+2]
use std::hash::Hash;

#[derive(Hash, Eq, PartialEq, Debug, Clone, PartialOrd, Ord)]
// ss[related telemetry.dot-export+2]
pub(crate) struct PrimaryGroupKey {
    // ss[impl telemetry.dot-export+2]
    pub(crate) from_name: Option<&'static str>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) from_suffix: Option<usize>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) to_name: Option<&'static str>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) to_suffix: Option<usize>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) sub_capacities: Vec<usize>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) type_name: String,
    // ss[impl telemetry.dot-export+2]
    pub(crate) sidecar: bool,
    // ss[impl telemetry.dot-export+2]
    pub(crate) partner: Option<&'static str>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
// ss[related telemetry.dot-export+2]
pub(crate) struct PartnerKey {
    // ss[impl telemetry.dot-export+2]
    pub(crate) from: Option<(&'static str, Option<usize>)>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) to: Option<(&'static str, Option<usize>)>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) partner: Option<&'static str>,
    // ss[impl telemetry.dot-export+2]
    pub(crate) bundle_index: Option<usize>,
    /// Only used if partner is None to keep edges separate.
    // ss[impl telemetry.dot-export+2]
    pub(crate) edge_id: Option<usize>,
}
