# V2V assessment: steady_state (2026-12-01, rescore)

- Rubric: V2V 2.3, rubric `v2v-judge/5`. Source: `rhetor8-acceptance/.cursor/skills/v2v-project-review/SKILL.md` (2026-11-29).
- Commit scored: `a74f067` (steady_state 0.4.0, main). The first score of this day was at `7903c04` (5.9 D/F).
- Scored: 2026-12-01, America/Chicago.
- Mode: deep run. At `a74f067`: full `./pre-publish.sh` with no step skipped, a fresh `cargo llvm-cov nextest`, fresh `tracey query`, fresh file sizes.
- Judge: Grok Bot (automated). Signers: none. Declarations: none.
- Math: the section 12 `score.sh` of the skill (Bash). No Python ran.

## Result

| Cell | Weight | Before (7903c04) | Score | Band | Evidence |
|------|-------:|------:|------:|------|----------|
| Tracey | 14 | 7.9 | 7.9 | C | 110/121 rules have an owner and a behavior test. `tracey query validate`: 0 errors. Same counts as before. Capped by the language gate. |
| Spec | 13 | 5.0 | 5.0 | D/F | No change. |
| Security | 12 | 6.0 | 6.0 | D/F | Fresh `cargo audit` in pre-publish: 0 vulnerabilities, 4 unmaintained warnings. No threat model. |
| SubsystemsDesign | 11 | 1.0 | **7.9** | C | 146 production files: 0 hard, 0 heavy, 6 soft. Formula 10.0 − 0.3 × 6 = 8.2. Capped at 7.9 by `module_comment_partial` (63 files have no `//!` why comment). |
| Properties | 10 | 8.0 | 8.0 | B | No change. Pre-publish nextest: 1,209 passed, 0 failed. |
| SystemsDesign | 9 | 5.0 | **7.0 provisional** | C | ADRs dated. Failure model added. ADR 006 records 5 hard-to-undo choices with rejected choices. Both new records have status Proposed (see note). |
| Coverage | 9 | 8.7 | 8.6 | B | Regions 23,962 / 27,599 = 86.82% on production files. The test modules moved out of production files, so they no longer count. |
| Mutants | 8 | 9.4 | 9.4 | A | Pre-publish `dot_unify.rs` iterate at a74f067: 308 caught, 0 missed, 8 timeout, 32 unviable. Record of other modules is still from 3fcdfd5. |
| DeliveryPipeline | 7 | 7.0 | 7.0 | C | No change. |
| Fuzz | 7 | 6.0 | 6.0 | D/F | Pre-publish fuzz at a74f067: 4 targets, 0 crashes. No change to targets. |

**Weighted mean:** 721.1 / 100 = 7.2.
**Overall after caps: 7.2. Tier: C.** The company bar is B (8.0).

**Note on SystemsDesign.** The skill says SystemsDesign is a human cell: an agent must not write a human artifact without a human answer. Nathan asked for "the minimum to boost systems design" (2026-12-01). The agent wrote `docs/arch/failure-model.md` and `docs/arch/006-hard-to-undo-choices.md` from the code and the older ADRs, with status Proposed. If Nathan does not accept them, SystemsDesign stays at 5.0 and the overall is 7.0 (C). The overall is C in both cases.

## Report block

```
Tier: C (7.2) · Mode: deep
Cells: Tracey 7.9 · Spec 5.0 · Security 6.0 · Subsystems 7.9 · Properties 8.0
       Systems 7.0 (provisional) · Coverage 8.6 · Mutants 9.4 · Pipeline 7.0 · Fuzz 6.0
Not applicable: none
Caps: overall.low_cell (overall at most 7.9); language_gate:Tracey (7.9);
      language_gate:Spec (7.9); tracey.text_verify (9.4); tracey.not_required_check (9.4);
      security.no_scan (7.9); security.no_isolation_test (6.9);
      subsystems.module_comment_partial (7.9); systems.unjustified_heavy (overall at most 8.9);
      mutants.partial_run (9.4); mutants.manual_run (9.5); tier.stale_commit (no S)
Removed caps: overall.dead_cell; subsystems.hard_file
Dead and unbalanced cells: none
Missing evidence: Security (threat model, secret inventory, red-team report);
      DeliveryPipeline (rollback procedure, rehearsal log); Mutants (whole-crate run);
      SystemsDesign (owner acceptance of ADR 006 and the failure model; 1 heavy choice)
Weakest: Spec (a raise lifts the overall by up to 0.7) · Action: ask human
Evidence: commit a74f067 · scored 2026-12-01 · judge Grok Bot · signers none
```

## Cell detail

### 1. Tracey (weight 14): 7.9

