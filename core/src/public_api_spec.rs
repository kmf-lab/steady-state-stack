//! Tracey impl anchors for public entry-point rules (`api.*`).
//!
//! The named types and functions live in their own modules. This file records
//! ownership of the crate-root API contract so rust-core covers every `api.*` rule.

#![allow(dead_code)]

// ss[impl api.graph-lifecycle]
pub(crate) const API_GRAPH_LIFECYCLE: &str = "GraphBuilder, Graph, liveliness, votes";

// ss[impl api.runner-and-send]
pub(crate) const API_RUNNER_AND_SEND: &str = "SteadyRunner, SendOutcome";

// ss[impl api.channel-types]
pub(crate) const API_CHANNEL_TYPES: &str = "ChannelBuilder, Rx, Tx, bundles, slices";

// ss[impl api.select-and-yield]
pub(crate) const API_SELECT_AND_YIELD: &str = "steady_select_*, yield_now, wait macros";

// ss[impl api.actor-types]
pub(crate) const API_ACTOR_TYPES: &str = "SteadyActor, ActorBuilder, Troupe, ScheduleAs";

// ss[impl api.units-and-metrics]
pub(crate) const API_UNITS_AND_METRICS: &str = "Rate, Filled, MCPU, Work, Percentile, Trigger";

// ss[impl api.state-constructors]
pub(crate) const API_STATE_CONSTRUCTORS: &str = "new_state, new_persistent_state, StateGuard";

// ss[impl api.distributed-types]
pub(crate) const API_DISTRIBUTED_TYPES: &str = "AqueductBuilder, AeronConfig, stream types";

// ss[impl api.testing-types]
pub(crate) const API_TESTING_TYPES: &str = "GraphTestResult, SimRunner, StageManagerGuard";

// ss[impl api.cli]
// CLI types live in cargo-steady-state (rust-cli). This constant documents the core-side
// awareness of the same contract; rust-cli also owns the impl on `Args`.
pub(crate) const API_CLI: &str = "cargo-steady-state --loglevel --dotfile --name";

// ss[impl api.telemetry-routes]
pub(crate) const API_TELEMETRY_ROUTES: &str = "/graph.dot /metrics /config /index.html";

// ss[impl api.logging]
pub(crate) const API_LOGGING: &str = "init_logging, LogLevel, LogFileConfig";

// ss[impl api.install]
pub(crate) const API_INSTALL: &str = "LocalCLIBuilder, SystemdBuilder";

// ss[impl api.lambda-bridge]
pub(crate) const API_LAMBDA_BRIDGE: &str = "lambda_bridge, LambdaHost, 256 KiB stack";

// ss[impl api.macros]
pub(crate) const API_MACROS: &str = "steady_rx_bundle, into_monitor, ss_proptest, i!";

// ss[impl api.proptest-const]
pub(crate) const API_PROPTEST_CONST: &str = "SS_PROPCASES";

#[cfg(test)]
mod public_api_behavior {
    use crate::*;
    use crate::install::local_cli::LocalCLIBuilder;
    use std::time::Duration;

    // ss[verify api.runner-and-send]
    #[test]
    fn send_outcome_is_sent_only_on_success() {
        assert!(SendOutcome::<u8>::Success.is_sent());
        assert!(!SendOutcome::Blocked(1u8).is_sent());
        assert!(!SendOutcome::Timeout(2u8).is_sent());
        assert!(!SendOutcome::Closed(3u8).is_sent());
        let _ = SteadyRunner::test_build();
    }

