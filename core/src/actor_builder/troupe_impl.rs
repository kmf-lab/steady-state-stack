//! Part of `core/src/actor_builder/troupe.rs`: the Troupe methods that add, spawn and poll actor slots.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

// ss[related actor.regeneration-survives]
impl Troupe {
    /// Creates a new `Troupe` instance with a unique team identifier derived from the graph.
    ///
    /// # Arguments
    ///
    /// * `graph` - A reference to the `Graph` from which to derive the team count.
    ///
    /// # Returns
    ///
    /// A new `Troupe` instance.
    // ss[related actor.regeneration-survives]
    pub(crate) fn new(graph: &Graph) -> Self {
        Troupe {
            future_builder: VecDeque::new(),
            team_id: graph.team_count.fetch_add(1, Ordering::SeqCst),
            name: None,
            kind: TroupeKind::Normal,
        }
    }

    /// Build-time bag for packing (`Graph::dynamic_troupe`). Not an OS thread.
    // ss[impl troupe.dynamic-is-a-bag]
    pub(crate) fn new_dynamic(graph: &Graph) -> Self {
        Troupe {
            future_builder: VecDeque::new(),
            team_id: graph.team_count.fetch_add(1, Ordering::SeqCst),
            name: None,
            kind: TroupeKind::Dynamic,
        }
    }

    /// Sets a custom name for the troupe.
    ///
    /// # Arguments
    ///
    /// * `name` - THE custom name for the troupe.
    ///
    /// # Returns
    ///
    /// A mutable reference to the `Troupe` instance.
    // ss[related actor.regeneration-survives]
    pub fn with_name(&mut self, name: &str) -> &mut Self {
        self.name = Some(name.to_string());
        self
    }

    /// Adds an actor to the troupe with the specified context and execution parameters.
    ///
    /// # Arguments
    ///
    /// * `context_archetype` - THE archetype containing the actor's execution logic and context.
    /// * `frame_rate_ms` - THE frame rate in milliseconds for telemetry data collection.
    /// * `is_for_test` - Flag indicating whether the actor is for testing purposes.
    /// * `stack_size` - Optional stack size for the actor.
    // ss[related actor.regeneration-survives]
    pub(crate) fn add_actor(
        &mut self,
        context_archetype: SteadyContextArchetype<DynCall>,
        frame_rate_ms: u64,
        is_for_test: bool,
        stack_size: Option<usize>,
    ) {
        self.future_builder.push_back(FutureBuilderType::new(
            context_archetype.clone(),
            frame_rate_ms,
            is_for_test,
            stack_size,
        ));
    }

    /// Transfers the front actor to another `Troupe`.
    ///
    /// # Arguments
    ///
    /// * `other` - THE target `Troupe` to receive the actor.
    ///
    /// # Returns
    ///
    /// `true` if an actor was transferred, `false` if the troupe is empty.
    // ss[related actor.regeneration-survives]
    pub fn transfer_front_to(&mut self, other: &mut Self) -> bool {
        if let Some(f) = self.future_builder.pop_front() {
            other.future_builder.push_back(f);
            true
        } else {
            false
        }
    }

    /// Transfers the back actor to another `Troupe`.
    ///
    /// # Arguments
    ///
    /// * `other` - THE target `Troupe` to receive the actor.
    ///
    /// # Returns
    ///
    /// `true` if an actor was transferred, `false` if the troupe is empty.
    // ss[related actor.regeneration-survives]
    pub fn transfer_back_to(&mut self, other: &mut Self) -> bool {
        if let Some(f) = self.future_builder.pop_back() {
            other.future_builder.push_back(f);
            true
        } else {
            false
        }
    }

