//! Part of `core/src/distributed/aqueduct_stream.rs`: stream bundle types and traits (arrays of stream Tx/Rx and their lock/clone helpers).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

/// Type alias for an array of fixed size (GIRTH) containing thread-safe transmitters (Tx) for lazy-initialized streams.
// ss[related distributed.aqueduct-stream]
pub type LazySteadyStreamTxBundle<T, const GIRTH: usize> = [LazyStreamTx<T>; GIRTH];

/// Type alias for an array of fixed size (GIRTH) containing thread-safe receivers (Rx) for lazy-initialized streams.
// ss[related distributed.aqueduct-stream]
pub type LazySteadyStreamRxBundle<T, const GIRTH: usize> = [LazyStreamRx<T>; GIRTH];

/// Trait for cloning a bundle of lazy-initialized transmitter streams, triggering channel initialization if needed.
// ss[related distributed.aqueduct-stream]
pub trait LazySteadyStreamTxBundleClone<T: StreamControlItem, const GIRTH: usize> {
    /// Creates a new bundle of thread-safe transmitters by cloning the lazy-initialized channels and initializing them if not already done.
    // ss[related philosophy.structural-hierarchy]
    fn clone(&self) -> SteadyStreamTxBundle<T, GIRTH>;
}

/// Trait for cloning a bundle of lazy-initialized receiver streams, triggering channel initialization if needed.
// ss[related distributed.aqueduct-stream]
pub trait LazySteadyStreamRxBundleClone<T: StreamControlItem, const GIRTH: usize> {
    /// Creates a new bundle of thread-safe receivers by cloning the lazy-initialized channels and initializing them if not already done.
    // ss[related philosophy.structural-hierarchy]
    fn clone(&self) -> SteadyStreamRxBundle<T, GIRTH>;
}

/// Implementation of cloning for a bundle of lazy-initialized transmitter streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem, const GIRTH: usize> LazySteadyStreamTxBundleClone<T, GIRTH>
    for LazySteadyStreamTxBundle<T, GIRTH>
{
    // ss[related philosophy.structural-hierarchy]
    fn clone(&self) -> SteadyStreamTxBundle<T, GIRTH> {
        let tx_clones: Vec<SteadyStreamTx<T>> = self.iter().map(|l| l.clone()).collect();
        match tx_clones.try_into() {
            Ok(array) => Arc::new(array),
            Err(_) => {
                panic!("Internal error, bad length");
            }
        }
    }
}

/// Implementation of cloning for a bundle of lazy-initialized receiver streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem, const GIRTH: usize> LazySteadyStreamRxBundleClone<T, GIRTH>
    for LazySteadyStreamRxBundle<T, GIRTH>
{
    // ss[related philosophy.structural-hierarchy]
    fn clone(&self) -> SteadyStreamRxBundle<T, GIRTH> {
        let rx_clones: Vec<SteadyStreamRx<T>> = self.iter().map(|l| l.clone()).collect();
        match rx_clones.try_into() {
            Ok(array) => Arc::new(array),
            Err(_) => {
                panic!("Internal error, bad length");
            }
        }
    }
}

/// Type alias for a thread-safe, fixed-size array of receiver streams wrapped in an Arc.
// ss[related distributed.aqueduct-stream]
pub type SteadyStreamRxBundle<T, const GIRTH: usize> = Arc<[SteadyStreamRx<T>; GIRTH]>;

/// Type alias for a thread-safe, fixed-size array of transmitter streams wrapped in an Arc.
// ss[related distributed.aqueduct-stream]
pub type SteadyStreamTxBundle<T, const GIRTH: usize> = Arc<[SteadyStreamTx<T>; GIRTH]>;

/// Trait providing methods for interacting with a bundle of receiver streams.
// ss[related distributed.aqueduct-stream]
pub trait SteadyStreamRxBundleTrait<T: StreamControlItem, const GIRTH: usize> {
    /// Acquires the guards for all receivers in the bundle, returning a future that resolves when every guard is bound.
    // ss[related philosophy.structural-hierarchy]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, StreamRx<T>>>;

