# Coverage-guided fuzz (cargo-fuzz)

Hang-safe parse, protocol, and packing edges are fuzzed with **libFuzzer** via `cargo-fuzz`. Full actor graphs and a live Aeron media driver are **out of scope** (too slow and hang-prone). The `aeron_fragments` target covers only the subscriber reassembly path: it feeds fragments into a test stream channel in process, with no media driver.

A scored campaign is **60 seconds per target** (`SS_FUZZ_SECONDS`). Use `SS_FUZZ_SECONDS=20` for a local smoke. There is no GitHub PR fuzz job.

## Requirements

- Nightly Rust: `rustup toolchain install nightly`
- clang (libFuzzer link)
- `cargo install cargo-fuzz`

## Run

From the repository root:

```bash
bash scripts/run-fuzz.sh
```

Skip when nightly or clang is missing:

```bash
SS_SKIP_FUZZ=1 bash scripts/run-fuzz.sh
```

`pre-publish.sh` calls the same script after Gate A. Seed corpora live under `core/fuzz/corpus/<target>/seed_*` (hash-named files stay gitignored). Crashes land in `core/fuzz/artifacts/` (gitignored). After a campaign:

```bash
bash scripts/snapshot-fuzz-campaign.sh
```

## Targets

| Target | Surface | Feature path |
|--------|---------|--------------|
| `aeron_channel_uri` | `Channel::cstring()` URI build | public API |
| `fast_protocol_packed` | FAST signed/unsigned long codec | `--features fuzzing` |
| `cgroup_quota` | cgroup v1/v2 CPU quota parse | `--features fuzzing` |
| `pack_even_split` | even-split / empty-edge pack | `--features fuzzing` |
| `pack_kruskal` | Kruskal incidence packing | `--features fuzzing` |
| `packed_vec` | telemetry packed-vector round-trip | `--features fuzzing` |
| `telemetry_host_port` | telemetry bind address `host:port` parse | `--features fuzzing` |
| `telemetry_http` | telemetry HTTP request handler (one raw request in, response out) | `--features fuzzing` |
| `aeron_fragments` | Aeron fragment reassembly into a stream channel (no media driver) | `--features fuzzing` |
| `rust_log_spec` | `RUST_LOG` level parse; bare names and module prefix | `--features fuzzing` |
| `persistent_state` | persistent-state JSON load; must agree with a plain JSON parse | `--features fuzzing` |
| `dot_project_model` | `cargo-steady-state` DOT file read and project model extract (crate `cargo-steady-state/fuzz`) | in-tree source |

The `dot_project_model` target has its own fuzz crate in `cargo-steady-state/fuzz`. `scripts/run-fuzz.sh` runs it, and its crashes land in `cargo-steady-state/fuzz/artifacts/`.

Single target:

```bash
cd core && cargo +nightly fuzz run aeron_channel_uri -- -max_total_time=60
```

## Current score

<!-- CAMPAIGN_CURRENT_START -->
- **When:** 2026-12-03T02:57:00Z
- **git:** `25f8617`  **crate:** 0.4.0
- **seconds / target:** 60  **targets:** 12
- **crashes:** 0  (`0 crashes = pass`)
<!-- CAMPAIGN_CURRENT_END -->

## Campaign log

| Date | git | Seconds / target | Crashes | Notes |
|------|-----|------------------|---------|-------|
<!-- CAMPAIGN_LOG_ROWS -->
| 2026-12-02 | `25f8617` | 60 | 0 | 12 targets; pre-publish 1840 |
| 2026-09-18 | `ac01dde` | 60 | 0 | 6 hang-safe targets; local/pre-publish |
| 2026-09-10 | | 20 | (see run output) | Initial four-target program; local/pre-publish only |

Update this table after each campaign (`scripts/snapshot-fuzz-campaign.sh`). A crash is a defect: fix the production code, then re-run. Do not weaken the harness to hide `CString::new` failures on `Channel::cstring`. Do not call `add_vec` with a shorter vector than the previous (documented panic).