    /// Spawns the troupe, executing all actors on a shared thread.
    ///
    /// # Returns
    ///
    /// THE number of actors spawned.
    // ss[related actor.regeneration-survives]
    // ss[impl troupe.dynamic-channel-establish]
    pub(crate) fn spawn(self) -> usize {
        let count = Arc::new(AtomicUsize::new(0));
        if self.future_builder.is_empty() {
            return 0;
        }

        let (local_send, local_take) = oneshot::channel();
        let count_task = count.clone();
        let team_id = self.team_id;
        let max_stack_size = self
            .future_builder
            .iter()
            .filter_map(|f| f.stack_size)
            .max();

        // 1. ATOMIC REGISTRATION: Register all actors on the main thread.
        // This ensures the Graph is fully aware of all "voters" before any thread starts polling.
        let slots: Vec<ActorSlot> = self
            .future_builder
            .into_iter()
            .map(|f| ActorSlot {
                fun: f.register(),
                ctx: f.context(team_id),
                arch: f.fun.clone(),
            })
            .collect();

        count_task.store(slots.len(), Ordering::SeqCst);

        let thread_name = self
            .name
            .clone()
            .unwrap_or_else(|| format!("Troupe-{}", team_id));

        let mut thread_builder = std::thread::Builder::new().name(thread_name);
        if let Some(size) = max_stack_size {
            thread_builder = thread_builder.stack_size(size);
        }

        let handle = thread_builder.spawn(move || {
            let super_task = async move {
                #[cfg(feature = "core_affinity")]
                if let Err(e) = pin_thread_to_core(team_id) {
                    eprintln!("Failed to pin thread to core {}: {:?}", team_id, e);
                }

                // 2. SIGNAL-FIRST: Tell the main thread we are alive.
                let _ = local_send.send(());

                let mut futures = FuturesUnordered::new();
                for slot in slots {
                    futures.push(Self::build_async_fun(slot));
                }

                while let Some(outcome) = futures.next().await {
                    let mut slot = outcome.slot;
                    match outcome.result {
                        Ok(Ok(_)) => {
                            // Actor finished cleanly
                            exit_actor_registration(&slot.arch);
                        }
                        Ok(Err(e)) => {
                            // Actor returned an Error, restart it
                            error!("Actor {:?} error: {:?}", slot.ctx.ident, e);
                            if slot.ctx.runtime_state.read().is_in_state(&[
                                GraphLivelinessState::StopRequested,
                                GraphLivelinessState::Stopped,
                                GraphLivelinessState::StoppedUncleanly,
                            ]) {
                                exit_actor_registration(&slot.arch);
                            } else {
                                // ss[impl actor.regeneration-survives]
                                // ss[impl graph.panic-restart]
                                slot.ctx.regeneration += 1;
                                futures.push(Self::build_async_fun(slot));
                            }
                        }
                        Err(e) => {
                            // Actor panicked, restart it
                            let msg = if let Some(s) = e.downcast_ref::<&str>() {
                                *s
                            } else if let Some(s) = e.downcast_ref::<String>() {
                                s.as_str()
                            } else {
                                "Unknown panic payload"
                            };

                            error!("PANIC in troupe actor {:?}: {}", slot.ctx.ident, msg);
                            if slot.ctx.runtime_state.read().is_in_state(&[
                                GraphLivelinessState::StopRequested,
                                GraphLivelinessState::Stopped,
                                GraphLivelinessState::StoppedUncleanly,
                            ]) {
                                error!(
                                    "Troupe actor {:?} panicked during shutdown; not restarting",
                                    slot.ctx.ident
                                );
                                exit_actor_registration(&slot.arch);
                            } else {
                                // ss[impl actor.regeneration-survives]
                                // ss[impl graph.panic-restart]
                                slot.ctx.regeneration += 1;
                                futures.push(Self::build_async_fun(slot));
                            }
                        }
                    }
                }
            };
            core_exec::block_on(super_task);
        });

        if let Err(e) = handle {
            error!(
                "Failed to spawn OS thread for troupe: {}, error: {:?}",
                team_id, e
            );
        } else {
            // Wait for the troupe thread to signal it has started before returning.
            let _ = core_exec::block_on(local_take);
        }
        count.load(Ordering::SeqCst)
    }

    // ss[related actor.regeneration-survives]
    pub(super) fn build_async_fun(
        slot: ActorSlot,
    ) -> Pin<Box<dyn Future<Output = ActorSlotOutcome>>> {
        let fun = slot.fun.clone();
        Box::pin(async move {
            let result = AssertUnwindSafe(async {
                let f = {
                    let guard = fun.lock().await;
                    guard(slot.ctx.clone())
                };
                f.await
            })
            .catch_unwind()
            .await;
            ActorSlotOutcome { slot, result }
        })
    }
}
