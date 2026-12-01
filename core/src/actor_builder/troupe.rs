// ss[related actor.regeneration-survives]
#[cfg(feature = "core_affinity")]
use super::affinity::pin_thread_to_core;
// ss[related philosophy.structural-hierarchy]
use super::context::{
    build_actor_context, build_actor_registration, exit_actor_registration, DynCall,
    NonSendWrapper, SteadyContextArchetype,
};
// ss[related actor.regeneration-survives]
use crate::graph_liveliness::Graph;
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_shadow::SteadyActorShadow;
// ss[related philosophy.structural-hierarchy]
use crate::*;
// ss[related actor.regeneration-survives]
use futures::channel::oneshot;
// ss[related philosophy.structural-hierarchy]
use futures::FutureExt;
// ss[related philosophy.structural-hierarchy]
use futures::stream::{FuturesUnordered, StreamExt};
// ss[related actor.regeneration-survives]
use std::collections::VecDeque;
// ss[related philosophy.structural-hierarchy]
use std::any::Any;
// ss[related philosophy.structural-hierarchy]
use std::error::Error;
// ss[related actor.regeneration-survives]
use std::future::Future;
// ss[related philosophy.structural-hierarchy]
use std::panic::AssertUnwindSafe;
// ss[related philosophy.structural-hierarchy]
use std::pin::Pin;
// ss[related actor.regeneration-survives]
use std::sync::atomic::{AtomicUsize, Ordering};
// ss[related philosophy.structural-hierarchy]
use std::sync::Arc;

// ss[related actor.regeneration-survives]
type ActorRuntime = NonSendWrapper<DynCall>;

/// Whether a troupe is a normal OS-thread troupe or a dynamic packing bag.
///
/// Normal: `TroupeGuard` Drop spawns one OS thread (historical behavior).
/// Dynamic: bag owned by the Graph; `Graph::start` packs into ≤ N normal sub-troupes.
/// See `docs/spec/13-troupe-packing.md` and ADR 004.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// ss[impl troupe.dynamic-is-a-bag]
// ss[impl troupe.dynamic-member-of]
pub enum TroupeKind {
    /// One OS thread when the guard is dropped.
    Normal,
    /// Build-time bag; not an OS thread. Finalized at `Graph::start`.
    Dynamic,
}

/// Manages a collection of actors, facilitating their coordinated execution on a shared thread.
///
/// `Troupe` allows grouping multiple actors to run concurrently on the same thread, improving efficiency by reducing
/// thread management overhead.
///
/// A **dynamic** troupe (`TroupeKind::Dynamic`) is only a bag until packing finalize — it never
/// owns an OS thread itself (`troupe.dynamic-is-a-bag`).
// ss[related actor.regeneration-survives]
// ss[impl troupe.dynamic-is-a-bag]
pub struct Troupe {
    /// A queue of future builders for the actors in the troupe.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) future_builder: VecDeque<FutureBuilderType>,
    /// Unique identifier for the troupe.
    team_id: usize,
    /// Optional human-readable name for the troupe.
    // ss[related philosophy.structural-hierarchy]
    pub(crate) name: Option<String>,
    /// Normal (spawn on Drop) vs Dynamic (pack at start).
    // ss[impl troupe.dynamic-is-a-bag]
    pub(crate) kind: TroupeKind,
}

/// Represents a builder for a future, encapsulating the actor's execution logic and execution parameters.
// ss[related actor.regeneration-survives]
pub(crate) struct FutureBuilderType {
    /// THE archetype containing the actor's execution logic and context.
    fun: SteadyContextArchetype<DynCall>,
    /// THE frame rate in milliseconds for telemetry data collection.
    frame_rate_ms: u64,
    /// Flag indicating whether the actor is for testing purposes.
    is_for_test: bool,
    /// Optional stack size for the actor.
    stack_size: Option<usize>,
}

