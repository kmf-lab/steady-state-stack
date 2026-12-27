# Dependencies and platform

**Who should read this:** Release engineers and platform porters.

**See also:** `core/Cargo.toml`, [Migration guide](../migration_guide.md), [Lambda warm graph / no Tokio](14-lambda.md).

---

ss[platform.ringbuf-pin]

`ringbuf` MUST stay aligned with `async-ringbuf` (currently `ringbuf` 0.6.0 + `async-ringbuf` 0.4.0); bumping one without the other is MUST NOT in a single change.

**Tier:** 0

---

ss[platform.executor-features]

The default build MUST drive actor futures with nestable `futures_lite::future::block_on` on the SOLO/TROUP OS thread. The optional `tokio` Cargo feature MUST only install a **current-thread** Tokio runtime inside that same `block_on` (I/O reactor on the pinned thread). It MUST NOT spawn actors onto a Tokio work-stealing pool and MUST NOT require `Send` on actor futures. Default `cargo tree -p steady_state` MUST NOT include `tokio`.

**Tier:** 0

---

ss[platform.coverage-merge]

Release coverage interpretation MUST merge the same feature-set LCOV runs as `pre-publish.sh`, not a single default-feature run alone.

**Tier:** 1

---

ss[platform.aeron-out-of-scope-coverage+2]

Gate B llvm-cov line percent MUST exclude live Aeron/aqueduct integration and `simulate_edge` driver paths. Gate C merges those paths only when `SS_AERON_GATE_C=1`. This waiver is recorded in CHANGELOG policy.

**Tier:** 2

---

## Requirement index

| ID | Summary | Tier |
|----|---------|------|
| `platform.ringbuf-pin` | ringbuf 0.6.0 pin | 0 |
| `platform.executor-features` | Bare-metal block_on; optional tokio reactor | 0 |
| `platform.coverage-merge` | Merged LCOV | 1 |
| `platform.aeron-out-of-scope-coverage` | Coverage exclusions | 2 |