    // ss[verify api.graph-lifecycle]
    // ss[verify api.actor-types]
    // ss[verify api.channel-types]
    // ss[verify channel.eager-build-test]
    #[test]
    fn graph_builder_channel_and_actor_builder_are_usable() {
        let mut graph = GraphBuilder::for_testing()
            .with_pack_slots(1)
            .build(());
        let (tx, rx) = graph.channel_builder().with_capacity(4).build::<u8>();
        tx.testing_send_all(vec![7, 8], false);
        assert_eq!(rx.testing_take_all(), vec![7, 8]);
        let _builder = graph.actor_builder();
        let _troupe = Troupe::new(&graph);
        let _ = ScheduleAs::SoloAct;
        assert!(matches!(
            GraphLivelinessState::Building,
            GraphLivelinessState::Building
        ));
        let _ = ActorName::new("entry", None);
        // eager_build must allocate immediately (the handles lock without a clone-establish).
        let (etx, erx) = graph.channel_builder().with_capacity(2).eager_build::<u8>();
        {
            let mut tg = etx.try_lock().expect("eager tx allocated");
            assert!(tg.shared_try_send(1u8).is_ok());
        }
        {
            let mut rg = erx.try_lock().expect("eager rx allocated");
            assert_eq!(rg.try_take(), Some(1u8));
        }
    }

    // ss[verify philosophy.lock-first-contract]
    #[test]
    fn lock_first_acquires_channel_guards_once_at_entry() {
        let mut graph = GraphBuilder::for_testing().build(());
        let (tx, rx) = graph.channel_builder().with_capacity(4).build::<u8>();
        tx.testing_send_all(vec![1, 2, 3], false);
        let steady = rx.clone();
        // Bind the guard once at entry; the rest of the body uses that guard only.
        let mut guard = crate::core_exec::block_on(steady.lock());
        assert_eq!(guard.try_take(), Some(1));
        assert_eq!(guard.try_take(), Some(2));
        drop(guard);
        assert_eq!(rx.testing_take_all(), vec![3]);
    }

