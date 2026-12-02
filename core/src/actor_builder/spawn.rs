//! Starts an actor on its own thread (`SoloAct`) or in a troupe (`MemberOf`), and restarts it after a panic.

// ss[related actor.regeneration-survives]
#[cfg(feature = "core_affinity")]
use super::affinity::pin_thread_to_core;
// ss[related philosophy.structural-hierarchy]
use super::builder::ActorBuilder;
// ss[related philosophy.structural-hierarchy]
use super::context::{
    build_actor_context, build_actor_registration, exit_actor_registration, DynCall,
    NonSendWrapper, SteadyContextArchetype,
};
// ss[related actor.regeneration-survives]
use super::troupe::TroupeGuard;
// ss[related philosophy.structural-hierarchy]
use crate::steady_actor_shadow::SteadyActorShadow;
// ss[related philosophy.structural-hierarchy]
use crate::*;
// ss[related philosophy.structural-hierarchy]
use std::error::Error;
// ss[related philosophy.structural-hierarchy]
use std::future::Future;
// ss[related actor.regeneration-survives]
use std::panic::{catch_unwind, AssertUnwindSafe};
// ss[related philosophy.structural-hierarchy]
use std::sync::atomic::Ordering;

/// Launches an actor by blocking on its future until completion.
///
/// **Warning:** Do not rename this function without updating backtrace printing, as it serves as a "stop" to shorten traces.
///
/// # Type Parameters
///
/// * `F` - THE type of the future to execute.
/// * `T` - THE output type of the future.
///
/// # Arguments
///
/// * `future` - THE future to execute.
///
/// # Returns
///
/// THE result of the future execution.
// ss[related actor.regeneration-survives]
pub(crate) fn launch_actor<F: Future<Output = T>, T>(future: F) -> T {
    core_exec::block_on(future)
}

/// Represents the scheduling options for an actor: solo OS thread or member of a troupe guard.
///
/// `MemberOf` takes a [`TroupeGuard`] so both **normal** (spawn-on-Drop) and **dynamic**
/// (pack-at-start) troupes use the same call site. See `docs/spec/13-troupe-packing.md`.
// ss[related actor.regeneration-survives]
// ss[impl troupe.dynamic-member-of]
pub enum ScheduleAs<'a> {
    /// THE actor runs independently on its own thread.
    SoloAct,
    /// THE actor is part of a troupe (normal or dynamic), sharing a thread with other actors
    /// after spawn / packing finalize.
    MemberOf(&'a mut TroupeGuard),
}

// ss[related actor.regeneration-survives]
impl ScheduleAs<'_> {
    /// Determines the scheduling type based on the presence of a troupe guard.
    ///
    /// This is **not** dynamic packing — it only picks Solo vs an optional normal/dynamic
    /// troupe already constructed by the caller.
    // ss[related actor.regeneration-survives]
    pub fn dynamic_schedule(some_troupe: &mut Option<TroupeGuard>) -> ScheduleAs<'_> {
        if let Some(t) = some_troupe {
            ScheduleAs::MemberOf(t)
        } else {
            ScheduleAs::SoloAct
        }
    }
}


