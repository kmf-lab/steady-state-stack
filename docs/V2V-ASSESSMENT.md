# V2V assessment: steady_state (2026-12-01)

- Rubric: V2V 2.3, rubric `v2v-judge/5`. Source: `rhetor8-acceptance/.cursor/skills/v2v-project-review/SKILL.md` (2026-11-29). Weights and caps also agree with `rhetor8-acceptance/docs/spec/v2v/standard.md`.
- Commit scored: `7903c04` (steady_state 0.4.0, main).
- Scored: 2026-12-01, America/Chicago.
- Mode: deep run. Coverage was measured again at this commit. All other cells use fresh reads of the repo at this commit.
- Judge: Grok Bot (automated). Signers: none. Declarations: none.
- Math: the section 12 `score.sh` of the skill (Bash). No Python ran.

## Result

| Cell | Weight | Score | Band | Evidence |
|------|-------:|------:|------|----------|
| Tracey | 14 | 7.9 | C | 110/121 rules have an owner and a behavior test (ratio 0.909, formula 8.1). Capped at 7.9 by the language gate. |
| Spec | 13 | 5.0 | D/F | R = 121. Rules name 18 of 59 sampled public entry points (Ee/E = 0.31). No red-team record. Cl/R = 99/121. |
| Security | 12 | 6.0 | D/F | `cargo audit` at 2026-12-01: 0 vulnerabilities, 4 unmaintained warnings. No threat model. |
| SubsystemsDesign | 11 | 1.0 | D/F | 109 production files: 9 hard (above 36 KiB), 13 heavy, 13 soft. The formula gives below 0, so the existence floor gives 1.0. |
| Properties | 10 | 8.0 | B | 55 property files. `core/proptest-regressions` has 19 files. The nextest run passes. Not a required check. |
| SystemsDesign | 9 | 5.0 | D/F | 6 ADRs in `docs/arch`. No dates. No failure model. 3 unjustified heavy choices. |
| Coverage | 9 | 8.7 | B | Regions 27,583/31,435 = 87.75% on production files. `cargo llvm-cov nextest --workspace` at 7903c04. |
| Mutants | 8 | 9.4 | A | 316/316 reachable mutants killed (308 caught, 8 timeout, 32 unviable). 4 modules. 348 of 4,773 mutants tested. Run is stale (3fcdfd5). |
| DeliveryPipeline | 7 | 7.0 | C | `rust.yml` at 7903c04 passed on a clean runner (OC). No rollback file. No rehearsal log. |
| Fuzz | 7 | 6.0 | D/F | 4 targets that count. 0 crashes in 20 s per target. Other byte inputs have no target. Not scheduled. |

**Weighted mean:** 628.1 / 100 = 6.3.
**Overall after caps: 5.9. Tier: D/F.** The company bar is B (8.0).

Band per cell uses the tier floors of the skill, section 6: S 9.6, A 9.0, B 8.0, C 7.0, D/F below 7.0.
Note: `standard.md` (`r[v2v.standard.tier]`) states older floors (S 9.0, A 8.0, B 7.0, C 6.0). With those floors the overall is still D/F.

## Report block

