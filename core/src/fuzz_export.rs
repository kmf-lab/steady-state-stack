//! Gated wrappers for coverage-guided fuzz targets.
//!
//! Enabled only with `--features fuzzing`. Production graphs must not depend on this module.

use bytes::{Bytes, BytesMut};

/// Parse cgroup v2 `cpu.max` quota/period into a core count.
// ss[impl verify.process.fuzz+4]
// ss[impl troupe.dynamic-slot-budget+2]
pub fn parse_cgroup_v2_quota(quota: &str, period: &str) -> Option<usize> {
    crate::actor_builder::slot_budget::parse_cgroup_v2_quota(quota, period)
}

/// Parse cgroup v1 `cpu.cfs_quota_us` / `cpu.cfs_period_us` into a core count.
// ss[impl verify.process.fuzz+4]
// ss[impl troupe.dynamic-slot-budget+2]
pub fn parse_cgroup_v1_quota_us(quota: &str, period: &str) -> Option<usize> {
    crate::actor_builder::slot_budget::parse_cgroup_v1_quota_us(quota, period)
}

/// Even-split packable actor ids into at most `slots` clusters.
// ss[impl verify.process.fuzz+4]
// ss[impl troupe.dynamic-no-incidence-fallback+2]
pub fn even_split(actor_ids: &[usize], slots: usize) -> Vec<Vec<usize>> {
    crate::actor_builder::pack::even_split(actor_ids, slots)
}

/// Pack actor ids; empty incidence falls back to [`even_split`].
// ss[impl verify.process.fuzz+4]
// ss[impl troupe.dynamic-no-incidence-fallback+2]
pub fn pack_actors(actor_ids: &[usize], slots: usize) -> Vec<Vec<usize>> {
    crate::actor_builder::pack::pack_actors(actor_ids, &[], slots)
}

/// Kruskal incidence edge (`troupe.dynamic-kruskal-capacity`).
// ss[impl verify.process.fuzz+4]
// ss[impl troupe.dynamic-kruskal-capacity+2]
pub use crate::actor_builder::pack::{BundleFamily, PackEdge};

/// Kruskal-style clustering on incidence edges (no OS threads).
// ss[impl verify.process.fuzz+4]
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
// ss[impl verify.process.fuzz+4]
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
// ss[impl verify.process.fuzz+4]
// ss[impl stream.control-payload]
pub fn read_long_signed(byte_buffer: &mut Bytes) -> Option<i64> {
    crate::serialize::fast_protocol_packed::read_long_signed(byte_buffer)
}

/// Read a FAST unsigned long; `None` on empty or invalid data.
// ss[impl verify.process.fuzz+4]
// ss[impl stream.control-payload]
pub fn read_long_unsigned(byte_buffer: &mut Bytes) -> Option<u64> {
    crate::serialize::fast_protocol_packed::read_long_unsigned(byte_buffer)
}

/// Write a FAST signed long.
// ss[impl verify.process.fuzz+4]
// ss[impl stream.control-payload]
pub fn write_long_signed(value: i64, byte_buffer: &mut BytesMut) {
    crate::serialize::fast_protocol_packed::write_long_signed(value, byte_buffer)
}

/// Write a FAST unsigned long.
// ss[impl verify.process.fuzz+4]
// ss[impl stream.control-payload]
pub fn write_long_unsigned(value: u64, byte_buffer: &mut BytesMut) {
    crate::serialize::fast_protocol_packed::write_long_unsigned(value, byte_buffer)
}

/// Parse a telemetry bind address of the form `host:port`.
// ss[impl verify.process.fuzz+4]
// ss[impl telemetry.builtin-server+2]
pub fn parse_host_port(addr: &str) -> Option<(String, u16)> {
    crate::telemetry::metrics_server::parse_host_port(addr)
}

/// Serve one raw request through the telemetry HTTP handler; return the response bytes.
// ss[impl verify.process.fuzz+4]
// ss[impl telemetry.builtin-server+2]
pub fn telemetry_http_response(request: &[u8]) -> Vec<u8> {
    crate::telemetry::metrics_server::fuzz_serve_request(request)
}

/// One Aeron fragment as the subscriber gives it to the stream.
#[derive(Clone, Debug)]
pub struct AeronFragment {
    /// Aeron session id.
    pub session: i32,
    /// Fragment payload.
    pub payload: Vec<u8>,
    /// The END_FRAG flag.
    pub is_end: bool,
}

