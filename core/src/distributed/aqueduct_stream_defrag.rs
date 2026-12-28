//! Defragmentation buffer for reassembling fragmented Aeron stream messages.

use super::*;

/// Represents a defragmentation entry for reassembling stream messages.
// ss[related distributed.aqueduct-stream]
// ss[impl api.aeron-actor-state]
pub struct Defrag<T: StreamControlItem> {
    /// The time when the first fragment was received, if available.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) arrival: Option<Instant>,
    /// The time when the last fragment was received, if available.
    // ss[related distributed.aqueduct-stream]
    pub(crate) finish: Option<Instant>,
    /// The session identifier for the defragmentation entry.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) session_id: i32,
    /// The cumulative length of data in the defragmentation buffer.
    // ss[related distributed.aqueduct-stream]
    pub(crate) running_length: usize,
    /// Ring buffers for storing stream control items (producer and consumer).
    #[allow(clippy::type_complexity)]
    // ss[related distributed.aqueduct-stream]
    pub(crate) ringbuffer_items: (
        AsyncWrap<Arc<AsyncRb<Heap<T>>>, true, false>,
        AsyncWrap<Arc<AsyncRb<Heap<T>>>, false, true>,
    ),
    /// Ring buffers for storing raw byte data (producer and consumer).
    // ss[related distributed.aqueduct-stream]
    pub(crate) ringbuffer_bytes: (
        AsyncWrap<Arc<AsyncRb<Heap<u8>>>, true, false>,
        AsyncWrap<Arc<AsyncRb<Heap<u8>>>, false, true>,
    ),
    /// True while the rest of a discarded message arrives; cleared by the next begin fragment.
    // ss[related distributed.defrag-oversize]
    pub(crate) discarding: bool,
}

/// Methods for managing defragmentation entries.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> Defrag<T> {
    /// Creates a new defragmentation entry with the specified session ID and buffer capacities.
    // ss[related philosophy.structural-hierarchy]
    pub fn new(session_id: i32, items: usize, bytes: usize) -> Self {
        Defrag {
            arrival: None,
            finish: None,
            session_id,
            running_length: 0,
            ringbuffer_items: AsyncRb::<Heap<T>>::new(items).split(),
            ringbuffer_bytes: AsyncRb::<Heap<u8>>::new(bytes).split(),
            discarding: false,
        }
    }

    /// Discards the partial message at the end of the byte buffer and keeps the complete messages.
    // ss[impl distributed.defrag-oversize]
    pub(crate) fn drop_partial(&mut self) {
        let keep: usize = {
            let (a, b) = self.ringbuffer_items.1.as_slices();
            a.iter().chain(b.iter()).map(|item| item.length() as usize).sum()
        };
        let capacity = self.ringbuffer_bytes.0.capacity();
        let (mut producer, consumer) = AsyncRb::<Heap<u8>>::new(usize::from(capacity)).split();
        let (a, b) = self.ringbuffer_bytes.1.as_slices();
        let from_a = keep.min(a.len());
        let pushed = producer.push_slice(&a[..from_a]) + producer.push_slice(&b[..keep - from_a]);
        debug_assert_eq!(pushed, keep, "complete messages stay in the buffer");
        self.ringbuffer_bytes = (producer, consumer);
        self.running_length = 0;
        self.arrival = None;
        self.finish = None;
    }

    /// Ensures the defragmentation buffers have sufficient capacity for additional items and bytes.
    // ss[related distributed.aqueduct-stream]
    pub fn ensure_additional_capacity(&mut self, items: usize, bytes: usize) {
        // Handle ringbuffer_bytes
        let bytes_vacant = self.ringbuffer_bytes.0.vacant_len();
        if bytes_vacant < bytes {
            // Calculate new capacity: at least occupied + required, or double current capacity
            let current_capacity = self.ringbuffer_bytes.0.capacity();
            let occupied = self.ringbuffer_bytes.1.occupied_len();
            let required_capacity = occupied + bytes;
            let new_capacity = current_capacity.max(NonZero::try_from(required_capacity).expect("internal"));

            // Create new ring buffer and split it
            let new_rb = AsyncRb::<Heap<u8>>::new(usize::from(new_capacity));
            let (mut new_producer, new_consumer) = new_rb.split();

            // Transfer existing data from old consumer to new producer, in order
            let (old_a, old_b) = self.ringbuffer_bytes.1.as_slices();
            let pushed = new_producer.push_slice(old_a) + new_producer.push_slice(old_b);
            debug_assert_eq!(pushed, occupied, "all occupied bytes move to the new buffer");

            // Replace the old ringbuffer_bytes with the new one
            self.ringbuffer_bytes = (new_producer, new_consumer);
        }

        // Handle ringbuffer_items
        let items_vacant = self.ringbuffer_items.0.vacant_len();
        if items_vacant < items {
            // Calculate new capacity: at least occupied + required, or double current capacity
            let current_capacity = self.ringbuffer_items.0.capacity();
            let occupied = self.ringbuffer_items.1.occupied_len();
            let required_capacity = occupied + items;
            let new_capacity = current_capacity.max(NonZero::try_from(required_capacity).expect("internal"));

            // Create new ring buffer and split it
            let new_rb = AsyncRb::<Heap<T>>::new(usize::from(new_capacity));
            let (mut new_producer, new_consumer) = new_rb.split();

            // Transfer existing data from old consumer to new producer
            while let Some(item) = self.ringbuffer_items.1.try_pop() {
                let ok = new_producer.try_push(item).is_ok();
                debug_assert!(ok, "Pushed bytes should match popped count");
            }

            // Replace the old ringbuffer_items with the new one
            self.ringbuffer_items = (new_producer, new_consumer);
        }
    }
}