```
Tier: D/F (5.9) · Mode: deep
Cells: Tracey 7.9 · Spec 5.0 · Security 6.0 · Subsystems 1.0 · Properties 8.0
       Systems 5.0 · Coverage 8.7 · Mutants 9.4 · Pipeline 7.0 · Fuzz 6.0
Not applicable: none
Caps: overall.dead_cell (overall at most 5.9); overall.low_cell (overall at most 7.9);
      language_gate:Tracey (7.9); language_gate:Spec (7.9); tracey.text_verify (9.4);
      tracey.not_required_check (9.4); security.no_scan (7.9); security.no_isolation_test (6.9);
      subsystems.hard_file (7.9); subsystems.module_comment_partial (7.9);
      systems.unjustified_heavy (overall at most 8.9); mutants.partial_run (9.4);
      mutants.manual_run (9.5); tier.stale_commit (no S)
Dead and unbalanced cells: dead SubsystemsDesign 1.0; unbalanced SubsystemsDesign 1.0
Missing evidence: Security (threat model, secret inventory, red-team report);
      SystemsDesign (failure model, dated decision records); DeliveryPipeline (rollback
      procedure, rehearsal log); Mutants (run at 7903c04, whole-crate run)
Weakest: SubsystemsDesign (a raise lifts the overall by up to 1.4) · Action: work
Spec: Cl/R = 99/121 · Cf = not counted · Qd = not counted
Next action: SubsystemsDesign: split cargo-steady-state/src/main.rs (50,944 bytes) and
      move in-file test modules out of the 9 hard files.
Evidence: commit 7903c04 · scored 2026-12-01 · judge Grok Bot · signers none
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

### 4. SubsystemsDesign (weight 11): 1.0 (dead cell)

- Production set: 109 tracked `.rs` files. Excluded (2026-12-01): `tests/`, `examples/`, `benches/`, `fuzz/` and test-named files (`*_tests.rs`, `*_proptest.rs`, `tests.rs`, `round*_coverage_tests.rs`). Reason: they are test code.
- Size = the smaller of the bytes and 80 bytes per line.
- Hard (above 36,864): `cargo-steady-state/src/main.rs` 50,944; `channel_stats.rs` 46,596; `telemetry/metrics_server.rs` 46,168; `telemetry/setup.rs` 44,237; `steady_actor_spotlight/mod.rs` 41,763; `steady_rx.rs` 41,228; `core_tx_stream.rs` 40,920; `cargo-steady-state/src/extract_details.rs` 37,463; `steady_actor.rs` 37,208.
- Heavy (28,673 to 36,864): 13 files. Soft (20,481 to 28,672): 13 files.
- Formula: 10.0 − 0.3 × 13 − 0.5 × 13 = −0.4. The existence floor sets 1.0.
- Note: ADR 000 counts lines (soft 1,200, hard 1,800), and `scripts/check-file-size.sh` passes. V2V counts bytes. Many large files hold an in-file `#[cfg(test)]` module, which also counts.
- Cap `subsystems.module_comment_partial`: 63 of 109 files have no `//!` comment that says why the file exists. Many files start with a `ss[related ...]` tag only.

### 5. Properties (weight 10): 8.0

- 55 files hold `proptest!` or `ss_proptest!`.
- `core/proptest-regressions/` holds 19 files (Y = 1).
- The sampled core types (`Rate`, `Filled`, `MCPU`, `Work`, `Percentile`, `SteadyState`, `Troupe`, `SteadyRunner`, `GraphBuilder` and others, 28 types) all appear in property files.
- Codec pairs by the section 9.5 grep: K = 0 (`parse_*` functions have no `print_*` half). Kp/K = 1.0 by rule 5. Note: the FAST `read_long_*` / `write_long_*` pair has a fuzz round trip, but the grep does not count it.
- The recorded run passes: `cargo llvm-cov nextest --workspace` at 7903c04, 1,182 passed, 0 failed.
- The 9.0 row fails: Z = 0. `rust.yml` runs the tests on push and pull request, but `main` has no branch protection, so the check does not block a merge.

### 6. SystemsDesign (weight 9): 5.0

- `docs/arch/` has ADR 000 to ADR 005. They can be read, and the code has what they name (Ds = 1).
- No ADR has a date. Only ADR 004 and ADR 005 list rejected choices.
- Hard-to-undo choices with no record: the Aeron transport, the FAST packed wire format, and the public actor API shape. Dr/D is below 1.0.
- Heavy choices with no `Measured need:` line: `other_language:py` (3 tracked `.py` files in `scripts/`), `many_dependencies` (`core/Cargo.toml` has 52 direct dependencies), `no_local_run` (README has no `cargo run` line). Cap `systems.unjustified_heavy` (overall at most 8.9).
- No failure model, no rollback section, no dated plan.

### 7. Coverage (weight 9): 8.7

- Command: `cargo llvm-cov nextest --workspace --no-fail-fast --profile ci-unit --summary-only`, default features, at 7903c04, 2026-12-01. Wall time 3 min 30 s. 1,182 passed, 10 skipped by the profile filter (live Aeron suite).
- Production files only (same exclusions as SubsystemsDesign): regions 27,583 / 31,435 = 0.8775. Lines 17,302 / 19,547 = 0.8851.
- The workspace TOTAL with test files is 90.89% regions. It is not used.
- Score: 2.0 + 7.6 × 0.8775 = 8.7.
- Lowest large files: `steady_actor_spotlight/mod.rs` 73.7%, `steady_actor_spotlight/wait.rs` 78.2%, `steady_actor.rs` 82.5%, `telemetry/setup.rs` 84.1%.
- Not a required check, so 10.0 is not possible.

### 8. Mutants (weight 8): 9.4 (stale)