/// Feeds fragments through the subscriber reassembly path and checks each session's bytes.
///
/// The input follows the Aeron contract that the subscriber relies on:
/// - In each session, the first fragment of a message has the begin flag, and no
///   later fragment of that message has it.
/// - No fragment is empty. A fragment can be larger than one item, because Aeron cuts
///   fragments at the MTU and not at the bytes per item.
/// - A message can be up to one item larger than the payload channel. Each message that
///   fits in the payload channel must arrive complete. Each larger message must be
///   discarded, and the messages after it must still arrive.
///
/// The function panics if the stream stalls, loses bytes, cuts a message, or mixes sessions.
// ss[impl verify.process.fuzz+4]
// ss[impl distributed.aqueduct-stream]
pub fn aeron_fragments_reassemble(fragments: &[AeronFragment]) {
    use std::collections::HashMap;
    use std::time::Instant;
    const ITEMS: usize = 4;
    const BYTES_PER_ITEM: usize = 32;
    // The largest message that fits in the payload channel.
    const MSG_FITS: usize = ITEMS * BYTES_PER_ITEM;
    // Messages up to one item larger are in the input too, to prove that they are discarded.
    const MSG_MAX: usize = MSG_FITS + BYTES_PER_ITEM;

    let mut graph = crate::GraphBuilder::for_testing().build(());
    let (lazy_tx, lazy_rx) = graph
        .channel_builder()
        .with_capacity(ITEMS)
        .build_stream::<crate::StreamIngress>(BYTES_PER_ITEM);
    let mut actor = graph.new_testing_test_monitor("fuzz_aeron").into_spotlight([], []);
    let steady_tx = lazy_tx.clone();
    let mut tx = crate::core_exec::block_on(steady_tx.lock());

    let mut open: HashMap<i32, Vec<u8>> = HashMap::new();
    let mut expected: HashMap<i32, Vec<u8>> = HashMap::new();
    let mut got: HashMap<i32, Vec<u8>> = HashMap::new();
    let drain = |got: &mut HashMap<i32, Vec<u8>>| {
        for (item, bytes) in lazy_rx.testing_take_all() {
            assert_eq!(item.length as usize, bytes.len(), "control length must match payload");
            got.entry(item.session_id).or_default().extend_from_slice(&bytes);
        }
    };

    for frag in fragments {
        let pending = open.get(&frag.session).map_or(0, Vec::len);
        let len = frag.payload.len().min(MSG_MAX - pending);
        if len == 0 {
            continue;
        }
        let is_begin = pending == 0;
        let is_end = frag.is_end || pending + len == MSG_MAX;
        let mut tries = 0;
        while tx.defrag_has_room_for() == 0 {
            tx.fragment_flush_ready(&mut actor);
            drain(&mut got);
            tries += 1;
            assert!(tries < 64, "stream stalled: no defrag room after flush and drain");
        }
        let slice = &frag.payload[..len];
        tx.fragment_consume(frag.session, slice, is_begin, is_end, Instant::now());
        let buf = open.entry(frag.session).or_default();
        buf.extend_from_slice(slice);
        if is_end {
            let done = std::mem::take(buf);
            if done.len() <= MSG_FITS {
                expected.entry(frag.session).or_default().extend_from_slice(&done);
            }
        }
    }
    for _ in 0..64 {
        if tx.ready_msg_session.is_empty() {
            break;
        }
        tx.fragment_flush_ready(&mut actor);
        drain(&mut got);
    }
    drain(&mut got);
    assert!(tx.ready_msg_session.is_empty(), "ready messages left after flush and drain");
    expected.retain(|_, v| !v.is_empty());
    assert_eq!(got, expected, "reassembled bytes per session");
}

/// Parse a `RUST_LOG` style spec into a log level.
// ss[impl verify.process.fuzz+4]
// ss[impl api.log-capture+2]
pub fn parse_rust_log_level(spec: &str) -> crate::LogLevel {
    crate::logging_util::steady_logger::parse_rust_log_spec(spec)
}

/// Load persistent state from raw file bytes; `None` when the bytes are not a valid state file.
///
/// The bytes go through a temp file and `new_persistent_state`, the same path as a real restart.
// ss[impl verify.process.fuzz+4]
// ss[impl state.persistent-load]
pub fn load_persistent_state(bytes: &[u8]) -> Option<Vec<i64>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "ss-fuzz-state-{}-{}.json",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, bytes).expect("write fuzz state file");
    let state = crate::state_management::new_persistent_state::<Vec<i64>, _>(&path);
    let loaded = state.try_lock_sync().map(|guard| guard.clone());
    drop(state);
    let _ = std::fs::remove_file(&path);
    loaded
}