    /// Guard-first alias for [`SteadyStreamRxBundleTrait::lock`] — the preferred spelling.
    ///
    /// Identical future and semantics; only the vocabulary changes. Hold the guards for the
    /// life of the actor; this is not a mutex critical section.
    // ss[related distributed.aqueduct-stream]
    fn acquire_guard(&self) -> futures::future::JoinAll<MutexLockFuture<'_, StreamRx<T>>> {
        self.lock()
    }

    /// Retrieves metadata for the control channels of all receivers in the bundle.
    // ss[related distributed.aqueduct-stream]
    fn control_meta_data(&self) -> [&dyn RxMetaDataProvider; GIRTH];

    /// Retrieves metadata for the payload channels of all receivers in the bundle.
    // ss[related distributed.aqueduct-stream]
    fn payload_meta_data(&self) -> [&dyn RxMetaDataProvider; GIRTH];
}

/// Implementation of receiver bundle operations for a thread-safe array of receiver streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem, const GIRTH: usize> SteadyStreamRxBundleTrait<T, GIRTH>
    for SteadyStreamRxBundle<T, GIRTH>
{
    // ss[related philosophy.structural-hierarchy]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, StreamRx<T>>> {
        futures::future::join_all(self.iter().map(|m| m.lock()))
    }

    // ss[related distributed.aqueduct-stream]
    fn control_meta_data(&self) -> [&dyn RxMetaDataProvider; GIRTH] {
        self.iter()
            .map(|steady_stream| steady_stream as &dyn RxMetaDataProvider)
            .collect::<Vec<_>>()
            .try_into()
            .expect("Internal Error")
    }

    // ss[related distributed.aqueduct-stream]
    fn payload_meta_data(&self) -> [&dyn RxMetaDataProvider; GIRTH] {
        self.iter()
            .map(|steady_stream| {
                {
                    steady_stream
                        .try_lock()
                        .expect("Internal error")
                        .spotlight_control = false;
                }
                steady_stream as &dyn RxMetaDataProvider
            })
            .collect::<Vec<_>>()
            .try_into()
            .expect("Internal Error")
    }
}

/// Trait providing methods for interacting with a bundle of transmitter streams.
// ss[related distributed.aqueduct-stream]
pub trait SteadyStreamTxBundleTrait<T: StreamControlItem, const GIRTH: usize> {
    /// Acquires the guards for all transmitters in the bundle, returning a future that resolves when every guard is bound.
    // ss[related philosophy.structural-hierarchy]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, StreamTx<T>>>;

    /// Guard-first alias for [`SteadyStreamTxBundleTrait::lock`] — the preferred spelling.
    ///
    /// Identical future and semantics; only the vocabulary changes. Hold the guards for the
    /// life of the actor; this is not a mutex critical section.
    // ss[related distributed.aqueduct-stream]
    fn acquire_guard(&self) -> futures::future::JoinAll<MutexLockFuture<'_, StreamTx<T>>> {
        self.lock()
    }

    /// Retrieves metadata for the control channels of all transmitters in the bundle.
    // ss[related distributed.aqueduct-stream]
    fn control_meta_data(&self) -> [&dyn TxMetaDataProvider; GIRTH];

    /// Retrieves metadata for the payload channels of all transmitters in the bundle.
    // ss[related distributed.aqueduct-stream]
    fn payload_meta_data(&self) -> [&dyn TxMetaDataProvider; GIRTH];
}

