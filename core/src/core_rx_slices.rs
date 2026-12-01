//! Part of `core/src/core_rx.rs`: the QuadSlice and StreamQuadSliceCopy traits and impls for split ring-buffer slices.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Trait for working with four slices representing two data types, typically items and payloads.
///
/// This trait provides methods to iterate over, convert to vectors, and calculate lengths for
/// two pairs of slices: one pair for items and another for payloads. It is designed for use in
/// stream-based systems where control items and their associated payload bytes are handled together.
// ss[related philosophy.zero-copy-discipline]
pub trait QuadSlice<'a, T: 'a, U: 'a> {
    /// Returns an iterator over the combined items from the first pair of slices.
    ///
    /// This method allows iteration over all items as a single sequence.
    // ss[related philosophy.zero-copy-discipline]
    fn items_iter(&'a self) -> Box<dyn Iterator<Item = &'a T> + 'a>;

    /// Returns an iterator over the combined payload elements from the second pair of slices.
    ///
    /// This method provides a unified view of the payload data across both slices.
    // ss[related philosophy.zero-copy-discipline]
    fn payload_iter(&'a self) -> Box<dyn Iterator<Item = &'a U> + 'a>;

    /// Converts the combined items from the first pair of slices into a single vector.
    ///
    /// This method creates a new vector of items, requiring the type `T` to be cloneable.
    // ss[related philosophy.zero-copy-discipline]
    fn items_vec(&self) -> Vec<T>
    where
        T: Clone;

    /// Converts the combined payloads from the second pair of slices into a single vector.
    ///
    /// This method creates a new vector of payload elements, requiring the type `U` to be cloneable.
    // ss[related philosophy.zero-copy-discipline]
    fn payload_vec(&self) -> Vec<U>
    where
        U: Clone;

    /// Returns the total number of items across the first pair of slices.
    ///
    /// This method calculates the combined length of the item slices.
    // ss[related philosophy.zero-copy-discipline]
    fn items_len(&self) -> usize;

    /// Returns the total number of payload elements across the second pair of slices.
    ///
    /// This method calculates the combined length of the payload slices.
    // ss[related philosophy.zero-copy-discipline]
    fn payload_len(&self) -> usize;
}

/// Implementation of `QuadSlice` for four slices representing items and payloads.
///
/// This implementation treats two pairs of slices (items and payloads) as unified data sources,
/// supporting iteration, vector conversion, and length calculation for both item and payload data.
// ss[related philosophy.zero-copy-discipline]
impl<'a, T: 'a, U: 'a> QuadSlice<'a, T, U> for (&'a [T], &'a [T], &'a [U], &'a [U]) {
    // ss[related philosophy.structural-hierarchy]
    fn items_iter(&'a self) -> Box<dyn Iterator<Item = &'a T> + 'a> {
        Box::new(self.0.iter().chain(self.1.iter()))
    }
    // ss[related philosophy.zero-copy-discipline]
    fn payload_iter(&'a self) -> Box<dyn Iterator<Item = &'a U> + 'a> {
        Box::new(self.2.iter().chain(self.3.iter()))
    }
    // ss[related philosophy.zero-copy-discipline]
    fn items_vec(&self) -> Vec<T>
    where
        T: Clone,
    {
        let mut v = Vec::with_capacity(self.0.len() + self.1.len());
        v.extend_from_slice(self.0);
        v.extend_from_slice(self.1);
        v
    }
    // ss[related philosophy.zero-copy-discipline]
    fn payload_vec(&self) -> Vec<U>
    where
        U: Clone,
    {
        let mut v = Vec::with_capacity(self.2.len() + self.3.len());
        v.extend_from_slice(self.2);
        v.extend_from_slice(self.3);
        v
    }
    // ss[related philosophy.zero-copy-discipline]
    fn items_len(&self) -> usize {
        self.0.len() + self.1.len()
    }
    // ss[related philosophy.zero-copy-discipline]
    fn payload_len(&self) -> usize {
        self.2.len() + self.3.len()
    }
}

/// Trait for copying items and their payloads from four slices into target slices.
///
/// This trait defines a method to copy control items and their associated payload bytes from
/// a quadruple of slices into two target slices, ensuring synchronized data transfer in stream-based systems.
// ss[related philosophy.zero-copy-discipline]
pub trait StreamQuadSliceCopy<'a, T: StreamControlItem> {
    /// Copies items and their payloads into the provided target slices.
    ///
    /// This method fills the item and payload target slices with as much data as possible,
    /// respecting the length constraints of the payloads associated with each item. It returns
    /// a tuple indicating the number of items and bytes copied.
    // ss[related philosophy.zero-copy-discipline]
    fn copy_items_and_payloads(
        &self,
        item_target: &mut [T],
        payload_target: &mut [u8],
    ) -> (usize, usize)
    where
        T: Copy;
}

/// Implementation of `StreamQuadSliceCopy` for four slices representing items and payloads.
///
/// This implementation handles the synchronized copying of control items and their payload bytes
/// from two pairs of slices into respective target slices, ensuring that payload lengths match
/// the requirements of each item.
// ss[related philosophy.zero-copy-discipline]
impl<'a, T: StreamControlItem> StreamQuadSliceCopy<'a, T>
    for (&'a [T], &'a [T], &'a [u8], &'a [u8])
{
    // ss[related philosophy.structural-hierarchy]
    fn copy_items_and_payloads(
        &self,
        item_target: &mut [T],
        payload_target: &mut [u8],
    ) -> (usize, usize)
    where
        T: Copy,
    {
        let (a, b, c, d) = self;
        let items_iter = a.iter().chain(b.iter());
        let mut items_copied = 0;
        let mut bytes_needed = 0;

        for item in items_iter.clone() {
            let item_len = item.length() as usize;
            if items_copied < item_target.len() && bytes_needed + item_len <= payload_target.len() {
                items_copied += 1;
                bytes_needed += item_len;
            } else {
                break;
            }
        }

        let mut copied = 0;
        for item in items_iter.take(items_copied) {
            item_target[copied] = *item;
            copied += 1;
        }

        let mut payload_copied = 0;
        let n = c.len().min(bytes_needed);
        if n > 0 {
            payload_target[..n].copy_from_slice(&c[..n]);
            payload_copied += n;
        }
        if payload_copied < bytes_needed {
            let m = d.len().min(bytes_needed - payload_copied);
            if m > 0 {
                payload_target[payload_copied..payload_copied + m].copy_from_slice(&d[..m]);
                payload_copied += m;
            }
        }

        (items_copied, payload_copied)
    }
}
