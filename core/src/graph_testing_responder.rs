//! Side-channel responder for stage-based actor testing.

#[allow(unused_imports)]
use super::*;

/// Provides a way to respond to messages from a side channel.
#[derive(Clone)]
// ss[related testing.graph-for-testing]
// ss[impl api.stage-testing]
pub struct SideChannelResponder {
    // ss[related testing.graph-for-testing]
    pub(crate) arc: Arc<Mutex<(SideChannel, Receiver<()>)>>,
    // ss[related testing.graph-for-testing]
    pub(crate) identity: ActorIdentity,
    /// Wall-clock start of the current [`StageWaitFor`] command (peeked, not yet completed).
    // ss[related testing.graph-for-testing]
    pub(crate) stage_wait_start: Arc<StdMutex<Option<Instant>>>,
}

/// Constant for the "ok" message.
// ss[related testing.graph-for-testing]
pub(crate) const OK_MESSAGE: &str = "ok";
/// Constant for the "timeout" message.
// ss[related testing.graph-for-testing]
pub(crate) const TIMEOUT: &str = "timeout, no message";

// ss[related testing.graph-for-testing]
impl SideChannelResponder {
    /// Simulates a direction action by sending a message to a transmitter.
    ///
    /// # Arguments
    /// * `tx_core` - The transmitter core.
    /// * `actor` - The actor instance.
    /// * `index` - The index for the action.
    ///
    /// # Returns
    /// The simulation step result or error.
    // ss[related testing.graph-for-testing]
    pub fn simulate_direction<
        'a,
        T: 'static + Debug + Clone,
        X: TxCore<MsgIn<'a> = T>,
        C: SteadyActor,
    >(
        &self,
        tx_core: &mut X,
        actor: &mut C,
        index: usize,
    ) -> Result<SimStepResult, Box<dyn Error>>
    where
        <X as TxCore>::MsgOut: Send,
        <X as TxCore>::MsgOut: Sync,
        <X as TxCore>::MsgOut: 'static,
    {
        let wait_reset = self.stage_wait_start.clone();
        let r = self.respond_with(
            move |message, actor| {
                let Some(msg) = message.downcast_ref::<StageDirection<X::MsgIn<'a>>>() else {
                    return None;
                };
                match msg {
                    StageDirection::Echo(m) => match actor.try_send(tx_core, m.clone()) {
                        SendOutcome::Success => {
                            if let Ok(mut w) = wait_reset.lock() {
                                *w = None;
                            }
                            Some(Box::new(OK_MESSAGE))
                        }
                        SendOutcome::Blocked(msg) | SendOutcome::Timeout(msg) | SendOutcome::Closed(msg) => Some(Box::new(msg)),
                    },
                    StageDirection::EchoAt(i, m) => {
                        if *i == index {
                            match actor.try_send(tx_core, m.clone()) {
                                SendOutcome::Success => {
                                    if let Ok(mut w) = wait_reset.lock() {
                                        *w = None;
                                    }
                                    Some(Box::new(OK_MESSAGE))
                                }
                                SendOutcome::Blocked(msg) | SendOutcome::Timeout(msg) | SendOutcome::Closed(msg) => Some(Box::new(msg)),
                            }
                        } else {
                            None
                        }
                    }
                }
            },
            actor,
        );

