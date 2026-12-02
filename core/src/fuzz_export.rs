//! Gated wrappers for coverage-guided fuzz targets.
//!
//! Enabled only with `--features fuzzing`. Production graphs must not depend on this module.

use bytes::{Bytes, BytesMut};

/// Parse cgroup v2 `cpu.max` quota/period into a core count.
// ss[impl verify.process.fuzz+2]
// ss[impl troupe.dynamic-slot-budget+2]
pub fn parse_cgroup_v2_quota(quota: &str, period: &str) -> Option<usize> {
    crate::actor_builder::slot_budget::parse_cgroup_v2_quota(quota, period)
}

/// Parse cgroup v1 `cpu.cfs_quota_us` / `cpu.cfs_period_us` into a core count.
// ss[impl verify.process.fuzz+2]
// ss[impl troupe.dynamic-slot-budget+2]
pub fn parse_cgroup_v1_quota_us(quota: &str, period: &str) -> Option<usize> {
    crate::actor_builder::slot_budget::parse_cgroup_v1_quota_us(quota, period)
}

/// Even-split packable actor ids into at most `slots` clusters.
// ss[impl verify.process.fuzz+2]
// ss[impl troupe.dynamic-no-incidence-fallback+2]
pub fn even_split(actor_ids: &[usize], slots: usize) -> Vec<Vec<usize>> {
    crate::actor_builder::pack::even_split(actor_ids, slots)
}

/// Pack actor ids; empty incidence falls back to [`even_split`].
// ss[impl verify.process.fuzz+2]
// ss[impl troupe.dynamic-no-incidence-fallback+2]
pub fn pack_actors(actor_ids: &[usize], slots: usize) -> Vec<Vec<usize>> {
    crate::actor_builder::pack::pack_actors(actor_ids, &[], slots)
}

/// Kruskal incidence edge (`troupe.dynamic-kruskal-capacity`).
// ss[impl verify.process.fuzz+2]
// ss[impl troupe.dynamic-kruskal-capacity+2]
pub use crate::actor_builder::pack::{BundleFamily, PackEdge};

/// Kruskal-style clustering on incidence edges (no OS threads).
// ss[impl verify.process.fuzz+2]
// ss[impl troupe.dynamic-kruskal-capacity+2]
pub fn pack_kruskal(
    actor_ids: &[usize],
    edges: &[PackEdge],
    slots: usize,
) -> Vec<Vec<usize>> {
    crate::actor_builder::pack::pack_kruskal(actor_ids, edges, slots)
}

/// Encode `first` as a full sync, then optional `second` as a delta.
///
/// A `second` shorter than `first` is skipped: [`PackedVecWriter::add_vec`]
/// documents a panic on shrink, and that contract is not a fuzz finding.
// ss[impl verify.process.fuzz+2]
// ss[impl stream.control-payload]
pub fn packed_vec_round_trip(first: &[i64], second: Option<&[i64]>) {
    use crate::serialize::byte_buffer_packer::{PackedVecReader, PackedVecWriter};

    let mut writer = PackedVecWriter::<i64>::new();
    let mut reader = PackedVecReader::<i64> {
        previous: Vec::new(),
    };

    let mut buf = BytesMut::new();
    writer.add_vec(&mut buf, first);
    let got = reader
        .restore_vec(&mut buf.freeze())
        .expect("packed_vec first restore");
    assert_eq!(got.as_slice(), first, "packed_vec first round-trip");

    let Some(second) = second else {
        return;
    };
    if second.len() < first.len() {
        return;
    }
    let mut buf = BytesMut::new();
    writer.add_vec(&mut buf, second);
    let got = reader
        .restore_vec(&mut buf.freeze())
        .expect("packed_vec second restore");
    assert_eq!(got.as_slice(), second, "packed_vec second round-trip");
}

/// Read a FAST signed long; `None` on empty or invalid data.
// ss[impl verify.process.fuzz+2]
// ss[impl stream.control-payload]
pub fn read_long_signed(byte_buffer: &mut Bytes) -> Option<i64> {
    crate::serialize::fast_protocol_packed::read_long_signed(byte_buffer)
}

/// Read a FAST unsigned long; `None` on empty or invalid data.
// ss[impl verify.process.fuzz+2]
// ss[impl stream.control-payload]
pub fn read_long_unsigned(byte_buffer: &mut Bytes) -> Option<u64> {
    crate::serialize::fast_protocol_packed::read_long_unsigned(byte_buffer)
}

/// Write a FAST signed long.
// ss[impl verify.process.fuzz+2]
// ss[impl stream.control-payload]
pub fn write_long_signed(value: i64, byte_buffer: &mut BytesMut) {
    crate::serialize::fast_protocol_packed::write_long_signed(value, byte_buffer)
}

/// Write a FAST unsigned long.
// ss[impl verify.process.fuzz+2]
// ss[impl stream.control-payload]
pub fn write_long_unsigned(value: u64, byte_buffer: &mut BytesMut) {
    crate::serialize::fast_protocol_packed::write_long_unsigned(value, byte_buffer)
}
