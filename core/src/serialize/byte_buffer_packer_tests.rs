//! Unit and property tests for PackedVecWriter and PackedVecReader.

// ss[related philosophy.structural-hierarchy]
use super::*;
// ss[related philosophy.structural-hierarchy]
use crate::ss_proptest;
// ss[impl stream.control-payload]
use bytes::BytesMut;
// ss[impl stream.control-payload]
use log::trace;

#[test]
// ss[verify stream.control-payload]
fn test_round_trip_single_change() {
    let mut writer: PackedVecWriter<i128> = PackedVecWriter {
        previous: vec![1, 2, 3, 4],
        sync_required: Arc::new(AtomicBool::from(false)),
        delta_write_count: 0,
    };
    let mut reader: PackedVecReader<i128> = PackedVecReader {
        previous: vec![1, 2, 3, 4],
    };

    let mut buffer = BytesMut::new();
    let new_vec: Vec<i128> = vec![1, 2, 3, 5]; // One element changed
    writer.add_vec(&mut buffer, &new_vec);

    trace!("buffer len {:?}", buffer.len());

    let mut buffer = buffer.freeze();
    let restored_vec = reader.restore_vec(&mut buffer);

    assert_eq!(restored_vec.expect("iternal error"), new_vec);
}

#[test]
// ss[verify stream.control-payload]
fn test_round_trip_multiple_changes() {
    let mut writer: PackedVecWriter<i64> = PackedVecWriter {
        previous: vec![10, 20, 30, 40],
        sync_required: Arc::new(AtomicBool::from(false)),
        delta_write_count: 0,
    };
    let mut reader: PackedVecReader<i64> = PackedVecReader {
        previous: vec![10, 20, 30, 40],
    };

    let mut buffer = BytesMut::new();
    let new_vec = vec![11, 21, 31, 41]; // All elements changed
    writer.add_vec(&mut buffer, &new_vec);

    trace!("buffer len {:?}", buffer.len());

    let mut buffer = buffer.freeze();
    let restored_vec = reader.restore_vec(&mut buffer);

    assert_eq!(restored_vec.expect("iternal error"), new_vec);
}

#[test]
// ss[verify stream.control-payload]
fn test_round_trip_no_change() {
    let mut writer: PackedVecWriter<i128> = PackedVecWriter {
        previous: vec![5, 5, 5, 5],
        sync_required: Arc::new(AtomicBool::from(true)),
        delta_write_count: 0,
    };
    let mut reader: PackedVecReader<i128> = PackedVecReader {
        previous: vec![5, 5, 5, 5],
    };

    let mut buffer = BytesMut::new();
    let new_vec = vec![5, 5, 5, 5]; // No change
    writer.add_vec(&mut buffer, &new_vec);

    trace!("buffer len {:?}", buffer.len());

    let mut buffer = buffer.freeze().clone();
    let restored_vec = reader.restore_vec(&mut buffer);

    assert_eq!(restored_vec.expect("iternal error"), new_vec);
}

#[test]
// ss[verify stream.control-payload]
// ss[verify verify.process.fuzz+4]
fn packed_vec_sync_then_delta_round_trip() {
    let mut writer = PackedVecWriter::<i64>::new();
    let mut reader: PackedVecReader<i64> = PackedVecReader {
        previous: Vec::new(),
    };

    let first = vec![1i64, 2, 3];
    let mut buffer = BytesMut::new();
    writer.add_vec(&mut buffer, &first);
    let got = reader
        .restore_vec(&mut buffer.freeze())
        .expect("first restore");
    assert_eq!(got, first);

    let second = vec![1i64, 2, 4, 5];
    let mut buffer = BytesMut::new();
    writer.add_vec(&mut buffer, &second);
    let got = reader
        .restore_vec(&mut buffer.freeze())
        .expect("second restore");
    assert_eq!(got, second);
}

