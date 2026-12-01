//! Part of `core/src/steady_rx.rs`: the bundle traits (SteadyRxBundleTrait, RxBundleTrait) and their impls for groups of receivers.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Trait defining the required methods for a steady receiver bundle.
// ss[related philosophy.zero-copy-discipline]
pub trait SteadyRxBundleTrait<T, const GIRTH: usize> {
    /// Acquires the guards for all receivers in the bundle.
    ///
    /// This method prepares all receivers for synchronized access, returning a future that resolves
    /// when every guard is bound. Hold the guards for the life of the actor (guard-first,
    /// bind-all-at-entry); on panic they are dropped and the rings retain their messages.
    ///
    /// # Returns
    /// A future resolving to a collection of channel guards for the receivers.
    // ss[impl philosophy.lock-first-contract]
    // ss[impl actor.lock-first.channels]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, Rx<T>>>;

    /// Guard-first alias for [`SteadyRxBundleTrait::lock`] — the preferred spelling.
    ///
    /// Identical future and semantics; only the vocabulary changes. Steady says
    /// "acquire the guard", not "lock", because this is not a mutex critical section:
    /// guards are held across `.await` for the actor's lifetime.
    // ss[impl philosophy.lock-first-contract]
    // ss[impl actor.lock-first.channels]
    fn acquire_guard(&self) -> futures::future::JoinAll<MutexLockFuture<'_, Rx<T>>> {
        self.lock()
    }

    /// Retrieves metadata for all receivers in the bundle.
    ///
    /// This method collects metadata from each receiver, enabling comprehensive channel information access.
    ///
    /// # Returns
    /// An array of references to metadata providers, one for each receiver.
    // ss[related philosophy.zero-copy-discipline]
    fn meta_data(&self) -> [&dyn RxMetaDataProvider; GIRTH];

    /// Asynchronously waits for a specified number of units to be available in the bundle.
    ///
    /// This method waits until a certain number of receivers have at least the specified number of
    /// messages available, coordinating multi-channel operations.
    ///
    /// # Parameters
    /// - `avail_count`: The number of messages to wait for in each channel.
    /// - `ready_channels`: The number of channels that must meet the availability condition.
    ///
    /// # Returns
    /// A future that resolves when the conditions are met.
    // ss[related philosophy.zero-copy-discipline]
    fn wait_avail_units(
        &self,
        avail_count: usize,
        ready_channels: usize,
    ) -> impl std::future::Future<Output = ()>;

    /// Waits for the first receiver in the bundle to have at least its required item count.
    ///
    /// Each position in `avail_counts` maps positionally to the bundle. The method waits until at
    /// least one channel satisfies `avail_units >= avail_counts[i]`, then returns its index.
    /// Positions with `avail_counts[i] == 0` are skipped.
    ///
    // ss[impl bundle.trait-vs-actor-index]
    /// **Prefer [`SteadyActor::wait_avail_index`](crate::steady_actor::SteadyActor::wait_avail_index) inside actors:**
    /// that API is graph-shutdown-aware, returns `Option<usize>`, and uses round-robin among lanes.
    /// This bundle-trait method returns `usize` only, does not integrate the actor shutdown signal,
    /// and does not apply monitor round-robin state.
    // ss[related philosophy.zero-copy-discipline]
    fn wait_avail_index(&self, avail_counts: &[usize]) -> impl std::future::Future<Output = usize>;

    /// Returns the total reserved memory footprint of all channels in the bundle.
    ///
    /// Sums `capacity() × width()` across every lane — the same per-lane formula as
    /// [`Rx::memory_bytes`](Rx::memory_bytes), rolled up for capacity planning:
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

