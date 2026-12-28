//! StageManager side channels for full-graph integration tests.
//!
//! Invariant: unit tests call `internal_behavior` directly; this module is for wiring tests via
//! `actor_perform`. See `docs/arch/003-graph-testing-side-channel.md`.

// ss[related testing.graph-for-testing]
use std::any::Any;
// ss[related testing.graph-for-testing]
use std::collections::HashMap;
// ss[related testing.graph-for-testing]
use std::error::Error;
// ss[related testing.graph-for-testing]
use std::fmt::Debug;
// ss[related testing.graph-for-testing]
use std::ops::DerefMut;
// ss[related testing.graph-for-testing]
use std::sync::Arc;
// ss[related testing.graph-for-testing]
use std::sync::Mutex as StdMutex;
// ss[related testing.graph-for-testing]
use std::time::{Duration, Instant};
// ss[related testing.graph-for-testing]
use async_ringbuf::AsyncRb;
// ss[related testing.graph-for-testing]
use async_ringbuf::consumer::AsyncConsumer;
// ss[related testing.graph-for-testing]
use async_ringbuf::producer::AsyncProducer;
// ss[related testing.graph-for-testing]
use log::*;
// ss[related testing.graph-for-testing]
use futures_util::lock::{Mutex, MutexGuard};
// ss[related testing.graph-for-testing]
use async_ringbuf::traits::Split;
// ss[related testing.graph-for-testing]
use futures::channel::oneshot::Receiver;
// ss[related testing.graph-for-testing]
use futures_util::future::FusedFuture;
// ss[related testing.graph-for-testing]
use futures_util::select;
// ss[related testing.graph-for-testing]
use ringbuf::consumer::Consumer;
// ss[related testing.graph-for-testing]
use crate::{ActorIdentity, ActorName, Rx, RxBundle, SteadyActor, TxBundle};
// ss[related testing.graph-for-testing]
use crate::channel_builder::{ChannelBacking, InternalReceiver, InternalSender};
// ss[related testing.graph-for-testing]
use ringbuf::traits::Observer;
// ss[related testing.graph-for-testing]
use crate::actor_builder::NodeTxRx;
// ss[related testing.graph-for-testing]
use crate::steady_actor::SendOutcome;
// ss[related testing.graph-for-testing]
use crate::core_rx::RxCore;
// ss[related testing.graph-for-testing]
use crate::core_tx::TxCore;
// ss[related testing.graph-for-testing]
use ringbuf::producer::Producer;
// ss[related testing.graph-for-testing]
use crate::simulate_edge::SimStepResult;

/// Represents the result of a graph test, which can be either success or error.
///
/// Used to encapsulate the outcome of testing a graph of actors within the SteadyState framework.
#[derive(Debug)]
// ss[related testing.graph-for-testing]
pub enum GraphTestResult<K, E>
where
    K: Any + Send + Sync + Debug,
    E: Any + Send + Sync + Debug,
{
    /// Indicates a successful test result, containing the value `K`.
    Ok(K),
    /// Indicates a failed test result, containing the error value `E`.
    Err(E),
}

/// Manages side channels for nodes in the graph, providing a central message hub.
///
/// Each node holds its own lock on read and write to the backplane.
/// The backplane ensures only one user can hold it at a time.
#[derive(Clone, Default)]
// ss[impl testing.stage-manager-integration]
pub struct StageManager {
    node: HashMap<ActorName, Arc<NodeTxRx>>,
    // ss[related testing.graph-for-testing]
    pub(crate) backplane: HashMap<ActorName, Arc<Mutex<SideChannel>>>,
}

// ss[related testing.graph-for-testing]
impl Debug for StageManager {
    // ss[related testing.graph-for-testing]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SideChannelHub")
            .field("node", &self.node)
            .finish()
    }
}

/// Type alias for a side channel, which is a pair of internal sender and receiver.
// ss[related testing.graph-for-testing]
pub(crate) type SideChannel =
(InternalSender<Box<dyn Any + Send + Sync>>, InternalReceiver<Box<dyn Any + Send + Sync>>);

/// Marker trait for actions that can be performed on a stage.
// ss[related testing.graph-for-testing]
// ss[impl api.stage-testing]
pub trait StageAction {}

/// Represents a direction action for a stage, such as echoing a message.
// ss[related testing.graph-for-testing]
// ss[impl api.stage-testing]
pub enum StageDirection<T> {
    /// Echo a message.
    Echo(T),
    /// Echo a message at a specific index.
    EchoAt(usize, T),
}

/// Represents a wait-for action for a stage, such as waiting for a message.
// ss[related testing.graph-for-testing]
// ss[impl api.stage-testing]
pub enum StageWaitFor<T: Debug + Eq> {
    /// Wait for a specific message with a timeout.
    Message(T, Duration),
    /// Wait for a specific message at a given index with a timeout.
    MessageAt(usize, T, Duration),
}

// ss[related testing.graph-for-testing]
impl<T: Debug + Eq> StageAction for StageWaitFor<T> {}
// ss[related testing.graph-for-testing]
impl<T: Debug + Clone> StageAction for StageDirection<T> {}