- Record: `mutants.out/` and `docs/mutants/latest/` at 3fcdfd5 (2026-09-17). The run at 7903c04 tested 0 new mutants, because it skipped the 340 mutants that were caught before.
- Modules: `core_tx_stream.rs`, `core_rx_stream.rs`, `graph/liveliness.rs`, `dot_unify.rs`.
- 348 mutants: 308 caught, 8 timeout, 0 missed, 32 unviable. Timeout counts as killed (`core/mutants.toml`). Ratio = 316 / 316 = 1.0, formula 9.6.
- `cargo mutants --list --workspace` lists 4,773 mutants. Thus 348 of 4,773 were tested. Cap `mutants.partial_run` sets 9.4.
- Other caps: `mutants.manual_run` (9.5), `tier.stale_commit` (no S).

### 9. DeliveryPipeline (weight 7): 7.0

- PF: `.github/workflows/rust.yml`, `aeron-integration.yml`, `manual.yml`.
- OC: run 46581519433 at 7903c04 on `ubuntu-latest` did `cargo clean`, build, and two nextest passes (1,209 and 1,214 tests). It passed.
- RF: no Markdown file has a rollback procedure with numbered steps. RH: no rehearsal log. The 8.0 row fails.
- `pre-publish.sh` is the full local release gate. It passed on 7903c04 on 2026-11-30. It is not a pipeline file.

### 10. Fuzz (weight 7): 6.0

- Targets in `core/fuzz/fuzz_targets/`: `aeron_channel_uri`, `cgroup_quota`, `fast_protocol_packed`, `pack_even_split`. Each target reaches a parser or a decision branch (It = 4).
- Last run: the pre-publish run on 7903c04, 20 s per target, "cargo-fuzz campaign complete (0 crashes)".
- Corpus: 28, 417, 44 and 181 files (Ck = 1).
- Byte inputs with no target: the telemetry HTTP request path in `telemetry/metrics_server.rs`, `parse_host_port`, `parse_rust_log_spec`, persisted state bytes, Aeron stream fragments and defragmentation, and the DOT model that `cargo-steady-state` reads. It/I is below 1.0, so the 7.0 row fails.
- State machines with no action-sequence target: graph liveliness and shutdown voting.
- Qr = 0: no workflow runs fuzz.

## Lowest cells and the work that raises them

| Cell | Score | Loss = (10 − score) × weight | Work |
|------|------:|-----:|------|
| SubsystemsDesign | 1.0 | 99 | Split the 9 hard files below 36 KiB. Move in-file test modules to `*_tests.rs` files. Add a `//!` "why" comment to each file. With 0 hard and 0 heavy files, and the 13 soft files left, the cell is 6.1. |
| Spec | 5.0 | 65 | Human cell. Add rules for each public entry point (Ee/E = 1.0) to reach 7.0. Then add a dated red-team record, fix the 22 lint failures, and add a glossary. |
| SystemsDesign | 5.0 | 45 | Human cell. Date each ADR. Add ADRs for Aeron, the FAST wire format and the API shape, with rejected choices. Write a failure model. Justify or remove the 3 heavy choices. |

Security (6.0, loss 48) has a larger loss than SystemsDesign. It needs a dated threat model with boundaries and controls to reach 7.0.

The dead cell caps the overall at 5.9. If SubsystemsDesign goes to 10.0 with its caps removed, the overall goes up by up to 1.4.

## ETA

`standard.md` has an ETA addendum for release-train status posts. It is not one of the ten cells. Nathan does the steady_state release by hand, so no ETA applies.

## Commands (repeat this score)

```bash
cd ~/git/steady-state-stack
tracey query validate && tracey query status
cargo llvm-cov nextest --workspace --no-fail-fast --profile ci-unit --summary-only
cargo audit
cargo outdated -R --workspace
cargo mutants --list --workspace | wc -l
bash score.sh Tracey=7.9 Spec=5.0 Security=6.0 SubsystemsDesign=1.0 Properties=8.0 \
  SystemsDesign=5.0 Coverage=8.7 Mutants=9.4 DeliveryPipeline=7.0 Fuzz=6.0 \
  language_gate:Tracey language_gate:Spec tracey.text_verify tracey.not_required_check \
  security.no_scan security.no_isolation_test subsystems.hard_file \
  subsystems.module_comment_partial systems.unjustified_heavy mutants.partial_run \
  mutants.manual_run tier.stale_commit
```