// ss[related philosophy.zero-copy-discipline]
impl<T: Send + Sync, const GIRTH: usize> SteadyRxBundleTrait<T, GIRTH>
    for SteadyRxBundle<T, GIRTH>
{
    // ss[related philosophy.structural-hierarchy]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, Rx<T>>> {
        futures::future::join_all(self.iter().map(|m| m.lock()))
    }

    // ss[related philosophy.zero-copy-discipline]
    fn meta_data(&self) -> [&dyn RxMetaDataProvider; GIRTH] {
        self.iter()
            .map(|x| x as &dyn RxMetaDataProvider)
            .collect::<Vec<_>>()
            .try_into()
            .expect("Wrong number of elements")
    }

    // ss[related philosophy.zero-copy-discipline]
    async fn wait_avail_units(&self, avail_count: usize, ready_channels: usize) {
        let futures = self.iter().map(|rx| {
            let rx = rx.clone();
            async move {
                let mut guard = rx.lock().await;
                guard.shared_wait_closed_or_avail_units(avail_count).await;
            }
            .boxed()
        });

        let mut count_down = ready_channels.min(GIRTH);
        let mut futures: Vec<_> = futures.collect();
        while !futures.is_empty() {
            let (_result, _index, remaining) = select_all(futures).await;
            futures = remaining;
            count_down -= 1;
            if count_down == 0 {
                break;
            }
        }
    }

    // ss[impl bundle.index-wait-readiness]
    // ss[verify bundle.trait-vs-actor-index]
    async fn wait_avail_index(&self, avail_counts: &[usize]) -> usize {
        debug_assert_eq!(
            GIRTH,
            avail_counts.len(),
            "wait_avail_index: bundle and counts length mismatch"
        );

        // Spawn one future per channel with a non-zero count, tracking its index
        let mut index_futures = Vec::new();
        for (i, &count) in avail_counts.iter().enumerate() {
            if count == 0 {
                // Immediately return the index for zero-count channels (they're trivially ready)
                return i;
            }
            let rx = self[i].clone();
            index_futures.push(
                async move {
                    let mut guard = rx.lock().await;
                    guard.shared_wait_closed_or_avail_units(count).await;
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
            .map(|rx| {
                crate::monitor::channel_ring_memory_footprint(&*RxMetaDataProvider::meta_data(rx))
            })
            .sum()
    }

    fn dynamic_memory_bytes(&self) -> usize {
        self.iter()
            .map(|rx| {
                crate::monitor::channel_dynamic_memory_footprint(&*RxMetaDataProvider::meta_data(
                    rx,
                ))
            })
            .sum()
    }
}

/// Trait defining the required methods for a receiver bundle.
// ss[related philosophy.zero-copy-discipline]
pub trait RxBundleTrait {
    /// Checks if all receivers in the bundle are closed and empty.
    ///
    /// This method is critical for shutdown checks, ensuring all channels have completed processing.
    ///
    /// # Returns
    /// `true` if all receivers are closed and empty, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    fn is_closed_and_empty(&mut self) -> bool;

    /// Checks if all receivers in the bundle are closed.
    ///
    /// This method verifies if all channels have ceased accepting new messages.
    ///
    /// # Returns
    /// `true` if all receivers are closed, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    fn is_closed(&mut self) -> bool;

    /// Checks if all receivers in the bundle are empty.
    ///
    /// This method indicates if no messages remain in any channel, though it is less reliable for
    /// shutdown checks than `is_closed_and_empty`.
    ///
    /// # Returns
    /// `true` if all receivers are empty, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    fn is_empty(&mut self) -> bool;

    /// Checks if the transmitter instance has changed for any receiver in the bundle.
    ///
    /// This method detects updates or replacements in any transmitter, triggering resets if necessary.
    ///
    /// # Returns
    /// `true` if any transmitter instance has changed, `false` otherwise.
    // ss[related philosophy.zero-copy-discipline]
    fn tx_instance_changed(&mut self) -> bool;

    /// Resets the transmitter instance for all receivers in the bundle.
    ///
    /// This method updates the internal state of all receivers to reflect current transmitter instances,
    /// typically after a change is handled.
    // ss[related philosophy.zero-copy-discipline]
    fn tx_instance_reset(&mut self);
}

// ss[related philosophy.zero-copy-discipline]
impl<T> RxBundleTrait for RxBundle<'_, T> {
    // ss[related philosophy.structural-hierarchy]
    fn is_closed_and_empty(&mut self) -> bool {
        self.iter_mut().all(|f| f.is_closed_and_empty())
    }

    // ss[related philosophy.zero-copy-discipline]
    fn is_closed(&mut self) -> bool {
        self.iter_mut().all(|f| f.is_closed())
    }

    // ss[related philosophy.zero-copy-discipline]
    fn is_empty(&mut self) -> bool {
        self.iter_mut().all(|f| f.is_empty())
    }

    // ss[related philosophy.zero-copy-discipline]
    fn tx_instance_changed(&mut self) -> bool {
        if self.iter_mut().any(|f| f.tx_instance_changed()) {
            self.iter_mut().for_each(|f| f.tx_instance_reset());
            true
        } else {
            false
        }
    }

    // ss[related philosophy.zero-copy-discipline]
    fn tx_instance_reset(&mut self) {
        self.iter_mut().for_each(|f| f.tx_instance_reset());
    }
}