/// Represents a stable slot for an actor's execution state within a troupe.
// ss[related actor.regeneration-survives]
struct ActorSlot {
    fun: ActorRuntime,
    ctx: SteadyActorShadow,
    arch: SteadyContextArchetype<DynCall>,
}

/// Represents the outcome of an actor's execution, returning the slot for potential restart.
// ss[related actor.regeneration-survives]
struct ActorSlotOutcome {
    slot: ActorSlot,
    result: Result<Result<(), Box<dyn Error>>, Box<dyn Any + Send>>,
}

// ss[related actor.regeneration-survives]
impl FutureBuilderType {
    /// Creates a new `FutureBuilderType` instance.
    ///
    /// # Arguments
    ///
    /// * `fun` - THE archetype containing the actor's execution logic and context.
    /// * `frame_rate_ms` - THE frame rate in milliseconds for telemetry data collection.
    /// * `is_for_test` - Flag indicating whether the actor is for testing purposes.
    /// * `stack_size` - Optional stack size for the actor.
    ///
    /// # Returns
    ///
    /// A new `FutureBuilderType` instance.
    // ss[related actor.regeneration-survives]
    fn new(
        fun: SteadyContextArchetype<DynCall>,
        frame_rate_ms: u64,
        is_for_test: bool,
        stack_size: Option<usize>,
    ) -> Self {
        FutureBuilderType {
            fun,
            frame_rate_ms,
            is_for_test,
            stack_size,
        }
    }

    /// Registers the actor with the graph's liveliness state and returns the execution logic wrapper.
    ///
    /// # Returns
    ///
    /// THE `ActorRuntime` containing the registered execution logic.
    // ss[related actor.regeneration-survives]
    fn register(&self) -> ActorRuntime {
        build_actor_registration(&self.fun)
    }

    /// Constructs a `SteadyActorShadow` context for the actor.
    ///
    /// # Arguments
    ///
    /// * `team_display_id` - THE identifier of the team for display purposes.
    ///
    /// # Returns
    ///
    /// A `SteadyActorShadow` instance representing the actor's runtime context.
    // ss[related actor.regeneration-survives]
    fn context(&self, team_display_id: usize) -> SteadyActorShadow {
        build_actor_context(
            &self.fun,
            self.frame_rate_ms,
            team_display_id,
            self.is_for_test,
        )
    }

    /// Actor identity for packing (available before spawn).
    // ss[impl graph.pack.incidence-before-start]
    pub(crate) fn ident(&self) -> ActorIdentity {
        self.fun.ident
    }
}

/// A guard that owns a troupe until drop (normal) or until `Graph::start` packs it (dynamic).
///
/// **Normal:** Drop spawns one OS thread.
/// **Dynamic:** Drop stashes the bag onto the Graph’s pending list (does **not** spawn).
/// Holding a dynamic guard across `start()` works because the bag was registered on the Graph
/// at `dynamic_troupe()` creation; Drop then finds an empty slot (already taken by finalize).
// ss[related actor.regeneration-survives]
// ss[impl troupe.dynamic-is-a-bag]
// ss[impl troupe.dynamic-hold-until-start]
// ss[impl troupe.dynamic-finalize-at-start]
pub struct TroupeGuard {
    /// THE optional troupe (local ownership for Normal).
    // ss[related philosophy.structural-hierarchy]
    pub(crate) troupe: Option<Troupe>,
    /// Shared bag entry for Dynamic troupes (Graph pending list holds the same Arc).
    // ss[impl troupe.dynamic-is-a-bag]
    pub(crate) dynamic_shared: Option<Arc<parking_lot::Mutex<Option<Troupe>>>>,
    /// Incremented by 1 when a normal troupe actually spawns (slot budget).
    // ss[impl troupe.dynamic-slot-budget]
    pub(crate) on_normal_spawned: Option<Arc<AtomicUsize>>,
}

// ss[related actor.regeneration-survives]
impl std::ops::Deref for TroupeGuard {
    // ss[related philosophy.structural-hierarchy]
    type Target = Troupe;

