# Public entry points

Normative rules that name first-party public entry points: crate-root types,
functions, constants, and macros; `ActorBuilder`, `ChannelBuilder`, `TroupeGuard`,
`TroupeKind`, and `LocalCLIBuilder`; the `cargo-steady-state` CLI; and builtin
telemetry HTTP routes. Third-party convenience re-exports (`clap`, `log`,
`Duration`, `Instant`, `Error`, `Future`, `Delay`) are not entry points of this
crate.

---

ss[api.graph-lifecycle]

`GraphBuilder` MUST build a `Graph`. Production graphs use `for_production`. Test graphs use `for_testing`. Lambda graphs use `for_lambda`. `Graph::start` and `Graph::start_with_timeout` MUST start actors. `Graph::request_shutdown` MUST begin cooperative shutdown. `Graph::block_until_stopped` MUST wait until voters agree or the timeout reports an unclean stop. `GraphLiveliness` and `GraphLivelinessState` MUST record liveliness. `ShutdownVote` MUST record each shutdown vote. Votes MUST key on `ActorIdentity`. `ActorName` MUST be the stable display name. `PackPorts` MUST record pack port ids at build.

**Tier:** 0

---

ss[api.runner-and-send]

`SteadyRunner` MUST be the crate-root helper for test builds (`test_build`) and release builds (`release_build`). `SendOutcome` MUST be the result of a send and MUST include `Success`, `Blocked`, `Timeout`, and `Closed`. `SendOutcome::is_sent` MUST be true only for `Success`.

**Tier:** 0

---

ss[api.channel-types]

`ChannelBuilder` MUST build channels. The types `Rx`, `Tx`, `SteadyRx`, `SteadyTx`, `LazySteadyRx`, `LazySteadyTx`, `LazySteadyRxBundle`, `LazySteadyTxBundle`, `LazySteadyRxBundleClone`, `LazySteadyTxBundleClone`, `SteadyRxBundle`, `SteadyTxBundle`, `RxBundle`, `TxBundle`, `TxCoreBundle`, and `RxCoreBundle` MUST be the public channel handles. `RxCore` and `TxCore` MUST be the core traits. `DoubleSlice`, `DoubleSliceCopy`, `QuadSlice`, and `StreamQuadSliceCopy` MUST be the public slice views. `RxDone` and `TxDone` MUST report completed take and send counts. `RxBundleTrait`, `TxBundleTrait`, `SteadyRxBundleTrait`, and `SteadyTxBundleTrait` MUST be the public bundle traits. `SteadyChannelExt` MUST extend channel guards. `RxMetaDataHolder`, `TxMetaDataHolder`, `RxMetaDataProvider`, and `TxMetaDataProvider` MUST expose channel metadata.

**Tier:** 0

---

ss[api.select-and-yield]

`steady_select_two`, `steady_select_three`, `steady_select_four`, and `steady_select_five` MUST select among two to five futures. `steady_await_for_all_or_proceed_upon_two`, `steady_await_for_all_or_proceed_upon_three`, `steady_await_for_all_or_proceed_upon_four`, and `steady_await_for_all_or_proceed_upon_five` MUST wait for all listed futures, or proceed when the first ready future is the lead future. `steady_fuse_future` MUST fuse a future for reuse in a select. `yield_now` MUST yield the current actor future once. The macros `await_for_all`, `wait_for_all`, `await_for_all_or_proceed_upon`, `await_for_any`, `wait_for_any`, and `wait_for_index` MUST provide the same waits from actor code.

**Tier:** 0

---

ss[api.actor-types]

`SteadyActor` MUST be the actor trait used in `run` and `internal_behavior`. `SteadyActorShadow` MUST be the pre-monitor actor handle. `SteadyContext` MUST be an alias for `SteadyActorShadow`. `SteadyActorSpotlight` MUST be the in-loop monitor handle. `ActorBuilder` MUST spawn actors. `CoreBalancer` MUST help place work on cores. `Troupe`, `TroupeGuard`, and `TroupeKind` MUST represent packed actor groups. `ScheduleAs` MUST be `SoloAct` or `MemberOf` a troupe guard.

**Tier:** 0

---

ss[api.units-and-metrics]

`Rate`, `Filled`, `MCPU`, `Work`, and `Percentile` MUST be the public builder units for channel and actor metrics. `SendSaturation` MUST name send saturation policy. `StdDev` MUST be a standard-deviation window. `Metric`, `DataMetric`, and `ComputeMetric` MUST be the metric traits. `AlertColor` and `Trigger` MUST be the public alert types. `MONITOR_UNKNOWN` and `MONITOR_NOT` MUST be the reserved monitor name constants.

**Tier:** 1

---

ss[api.state-constructors]

`new_state` MUST build an in-memory `SteadyState`. `new_persistent_state` MUST build a file-backed `SteadyState`. `new_persistent_state_with` MUST accept load and persist callbacks. `StateGuard` MUST be the guard returned when the actor locks that state.

