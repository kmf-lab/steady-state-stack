# Verification stack (process)

**Who should read this:** CI maintainers adopting nextest, llvm-cov, proptest, fuzz, and mutants.

**Note:** Process requirements here define targets. llvm-cov CI remains follow-on work per [00-conventions](00-conventions.md) waivers. Fuzz runs via `scripts/run-fuzz.sh`. Mutants run via `scripts/run-mutants-iterate.sh` (local/pre-publish, not a GitHub PR job).

---

ss[verify.process.nextest+2]

CI and release scripts MUST run workspace tests with `cargo nextest`. They MUST use the `ci-unit` profile for Gate A.

**Tier:** 1

---

ss[verify.process.llvm-cov+2]

Coverage gates MUST use `cargo llvm-cov` and MUST merge LCOV as required by `platform.coverage-merge`.

**Tier:** 1

---

ss[verify.process.proptest]

Property tests cover Tier-0 channel, actor, stats, graph, and telemetry invariants at **2048** cases per property (`ss_proptest!`, `core/src/proptest_support/`). See `docs/testing.md` for conventions.

**Tier:** 1

---

ss[verify.process.fuzz+4]

The repository MUST contain `cargo-fuzz` targets under `core/fuzz`. The targets MUST cover Aeron channel URIs, packed-protocol longs, cgroup CPU quotas, even-split packing, and Kruskal packing. The targets MUST also cover packed telemetry vectors, telemetry bind addresses, telemetry HTTP requests, and Aeron fragment reassembly. The targets MUST also cover the log level parser, the persistent-state load, and the `cargo-steady-state` DOT reader. Release and local campaigns MUST run via `scripts/run-fuzz.sh`. The script MUST honor `SS_SKIP_FUZZ=1` when nightly or clang is not present. The default campaign duration MUST be 60 seconds per target, set by `SS_FUZZ_SECONDS`. A local smoke run can set `SS_FUZZ_SECONDS=20`. The crash count MUST be recorded in `docs/fuzz.md` and `docs/fuzz/latest/campaign.json`. Zero crashes is a pass.

**Tier:** 1

---

ss[verify.process.mutants]

A current nextest `cargo-mutants` campaign MUST cover the Stage-1 critical modules listed in `core/mutants.toml` `examine_globs` (`dot_unify.rs`, `graph/liveliness.rs`, `core_rx_stream.rs`, `core_tx_stream.rs`). Local and pre-publish runs MUST use `scripts/run-mutants-iterate.sh` (honor `SS_SKIP_MUTANTS=1` when the toolchain is unavailable; keep the call **file-scoped**, not whole-crate). Kill-rate MUST be recorded in `docs/mutants.md` as `(caught + timeout) / (caught + timeout + missed)` with `missed = 0` on that set. Timeouts count as killed. There is no GitHub PR mutants job.

**Tier:** 1

---

ss[verify.process.tracey-gate+2]

When the Tracey CLI is installed, pull requests and release scripts MUST run Tracey `validate`. They MUST fail on uncovered or untested Tier-0 requirements.

**Tier:** 1

---

ss[verify.process.file-size+2]

Rust sources under `core/src/` MUST NOT exceed 1,800 lines (hard cap). The soft target is 1,200 lines. CI MUST run `bash scripts/check-file-size.sh` on pull requests.

**Tier:** 1

---

## Requirement index

| ID | Summary | Tier |
|----|---------|------|
| `verify.process.nextest` | nextest in CI | 1 |
| `verify.process.llvm-cov` | llvm-cov merge | 1 |
| `verify.process.proptest` | proptest (deferred) | 1 |
| `verify.process.fuzz` | cargo-fuzz hang-safe parse/pack/protocol targets | 1 |
| `verify.process.mutants` | cargo-mutants Stage-1 campaign | 1 |
| `verify.process.tracey-gate` | Tracey on PR | 1 |
| `verify.process.file-size` | per-file line cap | 1 |