    /// Provides immutable access to the underlying troupe.
    // ss[related actor.regeneration-survives]
    fn deref(&self) -> &Self::Target {
        if let Some(t) = self.troupe.as_ref() {
            return t;
        }
        // Dynamic: peek through shared mutex without holding the guard across return —
        // this path is only safe for short reads; prefer DerefMut via lock for mutations.
        panic!("TroupeGuard troupe was already consumed; dynamic guards must use lock_dynamic for access after move");
    }
}

// ss[related actor.regeneration-survives]
impl std::ops::DerefMut for TroupeGuard {
    /// Provides mutable access to the underlying troupe.
    // ss[related philosophy.structural-hierarchy]
    fn deref_mut(&mut self) -> &mut Self::Target {
        if let Some(t) = self.troupe.as_mut() {
            return t;
        }
        panic!("TroupeGuard troupe was already consumed");
    }
}

// ss[impl troupe.dynamic-is-a-bag]
// ss[impl troupe.dynamic-finalize-at-start]
impl Drop for TroupeGuard {
    /// Normal: spawn. Dynamic: stash onto Graph pending (no OS thread).
    // ss[related philosophy.structural-hierarchy]
    fn drop(&mut self) {
        if let Some(troupe) = self.troupe.take() {
            match troupe.kind {
                TroupeKind::Normal => {
                    // Historical behavior: Drop of a normal troupe guard is spawn.
                    let n = troupe.spawn();
                    if n > 0 {
                        if let Some(c) = &self.on_normal_spawned {
                            c.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                }
                TroupeKind::Dynamic => {
                    // Stash for Graph::start finalize. If finalize already took the shared
                    // slot, ignore (start owns the bag).
                    if let Some(shared) = &self.dynamic_shared {
                        let mut slot = shared.lock();
                        if slot.is_none() {
                            *slot = Some(troupe);
                        }
                    }
                }
            }
        }
    }
}

// ss[related actor.regeneration-survives]
impl TroupeGuard {
    /// Sets a custom name for the troupe, which will be used for the OS thread name.
    // ss[related actor.regeneration-survives]
    pub fn with_name(mut self, name: &str) -> Self {
        if let Some(ref mut t) = self.troupe {
            t.with_name(name);
        } else if let Some(shared) = &self.dynamic_shared {
            if let Some(ref mut t) = *shared.lock() {
                t.with_name(name);
            }
        }
        self
    }

    /// Kind of this guard’s troupe.
    // ss[impl troupe.dynamic-member-of]
    pub fn kind(&self) -> TroupeKind {
        if let Some(t) = &self.troupe {
            t.kind
        } else {
            TroupeKind::Dynamic
        }
    }

    /// Add an actor via the guard (works for Normal local and Dynamic shared bags).
    // ss[impl troupe.dynamic-member-of]
    pub(crate) fn add_actor(
        &mut self,
        context_archetype: SteadyContextArchetype<DynCall>,
        frame_rate_ms: u64,
        is_for_test: bool,
        stack_size: Option<usize>,
    ) {
        if let Some(t) = self.troupe.as_mut() {
            t.add_actor(context_archetype, frame_rate_ms, is_for_test, stack_size);
        } else if let Some(shared) = &self.dynamic_shared {
            let mut slot = shared.lock();
            let t = slot
                .as_mut()
                .expect("dynamic bag already finalized before add_actor");
            t.add_actor(context_archetype, frame_rate_ms, is_for_test, stack_size);
        } else {
            panic!("TroupeGuard has no troupe");
        }
    }
}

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
    fn build_async_fun(slot: ActorSlot) -> Pin<Box<dyn Future<Output = ActorSlotOutcome>>> {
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

#[cfg(test)]
// ss[related actor.regeneration-survives]
#[path = "troupe_proptest.rs"]
mod troupe_proptest;