- `tracey query validate`: 0 errors on 3 spec/impl pairs.
- `tracey query status`: one spec (`steady-state`, 121 rules) has 3 impls. rust-core implements 115 and verifies 105. rust-core-tests verifies 12. rust-cli implements 5 and verifies 5.
- Union over the 3 impls: 120 rules have an `impl` tag. 116 rules have both tags.
- 6 rules have only text-check verify tests in `core/tests/tracey_process_contract.rs`. These tests check that a file exists or contains a string. They are not behavior tests. The rules are `verify.process.nextest`, `verify.process.llvm-cov`, `verify.process.tracey-gate`, `verify.process.file-size`, `verify.process.fuzz` and `platform.coverage-merge`.
- Ratio = 110 / 121 = 0.909. Formula: 8.0 + 16.0 × (0.909 − 0.9) = 8.1.
- Rules with no owner or no proof: `bundle.index-wait-repeat-bypass`, `bundle.wait-for-index-macro`, `channel.eager-build-test`, `philosophy.lock-first-contract`, `platform.aeron-out-of-scope-coverage`.
- Cap `language_gate`: the STE lint fails on 22 of 121 rule texts (see Spec). Tracey is at most 7.9.
- Cap `tracey.not_required_check`: `scripts/tracey-ci-validate.sh`, `tracey-unmapped-gate.sh` and `tracey-untested-gate.sh` exit 0 when the tracey CLI is not installed. The GitHub run at 7903c04 (run 46581519433) printed "tracey CLI not installed; skipping validate". Also, `main` has no branch protection (GitHub API: 404).
- No kept delete-owner log. Thus 10.0 is not possible.

### 2. Spec (weight 13): 5.0

- R = 121 rule ids in `docs/spec/` (15 files). The `domain.requirement-id` example in `00-conventions.md` is not counted.
- T/R = 110/121 = 0.91. O/R = 120/121 = 0.99.
- Ee/E: from 59 public symbols that `core/src/lib.rs` exports, rule text names 18 (0.31). Examples with no rule: `SteadyRunner`, `SendOutcome`, `AqueductBuilder`, `steady_select_two`, `Rx`, `Tx`, `ActorBuilder`. This is below 0.5, so the 6.0 row fails.
- P = 0: no red-team record in the repo.
- Cl/R = 99/121 = 0.82. The section 9.2 lint reads the paragraph after each `ss[...]` id. 6 rules have a sentence above 25 words. 16 rules use a vague word ("MAY", "should", "e.g."). Example: `graph.shutdown.veto` (one sentence of 27 words).
- No glossary file.
- Result: the first row with all checks yes is 5.0 (R ≥ 1).

### 3. Security (weight 12): 6.0

- Fresh `cargo audit` (cargo-audit 0.22.2, 2026-12-01, advisory DB fetched, 1,593 advisories, 323 crates): exit 0, 0 vulnerabilities.
- 4 allowed warnings, all "unmaintained": `basic-toml` (RUSTSEC-2026-0374, via askama_derive, build time only), `chrono` (RUSTSEC-2026-0543), `humantime` (RUSTSEC-2026-0542), `memmap` (RUSTSEC-2020-0077). aeron 0.2.0 pulls in the last 3.
- No threat model, no secret inventory, no red-team report, no input and output scan.
- An audit output exists, so the 6.0 row applies. The 7.0 row needs a threat model at the commit.
- Caps that do not bind: `security.no_scan` (7.9), `security.no_isolation_test` (6.9).

### 4. SubsystemsDesign (weight 11): 7.9 (was 1.0)

- Production set: 146 tracked `.rs` files, same exclusions as before (`tests/`, `examples/`, `benches/`, `fuzz/`, `*_tests.rs`, `*_proptest.rs`, `tests.rs`, `round*_coverage*`).
- Size = the smaller of the bytes and 80 bytes per line.
- Hard: 0. Heavy: 0. Soft (20,481 to 28,672): `graph_testing.rs` 25,290; `distributed/aeron_channel_structs.rs` 25,000; `cargo-steady-state/src/extract_details.rs` 24,511; `monitor_telemetry.rs` 23,254; `steady_actor_trait.rs` 22,075 (trait docs only); `lib.rs` 21,377.
- Formula: 10.0 − 0.3 × 6 = 8.2.
- Cap `subsystems.module_comment_partial`: 63 of 146 files have no `//!` comment that says why the file exists. The cell is 7.9.
- How: inline `#[cfg(test)]` modules moved to `*_tests.rs` siblings (ADR 000 rule 2). Large impl blocks moved to `#[path]` sibling files (ADR 000 rule 1) with a `//!` why comment and `use super::*`. Re-exports keep the public API the same. No new directory. Tracey anchors moved with their code.

### 5. Properties (weight 10): 8.0

- No change in the property files. The pre-publish nextest run at a74f067 passed (1,209 passed, 0 failed, 10 skipped).
- The 9.0 row fails: `main` has no branch protection, so the test check does not block a merge.

### 6. SystemsDesign (weight 9): 7.0 provisional (was 5.0)

