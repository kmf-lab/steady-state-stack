//! Part of `core/src/graph/graph.rs`: start, troupe finalize, pack-edge rebuild, shutdown request and block_until_stopped for Graph.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related graph.for-testing]
impl Graph {
    /// Applies fail-fast behavior by setting a panic hook that exits immediately on panic.
    ///
    /// This method is active only in debug builds and can be disabled via configuration.
    #[cfg(feature = "disable_actor_restart_on_failure")]
    // ss[related graph.for-testing]
    pub(crate) fn apply_fail_fast(&self) {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic_info| {
            default_hook(panic_info);
            std::process::exit(-1);
        }));
    }

    /// Starts the graph with a default timeout of 40 seconds for actor registration.
    ///
    /// This method initiates the graph's operation, waiting for actors to register before proceeding.
    // ss[related graph.for-testing]
    pub fn start(&mut self) {
        self.start_with_timeout(Duration::from_secs(20));
    }

    /// Starts the graph with a specified timeout for actor registration.
    ///
    /// This method initiates the graph and waits for all actors to register within the given duration.
    ///
    /// # Arguments
    ///
    /// * `duration` - THE maximum time to wait for actor registration.
    ///
    /// # Returns
    ///
    /// `true` if all actors registered within the timeout, `false` otherwise.
    // ss[related graph.for-testing]
    // ss[impl troupe.dynamic-finalize-at-start]
    // ss[impl philosophy.startup-schedule]
    pub fn start_with_timeout(&mut self, duration: Duration) -> bool {
        trace!("start was called");
        // Pack dynamic troupes onto OS threads BEFORE waiting for registrations.
        // Packable actors must not run until their sub-troupe is spawned.
        self.finalize_dynamic_troupes();
        let mut state = self.runtime_state.write();
        state.wait_for_registrations(duration);
        if !state.is_in_state(&[GraphLivelinessState::Running]) {
            error!("timeout on startup, graph is not in the running state");
            false
        } else {
            true
        }
    }

    /// Drain pending dynamic bags, pack into ≤ slots normal troupes, and spawn them.
    ///
    /// Idempotent: a second call finds an empty pending list.
    // ss[impl troupe.dynamic-finalize-at-start]
    // ss[impl troupe.dynamic-is-a-bag]
    // ss[impl troupe.dynamic-slot-budget+2]
    // ss[impl troupe.dynamic-no-incidence-fallback+2]
    // ss[impl troupe.dynamic-hold-until-start]
    // ss[impl troupe.dynamic-channel-establish]
    // ss[impl troupe.dynamic-no-repack]
    pub(crate) fn finalize_dynamic_troupes(&mut self) {
        use crate::actor_builder::pack::{PackEdge, pack_actors};
        use crate::actor_builder::slot_budget::SlotBudget;
        use crate::actor_builder::{Troupe, TroupeKind};
        use log::debug;

        let bags: Vec<_> = {
            let mut pending = self.pending_dynamic_troupes.lock();
            std::mem::take(&mut *pending)
        };
        if bags.is_empty() {
            return;
        }

        // Take troupes out of shared slots (guards still alive see None afterward).
        let mut all_troupes: Vec<Troupe> = Vec::new();
        for bag in bags {
            let mut slot = bag.lock();
            if let Some(t) = slot.take() {
                if t.kind == TroupeKind::Dynamic {
                    all_troupes.push(t);
                }
            }
        }
        if all_troupes.is_empty() {
            return;
        }

        // SoloAct threads (including telemetry actors when enabled) and normal troupes
        // already occupy OS threads; do not double-count telemetry.
        let reserved = self.solo_thread_count.load(Ordering::SeqCst)
            + self.normal_troupe_thread_count.load(Ordering::SeqCst);
        let budget = match self.pack_slots {
            Some(n) => SlotBudget::Pinned(n),
            None if self.is_for_testing => SlotBudget::Pinned(1),
            None => SlotBudget::Detect,
        };
        let slots = budget.resolve(reserved);
        debug!(
            "dynamic troupe packing: reserved_threads={} (solo+normal), pack_slots_budget={}",
            reserved, slots
        );

        let mut flat: Vec<(usize, crate::actor_builder::FutureBuilderType)> = Vec::new();
        for mut t in all_troupes {
            while let Some(fb) = t.future_builder.pop_front() {
                let id = fb.ident().id;
                flat.push((id, fb));
            }
        }
        if flat.is_empty() {
            return;
        }

        let actor_ids: Vec<usize> = flat.iter().map(|(id, _)| *id).collect();
        // Rebuild incidence from pack_ports if present; else empty → even-split.
        let edges: Vec<PackEdge> = self.rebuild_pack_edges();
        if edges.is_empty() {
            debug!(
                "dynamic troupe packing: no incidence; even-split into {} slot(s) for {} actor(s)",
                slots,
                actor_ids.len()
            );
        } else {
            debug!(
                "dynamic troupe packing: Kruskal/even into {} slot(s) for {} actor(s), {} edge(s)",
                slots,
                actor_ids.len(),
                edges.len()
            );
        }
        let clusters = pack_actors(&actor_ids, &edges, slots);

        let mut by_id: std::collections::HashMap<usize, _> =
            flat.into_iter().map(|(id, fb)| (id, fb)).collect();

        for (i, cluster) in clusters.into_iter().enumerate() {
            let mut sub = Troupe::new(self);
            sub.kind = TroupeKind::Normal;
            sub.with_name(&format!("Packed-{}", i));
            for id in cluster {
                if let Some(fb) = by_id.remove(&id) {
                    sub.future_builder.push_back(fb);
                }
            }
            if !sub.future_builder.is_empty() {
                let n = sub.spawn();
                if n > 0 {
                    self.normal_troupe_thread_count
                        .fetch_add(1, Ordering::SeqCst);
                }
            }
        }
    }

    /// Build PackEdge list from recorded pack ports + channel pack meta.
    // ss[impl graph.pack.incidence-before-start+2]
    pub(crate) fn rebuild_pack_edges(&self) -> Vec<crate::actor_builder::pack::PackEdge> {
        use crate::actor_builder::pack::{BundleFamily, PackEdge};
        let ports = self.pack_ports.lock();
        if ports.is_empty() {
            return self.pack_incidence.lock().clone();
        }
        // Map channel_id → (tx_actor, rx_actors...)
        let mut tx_owner: std::collections::HashMap<usize, usize> =
            std::collections::HashMap::new();
        let mut rx_owners: std::collections::HashMap<usize, Vec<usize>> =
            std::collections::HashMap::new();
        for (actor_id, p) in ports.iter() {
            for &cid in &p.tx_channel_ids {
                tx_owner.insert(cid, *actor_id);
            }
            for &cid in &p.rx_channel_ids {
                rx_owners.entry(cid).or_default().push(*actor_id);
            }
        }
        let meta = self.channel_pack_meta.lock();
        let mut edges = Vec::new();
        for (cid, rx_list) in &rx_owners {
            let Some(&from) = tx_owner.get(cid) else {
                continue;
            };
            let (capacity, bytes, girth, bundle_key) =
                meta.get(cid).copied().unwrap_or((64, 512, 1, None));
            for &to in rx_list {
                if from == to {
                    continue;
                }
                let bundle_family = if girth > 1 {
                    bundle_key.map(|family_key| BundleFamily {
                        producer: from,
                        family_key,
                    })
                } else {
                    None
                };
                edges.push(PackEdge {
                    from,
                    to,
                    capacity,
                    byte_footprint: bytes,
                    bundle_family,
                });
            }
        }
        edges
    }

    /// Requests the shutdown of the graph, notifying all actors.
    ///
    /// This method initiates the shutdown process, triggering the voting mechanism among actors.
    // ss[impl graph.request-shutdown]
    pub fn request_shutdown(&mut self) {
        let a = self.runtime_state.clone();
        core_exec::block_on(async move { GraphLiveliness::internal_request_shutdown(a).await });
    }

    /// Blocks the current thread until the graph has fully stopped.
    ///
    /// This method first waits indefinitely for shutdown to be requested (i.e. for the graph
    /// to leave the `Running`/`Building` state). Only once shutdown has been requested does
    /// `clean_shutdown_timeout` begin: it bounds the voting/draining phase during which all
    /// actors must accept the stop.
    ///
    /// # Arguments
    ///
    /// * `clean_shutdown_timeout` - THE maximum duration to wait for a clean shutdown
    ///   after shutdown has been requested.
    ///
    /// # Returns
    ///
    /// `Ok(())` if the shutdown was clean, or an error if it was unclean.
    // ss[impl graph.block-until-stopped]
    pub fn block_until_stopped(
        self,
        clean_shutdown_timeout: Duration,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let timeout = effective_block_until_stopped_timeout(
            clean_shutdown_timeout,
            self.telemetry_production_rate_ms,
        );
        if let Some(wait_on) = {
            self.runtime_state.write().shutdown_timeout = Some(timeout);
            if self.runtime_state.read().is_in_state(&[
                GraphLivelinessState::Running,
                GraphLivelinessState::Building,
            ]) {
                let (tx, rx) = oneshot::channel();
                let v = self.runtime_state.read().shutdown_one_shot_vec.clone();
                core_exec::block_on(async move {
                    v.lock().await.push(tx);
                });
                Some(rx)
            } else {
                None
            }
        } {
            // Re-check after registration: internal_request_shutdown sets StopRequested
            // BEFORE draining the oneshot vec, so if we observe StopRequested here our
            // tx was either already fired or will never fire - waiting would hang forever.
            // If we still observe Running/Building, our push happened-before any future
            // drain, guaranteeing the oneshot fires.
            if self.runtime_state.read().is_in_state(&[
                GraphLivelinessState::Running,
                GraphLivelinessState::Building,
            ]) {
                // Wait without a timeout for shutdown to be requested; the clean-shutdown
                // timeout applies only to the voting phase watched below.
                if let Err(dropped) = core_exec::block_on(wait_on) {
                    debug!("shutdown oneshot sender dropped: {:?}", dropped);
                }
            }
        }
        let now = Instant::now();
        let rs = self.runtime_state;
        let tel_prod_rate = Duration::from_millis(self.telemetry_production_rate_ms);
        watch_shutdown(timeout, now, rs, tel_prod_rate)
    }
}