// ss[related testing.graph-for-testing]
impl StageManager {
    /// Retrieves the transmitter and receiver for a node by its id.
    ///
    /// # Arguments
    /// * `key` - The name of the node.
    ///
    /// # Returns
    /// An `Option` containing an `Arc<NodeTxRx>` if the node exists.
    // ss[related testing.graph-for-testing]
    pub(crate) fn node_tx_rx(&self, key: ActorName) -> Option<Arc<NodeTxRx>> {
        self.node.get(&key).cloned()
    }

    /// Registers a new node with the specified name and capacity.
    ///
    /// # Arguments
    /// * `key` - The name of the node.
    /// * `capacity` - The capacity of the ring buffer.
    /// * `shutdown_rx` - The shutdown receiver for the node.
    ///
    /// # Returns
    /// `true` if the node was registered, `false` if it already exists.
    // ss[related testing.graph-for-testing]
    pub(crate) fn register_node(
        &mut self,
        key: ActorName,
        capacity: usize,
        shutdown_rx: Receiver<()>,
    ) -> bool {
        let rb = AsyncRb::<ChannelBacking<Box<dyn Any + Send + Sync>>>::new(capacity);
        let (sender_tx, receiver_tx) = rb.split();

        let rb = AsyncRb::<ChannelBacking<Box<dyn Any + Send + Sync>>>::new(capacity);
        let (sender_rx, receiver_rx) = rb.split();

        if self.node.contains_key(&key) || self.backplane.contains_key(&key) {
            trace!(
                "Node with name {:?} already exists, check suffix usage",
                key
            );
            false
        } else {
            self.node.insert(
                key,
                Arc::new(Mutex::new(((sender_rx, receiver_tx), shutdown_rx))),
            );
            self.backplane
                .insert(key, Arc::new(Mutex::new((sender_tx, receiver_rx))));
            true
        }
    }

    /// Performs an action on an actor by name.
    ///
    /// # Arguments
    /// * `name` - The name of the actor.
    /// * `action` - The action to perform.
    ///
    /// # Returns
    /// The result of the action as a boxed value or error.
    // ss[related testing.graph-for-testing]
    pub fn actor_perform<S: StageAction + 'static + Send + Sync>(
        &self,
        name: &'static str,
        action: S,
    ) -> Result<Box<dyn Any + Send + Sync>, Box<dyn Error>> {
        self.call_actor_internal(Box::new(action), ActorName::new(name, None))
    }

    /// Performs an action on an actor by name and suffix.
    ///
    /// # Arguments
    /// * `name` - The name of the actor.
    /// * `suffix` - The suffix for the actor name.
    /// * `action` - The action to perform.
    ///
    /// # Returns
    /// The result of the action as a boxed value or error.
    // ss[related testing.graph-for-testing]
    pub fn actor_perform_with_suffix<S: StageAction + 'static + Send + Sync>(
        &self,
        name: &'static str,
        suffix: usize,
        action: S,
    ) -> Result<Box<dyn Any + Send + Sync>, Box<dyn Error>> {
        self.call_actor_internal(Box::new(action), ActorName::new(name, Some(suffix)))
    }

    /// Sends a message to a node and waits for a response.
    ///
    /// # Arguments
    /// * `msg` - The message to send.
    /// * `id` - The name of the node.
    ///
    /// # Returns
    /// The response message or an error.
    // ss[related testing.graph-for-testing]
    pub(crate) fn call_actor_internal(
        &self,
        msg: Box<dyn Any + Send + Sync>,
        id: ActorName,
    ) -> Result<Box<dyn Any + Send + Sync>, Box<dyn Error>> {
        // ss[related testing.graph-for-testing]
        use crate::core_exec;

        if let Some(sc) = self.backplane.get(&id) {
            core_exec::block_on(async move {
                let mut sc_guard = sc.lock().await;
                let (tx, rx) = sc_guard.deref_mut();
                match tx.push(msg).await {
                    Ok(_) => {
                        if let Some(response) = rx.pop().await {
                            let is_ok = response
                                .downcast_ref::<&str>()
                                .map(|msg| *msg == OK_MESSAGE)
                                .or_else(|| {
                                    response
                                        .downcast_ref::<String>()
                                        .map(|msg| msg == OK_MESSAGE)
                                })
                                .unwrap_or(false);

                            let is_timeout = response
                                .downcast_ref::<&str>()
                                .map(|msg| *msg == TIMEOUT)
                                .or_else(|| {
                                    response
                                        .downcast_ref::<String>()
                                        .map(|msg| msg == TIMEOUT)
                                })
                                .unwrap_or(false);

                            if is_ok {
                                Ok(response)
                            } else if is_timeout {
                                Err(TIMEOUT.into())
                            } else {
                                Err("Actor responded with unexpected message".into())
                            }
                        } else {
                            error!("Actor responded unexpected message");
                            Err("Actor disconnected, no response".into())
                        }
                    }
                    Err(e) => {
                        error!("Error sending test request: {:?}", e);
                        Err("Unable to send request, see logs".into())
                    }
                }
            })
        } else {
            error!("Actor with name {:?} not found", id);
            Err("Unable to find the target actor.".into())
        }
    }
}

#[path = "graph_testing_responder.rs"]
mod graph_testing_responder;
pub use graph_testing_responder::SideChannelResponder;
pub(crate) use graph_testing_responder::{OK_MESSAGE, TIMEOUT};

#[cfg(test)]
// ss[related testing.graph-for-testing]
#[path = "graph_testing_tests.rs"]
mod graph_testing_tests;