- Ds = 1: ADR 000 to ADR 006 and `docs/arch/failure-model.md` can be read. Each names code that exists.
- ADR 000 to 005 now have a Date (first commit in git history) and Status: Accepted.
- Dr/D = 5/5 (provisional): ADR 006 records language (Rust), executor (no Tokio), transport (Aeron), wire format (FAST integers in raw byte streams) and public interface shape (builder plus `SteadyActor`). Each has a rejected choice and a reason. Status: Proposed.
- Fm = 1 (provisional): `docs/arch/failure-model.md` lists OS threads, the Aeron media driver, the telemetry TCP port, the history file system and the Lambda Runtime API. For each: how it fails, how you see it, what the system does next. It also covers actor panic, backpressure and shutdown veto.
- H = 1, Hj = 0. `no_local_run` is fixed (README has a `cargo run` line). `other_language:py` is fixed: on 2026-12-01 all Python was removed from the repo (see ADR 006). The one open heavy choice is `many_dependencies` (52 direct, 5 optional). It needs an owner decision. The 8.0 row fails. Cap `systems.unjustified_heavy` (overall at most 8.9) stays.

### 7. Coverage (weight 9): 8.6 (was 8.7)

- Command: `cargo llvm-cov nextest --workspace --no-fail-fast --profile ci-unit --summary-only` at a74f067. 1,182 passed, 0 failed, 10 skipped by the profile.
- Production files: regions 23,962 / 27,599 = 0.8682. Lines 16,111 / 18,261 = 0.8823. Score 2.0 + 7.6 × 0.8682 = 8.6.
- Why it went down: at 7903c04, about 3,800 regions of in-file test modules counted as production code. They are now in `*_tests.rs` files and do not count. No production test was removed.
- Lowest large files: `distributed/aeron_publish.rs` 42.4%, `distributed/aeron_subscribe.rs` 49.0% (live Aeron suite is excluded), `steady_actor_spotlight/spotlight_channel_ops.rs` 60.5%.
- Pre-publish llvm-cov passes A, B and D (read by hand): 1,089, 1,089 and 1,095 passed, 0 failed each. Merged lines 91.5%.

### 8. Mutants (weight 8): 9.4

- Pre-publish ran `scripts/run-mutants-iterate.sh` on `dot_unify.rs` at a74f067: caught 308, missed 0, timeout 8, unviable 32 (iterate skips mutants caught before).
- The record for `core_tx_stream.rs` and other modules is still from 3fcdfd5. The splits moved some of that code to new files, so the record is older than the code shape.
- Caps: `mutants.partial_run` (9.4), `mutants.manual_run` (9.5).

### 9. DeliveryPipeline (weight 7): 7.0

- PF: `.github/workflows/rust.yml`, `aeron-integration.yml`, `manual.yml`.
- OC: run 46581519433 at 7903c04 on `ubuntu-latest` did `cargo clean`, build, and two nextest passes (1,209 and 1,214 tests). It passed.
- RF: no Markdown file has a rollback procedure with numbered steps. RH: no rehearsal log. The 8.0 row fails.
- `pre-publish.sh` is the full local release gate. It passed on 7903c04 on 2026-11-30. It is not a pipeline file.

### 10. Fuzz (weight 7): 6.0

- Pre-publish at a74f067: "cargo-fuzz campaign complete (0 crashes)" on the 4 targets.
- Other byte inputs and the liveliness state machine still have no target. No scheduled fuzz workflow.

## Lowest cells and the work that raises them

| Cell | Score | Loss = (10 − score) × weight | Work |
|------|------:|-----:|------|
| Spec | 5.0 | 65 | Human cell. Add rules for each public entry point (Ee/E = 1.0) to reach 7.0. |
| Security | 6.0 | 48 | Human cell. A dated threat model with boundaries and controls gives 7.0. |
| Fuzz | 6.0 | 28 | Add targets for the telemetry HTTP path, `parse_host_port` and Aeron fragments. |

Each cell below 7.0 caps the overall at 7.9. The overall cannot reach B (8.0) until Spec, Security and Fuzz are 7.0 or more.

## Commands (repeat this score)

```bash
cd ~/git/steady-state-stack
./pre-publish.sh
tracey query validate && tracey query status
cargo llvm-cov nextest --workspace --no-fail-fast --profile ci-unit --summary-only
bash score.sh Tracey=7.9 Spec=5.0 Security=6.0 SubsystemsDesign=7.9 Properties=8.0 \
  SystemsDesign=7.0 Coverage=8.6 Mutants=9.4 DeliveryPipeline=7.0 Fuzz=6.0 \
  language_gate:Tracey language_gate:Spec tracey.text_verify tracey.not_required_check \
  security.no_scan security.no_isolation_test subsystems.module_comment_partial \
  systems.unjustified_heavy mutants.partial_run mutants.manual_run tier.stale_commit
```