#[test]
// ss[verify stream.control-payload]
// ss[verify verify.process.fuzz+4]
fn packed_vec_empty_then_grow_round_trip() {
    // libFuzzer seed `two-i16-vecs`: empty first write, then a longer second.
    let mut writer = PackedVecWriter::<i64>::new();
    let mut reader: PackedVecReader<i64> = PackedVecReader {
        previous: Vec::new(),
    };

    let first: Vec<i64> = Vec::new();
    let mut buffer = BytesMut::new();
    writer.add_vec(&mut buffer, &first);
    let got = reader
        .restore_vec(&mut buffer.freeze())
        .expect("empty restore");
    assert_eq!(got, first);

    let second = vec![26925i64, 11574];
    let mut buffer = BytesMut::new();
    writer.add_vec(&mut buffer, &second);
    let got = reader
        .restore_vec(&mut buffer.freeze())
        .expect("grow restore");
    assert_eq!(got, second);
}

#[test]
// ss[verify stream.control-payload]
// ss[verify verify.process.fuzz+4]
fn packed_vec_identical_delta_keeps_values() {
    // libFuzzer: first=[-1], second=[-1] wrote chunk-count 0 (no changes).
    let mut writer = PackedVecWriter::<i64>::new();
    let mut reader: PackedVecReader<i64> = PackedVecReader {
        previous: Vec::new(),
    };

    let first = vec![-1i64];
    let mut buffer = BytesMut::new();
    writer.add_vec(&mut buffer, &first);
    let got = reader
        .restore_vec(&mut buffer.freeze())
        .expect("first restore");
    assert_eq!(got, first);

    let second = vec![-1i64];
    let mut buffer = BytesMut::new();
    writer.add_vec(&mut buffer, &second);
    let got = reader
        .restore_vec(&mut buffer.freeze())
        .expect("identical delta restore");
    assert_eq!(got, second);
}

// Add more tests to cover different scenarios
#[test]
// ss[verify stream.control-payload]
fn test_consume_to_u64_small() {
    // bits length less than 64
    let bits = [1u8, 0, 1]; // 1<<0 + 1<<2 = 1 + 4 = 5
    let result = PackedVecWriter::<i32>::consume_to_u64(&bits);
    assert_eq!(result, vec![5u64]);
}

#[test]
// ss[verify stream.control-payload]
fn test_consume_to_u64_large() {
    // bits length greater than 64
    let bits = vec![1u8; 70];
    let result = PackedVecWriter::<i32>::consume_to_u64(&bits);
    // First chunk: bits[0..64] all 1 => 2^64 - 1
    let expected0 = u64::MAX;
    // Second chunk: bits[64..70] all 1 => sum of bits 0..5 = 63
    let expected1 = (0..6).fold(0u64, |acc, i| acc | (1u64 << i));
    assert_eq!(result, vec![expected0, expected1]);
}

#[test]
// ss[verify stream.control-payload]
fn test_delta_write_count_and_sync() {
    let mut writer: PackedVecWriter<i32> = PackedVecWriter::new();
    let mut buffer1 = BytesMut::new();
    // First write should be full sync, so delta_write_count remains 0
    writer.add_vec(&mut buffer1, &[10, 20, 30]);
    assert_eq!(writer.delta_write_count(), 0);
    // Second write should be a delta, so delta_write_count increments
    let mut buffer2 = BytesMut::new();
    writer.add_vec(&mut buffer2, &[11, 21, 30]);
    assert_eq!(writer.delta_write_count(), 1);
}

#[test]
// ss[verify stream.control-payload]
fn test_sync_data_forces_full_record() {
    let mut writer: PackedVecWriter<i64> = PackedVecWriter {
        previous: vec![1, 2, 3],
        sync_required: Arc::new(AtomicBool::from(false)),
        delta_write_count: 2,
    };
    writer.sync_data();
    let mut buffer = BytesMut::new();
    writer.add_vec(&mut buffer, &[4, 5, 6]);
    assert_eq!(writer.delta_write_count(), 0);
    let mut reader: PackedVecReader<i64> = PackedVecReader {
        previous: vec![1, 2, 3],
    };
    let restored = reader
        .restore_vec(&mut buffer.freeze())
        .expect("full sync must restore");
    assert_eq!(restored, vec![4, 5, 6]);
}

// ss[impl stream.control-payload]
use proptest::prelude::*;

