//! Packs vectors of telemetry numbers into a compact byte form and reads them back.

// ss[impl stream.control-payload]
use std::ops::{Add, Sub};
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use std::sync::atomic::{AtomicBool, Ordering};
// ss[impl stream.control-payload]
use bytes::{Bytes, BytesMut};
// ss[related philosophy.structural-hierarchy]
use num_traits::Zero;
// ss[related philosophy.structural-hierarchy]
use crate::serialize::fast_protocol_packed::{read_long_signed, read_long_unsigned, write_long_signed, write_long_unsigned};

/// PackedVecWriter is a helper class for writing history data.
/// It writes the deltas (differences) between consecutive data points to minimize the amount of data written or sent across the system.
///
/// # Generics
///
/// * `T` - The type of the elements in the vector. It must implement the `Sub`, `Into<i128>`, `Copy`, `Zero`, and `PartialEq` traits.
// ss[impl stream.control-payload]
pub(crate) struct PackedVecWriter<T> {
    // ss[related philosophy.structural-hierarchy]
    pub(crate) previous: Vec<T>,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) delta_write_count: usize,
    // ss[related philosophy.structural-hierarchy]
    pub(crate) sync_required: Arc<AtomicBool>, // Indicates if the next write should be a full sync rather than a delta
}

// ss[impl stream.control-payload]
impl<T> PackedVecWriter<T> {
    /// Creates a new `PackedVecWriter` instance.
    // ss[related philosophy.structural-hierarchy]
    pub fn new() -> Self {
        PackedVecWriter {
            previous: Vec::new(),
            delta_write_count: 0,
            sync_required: Arc::new(AtomicBool::from(true)),
        }
    }

    /// Marks the data as requiring a full sync on the next write.
    // ss[impl stream.control-payload]
    pub fn sync_data(&mut self) {
        self.sync_required = Arc::new(AtomicBool::from(true));
    }

    /// Returns the count of delta writes performed.
    // ss[impl stream.control-payload]
    pub fn delta_write_count(&self) -> usize {
        self.delta_write_count
    }
}

/// Implements the functionality to add vectors and compute deltas.
///
/// # Generics
///
/// * `T` - The type of the elements in the vector. It must implement the `Sub`, `Into<i128>`, `Copy`, `Zero`, and `PartialEq` traits.
// ss[impl stream.control-payload]
impl<T> PackedVecWriter<T>
    where
        T: Sub<Output = T> + Into<i128> + Copy + Zero + PartialEq,
{
    /// Converts a slice of bits into a vector of `u64` values.
    ///
    /// # Arguments
    ///
    /// * `bits` - A slice of bits.
    ///
    /// # Returns
    ///
    /// A vector of `u64` values.
    // ss[impl stream.control-payload]
    fn consume_to_u64(bits: &[u8]) -> Vec<u64> {
        let mut u64_values = Vec::with_capacity(1 + (bits.len() >> 6));
        let mut p: usize = 0;
        while p < bits.len() {
            let mut value: u64 = 0;
            for i in 0..64 {
                if p < bits.len() {
                    value |= (bits[p] as u64) << i;
                    p += 1;
                } else {
                    break;
                }
            }
            u64_values.push(value);
        }
        u64_values
    }

    /// Adds a vector to the writer and computes the deltas.
    ///
    /// # Arguments
    ///
    /// * `target` - A mutable reference to the `BytesMut` buffer where the data will be written.
    /// * `source` - A slice of the source vector.
    ///
    /// # Panics
    ///
    /// Panics if the length of the source vector is smaller than the length of the previous vector.
    // ss[impl stream.control-payload]
    pub(crate) fn add_vec(&mut self, target: &mut BytesMut, source: &[T]) {
        assert!(
            source.len() >= self.previous.len(),
            "new source {:?} >= prev {:?}",
            source.len(),
            self.previous.len()
        );

        if !self.sync_required.load(Ordering::SeqCst)
            && source.len() == self.previous.len()
        {
            // Compute which numbers changed (1 if changed, 0 otherwise)
            let zero = T::zero();
            let previous_iter = self.previous.iter().chain(std::iter::repeat(&zero));
            let bits: Vec<u8> = source.iter()
                .zip(previous_iter)
                .map(|(s, p)| (*s != *p) as u8)
                .collect();
            let mut chunks: Vec<u64> = Self::consume_to_u64(&bits);

            // Remove any trailing zeros
            while !chunks.is_empty() && 0 == chunks[chunks.len() - 1] {
                chunks.truncate(chunks.len() - 1);
            }

            // Write length of chunks
            // Negative length indicates a full record
            write_long_signed(chunks.len() as i64, target);

            // Write the bit mask for which elements have changes
            chunks.iter().for_each(|c| write_long_unsigned(*c, target));

            // Write each of the deltas
            self.previous.iter()
                .zip(source.iter())
                .for_each(|(p, s)| {
                    let dif: i128 = (*s - *p).into();
                    if dif != 0 {
                        write_long_signed(dif as i64, target);
                    }
                });

            self.delta_write_count += 1;
        } else {
            // Full record when sync is required *or* the vector grew.
            // Delta encoding only covers `previous.len()` slots; a longer
            // `source` would drop the tail on restore (fuzz: empty then grow).
            write_long_signed(-(source.len() as i64), target);
            source.iter().for_each(|s| write_long_signed((*s).into() as i64, target));

            self.delta_write_count = 0;
            self.sync_required = Arc::new(AtomicBool::from(false));
        };

        self.previous.clear();
        self.previous.extend_from_slice(source);
    }
}