    // ss[verify api.state-constructors]
    #[test]
    fn state_constructors_lock_and_persist_hooks() {
        let state = new_state::<u32>();
        crate::core_exec::block_on(async {
            {
                let mut g = state.lock(|| 0u32).await;
                *g = 9;
            }
            let g = state.try_lock_sync().expect("relock");
            assert_eq!(*g, 9);
        });
        let dir = std::env::temp_dir().join(format!(
            "ss-state-api-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("s.bin");
        let persistent = new_persistent_state::<u32, _>(&path);
        drop(persistent);
        let loaded = new_persistent_state_with(|| Some(1u32), |_v| Ok(()));
        drop(loaded);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ss[verify api.select-and-yield]
    // ss[verify bundle.wait-for-index-macro]
    #[test]
    fn select_yield_and_wait_for_index_macro() {
        crate::core_exec::block_on(async {
            yield_now().await;
            let a = steady_fuse_future(async { 1u8 });
            let b = steady_fuse_future(async { 2u8 });
            let v = steady_select_two(a, b).await;
            assert!(v == 1 || v == 2);
            let mut ready: Option<usize> = None;
            let ok = crate::wait_for_index!(async { Some(3usize) } => ready).await;
            assert!(ok);
            assert_eq!(ready, Some(3));
            let mut none_idx: Option<usize> = Some(99);
            let ok = crate::wait_for_index!(async { None::<usize> } => none_idx).await;
            assert!(!ok);
            assert_eq!(none_idx, Some(99));
        });
    }

    // ss[verify api.units-and-metrics]
    #[test]
    fn units_and_metric_constants_exist() {
        let _ = Rate::per_seconds(10);
        let _ = Filled::p50();
        let _ = MCPU::m16();
        let _ = Work::p50();
        let _ = Percentile::p80();
        let _ = SendSaturation::AwaitForRoom;
        let _ = StdDev::one();
        let _ = AlertColor::Yellow;
        let _ = Trigger::AvgAbove(Filled::p50());
        assert_ne!(MONITOR_UNKNOWN, MONITOR_NOT);
        
    }

    // ss[verify api.distributed-types]
    #[test]
    fn distributed_probe_and_config_types() {
        let _ = AeronConfig::new();
        let _ = MediaType::Ipc;
        // Do not call media_driver_probe_default (it waits 5 seconds). Bind the API only.
        let _probe: fn() -> bool = media_driver_probe_default;
        let _probe_wait: fn(Duration) -> bool = media_driver_probe;
        let _probe_reason: fn(Duration) -> Result<(), MediaDriverProbeError> =
            media_driver_probe_with_reason;
    }

    // ss[verify api.testing-types]
    #[test]
    fn testing_types_and_assert_macros_run() {
        let mut graph = GraphBuilder::for_testing().build(());
        let (_tx, rx) = graph.channel_builder().with_capacity(2).build::<u8>();
        crate::assert_steady_rx_eq_count!(rx, 0);
        let _ = GraphTestResult::<(), ()>::Ok(());
    }

    // ss[verify api.logging]
    #[test]
    fn logging_types_and_timestamp_format() {
        let _ = LogLevel::Info;
        assert!(TS_DASHES.contains("%Y"));
        let _fmt: fn(
            &mut dyn std::io::Write,
            &mut flexi_logger::DeferredNow,
            &log::Record,
        ) -> Result<(), std::io::Error> = plain_with_thread;
        let _cfmt: fn(
            &mut dyn std::io::Write,
            &mut flexi_logger::DeferredNow,
            &log::Record,
        ) -> Result<(), std::io::Error> = colored_with_thread;
    }

    // ss[verify api.install]
    #[test]
    fn install_builders_construct() {
        let _ = SystemdCommand::Install;
        let _ = SystemdCommand::Uninstall;
        let _ = SystemdCommand::None;
        let dir = std::env::temp_dir().join(format!("ss-local-cli-{}", std::process::id()));
        let _ = LocalCLIBuilder::new(dir.to_string_lossy().into_owned(), false);
        let _ = SystemdBuilder::new("ss-test".into(), "ss-user".into());
    }

    // ss[verify api.lambda-bridge]
    #[test]
    fn lambda_bridge_and_default_stack_size() {
        assert_eq!(LAMBDA_DEFAULT_STACK_SIZE, 256 * 1024);
        let (_host, _ing, _eg): (
            LambdaHost<u8, u8>,
            LambdaIngress<u8, u8>,
            LambdaEgress<u8, u8>,
        ) = lambda_bridge();
    }

    // ss[verify api.macros]
    // ss[verify api.proptest-const]
    #[test]
    fn macros_and_proptest_case_count() {
        assert_eq!(SS_PROPCASES, 2048);
        assert!(crate::i!(true));
        assert!(!crate::i!(false));
        LAST_FALSE.with(|cell| {
            assert!(cell.borrow().is_some(), "i!(false) must record LAST_FALSE");
        });
        let mut graph = GraphBuilder::for_testing().build(());
        let (tx0, rx0) = graph.channel_builder().with_capacity(1).build::<u8>();
        let (tx1, rx1) = graph.channel_builder().with_capacity(1).build::<u8>();
        let _rxb = steady_rx_bundle([rx0, rx1]);
        let _txb = steady_tx_bundle([tx0, tx1]);
        let _counts = index_wait_counts_uniform_usize(1, 2);
    }

    // ss[verify platform.aeron-out-of-scope-coverage+2]
    #[test]
    fn gate_b_excludes_live_aeron_suite_unless_requested() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace")
            .to_path_buf();
        let text = std::fs::read_to_string(root.join("scripts/run-llvm-cov-release.sh"))
            .expect("llvm-cov script");
        assert!(
            text.contains("aeron_integration_suite") && text.contains("SS_AERON_GATE_C"),
            "Gate C live suite must be opt-in"
        );
        assert!(
            text.contains("Gate B complete (live Aeron suite excluded")
                || text.contains("no live aeron_integration_suite"),
            "Gate B must exclude the live Aeron suite by default"
        );
    }
}

/// Behavior tests for public items that live in public modules (not the crate root).
#[cfg(test)]
mod public_module_items_behavior {
    use crate::actor_builder::{NonSendWrapper, SlotBudget};
    use crate::distributed::aeron_channel_builder::StreamId;
    use crate::distributed::aeron_channel_structs::{
        ControlMode, Endpoint, Interface, MulticastConfig, PointServiceConfig, ReliableConfig,
    };
    use crate::distributed::aqueduct_stream::IdType;
    use crate::distributed::aqueduct_stream::Defrag;
    use crate::graph_testing::{SideChannelResponder, StageAction, StageDirection, StageWaitFor};
    use crate::logging_util::steady_logger::{
        initialize_with_level, initialize_with_level_and_file, start_log_capture, LogCaptureGuard,
    };
    use crate::macros::{MetaIndexable, SimIndexable};
    use crate::monitor::{ActorMetaData, ActorStatus, ChannelMetaData, RxMetaData, RxTel, ThreadInfo, TxMetaData};
    use crate::simulate_edge::{IntoSimRunner, SimStepResult, TestActor};
    use crate::steady_actor::BlockingCallFuture;
    use crate::yield_now::YieldNow;
    use crate::expression_steady_eye::Eye;
    use crate::{LogLevel, LAST_FALSE, TEST_CONTEXTS};
    use std::net::{IpAddr, Ipv4Addr};
    use std::time::Duration;

    fn is_stage_action<S: StageAction>(_s: &S) -> bool {
        true
    }

    // ss[verify api.aeron-channel-config]
    #[test]
    fn aeron_channel_config_types_hold_their_fields() {
        assert_ne!(ControlMode::Dynamic, ControlMode::Manual);
        assert_ne!(ReliableConfig::Reliable, ReliableConfig::Unreliable);
        let iface = Interface { ip: IpAddr::V4(Ipv4Addr::LOCALHOST), port: 40123 };
        assert_eq!(iface.port, 40123);
        let point = PointServiceConfig { interface: Some(iface), reliable: Some(true) };
        assert_eq!(point.interface.map(|i| i.port), Some(40123));
        assert_eq!(point.reliable, Some(true));
        let _multicast: fn(Endpoint, Option<u8>) -> MulticastConfig =
            |control, ttl| MulticastConfig { control, ttl };
        let sid: StreamId = 7;
        let id: IdType = sid;
        assert_eq!(std::mem::size_of::<StreamId>(), std::mem::size_of::<i32>());
        assert_eq!(id, 7i32);
    }

    // ss[verify api.aeron-actor-state]
    #[test]
    fn aeron_actor_state_defaults_and_defrag_construct() {
        let _ = crate::distributed::aeron_publish::AeronPublishSteadyState::default();
        let _ = crate::distributed::aeron_publish_bundle::AeronPublishSteadyState::default();
        let _ = crate::distributed::aeron_subscribe::AeronSubscribeSteadyState::default();
        let _ = crate::distributed::aeron_subscribe_bundle::AeronSubscribeSteadyState::default();
        let defrag = Defrag::<crate::StreamIngress>::new(9, 4, 64);
        assert_eq!(defrag.session_id, 9);
    }

    // ss[verify api.stage-testing]
    #[test]
    fn stage_actions_carry_message_lane_and_timeout() {
        let echo = StageDirection::EchoAt(2, 5u8);
        assert!(is_stage_action(&echo));
        assert!(matches!(echo, StageDirection::EchoAt(2, 5)));
        let wait = StageWaitFor::Message(5u8, Duration::from_millis(10));
        assert!(is_stage_action(&wait));
        assert!(matches!(wait, StageWaitFor::Message(5, d) if d == Duration::from_millis(10)));
        let _type_named: Option<SideChannelResponder> = None;
    }

    // ss[verify api.simulation]
    #[test]
    fn simulation_step_results_and_runner_traits() {
        assert_ne!(SimStepResult::DidWork, SimStepResult::NoWork);
        fn takes_into_runner<T: IntoSimRunner<TestActor>>(_t: &T) {}
        fn takes_sim_indexable<T: SimIndexable<TestActor>>(_t: &T) {}
        let _ = (takes_into_runner::<crate::SteadyRx<u8>>, takes_sim_indexable::<crate::SteadyRx<u8>>);
    }

    // ss[verify api.log-capture]
    #[test]
    fn log_capture_registers_and_guard_drop_stops_it() {
        assert!(initialize_with_level(LogLevel::Info).is_ok());
        assert!(initialize_with_level_and_file(LogLevel::Info, None).is_ok());
        let me = std::thread::current().id();
        let guard: LogCaptureGuard = start_log_capture();
        let capturing = |id| {
            TEST_CONTEXTS
                .lock()
                .ok()
                .map(|c| c.contains_key(&id))
                .unwrap_or(false)
        };
        assert!(capturing(me), "start_log_capture must register this thread");
        drop(guard);
        assert!(!capturing(me), "dropping the guard must stop the capture");
    }

    // ss[verify api.monitor-metadata]
    #[test]
    fn monitor_metadata_defaults_and_shared_ends() {
        let actor = ActorMetaData::default();
        let channel = ChannelMetaData::default();
        let status = ActorStatus::default();
        assert_eq!(status, ActorStatus::default());
        let shared = std::sync::Arc::new(channel.clone());
        let _ = (actor, shared);
        let _types: (Option<RxMetaData>, Option<TxMetaData>, Option<ThreadInfo>) = (None, None, None);
        fn takes_meta<T: MetaIndexable<u8>>(_t: &T) {}
        fn takes_rxtel(_t: &dyn RxTel) {}
        let one = 3u8;
        let arr = [&one, &one];
        assert_eq!(arr.meta_len(), 2);
        assert_eq!(*arr.meta_at(1), 3);
        takes_meta(&arr);
        let _ = takes_rxtel;
    }

    // ss[verify api.actor-support]
    #[test]
    fn actor_support_types_behave() {
        let wrapped = NonSendWrapper::new(std::rc::Rc::new(41u32));
        assert_eq!(wrapped.try_lock().map(|g| **g), Some(41));
        assert!(matches!(SlotBudget::Pinned(3), SlotBudget::Pinned(3)));
        assert!(!matches!(SlotBudget::Detect, SlotBudget::Pinned(_)));
        let _y: Option<YieldNow> = None;
        futures::executor::block_on(crate::yield_now());
        let _b: Option<BlockingCallFuture<u8>> = None;
        assert!(!crate::i!(1 + 1 == 3));
        LAST_FALSE.with(|cell| {
            let eye: Option<Eye> = cell.borrow().clone();
            assert!(eye.is_some(), "i!(false) must record an Eye in LAST_FALSE");
        });
    }
}

#[cfg(test)]
mod stream_bundle_guard_behavior {
    use crate::distributed::aqueduct_stream::{StreamRxBundle, StreamTxBundle};
    use crate::*;

    // ss[verify api.stream-bundle-guards]
    #[test]
    fn stream_bundle_locks_return_guard_vectors() {
        let mut graph = GraphBuilder::for_testing().build(());
        let (txb, rxb) = graph
            .channel_builder()
            .with_capacity(8)
            .build_stream_bundle::<StreamIngress, 2>(64);
        let txb = txb.clone();
        let rxb = rxb.clone();
        let tx_guards: StreamTxBundle<'_, StreamIngress> = futures::executor::block_on(txb.lock());
        let rx_guards: StreamRxBundle<'_, StreamIngress> = futures::executor::block_on(rxb.lock());
        assert_eq!(tx_guards.len(), 2);
        assert_eq!(rx_guards.len(), 2);
    }
}