ss_proptest! {

    /// Property: packed vector delta encoding round-trips when prior state is established.
    #[test]
    // ss[verify stream.control-payload]
    // ss[verify verify.process.proptest]
    fn proptest_packed_vec_roundtrip_delta(
        prev in prop::collection::vec(-1000i64..1000, 1..16),
        change_mask in prop::collection::vec(any::<bool>(), 1..16),
    ) {
        let next: Vec<i64> = prev
            .iter()
            .zip(change_mask.iter().cycle())
            .map(|(p, &change)| if change { p.saturating_add(1) } else { *p })
            .collect();
        prop_assume!(next != prev);
        let mut writer: PackedVecWriter<i64> = PackedVecWriter {
            previous: prev.clone(),
            sync_required: Arc::new(AtomicBool::from(false)),
            delta_write_count: 0,
        };
        let mut reader: PackedVecReader<i64> = PackedVecReader { previous: prev };
        let mut buffer = BytesMut::new();
        writer.add_vec(&mut buffer, &next);
        let restored = reader
            .restore_vec(&mut buffer.freeze())
            .expect("delta round-trip");
        prop_assert_eq!(&restored, &next);
    }

    /// Property: a no-change delta (chunk-count 0) restores the previous vector.
    #[test]
    // ss[verify stream.control-payload]
    // ss[verify verify.process.proptest]
    // ss[verify verify.process.fuzz+4]
    fn proptest_packed_vec_roundtrip_unchanged(
        prev in prop::collection::vec(-1000i64..1000, 1..16),
    ) {
        let mut writer: PackedVecWriter<i64> = PackedVecWriter {
            previous: prev.clone(),
            sync_required: Arc::new(AtomicBool::from(false)),
            delta_write_count: 0,
        };
        let mut reader: PackedVecReader<i64> = PackedVecReader {
            previous: prev.clone(),
        };
        let mut buffer = BytesMut::new();
        writer.add_vec(&mut buffer, &prev);
        let restored = reader
            .restore_vec(&mut buffer.freeze())
            .expect("unchanged delta round-trip");
        prop_assert_eq!(&restored, &prev);
    }

    /// Property: growing the vector (length change) round-trips via a full sync.
    #[test]
    // ss[verify stream.control-payload]
    // ss[verify verify.process.proptest]
    // ss[verify verify.process.fuzz+4]
    fn proptest_packed_vec_roundtrip_grow(
        prev in prop::collection::vec(-1000i64..1000, 0..12),
        extra in prop::collection::vec(-1000i64..1000, 1..8),
    ) {
        let mut next = prev.clone();
        next.extend(extra);
        let mut writer: PackedVecWriter<i64> = PackedVecWriter {
            previous: prev.clone(),
            sync_required: Arc::new(AtomicBool::from(false)),
            delta_write_count: 0,
        };
        let mut reader: PackedVecReader<i64> = PackedVecReader { previous: prev };
        let mut buffer = BytesMut::new();
        writer.add_vec(&mut buffer, &next);
        let restored = reader
            .restore_vec(&mut buffer.freeze())
            .expect("grow round-trip");
        prop_assert_eq!(&restored, &next);
    }

    /// Property: full sync after `sync_data()` round-trips arbitrary vectors.
    #[test]
    // ss[verify stream.control-payload]
    // ss[verify verify.process.proptest]
    fn proptest_packed_vec_full_sync_roundtrip(
        values in prop::collection::vec(-1000i64..1000, 1..32),
    ) {
        let mut writer: PackedVecWriter<i64> = PackedVecWriter::new();
        writer.sync_data();
        let mut reader: PackedVecReader<i64> = PackedVecReader { previous: values.clone() };
        let mut buffer = BytesMut::new();
        writer.add_vec(&mut buffer, &values);
        let restored = reader
            .restore_vec(&mut buffer.freeze())
            .expect("full sync round-trip");
        prop_assert_eq!(&restored, &values);
    }

    /// Property: consume_to_u64 reconstructs the original bit pattern.
    #[test]
    // ss[verify stream.control-payload]
    // ss[verify verify.process.proptest]
    fn proptest_consume_to_u64_roundtrip(bits in prop::collection::vec(any::<u8>().prop_map(|b| b & 1), 0..200)) {
        let u64_values = PackedVecWriter::<i32>::consume_to_u64(&bits);
        let mut reconstructed = Vec::with_capacity(bits.len());
        for chunk in u64_values {
            for i in 0..64 {
                reconstructed.push(((chunk >> i) & 1) as u8);
            }
        }
        reconstructed.truncate(bits.len());
        prop_assert_eq!(reconstructed, bits);
    }
}