/// Implementation of transmitter bundle operations for a thread-safe array of transmitter streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem, const GIRTH: usize> SteadyStreamTxBundleTrait<T, GIRTH>
    for SteadyStreamTxBundle<T, GIRTH>
{
    // ss[related philosophy.structural-hierarchy]
    fn lock(&self) -> futures::future::JoinAll<MutexLockFuture<'_, StreamTx<T>>> {
        futures::future::join_all(self.iter().map(|m| m.lock()))
    }

    // ss[related distributed.aqueduct-stream]
    fn control_meta_data(&self) -> [&dyn TxMetaDataProvider; GIRTH] {
        self.iter()
            .map(|steady_stream| steady_stream as &dyn TxMetaDataProvider)
            .collect::<Vec<_>>()
            .try_into()
            .expect("Internal Error")
    }

    // ss[related distributed.aqueduct-stream]
    fn payload_meta_data(&self) -> [&dyn TxMetaDataProvider; GIRTH] {
        self.iter()
            .map(|steady_stream| {
                {
                    steady_stream
                        .try_lock()
                        .expect("Internal error")
                        .spotlight_control = false;
                }
                steady_stream as &dyn TxMetaDataProvider
            })
            .collect::<Vec<_>>()
            .try_into()
            .expect("Internal Error")
    }
}

//////////////////////////////////////////////
/////   run loop functions
/////////////////////////////////

/// Type alias for a vector of locked transmitter stream guards.
// ss[related distributed.aqueduct-stream]
// ss[impl api.stream-bundle-guards]
pub type StreamTxBundle<'a, T> = Vec<MutexGuard<'a, StreamTx<T>>>;

/// Type alias for a vector of locked receiver stream guards.
// ss[related distributed.aqueduct-stream]
// ss[impl api.stream-bundle-guards]
pub type StreamRxBundle<'a, T> = Vec<MutexGuard<'a, StreamRx<T>>>;

/// Trait for managing a bundle of transmitter channels during runtime.
// ss[related distributed.aqueduct-stream]
pub trait StreamTxBundleTrait {
    /// Marks all channels in the bundle as closed, signaling that no further data will be sent.
    // ss[related philosophy.structural-hierarchy]
    fn mark_closed(&mut self) -> bool;
}

/// Trait for inspecting the state of a bundle of receiver channels during runtime.
// ss[related distributed.aqueduct-stream]
pub trait StreamRxBundleTrait {
    /// Checks if all channels in the bundle are closed and have no remaining data.
    // ss[related philosophy.structural-hierarchy]
    fn is_closed_and_empty(&mut self) -> bool;

    /// Checks if all channels in the bundle are closed.
    // ss[related distributed.aqueduct-stream]
    fn is_closed(&mut self) -> bool;

    /// Checks if all channels in the bundle have no remaining data.
    // ss[related distributed.aqueduct-stream]
    fn is_empty(&mut self) -> bool;
}

/// Implementation of transmitter bundle operations for a vector of locked transmitter streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> StreamTxBundleTrait for StreamTxBundle<'_, T> {
    // ss[related philosophy.structural-hierarchy]
    fn mark_closed(&mut self) -> bool {
        if self.is_empty() {
            trace!("bundle has no streams, nothing found to be closed");
            return true; // true we did close nothing
        }
        // NOTE: must be all or nothing it never returns early
        self.iter_mut().for_each(|f| {
            let _ = f.mark_closed();
        });
        true // always returns true, close request is never rejected by this method.
    }
}

/// Implementation of receiver bundle operations for a vector of locked receiver streams.
// ss[related distributed.aqueduct-stream]
impl<T: StreamControlItem> StreamRxBundleTrait for StreamRxBundle<'_, T> {
    // ss[related philosophy.structural-hierarchy]
    fn is_closed_and_empty(&mut self) -> bool {
        self.iter_mut().all(|f| f.is_closed_and_empty())
    }

    // ss[related distributed.aqueduct-stream]
    fn is_closed(&mut self) -> bool {
        self.iter_mut().all(|f| f.is_closed())
    }

    // ss[related distributed.aqueduct-stream]
    fn is_empty(&mut self) -> bool {
        self.iter_mut().all(|f| f.is_empty())
    }
}
