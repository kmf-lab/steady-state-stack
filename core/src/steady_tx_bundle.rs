//! Part of `core/src/steady_tx.rs`: the bundle traits (SteadyTxBundleTrait, TxBundleTrait) and their impls for groups of senders.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Defines an interface for managing a fixed-size bundle of transmission channels.
///
/// This trait provides methods for synchronized operations across multiple channels, such as locking or waiting for vacant units, which is valuable in systems requiring coordinated channel management.
// ss[related channel.backpressure-never-drop]
pub trait SteadyTxBundleTrait<T, const GIRTH: usize> {
    /// Acquires the guards on all channels in the bundle.
    ///
    /// This method returns a future that resolves when every channel guard in the bundle is bound, enabling synchronized access across the entire set.
    /// Hold the guards for the life of the actor (guard-first, bind-all-at-entry); on panic they are dropped and the rings retain their messages.
    ///
    /// # Returns
    /// A `JoinAll` future resolving to a collection of channel guards for the channels.
    // ss[related channel.backpressure-never-drop]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, Tx<T>>>;

    /// Guard-first alias for [`SteadyTxBundleTrait::lock`] — the preferred spelling.
    ///
    /// Identical future and semantics; only the vocabulary changes. Steady says
    /// "acquire the guard", not "lock", because this is not a mutex critical section:
    /// guards are held across `.await` for the actor's lifetime.
    // ss[related channel.backpressure-never-drop]
    fn acquire_guard(&self) -> futures::future::JoinAll<MutexLockFuture<'_, Tx<T>>> {
        self.lock()
    }

    /// Retrieves metadata for all transmission channels in the bundle.
    ///
    /// This method gathers metadata from each channel, providing a comprehensive overview of the bundle's state.
    ///
    /// # Returns
    /// An array of references to metadata providers, one for each channel in the bundle.
    // ss[related channel.backpressure-never-drop]
    fn meta_data(&self) -> [&dyn TxMetaDataProvider; GIRTH];

    /// Asynchronously waits until a specified number of channels have a certain number of vacant units.
    ///
    /// This method coordinates waiting across the bundle, ensuring that the required number of channels have sufficient free space before proceeding, which is useful for multi-channel flow control.
    ///
    /// # Parameters
    /// - `avail_count`: The number of vacant units to wait for in each channel.
    /// - `ready_channels`: The number of channels that must meet the vacancy condition.
    ///
    /// # Returns
    /// A future that resolves when the specified conditions are satisfied.
    // ss[related channel.backpressure-never-drop]
    fn wait_vacant_units(
        &self,
        avail_count: usize,
        ready_channels: usize,
    ) -> impl std::future::Future<Output = ()>;

    /// Waits for the first transmitter in the bundle to have at least its required vacant count.
    ///
    /// Each position in `vacant_counts` maps positionally to the bundle. The method waits until at
    /// least one channel satisfies `vacant_units >= vacant_counts[i]`, then returns its index.
    /// Positions with `vacant_counts[i] == 0` are skipped.
    ///
    /// **Prefer [`SteadyActor::wait_vacant_index`](crate::steady_actor::SteadyActor::wait_vacant_index) inside actors:**
    /// that API is graph-shutdown-aware, returns `Option<usize>`, and uses round-robin among lanes.
    /// This bundle-trait method returns `usize` only, does not integrate the actor shutdown signal,
    /// and does not apply monitor round-robin state.
    // ss[related channel.backpressure-never-drop]
    fn wait_vacant_index(
        &self,
        vacant_counts: &[usize],
    ) -> impl std::future::Future<Output = usize>;

    /// Returns the total reserved memory footprint of all channels in the bundle.
    ///
    /// Sums `capacity() × width()` across every lane — the same per-lane formula as
    /// [`Tx::memory_bytes`](Tx::memory_bytes), rolled up for capacity planning:
    ///
    /// ```ignore
    /// let total = bundle.memory_bytes(); // lane0_cap×8 + lane1_cap×8 + …
    /// ```
    ///
    /// # Returns
    /// Combined reserved buffer footprint in bytes.
    // ss[impl channel.memory-usage-telemetry]
    fn memory_bytes(&self) -> usize;

    /// Combined estimated dyn heap ceiling across all lanes in the bundle.
    // ss[impl channel.dynamic-payload-estimate]
    fn dynamic_memory_bytes(&self) -> usize;
}

