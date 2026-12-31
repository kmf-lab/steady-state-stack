# Changelog

All notable changes to this project are documented in this file.

## Unreleased

### Added

- `LambdaHost::recv_output`: an async wait for the next graph reply, so a host running on Tokio (such as `lambda_runtime`) can await responses without blocking its runtime. `LambdaHost` is now `Clone` and has `is_closed`. No new dependencies.
- `examples/lambda_tokio`: workspace member (`publish = false`) showing a warm four-actor graph (router, two async workers on Steady's current-thread Tokio reactor, aggregator with fan-in) hosted by the standard `lambda_runtime` crate. It covers persist-before-freeze, thaw gap detection with credential refresh and telemetry window reset, SIGTERM shutdown with a final persist, batching, structured Lambda errors, and invocation deadlines. It runs in the regular nextest suite, including an end-to-end test that drives the compiled binary through a mock Runtime API and a real SIGTERM. See ADR 007.

### Changed

- `lambda_tokio` handler now accepts the relative deadline sent by `cargo lambda watch`, as well as the absolute deadline sent by AWS Lambda. The Lambda spec now states the recommended `lambda_runtime` + Steady `tokio` path directly.
- Lambda guidance: `lambda_runtime` + Steady's `tokio` feature is the recommended Lambda path (ADR 007). The no-Tokio `lambda` feature and `core/examples/lambda_warm` remain an optional minimal path. The `steady_state` default dependency tree stays Tokio-free.

- steady_state 0.4.1 depends on mainline crates.io `aeron` 0.2.0 again (as 0.4.0 did) instead of the vendored fork `steady_state_aeron` 0.2.1, so publishing needs only `steady_state` and then `cargo-steady-state`; `steady_state_aeron` is not published. `vendor/aeron` stays in the repo as a reference copy of the conductor-lock patch.
- Ignored `test_aeron_client_calls_are_not_starved_by_conductor`: mainline `aeron` 0.2.0 keeps the known conductor-lock starvation (client calls such as `add_exclusive_publication` can wait 0.2 s to 10 s while the conductor idles), the same behavior published 0.4.0 had.

## 0.4.1 (2026-12-27)

### Release & dependency fixes

- Packaged the vendored Aeron lock-starvation fix as `steady_state_aeron` `0.2.1` (still exporting `[lib] name = "aeron"`), pointed `core/Cargo.toml` at it via package alias, and removed `[patch.crates-io]` from the workspace root so crates.io users receive the fix automatically. Added the upstream Apache-2.0 `vendor/aeron/LICENSE` and removed cargo unpack leftovers.
- Pinned `ringbuf = "=0.6.0"` in `core/Cargo.toml` so fresh installs and `cargo update` do not pull `ringbuf 0.6.1`, which breaks `async-ringbuf 0.4.0` (`R: Clone` not satisfied).

### API & internal cleanup

- Added `GraphBuilder::with_telemetry_production_rate_ms` and deprecated the misspelled `with_telemtry_production_rate_ms` (`since = "0.4.1"`), migrating all in-tree callers and examples.
- Migrated `core/src/distributed/aeron_publish_bundle.rs` from `wait_avail_bundle` to `wait_avail_index`.
- Renamed internal `deprecated_shared_take_slice` to `shared_take_slice_counting_messages`.

### Build, test reliability & docs

- `core/build.rs` now builds warning-free by default; set `SS_SHOW_SPONSOR_BANNER=1` to display the sponsor banner during compilation.
- Fixed a parallel `cargo test -p steady_state --lib` deadlock in `metadata_registry_populated_by_eager_channel_build` (re-entrant `parking_lot::RwLock::read()` on `METADATA_REGISTRY` when a parallel test waited on `write()`) and unified `TELEMETRY_ENV_LOCK` across `steady_config.rs`, `telemetry/setup.rs`, and `telemetry/metrics_server_tests.rs`.
- `cargo-steady-state` codegen integration tests now treat `sccache` as optional (no longer running `cargo install sccache` during `cargo test`), serialize `test_run` working-directory setup, and share `test_run/.target` across generated test projects.
- Workspace: excluded vendor/aeron from the root workspace with exclude = ["vendor/aeron"]. Pointing core at it as a path dependency made it an implicit workspace member, so cargo nextest run --workspace also ran its upstream counters and publish_subscribe integration tests, which spawn aeronmd and fail without a media driver.
- Repo hygiene: removed 5 committed build/test log files (`cargo_build_release.txt`, `cargo_test.txt`, `cargo_test_phase5.txt`, `core/june25.txt`, `core/june27.txt`) and ignored `cargo_*.txt`, `*.log`, and `*.out`.
- Updated `README.md`, `core/README.md`, `core/src/lib.rs`, `docs/getting_started.md`, and `docs/spec/` to `0.4.1` / MSRV `1.95+` with a sharper front-page overview, 2-minute quickstart, and live telemetry visual.


### Integrity, modularity & release verification

- Added pure-Rust SHA-256 sidecar tamper detection for persisted actor state (`core/src/state_integrity.rs`, `core/src/state_management.rs`) with 5 unit tests, remaining backward-compatible with legacy state files without a sidecar.
- Split 8 large modules into focused sibling files (`exports.rs`, `aeron_utils.rs`, `aqueduct_stream_defrag.rs`, `graph_testing_responder.rs`, `monitor_telemetry_rx_tel.rs`, `byte_buffer_packer_tests.rs`, `metrics_server_fuzz.rs`, `extract_label_parsers.rs`) and trimmed `steady_actor_trait.rs` to eliminate all soft/heavy/hard file-size limit findings.
- Removed 18 stale commented-out dependency lines from `core/Cargo.toml`.
- Fixed a WSL2 clock-granularity flake in `proptest_profile_guard_rollup_on_last_drop` (`core/src/monitor/helpers_proptest.rs`).
- Completed owner sign-off on `docs/arch/006-hard-to-undo-choices.md`, `docs/arch/failure-model.md`, and `docs/THREAT-MODEL.md` (credential inventory and in-process library scope), logged a live rollback rehearsal in `docs/ROLLBACK-REHEARSAL.md` and `docs/ROLLBACK.md`, and updated `docs/V2V-ASSESSMENT.md` (V2V 2.3 score `8.7`, Tier B).

### Publish and codegen

- `core/build.rs` writes rendered `index.html` and `webworker.js` only under `OUT_DIR`. `cargo publish` no longer sees a modified source tree. Set `SS_WRITE_TELEMETRY_STATIC=1` if you also want the committed copies under `static/telemetry/` refreshed.
- `cargo-steady-state` default log level is `info` (clap values are lowercase). Generated stub actors accept shutdown with the usual `is_running` veto (`is_closed_and_empty` / `mark_closed`). They drain remaining RX messages so the veto can succeed, and they do not try_send after the await returns early. The generated `main` demo runs 5 seconds, then `block_until_stopped` waits up to 15 seconds.

### Warnings

- `testing_send_all` warned "test data is larger than target channel" when the data filled the channel exactly (the check used `>=`). An exact fit is not an overflow, so the check now uses `>`. Tests that fill a channel exactly no longer log this warning. The message text is also corrected.
- Atomic counter updates use `try_update` (the std name). `fetch_update` is deprecated since Rust 1.99. `try_update` is stable since Rust 1.95, which is our minimum Rust. Three tests call the deprecated `wait_avail_bundle` and `wait_vacant_bundle` on purpose, to cover those public APIs. They carry `#[allow(deprecated)]`.
- The build is warning-free for rustc: unused `Result` values from `wait_vacant` and `wait_occupied` are ignored with `let _ =` (a closed channel is seen by the next send or take), and the Lambda SIGTERM items compile only with the `lambda` feature (or in tests).
- Five error-path properties (three unclean-shutdown watches and two injected simulation errors) use 64 cases instead of 2048. Their input space is small, and every case logs a real WARN. This cuts about 10,000 repeated warning lines from a pre-publish test run. The WARN text itself is unchanged.
- The exact-fit stream send test now ignores log lines captured from a sibling test. `MemoryWriter` writes to every active capture context, so a shared-process coverage run can see another test's WARN.
- Three more error-path properties in `graph_testing_proptest.rs` (missing actor, wait-for timeout, full response channel) use 64 cases instead of 2048. Each case logs a real ERROR. This removes about 18,000 repeated ERROR lines from the three coverage passes.
- `troupe_member_error_restarts_until_shutdown` failed on every start, so the member restarted in a tight loop and logged about 1,100 ERROR lines per run. The member now fails 3 times, then runs until shutdown. The test asserts that the restarts occurred.
- The stream backpressure warning text was "the payload of the stream should be larger". It now reads "stream payload channel is full: need N bytes, M vacant; waiting for room". Two backpressure tests trigger it on purpose (one ingress, one egress).
- `pre-publish.sh`: build, test, rustdoc, and coverage output now goes to the `cargo_*.txt` files with `2>&1`. Before, cargo wrote to stderr and those files were empty. The script now checks the exit code of the main nextest run and of the coverage script. At the end, a warning gate counts `use of deprecated` and `test data is larger than` in those files and fails if either count is not 0.

### cargo-steady-state (generator alignment)

- Emit **`wait_for_index!` / `wait_avail_index` / `index_wait_counts_uniform_usize`** for multi-lane OnEvent with no third field; keep deprecated **`wait_*_bundle`** for percent/explicit K-of-N and for full-girth OnCapacity; single-lane stays **`wait_avail` / `wait_vacant`**.
- Generated `internal_behavior` gets **`#[allow(deprecated)]`**. Does not emit `wait_avail_vacant_index`; example bodies still use `try_take` / lane `[0]`.
- Fixes: short OnEvent (missing second field) no longer panics; `AtLeastEvery(10sec)` parses as 10000 ms (DOT label quotes stripped; duration parse tolerates trailing junk after `)`); percent ready count clamped to `[1, girth]`; `await_for_all_or_proceed_upon!` capped at 5 futures (extras nested in `wait_for_all!`); suffix bundle indexes match `display_name` + `display_suffix`.

### Fuzz and rustdoc

- Fuzz: two more `cargo-fuzz` targets, `pack_kruskal` and `packed_vec`, with seed corpora. `scripts/run-fuzz.sh` runs all six targets for 60 seconds each by default. `scripts/snapshot-fuzz-campaign.sh` writes `docs/fuzz/latest/campaign.json` and the `docs/fuzz.md` block with jq and awk (no Python).
- `packed_vec` grow and zero-chunk fix in `core/src/serialize/byte_buffer_packer.rs`.
- rustdoc: eight module headers put `Tx<T>`, `Rx<T>` and `StreamTx<...>` in backticks. `cargo rustdoc` has no "unclosed HTML tag" warnings.
- Security floor: `rustls-ffi` 0.15.7 or later in the build and dev dependencies of `steady_state` (RUSTSEC-2026-0413). `curl-sys` pulls `rustls-ffi` for `isahc`; without the floor, Cargo can select 0.15.0.
- Security floor: pin `rustls` to 0.23.46. `rustls-ffi` 0.15.7 requires that exact version; without the pin, `cargo outdated` selects 0.23.47 and fails. `pre-publish.sh` runs `cargo outdated --exclude rustls` for the same reason.
- Tooling: `tempfile` is only a dev-dependency. It was unused in `[dependencies]` and `[build-dependencies]` (`cargo::unused_dependencies`). All uses are in `#[cfg(test)]` modules.
- Tooling: remove the unused always-on `winapi` dependency. Windows still uses the optional `[target.'cfg(windows)'.dependencies]` entry, which `core_affinity` and `core_display` enable.
- Tooling: `pre-publish.sh` and `scripts/run-llvm-cov-release.sh` set `RUSTUP_TOOLCHAIN=stable` so a rustup directory override cannot switch the release run to nightly. Coverage also drops a previous `llvm-cov-target` directory so nightly and stable artifacts are not mixed.

### Tooling: no Python

- All Python is removed from the repository. `scripts/tracey-annotate.sh` (Bash and awk) replaces `tracey_map_unmapped.py` (`map`) and `annotate_tracey_tests.py` (`tests`); the inline test rules moved to `scripts/tracey-legacy-test-rules.tsv`. `annotate_tracey_cargo.py` had no caller and is deleted.
- `scripts/check-coverage-gate.sh` compares with awk. It also reads the `lcov --summary` line again (the old pattern did not match, so the gate always read 0%).
- `scripts/snapshot-mutants-score.sh` writes `score.json`, the slim `outcomes.json` and the `docs/mutants.md` block with jq and awk. jq is now required.
- The aeronmd Debian Dockerfile no longer installs `python3` and `python3-dev`.

## 0.4.0

### Dependencies (security release)

- All direct dependencies are at the latest released versions. `cargo audit` shows 0 vulnerabilities.
- Fixed advisories (transitive, by upgrade): libz-sys RUSTSEC-2026-0544 and -0418; rustls RUSTSEC-2026-0346, -0347, -0348, -0349; rustls-webpki RUSTSEC-2026-0382; url RUSTSEC-2026-0592; webpki-roots RUSTSEC-2026-0381. Also fixed: rustix unsound RUSTSEC-2026-0486, tokio unsound RUSTSEC-2026-0386, yanked yoke-derive.
- Major bumps: ringbuf 0.6 + async-ringbuf 0.4, ureq 3 (feature `lambda`), flexi_logger 0.32, parking_lot 0.13, dirs 7, askama 0.16 (build), isahc 2 (build/dev), rand 0.10 (dev), dot-parser 0.6 (cargo-steady-state).
- Removed unused dependencies: `bincode` (unmaintained, RUSTSEC-2025-0141) and `rand_distr` (dev).
- flexi_logger 0.32 no longer pulls `chrono`.
- Known unmaintained crates that stay (no vulnerability): `chrono`, `memmap`, `humantime` come from `aeron` 0.2.0 (latest release); `basic-toml` comes from `askama_derive` 0.16.1 (build time only).
- Minimum Rust: parking_lot 0.13 needs Rust 1.95; flexi_logger 0.32 needs Rust 1.91. This is the reason for 0.4.0.
- Code: `lambda_runtime_api.rs` uses the ureq 3 API. Ring buffer index advance uses `ringbuf::traits::Raw`. `apply_fail_fast` is `pub(crate)` so `--all-features` builds.
- cargo-steady-state template: generated projects use steady_state 0.4.0 and flexi_logger 0.32.
- Security floors: the manifests cannot resolve the vulnerable versions. Feature `lambda` sets rustls >= 0.23.46, rustls-webpki >= 0.103.17, webpki-roots >= 1.0.12. Unix sets rustix >= 1.1.6. Build and dev set url >= 2.5.9, libz-sys >= 1.1.33, yoke-derive >= 0.8.4. Feature `tokio` sets tokio >= 1.54.1. These add no new crates. All other direct dependencies have the current version as the minimum, and `-Z direct-minimal-versions` resolves with 0 vulnerabilities.
- `rust-version = "1.95"` in steady_state, cargo-steady-state and the generated project template.
- scripts/run-mutants-iterate.sh: the stale-run check uses Bash, not Python.

### Telemetry: open-wait mCPU

- `status_message` counts an open profile guard as await on the current window clock. A parked `wait_shutdown` no longer looks fully busy in a snapshot taken while that guard is open.
- A status reset during an open wait treats the new window as all await.
- The diagram still keeps the last sample until the next `status_message`. `wait_shutdown` does not send a sample while it is parked.

## 0.3.1

### Dynamic troupe packing (startup schedule)

- `Graph::dynamic_troupe()` — build-time bag; `MemberOf` adds packable actors; **no** OS thread on Drop.
- `Graph::start` / `start_with_timeout` finalize packing **before** `wait_for_registrations` (even-split or Kruskal on build-time incidence).
- `GraphBuilder::with_pack_slots(n)` / `SS_PACK_SLOTS`; `for_testing` defaults to 1 packed slot.
- Slot budget prefers cgroup CPU quota over host core count; SoloAct / normal troupes reserve threads.
- `ActorBuilder::with_pack_ports` / `with_pack_ports_from`; lazy `pack_channel_id()` without establish.
- Example: `cargo run -p steady_state --example dynamic_troupe`. Spec: `docs/spec/13-troupe-packing.md`. Lesson: `lesson-on-dynamic-troupes.md`.
- `ScheduleAs::dynamic_schedule` is unchanged (Solo vs optional normal troupe) — different feature.

### Lambda warm graph (`for_lambda`, no Tokio)

- `GraphBuilder::for_lambda()` — telemetry off, no fail-fast exit, no StageManager, pack detect, 256 KiB stacks, **strict persist**.
- Host bridge: `Graph::lambda_bridge` → `LambdaHost` / `LambdaIngress` / `LambdaEgress` (blocking inject / wait-output on the host thread).
- `StateGuard` dirty bit + `new_persistent_state_with`; dirty-at-park under `with_strict_persist` / `for_lambda`.
- Optional Cargo feature **`lambda`**: blocking Runtime API client via `ureq` only (does **not** enable Steady `tokio`). Example: `cargo run -p steady_state --example lambda_warm --features lambda`.
- Spec: `docs/spec/14-lambda.md`. ADR: `docs/arch/005-lambda-warm-graph.md`.

### Fuzz (cargo-fuzz, hang-safe parse/pack/protocol)

- `core/fuzz` libFuzzer targets: `aeron_channel_uri`, `fast_protocol_packed`, `cgroup_quota`, `pack_even_split`, `pack_kruskal`, `packed_vec`.
- Non-default `fuzzing` feature re-exports cgroup/pack/FAST/packed-vec internals for those targets only.
- Scored local/pre-publish campaign: `bash scripts/run-fuzz.sh` (**60s**/target, skip with `SS_SKIP_FUZZ=1`). Ledger: `docs/fuzz.md` / `docs/fuzz/latest/campaign.json`. No GitHub PR fuzz job.
- Packed-vec grow: `add_vec` full-syncs when length changes (delta path dropped the tail). Identical-vector delta: `restore_vec` keeps previous when chunk-count is 0 (was treated as empty full sync). Both found by the `packed_vec` fuzzer.
- Spec: `verify.process.fuzz` names the six hang-safe targets. Notes: `docs/fuzz.md`.

### Telemetry

- **Avg load %** again reports this actor's share of summed graph **mCPU** (`100 × this_mcpu / Σ all_mcpu`), not the local busy ratio (which remains **Avg mCPU**). Uses last-known mCPU per node so sparse telemetry batches still produce a correct graph total.
- The builtin viewer title is **Live Telemetry** only after a successful recent `/graph.dot` pull. A failed pull keeps the last diagram and shows **Snapshot** (no “Live”). Initial placeholder remains **Loading…**.
- Builtin DOT layout is tighter (`nodesep=.35`, `ranksep=1.2` via `DOT_NODESEP` / `DOT_RANKSEP`). Raise `DOT_RANKSEP` first if edge labels collide.
- Telemetry viewer uses uniform **contain-fit** to the browser viewport on each successful pull and on window resize (preserves manual zoom level across refreshes).
- Actors that share a base name with distinct suffixes (`with_name_and_suffix`) are packed into one Graphviz column via `{rank=same}` for tighter LR layout.
- `connects_sidecar()` also uses `{rank=same}` (by design). Ranks are transitive: combining a sidecar on one instance of a shared name can pull the sidecar partner into that column — choose names and sidecar edges so the diagram stays readable.

### SteadyActor index waits

- **`wait_avail_index`**, **`wait_vacant_index`**, and **`wait_avail_vacant_index`** now wait only until a lane **truly** satisfies thresholds (RX closed-or-avail and TX shutdown-or-vacant semantics preserved); spurious completions no longer return a misleading index.
- **`wait_avail_vacant_index`** no longer uses an outer poll loop with `yield_now`; each lane uses a **paired** wait helper until both RX and TX sides are ready, with **`FuturesUnordered`** and graph shutdown **`select!`** at the monitor layer.
- **Round-robin** scan order and per-method cursors are unchanged; if the winning index would **repeat** the last returned index, a **synchronous** scan prefers another ready lane when one exists.
- **`None`** continues to mean graph shutdown (or empty bundle) for these methods; cursors are not updated on **`None`**.
- Helper **`index_wait_counts_uniform_usize`** (re-exported from the crate root) builds a uniform `Vec<usize>` for `wait_avail_index` counts.

### Threading / executor (breaking)

- Actor futures are driven with nestable **`futures_lite::future::block_on`** on the SOLO/TROUP OS thread. Exclusive executor features **`exec_async_std`**, **`proactor_nuclei`**, and **`proactor_tokio`** are removed, along with **`ProactorConfig`** and **`GraphBuilder::with_iouring_queue_length`**.
- Optional **`tokio`** feature installs a **current-thread** Tokio runtime inside `block_on` on that same thread (I/O reactor, not a work-stealing pool). Actors stay `!Send`-capable. Do not use `#[tokio::main]`. Default `cargo tree` does not include Tokio.

### Aeron

- Aeron publish actors wait for **one** egress item (plus a 10ms tick) instead of a large batch threshold, so single-frame IPC wire probes are not starved when the periodic timer is not the first to complete.

### Dependencies

- **`ringbuf`** is pinned to **0.5.2** and **`async-ringbuf`** to **0.3.9** (same `ringbuf` trait graph; addresses RUSTSEC-2026-0293 in ringbuf ≥0.5.2). **Do not bump one without the other** in the same change (see comments in `core/Cargo.toml`).

### Fixes

- Drop graph liveliness **read lock before shutdown veto** so coordinated stop cannot deadlock.
- **`cargo-steady-state`**: **CapacityDriven** bundle path no longer reads `v[2]` when the driver vector has only two entries (fixes panic / bad codegen).
- Pre-publish: **`RUST_LOG=warn`** for routine log noise; failures still fail the script on test/build errors.

### Testing and verification

- **Goal:** Raise merged `llvm-cov` coverage incrementally (Tier 1/2 tests); do **not** treat full **Aeron** / **aqueduct** stacks or huge **spotlight/shadow** surfaces as release blockers without dedicated CI (e.g. media driver jobs).
- **Interpretation:** When comparing totals, use the **same** two feature-set runs as `pre-publish.sh` and **merge** LCOVs; a single default `cargo llvm-cov -p steady_state` total will not match release-style numbers. Install the **`lcov`** package locally to run `lcov` / `genhtml` merge steps (`merged.lcov`, `coverage_html/`).
- **Out of scope for strict thresholds (unless policy changes):** `distributed/aeron_*`, deep **aqueduct** integration, **`test_panic_capture`** (panic harness), and **`simulate_edge`** — low or noisy coverage there is expected without extra infrastructure or exclusions.
- **Gate B (merged, 2026-09-12):** `scripts/run-llvm-cov-release.sh` → **83.7%** lines (19720 / 23569), **70.7%** functions (13861 / 19606). Informational; Aeron/spotlight/panic-harness remain waived. Earlier same-day remeasure was 82.5% / 70.0%; 2026-08-18 was 82.1% / 66.0% on a smaller surface.
- **`ss_proptest!`:** telemetry `parse_host_port` / `process_msg` / `generate_reports`, pack-edge rebuild + Kruskal leftovers, persist dirty-bit / persist-hook errors, Lambda Runtime API env/error paths, pack-port identity; `DoubleSlice` / `QuadSlice` / `StreamQuadSliceCopy`, `SimIndexable` / `MetaIndexable`, shutdown `report_votes` veto dump, Tx/stream `one`/`log_perodic`/capacity predicates, and `GraphBuilder::default`/`for_production` test panics; DOT same-name + sidecar `{rank=same}` coexistence, partial-vote unclean shutdown, `split_bundle` partitions, channel avg-fill when not shown.
- **Verification gates:** Gate A (`cargo nextest --profile ci-unit`), Gate B (`scripts/run-llvm-cov-release.sh`), Gate C (`scripts/run-aeron-integration.sh`); live `aeron_integration_suite` excluded from default nextest/llvm-cov.
- **Aeron release:** full-matrix sign-off via `scripts/run-aeron-release-signoff.sh` (≥17 `PASS [` scenarios); flake gate `scripts/run-aeron-flake-check.sh`; self-hosted CI job in `.github/workflows/aeron-integration.yml` (labels `self-hosted`, `aeron`); runner setup in `docs/AERON_RUNNER.md`.
- **Aeron Gate C reliability:** `suite_in_process_warmup` after script smoke (in-process wire proof); bundle lane wire retries + lane-0 warmup; `aeron_subscribe_bundle` connection bootstrap poll; harness contract tests.
- **Bundle pub/sub unit tests:** simulated graph start/stop for `aeron_publish_bundle` and `aeron_subscribe_bundle` (`GraphBuilder::for_testing`).
- **pre-publish:** `scripts/guard-llvm-cov-scope.sh` blocks accidental `cargo llvm-cov test --tests`.
- Aeron driver restart: `SS_AERON_RESTART_VIA` (docker-first), reduced in-suite refresh cadence, IPC wire probe after restart and at suite preflight (soft-skip when pub/sub not ready).
- Unit and integration tests for index-wait helpers, spotlight/shadow paths, bundle traits, and `wait_for_index!`; **`cargo-steady-state`** tests for multi-lane driver string emission (`wait_avail_bundle` / `wait_vacant_bundle`).
- **`cargo-steady-state`:** `build_driver_block` coverage for **`AtMostEvery`**, **`Other`**, **`AtLeastEvery` + `EventDriven`**, bundle **percent** parsing on RX/TX, and **`extract_percent`** decimal edge cases.
- **`graph_liveliness`:** clean shutdown path where the actor accepts stop (`is_running(|| true)`).
- **`macros`:** `split_bundle!` on a four-lane lazy TX bundle.
- **`channel_builder` / `channel_stats` / `steady_rx` / `steady_tx` / `core_rx_stream`:** small focused tests (`with_memory_usage`, Prometheus label suffix behavior, empty RX peek, TX vacant before/after send, stream capacity / avail predicates).

### Documentation

- **`lesson-on-bundles.md`**: index waits, RR, repeat-index bypass, paired behavior, shutdown semantics, telemetry/capacity notes, bundle-trait differences.
- **`SteadyActor`** trait rustdocs: telemetry and capacity differences vs `wait_avail` / `wait_vacant`, all-zero `avail_counts`, `wait_vacant_index` zero-threshold semantics vs bundle traits.
- **`SteadyRxBundleTrait::wait_avail_index`** / **`SteadyTxBundleTrait::wait_vacant_index`**: clarified difference vs **`SteadyActor`** (shutdown, `Option`, RR).

### Examples

- **`core/examples`**: `#[allow(deprecated)]` on actors that still intentionally use **`wait_*_bundle`** for **all-lanes** (or stream) readiness; index waits are not a drop-in replacement there.

### Tooling (`cargo-steady-state`)

- Regression tests for multi-lane **EventDriven** / **CapacityDriven** driver string emission (`wait_avail_bundle` / `wait_vacant_bundle`); single-lane drivers emit **`wait_avail`** / **`wait_vacant`**. (Superseded in **Unreleased**: multi-lane OnEvent no-third-field now emits index waits.)

### Deprecations

- **`wait_avail_bundle`** / **`wait_vacant_bundle`** remain deprecated in favor of the index-returning APIs where a single winning lane is enough; bundle waits still apply when “any K of N” semantics are required.

### Maintenance

- Split oversized core modules and embedded tests into sibling files for the file-size policy (no intended API change).
