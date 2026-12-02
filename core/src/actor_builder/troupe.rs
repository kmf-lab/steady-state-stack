//! Troupes: groups of actors that share one OS thread, and the guard that collects members before start.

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
    // ss[impl graph.pack.incidence-before-start+2]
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
    // ss[impl troupe.dynamic-slot-budget+2]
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


#[cfg(test)]
// ss[related actor.regeneration-survives]
#[path = "troupe_proptest.rs"]
mod troupe_proptest;

#[path = "troupe_impl.rs"]
mod troupe_impl;
#[allow(unused_imports)]
pub(crate) use troupe_impl::*;