/// PackedVecReader is a helper class for reading history data.
/// It reads the deltas (differences) between consecutive data points to reconstruct the original data.
///
/// # Generics
///
/// * `T` - The type of the elements in the vector. It must implement the `Sub`, `Add`, `Copy`, and `From<i64>` traits.
#[allow(dead_code)]
// ss[impl stream.control-payload]
pub(crate) struct PackedVecReader<T> {
    // ss[related philosophy.structural-hierarchy]
    pub(crate) previous: Vec<T>,
}

// ss[impl stream.control-payload]
impl<T> PackedVecReader<T>
    where
        T: From<i64> + Sub<Output = T> + Add<Output = T> + Copy,
{
    /// Restores a vector from the buffer by applying the deltas.
    ///
    /// # Arguments
    ///
    /// * `buffer` - A mutable reference to the `Bytes` buffer containing the data.
    ///
    /// # Returns
    ///
    /// An `Option` containing the restored vector or `None` if the read failed.
    #[allow(dead_code)]
    // ss[impl stream.control-payload]
    pub(crate) fn restore_vec(&mut self, buffer: &mut Bytes) -> Option<Vec<T>> {
        // Read the length of chunks
        let chunks_len = read_long_signed(buffer)?;

        let mut result: Vec<T> = Vec::with_capacity(self.previous.len());
        if chunks_len > 0 {
            // Read the bitmask chunks and reconstruct the bitmask
            let mut bitmask: Vec<u8> = Vec::new();
            for _ in 0..chunks_len {
                let chunk = read_long_unsigned(buffer)?;
                for i in 0..64 {
                    bitmask.push(((chunk >> i) & 1) as u8);
                }
            }

            // Apply differences based on the bitmask to reconstruct the vector
            let mut bitmask_iter = bitmask.into_iter();
            for &prev in &self.previous {
                if let Some(bit) = bitmask_iter.next() {
                    result.push(if bit == 0 {
                        prev
                    } else {
                        let val: i64 = read_long_signed(buffer)?;
                        prev + T::from(val)
                    });
                } else {
                    result.push(prev);
                }
            }
        } else if chunks_len < 0 {
            // Negative length denotes a full record
            for _ in 0..(-chunks_len) {
                result.push(T::from(read_long_signed(buffer)?));
            }
        } else {
            // Zero chunks: no-change delta (all bits truncated), or empty full sync.
            // Must keep previous; treating 0 as "full record of length 0" wipes history
            // (fuzz: first=[-1], second=[-1]).
            result.extend_from_slice(&self.previous);
        }
        self.previous.clear();
        self.previous.extend_from_slice(&result);
        Some(result)
    }
}

#[cfg(test)]
// ss[impl stream.control-payload]
mod tests {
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
}