**Tier:** 0

---

ss[api.distributed-types]

`AqueductBuilder` MUST build an aqueduct between a stream and Aeron. `AeronConfig` and `AqueTech` MUST configure the media. `Channel`, `Endpoint`, and `MediaType` MUST be the URI construction types. `media_driver_probe`, `media_driver_probe_default`, and `media_driver_probe_with_reason` MUST probe for a media driver and MUST return `MediaDriverProbeError` on failure. `StreamControlItem` MUST be the stream control message type. `StreamIngress`, `StreamEgress`, `StreamRx`, `StreamTx`, `SteadyStreamRx`, and `SteadyStreamTx` MUST be the public stream handles. `LazyStreamRx`, `LazyStreamTx`, `LazySteadyStreamRxBundle`, `LazySteadyStreamTxBundle`, `SteadyStreamRxBundle`, and `SteadyStreamTxBundle` MUST be the lazy and bundle stream types. `LazySteadyStreamRxBundleClone` and `LazySteadyStreamTxBundleClone` MUST be the clone traits for lazy stream bundles. `SteadyStreamRxBundleTrait`, `SteadyStreamTxBundleTrait`, `StreamRxBundleTrait`, and `StreamTxBundleTrait` MUST be the public stream bundle traits.

**Tier:** 1

---

ss[api.testing-types]

`GraphTestResult` MUST be the result of a graph test harness run. `SimRunner` MUST drive `simulate_edge` injections. `StageManagerGuard` MUST be the test StageManager backplane guard. `assert_steady_rx_eq_count`, `assert_steady_rx_gt_count`, and `assert_steady_rx_eq_take` MUST assert take counts or values in tests. `TestCaptureState` and `assert_in_logs` MUST capture and assert log text in tests. `sim_runners` MUST install simulated edge runners in test code.

**Tier:** 0

---

ss[api.cli]

The `cargo-steady-state` CLI MUST accept `--loglevel` / `-l` (default `info`), `--dotfile` / `-d` (default `graph.dot`), and `--name` / `-n` (default `unnamed`). The log level value MUST be a lowercase clap `LogLevel` name: `error`, `warn`, `info`, `debug`, or `trace`.

**Tier:** 0

---

ss[api.telemetry-routes]

The builtin telemetry HTTP server MUST serve `/` and `/index.html` as the viewer, `/graph.dot` as the DOT graph, `/metrics` as Prometheus text, and `/config` as JSON config. It MUST honor `/set?` query updates to the viewer. It MUST serve the static assets `/webworker.js`, `/dot-viewer.css`, `/dot-viewer.js`, `/viz-lite.js`, and the `/images/*` icons used by the viewer.

**Tier:** 1

---

ss[api.logging]

`init_logging` MUST install the process logger. `LogLevel` and `LogFileConfig` MUST be the public logging types. `plain_with_thread` and `colored_with_thread` MUST format log lines. `TS_DASHES` MUST be the timestamp format string.

**Tier:** 1

---

ss[api.install]

`LocalCLIBuilder` MUST write a local command-line install. `SystemdBuilder`, `SystemdCommand`, and `SystemdServiceManager` MUST create, inspect, or remove systemd units.

**Tier:** 1

---

ss[api.lambda-bridge]

`lambda_bridge` MUST build a `LambdaHost` with a `LambdaIngress` and a `LambdaEgress`. `IngressWait` MUST be the wait handle used when the host injects the next event. `LAMBDA_DEFAULT_STACK_SIZE` MUST be 256 KiB.

**Tier:** 0

---

ss[api.macros]

The crate MUST export these macros at the crate root: `steady_rx_bundle`, `steady_tx_bundle`, `steady_rx_bundle_active`, `steady_tx_bundle_active`, `into_monitor`, `rx_meta_data`, `tx_meta_data`, `split_bundle`, `ss_proptest`, `ss_proptest_telemetry`, `i`, and `__concat_meta_impl`. `index_wait_counts_uniform_usize` MUST build a uniform `Vec<usize>` of per-lane thresholds. `LAST_FALSE` MUST hold the last false `i!` expression for telemetry.

**Tier:** 1

---

ss[api.proptest-const]

`SS_PROPCASES` MUST be 2048. `ss_proptest` and `ss_proptest_telemetry` MUST use that case count unless a test overrides it.

**Tier:** 1

---

ss[api.aeron-channel-config]

`ControlMode` MUST name the multicast control mode: `Dynamic` or `Manual`. `ReliableConfig` MUST name the reliability mode: `Reliable` or `Unreliable`. `Interface` MUST hold an IP address and a port. `MulticastConfig` MUST hold the control `Endpoint` and an optional TTL. `PointServiceConfig` MUST hold an optional `Interface` and an optional reliable flag. `StreamId` and `IdType` MUST be `i32`.

**Tier:** 1

---

ss[api.aeron-actor-state]