// ss[related actor.regeneration-survives]
impl ActorBuilder {
    // ss[related philosophy.structural-hierarchy]
    fn build_spawn<F, I>(self, build_actor_exec: I)
    where
        I: Fn(SteadyActorShadow) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), Box<dyn Error>>> + 'static,
    {
        if self.actor_name.name.is_empty() {
            panic!(
                "Actor name must be set before calling build(). Use .with_name() or .with_name_and_suffix()."
            );
        }
        let excluded_cores = self.excluded_cores.clone();
        let core_balancer = self.core_balancer.clone();
        let explicit_core = self.explicit_core;
        let default_core = self.team_count.clone().fetch_add(1, Ordering::SeqCst);
        let thread_lock = self.thread_lock.clone();
        let rate_ms = self.frame_rate_ms;
        let is_for_test = self.is_for_test;
        let actor_name = self.actor_name.clone();
        let stack_size = self.stack_size;

        let context_archetype = self.clone().single_actor_exec_archetype(build_actor_exec);
        let solo_thread_count = self.solo_thread_count.clone();

        core_exec::block_on(async move {
            let _guard = thread_lock.lock().await;

            let fun: NonSendWrapper<DynCall> = build_actor_registration(&context_archetype);
            let mut master_ctx: SteadyActorShadow =
                build_actor_context(&context_archetype, rate_ms, default_core, is_for_test);

            let actor_name_clone = actor_name.name;

            let mut thread_builder = std::thread::Builder::new().name(actor_name_clone.to_string());
            if let Some(size) = stack_size {
                thread_builder = thread_builder.stack_size(size);
            }

            let handle = thread_builder.spawn(move || {
                let default = if let Some(exp) = explicit_core {
                    exp
                } else {
                    default_core
                };
                let _core = if let Some(mut balancer) = core_balancer {
                    balancer.allocate_core(excluded_cores.as_slice())
                } else if !excluded_cores.is_empty() {
                    if !excluded_cores.contains(&default) {
                        default
                    } else {
                        (0..excluded_cores.len())
                            .find(|&core| !excluded_cores.contains(&core))
                            .unwrap_or(default)
                    }
                } else {
                    default
                };

                #[cfg(feature = "core_affinity")]
                {
                    if let Err(e) = pin_thread_to_core(_core) {
                        eprintln!("Failed to pin thread to core {}: {:?}", _core, e);
                    }
                }

                trace!("Spawning SoloAct {:?} on new OS thread", &actor_name_clone);

                loop {
                    match catch_unwind(AssertUnwindSafe(|| match fun.clone().try_lock() {
                        Some(actor_run) => launch_actor(actor_run(master_ctx.clone())),
                        None => panic!("internal error, future (actor) already locked"),
                    })) {
                        Ok(_) => {
                            exit_actor_registration(&context_archetype);
                            break;
                        }
                        Err(e) => {
                            let msg = if let Some(s) = e.downcast_ref::<&str>() {
                                *s
                            } else if let Some(s) = e.downcast_ref::<String>() {
                                s.as_str()
                            } else {
                                "Unknown panic payload"
                            };

                            error!("PANIC in actor {:?}: {}", context_archetype.ident, msg);
                            // ss[impl actor.regeneration-survives]
                            // ss[impl graph.panic-restart]
                            if context_archetype
                                .runtime_state
                                .read()
                                .is_in_state(&[
                                    GraphLivelinessState::StopRequested,
                                    GraphLivelinessState::Stopped,
                                    GraphLivelinessState::StoppedUncleanly,
                                ])
                            {
                                error!(
                                    "Actor {:?} panicked during shutdown; not restarting",
                                    context_archetype.ident
                                );
                                exit_actor_registration(&context_archetype);
                                break;
                            }
                            master_ctx.regeneration += 1;
                            info!("Restarting actor: {:?}", context_archetype.ident);
                        }
                    }
                }
            });

            if let Err(e) = handle {
                error!(
                    "Failed to spawn OS thread for actor: {:?}, error: {:?}",
                    actor_name.name, e
                );
            } else {
                // ss[impl troupe.dynamic-slot-budget+2]
                solo_thread_count.fetch_add(1, Ordering::SeqCst);
            }
        });
    }

    /// Adds an actor to the specified `Troupe` for group execution.
    ///
    /// # Type Parameters
    ///
    /// * `F` - THE future returned by the execution logic.
    /// * `I` - THE execution logic function.
    ///
    /// # Arguments
    ///
    /// * `build_actor_exec` - THE execution logic for the actor.
    /// * `target` - THE `Troupe` to add the actor to.
    // ss[related actor.regeneration-survives]
    // ss[impl troupe.dynamic-member-of]
    fn build_join<F, I>(self, build_actor_exec: I, target: &mut TroupeGuard)
    where
        I: Fn(SteadyActorShadow) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), Box<dyn Error>>> + 'static,
    {
        if self.actor_name.name.is_empty() {
            panic!(
                "Actor name must be set before calling build(). Use .with_name() or .with_name_and_suffix()."
            );
        }
        let rate = self.frame_rate_ms;
        let is_for_test = self.is_for_test;
        let stack_size = self.stack_size;
        let pending_ports = self.pending_pack_ports.clone();
        let pack_ports_map = self.pack_ports_map.clone();
        let temp: SteadyContextArchetype<DynCall> =
            self.single_actor_exec_archetype(build_actor_exec);
        if let Some(ports) = pending_ports {
            let id = temp.ident.id;
            pack_ports_map.lock().insert(id, ports);
        }
        target.add_actor(temp, rate, is_for_test, stack_size);
    }

    /// Builds and schedules an actor based on the desired scheduling type.
    ///
    /// # Type Parameters
    ///
    /// * `F` - THE future returned by the execution logic.
    /// * `I` - THE execution logic function.
    ///
    /// # Arguments
    ///
    /// * `build_actor_exec` - THE execution logic for the actor.
    /// * `desired_scheduling` - THE scheduling type (`SoloAct` or `MemberOf`).
    // ss[related actor.regeneration-survives]
    pub fn build<F, I>(self, build_actor_exec: I, desired_scheduling: ScheduleAs)
    where
        I: Fn(SteadyActorShadow) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), Box<dyn Error>>> + 'static,
    {
        match desired_scheduling {
            ScheduleAs::SoloAct => {
                self.build_spawn(build_actor_exec);
            }
            ScheduleAs::MemberOf(team) => {
                self.build_join(build_actor_exec, team);
            }
        }
    }

}

#[cfg(test)]
// ss[related actor.regeneration-survives]
#[path = "spawn_proptest.rs"]
mod spawn_proptest;

#[cfg(all(test, feature = "tokio"))]
// ss[related platform.executor-features]
#[path = "spawn_tokio_reactor_tests.rs"]
mod tokio_reactor_tests;