// ss[related channel.backpressure-never-drop]
impl<T: Sync + Send, const GIRTH: usize> SteadyTxBundleTrait<T, GIRTH>
    for SteadyTxBundle<T, GIRTH>
{
    /// Locks all channels in the bundle concurrently.
    ///
    /// This implementation uses a join operation to acquire locks on all channels simultaneously, ensuring synchronized access.
    // ss[related channel.backpressure-never-drop]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, Tx<T>>> {
        futures::future::join_all(self.iter().map(|m| m.lock()))
    }

    /// Collects metadata from all channels in the bundle.
    ///
    /// This implementation iterates over the bundle, converting each channel into a metadata provider reference and returning them as a fixed-size array.
    // ss[related channel.backpressure-never-drop]
    fn meta_data(&self) -> [&dyn TxMetaDataProvider; GIRTH] {
        self.iter()
            .map(|x| x as &dyn TxMetaDataProvider)
            .collect::<Vec<_>>()
            .try_into()
            .expect("Internal Error")
    }

    /// Waits asynchronously until the specified number of channels have the required vacant units.
    ///
    /// This implementation creates a set of futures to monitor each channel, resolving when enough channels meet the vacancy condition or all channels have been checked.
    // ss[related channel.backpressure-never-drop]
    async fn wait_vacant_units(&self, avail_count: usize, ready_channels: usize) {
        let futures = self.iter().map(|tx| {
            let tx = tx.clone();
            async move {
                let mut tx = tx.lock().await;
                tx.wait_vacant_units(avail_count).await;
            }
            .boxed()
        });

        let mut futures: Vec<_> = futures.collect();
        let mut count_down = ready_channels.min(GIRTH);

        while !futures.is_empty() {
            let (_result, _index, remaining) = select_all(futures).await;
            futures = remaining;
            count_down -= 1;
            if count_down == 0 {
                break;
            }
        }
    }

    // ss[related channel.backpressure-never-drop]
    async fn wait_vacant_index(&self, vacant_counts: &[usize]) -> usize {
        debug_assert_eq!(
            GIRTH,
            vacant_counts.len(),
            "wait_vacant_index: bundle and counts length mismatch"
        );

        // Spawn one future per channel with a non-zero count, tracking its index
        let mut index_futures = Vec::new();
        for (i, &count) in vacant_counts.iter().enumerate() {
            if count == 0 {
                // Immediately return the index for zero-count channels (they're trivially ready)
                return i;
            }
            let tx = self[i].clone();
            index_futures.push(
                async move {
                    let mut tx = tx.lock().await;
                    tx.wait_vacant_units(count).await;
                    i
                }
                .boxed(),
            );
        }

        let (result, _index, _remaining) = select_all(index_futures).await;
        result
    }

    // ss[impl channel.memory-usage-telemetry]
    fn memory_bytes(&self) -> usize {
        self.iter()
            .map(|tx| {
                crate::monitor::channel_ring_memory_footprint(&*TxMetaDataProvider::meta_data(tx))
            })
            .sum()
    }

    fn dynamic_memory_bytes(&self) -> usize {
        self.iter()
            .map(|tx| {
                crate::monitor::channel_dynamic_memory_footprint(&*TxMetaDataProvider::meta_data(
                    tx,
                ))
            })
            .sum()
    }
}

/// Defines an interface for managing a collection of transmission channels.
///
/// This trait focuses on lifecycle operations across a group of channels, such as marking them all as closed.
// ss[related channel.backpressure-never-drop]
pub trait TxBundleTrait {
    /// Marks all channels in the bundle as closed.
    ///
    /// This method signals that no further messages will be sent through any channel in the bundle. It operates in an all-or-nothing manner and is idempotent, ensuring consistent behavior across multiple calls.
    ///
    /// # Returns
    /// A `bool` returning `true` to indicate the request was processed successfully.
    // ss[related channel.backpressure-never-drop]
    fn mark_closed(&mut self) -> bool;

    /// Returns true if all channels have been fully consumed
    // ss[related channel.backpressure-never-drop]
    fn is_all_empty(&mut self) -> bool;
}

// ss[related channel.backpressure-never-drop]
impl<T> TxBundleTrait for TxBundle<'_, T> {
    /// Closes all channels in the bundle.
    ///
    /// This implementation iterates over the bundle, marking each channel as closed. It always completes the operation fully and returns `true` to confirm the request was handled.
    // ss[related channel.backpressure-never-drop]
    fn mark_closed(&mut self) -> bool {
        // Ensures all channels are closed, never stopping early.
        self.iter_mut().for_each(|f| {
            let _ = f.mark_closed();
        });
        true // Always returns true, as the close request is never rejected by this method.
    }

    // ss[related channel.backpressure-never-drop]
    fn is_all_empty(&mut self) -> bool {
        // Ensures all channels are empty and fully consumed
        self.iter().all(|f| f.find_is_empty())
    }
}