`aeron_publish::AeronPublishSteadyState`, `aeron_publish_bundle::AeronPublishSteadyState`, `aeron_subscribe::AeronSubscribeSteadyState`, and `aeron_subscribe_bundle::AeronSubscribeSteadyState` MUST hold the Aeron registration state of their actor. Each MUST implement `Default`. `Defrag` MUST hold one stream message while the receiver joins its fragments.

**Tier:** 1

---

ss[api.stage-testing]

`StageDirection` MUST tell a test stage to echo a message, with `Echo` or `EchoAt` a lane index. `StageWaitFor` MUST tell a test stage to wait for a message for a `Duration`, with `Message` or `MessageAt`. `StageAction` MUST be the marker trait of both types. `SideChannelResponder` MUST let an actor answer the side-channel requests of the StageManager.

**Tier:** 1

---

ss[api.simulation]

`SimStepResult` MUST report `DidWork` or `NoWork` for one simulation step. `IntoSimRunner` MUST convert a channel or a bundle into a boxed `SimRunner`. `SimIndexable` MUST let `sim_runners!` flatten channels and bundles. `TestActor` MUST be a minimal `SteadyActor` for simulation and unit tests.

**Tier:** 1

---

ss[api.log-capture+2]

`start_log_capture` MUST start log capture for the current test thread and MUST return a `LogCaptureGuard`. When that guard drops, the capture MUST stop. `TEST_CONTEXTS` MUST hold the capture state of each test thread. When no logger runs, `initialize` MUST start the logger at the `RUST_LOG` level, or at Info when `RUST_LOG` names no known level. When a logger runs, `initialize` MUST return `Ok` and MUST NOT change the logger. `initialize_with_level` MUST set the logger level. `initialize_with_level_and_file` MUST set the logger level and an optional `LogFileConfig`.

**Tier:** 1

---

ss[api.monitor-metadata]

`ActorMetaData` MUST hold the monitor settings and the identity of one actor. `ChannelMetaData` MUST hold the fixed settings of one channel. `RxMetaData` and `TxMetaData` MUST share that channel metadata with each channel end. `MetaIndexable` MUST let `rx_meta_data!` and `tx_meta_data!` index channels and bundles. `ActorStatus` MUST report actor metrics and state flags. `ThreadInfo` MUST identify the thread that runs an actor. `RxTel` MUST be the trait that telemetry receivers implement.

**Tier:** 1

---

ss[api.actor-support]

`NonSendWrapper` MUST share a value that is not `Send` through a mutex. `SlotBudget` MUST be `Pinned` with a thread count, or `Detect`. `BlockingCallFuture` MUST give the result of a blocking call that runs off the actor thread. `YieldNow` MUST be the future that `yield_now` returns. `Eye` MUST hold the source location that `i!` records in `LAST_FALSE`.

**Tier:** 1

---

ss[api.stream-bundle-guards]

`StreamTxBundle` MUST be the vector of locked `StreamTx` guards that a stream sender bundle lock returns. `StreamRxBundle` MUST be the vector of locked `StreamRx` guards that a stream receiver bundle lock returns.

**Tier:** 1

---

## Index

| Id | Summary | Tier |
|----|---------|------|
| `api.graph-lifecycle` | Graph, GraphBuilder, liveliness, votes | 0 |
| `api.runner-and-send` | SteadyRunner, SendOutcome | 0 |
| `api.channel-types` | Channel and bundle types | 0 |
| `api.select-and-yield` | Select helpers, yield_now, wait macros | 0 |
| `api.actor-types` | Actor handles, ActorBuilder, troupes | 0 |
| `api.units-and-metrics` | Units, alerts, monitor constants | 1 |
| `api.state-constructors` | SteadyState constructors | 0 |
| `api.distributed-types` | Aqueduct, Aeron, stream types | 1 |
| `api.testing-types` | Graph tests, sim, assert macros | 0 |
| `api.cli` | cargo-steady-state flags | 0 |
| `api.telemetry-routes` | Builtin HTTP routes | 1 |
| `api.logging` | init_logging and formatters | 1 |
| `api.install` | Local CLI and systemd builders | 1 |
| `api.lambda-bridge` | LambdaHost and 256 KiB stack | 0 |
| `api.macros` | Exported macros and LAST_FALSE | 1 |
| `api.proptest-const` | SS_PROPCASES = 2048 | 1 |
| `api.aeron-channel-config` | Aeron channel config types | 1 |
| `api.aeron-actor-state` | Aeron actor state, Defrag | 1 |
| `api.stage-testing` | StageManager actions and responder | 1 |
| `api.simulation` | Simulation step types and traits | 1 |
| `api.log-capture` | Test log capture and logger level | 1 |
| `api.monitor-metadata` | Monitor metadata types | 1 |
| `api.actor-support` | NonSendWrapper, SlotBudget, futures, Eye | 1 |
| `api.stream-bundle-guards` | Locked stream bundle guard vectors | 1 |