        match r {
            Ok(true) => Ok(SimStepResult::DidWork),
            Ok(false) => Ok(SimStepResult::NoWork),
            Err(e) => Err(format!("error: {:?}", e).into()),
        }
    }

    /// Simulates waiting for a message on a receiver.
    ///
    /// # Arguments
    /// * `rx_core` - The receiver core.
    /// * `actor` - The actor instance.
    /// * `index` - The index for the action.
    ///
    /// # Returns
    /// The simulation step result or error.
    // ss[related testing.graph-for-testing]
    pub fn simulate_wait_for<
        T: Debug + Eq + 'static,
        X: RxCore<MsgOut = T>,
        C: SteadyActor,
    >(
        &self,
        rx_core: &mut X,
        actor: &mut C,
        index: usize,
    ) -> Result<SimStepResult, Box<dyn Error>>
    where
        <X as RxCore>::MsgOut: std::fmt::Debug,
    {
        let wait_clock = self.stage_wait_start.clone();
        let r = self.respond_with(
            move |message, actor_guard| {
                let Some(wait_for) = message.downcast_ref::<StageWaitFor<X::MsgOut>>() else {
                    return None;
                };

                let message = match wait_for {
                    StageWaitFor::Message(m, t) => Some((m, t)),
                    StageWaitFor::MessageAt(i, m, t) => {
                        if *i == index {
                            Some((m, t))
                        } else {
                            None
                        }
                    }
                };

                if let Some((expected, timeout)) = message {
                    match actor_guard.try_take(rx_core) {
                        Some(measured) => {
                            if let Ok(mut w) = wait_clock.lock() {
                                *w = None;
                            }
                            if expected.eq(&measured) {
                                Some(Box::new(OK_MESSAGE))
                            } else {
                                let failure = format!("no match {:?} {:?}", expected, measured);
                                Some(Box::new(failure))
                            }
                        }
                        None => {
                            let mut g = wait_clock.lock().ok()?;
                            match *g {
                                None => {
                                    *g = Some(Instant::now());
                                    None
                                }
                                Some(start) => {
                                    if start.elapsed() >= *timeout {
                                        *g = None;
                                        error!("timeout: {:?}", timeout);
                                        Some(Box::new(TIMEOUT.to_string()))
                                    } else {
                                        None
                                    }
                                }
                            }
                        }
                    }
                } else {
                    None
                }
            },
            actor,
        );
        match r {
            Ok(true) => Ok(SimStepResult::DidWork),
            Ok(false) => Ok(SimStepResult::NoWork),
            Err(e) => Err(format!("error: {:?}", e).into()),
        }
    }

    /// Creates a new `SideChannelResponder`.
    ///
    /// # Arguments
    /// * `arc` - The side channel and shutdown receiver.
    /// * `identity` - The actor identity.
    ///
    /// # Returns
    /// A new `SideChannelResponder` instance.
    // ss[related testing.graph-for-testing]
    pub fn new(
        arc: Arc<Mutex<(SideChannel, Receiver<()>)>>,
        identity: ActorIdentity,
    ) -> Self {
        SideChannelResponder {
            arc,
            identity,
            stage_wait_start: Arc::new(StdMutex::new(None)),
        }
    }

    /// Waits for a specified number of requests to be available.
    ///
    /// # Arguments
    /// * `count` - The number of requests to wait for.
    ///
    /// # Returns
    /// `true` if the count is met, `false` if shutdown is in process.
    // ss[related testing.graph-for-testing]
    pub async fn wait_available_units(&mut self, count: usize) -> bool {
        let mut guard = self.arc.lock().await;
        let ((_tx, rx), shutdown) = guard.deref_mut();

        if rx.occupied_len() >= count {
            true
        } else {
            let mut one_down = shutdown;
            if !one_down.is_terminated() {
                let mut operation = &mut rx.wait_occupied(count);
                select! { _ = one_down => false, _ = operation => true }
            } else {
                false
            }
        }
    }

    /// Listens for a message and echoes it to all outgoing channels in a bundle.
    ///
    /// # Arguments
    /// * `actor` - The actor instance.
    /// * `target_tx_bundle` - The bundle of outgoing channels.
    ///
    /// # Returns
    /// `true` if the operation succeeded, `false` otherwise.
    // ss[related testing.graph-for-testing]
    pub async fn echo_responder_bundle<
        M: 'static + Clone + Debug + Send,
        C: SteadyActor,
    >(
        &self,
        actor: &mut C,
        target_tx_bundle: &mut TxBundle<'_, M>,
    ) -> Result<bool, Box<dyn Error>> {
        if let Some(true) = self.should_apply::<M>().await {
            let girth = target_tx_bundle.len();

            for t in target_tx_bundle.iter_mut() {
                if !actor.wait_vacant(&mut *t, 1).await {
                    return Ok(true);
                }
            }

            self.respond_with(
                |message, actor| {
                    let msg = message.downcast_ref::<M>().expect("error casting");
                    let total: usize = (0..girth)
                        .filter(|&c| {
                            actor.try_send(&mut target_tx_bundle[c], msg.clone()).is_sent()
                        })
                        .count();

                    if total == girth {
                        Some(Box::new("ok".to_string()))
                    } else {
                        let failure =
                            format!("failed to echo to {:?} channels", girth - total);
                        Some(Box::new(failure))
                    }
                },
                actor,
            )
        } else {
            Ok(false)
        }
    }

    /// Verifies a message matches all incoming messages from a bundle of channels.
    ///
    /// # Arguments
    /// * `actor` - The actor instance.
    /// * `source_rx` - The bundle of incoming channels.
    ///
    /// # Returns
    /// `true` if the operation succeeded, `false` otherwise.
    // ss[related testing.graph-for-testing]
    pub async fn equals_responder_bundle<
        M: 'static + Clone + Debug + Send + Eq,
        C: SteadyActor,
    >(
        &self,
        actor: &mut C,
        source_rx: &mut RxBundle<'_, M>,
    ) -> Result<bool, Box<dyn Error>> {
        if let Some(true) = self.should_apply::<M>().await {
            let girth = source_rx.len();

            for x in 0..girth {
                let srx: &mut MutexGuard<Rx<M>> = &mut source_rx[x];
                if !actor.wait_avail(srx, 1).await {
                    return Ok(true);
                }
            }

            self.respond_with(
                |message, actor| {
                    let msg: &M = message.downcast_ref::<M>().expect("error casting");
                    let total = (0..girth)
                        .filter_map(|c| actor.try_take(&mut source_rx[c]))
                        .filter(|m| m.eq(msg))
                        .count();

                    if girth == total {
                        Some(Box::new("ok".to_string()))
                    } else {
                        let failure =
                            format!("match failure {:?} of {:?}", msg, girth - total);
                        Some(Box::new(failure))
                    }
                },
                actor,
            )
        } else {
            Ok(false)
        }
    }

    /// Checks if the next message in the queue matches the expected type without consuming it.
    ///
    /// # Type Parameters
    /// * `M` - The expected message type.
    ///
    /// # Returns
    /// `Some(true)` if the type matches, `Some(false)` if not, or `None` if no message is available.
    // ss[related testing.graph-for-testing]
    pub async fn should_apply<M: 'static>(&self) -> Option<bool> {
        let mut guard = self.arc.lock().await;
        let ((_, rx), _) = guard.deref_mut();

        if let Some(q) = rx.try_peek() {
            let is_correct_type = q.is::<M>();
            if !is_correct_type {
                debug!(
                    "should_apply: message at channel head does not match the requested type parameter"
                );
            }
            Some(is_correct_type)
        } else {
            None
        }
    }

    /// Waits until at least one message is available to process.
    // ss[related testing.graph-for-testing]
    pub async fn wait_avail(&self) {
        let mut guard = self.arc.lock().await;
        let ((_, rx), _) = guard.deref_mut();

        let _ = rx.wait_occupied(1).await;
    }

    /// Returns the number of available messages in the queue.
    // ss[related testing.graph-for-testing]
    pub fn avail(&self) -> usize {
        let mut guard = self.arc.try_lock().expect("internal lock issue");
        let ((_, rx), _) = guard.deref_mut();
        rx.occupied_len()
    }

    /// Responds to messages from the side channel using the provided function.
    ///
    /// # Arguments
    /// * `f` - A function that takes a message and returns a response.
    /// * `actor` - The actor instance.
    ///
    /// # Returns
    /// `true` if a message was handled and a response was sent to the test thread,
    /// `false` if there was nothing to do or the handler could not complete yet, or an error.
    // ss[related testing.graph-for-testing]
    pub fn respond_with<F, C>(
        &self,
        mut f: F,
        actor: &mut C,
    ) -> Result<bool, Box<dyn Error>>
    where
        C: SteadyActor,
        F: FnMut(&Box<dyn Any + Send + Sync>, &mut C) -> Option<Box<dyn Any + Send + Sync>>,
    {
        let mut guard = self.arc.try_lock().expect("internal lock error, should probably try again");
        let ((tx, rx), _shutdown) = guard.deref_mut();

        if rx.is_empty() {
            return Ok(false);
        }
        if let Some(q) = rx.try_peek() {
            if let Some(r) = f(q, actor) {
                match tx.try_push(r) {
                    Ok(_) => {
                        let _ = rx.try_pop();
                        Ok(true)
                    }
                    Err(e) => {
                        error!(
                            "Error sending test implementation response: {:?} Identity: {:?}",
                            e, self.identity
                        );
                        Err("internal error pushing response".into())
                    }
                }
            } else {
                Ok(false)
            }
        } else {
            Ok(false)
        }
    }
}

