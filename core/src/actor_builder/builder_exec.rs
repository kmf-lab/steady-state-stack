//! Part of `core/src/actor_builder/builder.rs`: build actor metadata and the single-actor run archetype (dyn call wrapper, exec loop).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related actor.regeneration-survives]
impl ActorBuilder {
    /// Converts a generic function into a dynamic callable object.
    ///
    /// # Type Parameters
    ///
    /// * `I` - THE input function type.
    /// * `F` - THE future type returned by the function.
    ///
    /// # Arguments
    ///
    /// * `f` - THE function to convert.
    ///
    /// # Returns
    ///
    /// A boxed dynamic function compatible with `DynCall`.
    // ss[related actor.regeneration-survives]
    pub(crate) fn to_dyn_call<I, F>(f: I) -> DynCall
    where
        I: Fn(SteadyActorShadow) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), Box<dyn Error>>> + 'static,
    {
        Box::new(move |ctx| Box::pin(f(ctx)))
    }

    /// Creates a `SteadyContextArchetype` for actor execution with the specified logic.
    ///
    /// # Type Parameters
    ///
    /// * `F` - THE future returned by the execution logic.
    /// * `I` - THE execution logic function.
    ///
    /// # Arguments
    ///
    /// * `build_actor_exec` - THE execution logic for the actor.
    ///
    /// # Returns
    ///
    /// A `SteadyContextArchetype` configured with the actor's execution logic.
    // ss[related actor.regeneration-survives]
    pub(crate) fn single_actor_exec_archetype<F, I>(
        self,
        build_actor_exec: I,
    ) -> SteadyContextArchetype<DynCall>
    where
        I: Fn(SteadyActorShadow) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), Box<dyn Error>>> + 'static,
    {
        let telemetry_tx = self.telemetry_tx.clone();
        let channel_count = self.channel_count.clone();
        let runtime_state = self.runtime_state.clone();
        let args = self.args.clone();
        let oneshot_shutdown_vec = self.oneshot_shutdown_vec.clone();
        let backplane = self.backplane.clone();
        let dyn_call = Self::to_dyn_call(build_actor_exec);

        let id = self
            .actor_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let immutable_identity =
            ActorIdentity::new(id, self.actor_name.name, self.actor_name.suffix);
        self.actor_catalog.write().push(immutable_identity.clone());

        let immutable_actor_metadata = self.build_actor_metadata(immutable_identity).clone();

        // Pre-register with telemetry to avoid "unknown" labels if the actor hangs at startup
        {
            let mut tx = self.telemetry_tx.write();
            tx.push(CollectorDetail {
                ident: immutable_identity,
                telemetry_take: VecDeque::new(),
            });
        }

        let oneshot_shutdown_vec_for_node = oneshot_shutdown_vec.clone();
        let immutable_node_tx_rx = core_exec::block_on(async move {
            let mut backplane = backplane.lock().await;
            if let Some(pb) = &mut *backplane {
                let (shutdown_tx, shutdown_rx) = oneshot::channel();
                {
                    let mut v: MutexGuard<'_, Vec<Sender<()>>> =
                        oneshot_shutdown_vec_for_node.lock().await;
                    v.push(shutdown_tx);
                }
                pb.register_node(
                    immutable_identity.label,
                    steady_config::BACKPLANE_CAPACITY,
                    shutdown_rx,
                );
                pb.node_tx_rx(immutable_identity.label)
            } else {
                None
            }
        });
        let immutable_oneshot_shutdown = {
            let (send_shutdown_notice, oneshot_shutdown) = oneshot::channel();
            let oneshot_shutdown_vec = oneshot_shutdown_vec.clone();
            let runtime_state = runtime_state.clone();
            core_exec::block_on(async move {
                let mut v: MutexGuard<'_, Vec<Sender<()>>> = oneshot_shutdown_vec.lock().await;
                // If the graph is already in StopRequested state, fire the signal immediately
                // for this new actor instance. This ensures that actors born during the
                // shutdown window (e.g. after a panic) don't miss the global signal.
                if runtime_state
                    .read()
                    .is_in_state(&[GraphLivelinessState::StopRequested])
                {
                    let _ = send_shutdown_notice.send(());
                } else {
                    v.push(send_shutdown_notice);
                }
            });
            oneshot_shutdown.shared()
        };
        let force_internal_behavior_in_test = self.is_for_test
            && self
                .test_pipeline_internal_names
                .contains(self.actor_name.name);
        SteadyContextArchetype {
            runtime_state: runtime_state.clone(),
            channel_count: channel_count.clone(),
            ident: immutable_identity,
            args: args.clone(),
            all_telemetry_rx: telemetry_tx.clone(),
            actor_metadata: immutable_actor_metadata.clone(),
            oneshot_shutdown_vec: oneshot_shutdown_vec.clone(),
            oneshot_shutdown: immutable_oneshot_shutdown.clone(),
            node_tx_rx: immutable_node_tx_rx.clone(),
            build_actor_exec: NonSendWrapper::new(dyn_call),
            show_thread_info: self.show_thread_info,
            aeron_meda_driver: self.aeron_meda_driver,
            aeron_init_for_tests: self.is_for_test,
            never_simulate: self.never_simulate,
            force_internal_behavior_in_test,
            shutdown_barrier: self.shutdown_barrier,
            pack_ports_map: self.pack_ports_map.clone(),
            strict_persist: self.strict_persist,
        }
    }

    /// Constructs actor metadata for telemetry and monitoring.
    ///
    /// # Arguments
    ///
    /// * `ident` - THE unique identifier for the actor.
    ///
    /// # Returns
    ///
    /// An `Arc` containing the actor metadata.
    // ss[related actor.regeneration-survives]
    pub(crate) fn build_actor_metadata(&self, ident: ActorIdentity) -> Arc<ActorMetaData> {
        Arc::new(ActorMetaData {
            ident,
            remote_details: self.remote_details.clone(),
            avg_mcpu: self.avg_mcpu,
            avg_work: self.avg_load,
            percentiles_mcpu: self.percentiles_mcpu.clone(),
            percentiles_work: self.percentiles_load.clone(),
            show_thread_info: self.show_thread_info,
            std_dev_mcpu: self.std_dev_mcpu.clone(),
            std_dev_work: self.std_dev_load.clone(),
            trigger_mcpu: self.trigger_mcpu.clone(),
            trigger_work: self.trigger_load.clone(),
            usage_review: self.usage_review,
            refresh_rate_in_bits: self.refresh_rate_in_bits,
            window_bucket_in_bits: self.window_bucket_in_bits,
        })
    }
}
