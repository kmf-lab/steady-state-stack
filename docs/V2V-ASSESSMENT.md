# V2V assessment: steady_state (2026-12-01, pre-release)

- Rubric: V2V 2.3, rubric `v2v-judge/5`. Source: `rhetor8-acceptance/.cursor/skills/v2v-project-review/SKILL.md` (2026-11-29). Math: the section 12 `score.sh` (Bash). No Python ran.
- Commit scored: `7ecd88a` (steady_state 0.4.0, main). Earlier scores today: `7903c04` (5.9 D/F), `a74f067` (7.2 C).
- Scored: 2026-12-01, 14:01 America/Chicago.
- Mode: deep run. Fresh evidence at this commit: `sizes.sh`, `tracey query validate` and `status`, today's full `./pre-publish.sh` (nothing skipped), merged llvm-cov, mutants `missed.txt`, fuzz campaign, a fresh `cargo audit` fetch, ADR status, no-Python check, lesson validation, and GitHub Actions run 46729094678.
- Judge: Grok Bot (automated). Signers: none. Declarations: none.

## Result

| Cell | Weight | a74f067 | Score | Band | Evidence (one line) |
|------|-------:|------:|------:|------|---------------------|
| Tracey | 14 | 7.9 | 7.9 | C | 110/121 rules have an owner and a behavior test (ratio 0.909, formula 8.1). `tracey query validate`: 0 errors. Capped by `language_gate`. |
| Spec | 13 | 5.0 | 5.0 | D/F | R = 121. Rules still name 18 of 59 sampled public entry points (Ee/E = 0.31). No red-team record. The 6.0 row fails. |
| Security | 12 | 6.0 | 6.0 | D/F | Fresh `cargo audit` (0.22.2, DB fetched, 1,594 advisories, 323 crates): 0 vulnerabilities, 4 unmaintained warnings. No threat model. |
| SubsystemsDesign | 11 | 7.9 | 7.9 | C | 146 production files: 0 hard, 0 heavy, 6 soft. Formula 10.0 − 0.3 × 6 = 8.2. Capped at 7.9: 63 files have no `//!` why comment. |
| Properties | 10 | 8.0 | 8.0 | B | Pre-publish nextest at this tree: 1,209 passed, 0 failed, 10 skipped. 19 files in `core/proptest-regressions`. `main` has no branch protection, so the 9.0 row fails. |
| SystemsDesign | 9 | 7.0 prov. | **7.0 provisional** | C | ADR 000–005 Accepted. ADR 006 and the failure model still Proposed (see note). `other_language:py` is resolved. `many_dependencies` (52 direct) is still open. |
| Coverage | 9 | 8.6 | **8.7** | B | Pre-publish merged llvm-cov has no region records, so the cell uses lines on SRC: 15,080 / 16,984 = 88.8%. Formula 2.0 + 7.6 × 0.8879 = 8.7. Headline merged lines including tests: 91.5% (25,205 / 27,555); functions 76.9%. |
| Mutants | 8 | 9.4 | 9.4 | A | Pre-publish `dot_unify.rs` iterate: caught 308, missed 0, timeout 8, unviable 32; `missed.txt` empty. Caps `mutants.partial_run` (9.4) and `mutants.manual_run` (9.5). |
| DeliveryPipeline | 7 | 7.0 | 7.0 | C | GitHub run 46729094678 at `7ecd88a` passed (clean, build, two nextest passes). No rollback procedure with numbered steps, so the 8.0 row fails. |
| Fuzz | 7 | 6.0 | 6.0 | D/F | Pre-publish: 4 targets (`aeron_channel_uri`, `fast_protocol_packed`, `cgroup_quota`, `pack_even_split`), 0 crashes. Other byte inputs still have no target. No scheduled fuzz workflow. |

**Weighted mean:** 722.0 / 100 = 7.220 (at a74f067: 721.1 / 100 = 7.211).
**Overall after caps: 7.2. Tier: C.** The company bar is B (8.0).

**Note on SystemsDesign.** The skill says SystemsDesign is a human cell. ADR 006 and `docs/arch/failure-model.md` are still Status: Proposed. If Nathan accepts them, SystemsDesign is 7.0 and the overall is **7.2 (C)**. If he does not, SystemsDesign stays at 5.0 and the overall is **7.0 (C)**. The overall is C in both cases. The 8.0 row still fails: `many_dependencies` has no measured-need justification.

**Change vs a74f067.** Nine cells keep the same score. Coverage moves 8.6 → 8.7 because today's recorded run is the pre-publish merged llvm-cov, which has line records only (no regions). The overall stays 7.2 C. Caps that bind the overall are unchanged (`overall.low_cell` at 7.9, from Spec, Security, and Fuzz).

## Report block

```
Tier: C (7.2) · Mode: deep
Cells: Tracey 7.9 · Spec 5.0 · Security 6.0 · Subsystems 7.9 · Properties 8.0
       Systems 7.0 (provisional; 5.0 if ADR 006 and the failure model are not accepted)
       Coverage 8.7 · Mutants 9.4 · Pipeline 7.0 · Fuzz 6.0
Not applicable: none
Caps: overall.low_cell (overall at most 7.9); language_gate:Tracey (7.9);
      language_gate:Spec (7.9); tracey.text_verify (9.4); tracey.not_required_check (9.4);
      security.no_scan (7.9); security.no_isolation_test (6.9);
      subsystems.module_comment_partial (7.9); systems.unjustified_heavy (overall at most 8.9);
      mutants.partial_run (9.4); mutants.manual_run (9.5)
Removed caps: none vs a74f067 (`tier.stale_commit` is not applied: run evidence is at 7ecd88a)
Dead and unbalanced cells: none
Missing evidence: Security (threat model, secret inventory, red-team report);
      DeliveryPipeline (rollback procedure, rehearsal log); Mutants (whole-crate run);
      SystemsDesign (owner acceptance of ADR 006 and the failure model; 1 heavy choice)
Weakest: Spec (a raise lifts the overall by up to 0.7) · Action: ask human
Spec: Cl/R and Cf unchanged from a74f067 (language_gate still binds; sample: graph.shutdown.veto, 27 words)
Next action: ask Nathan to accept or correct ADR 006 and the failure model, or to add rules for public entry points (Ee/E) so Spec can reach 7.0
Evidence: commit 7ecd88a · scored 2026-12-01 14:01 America/Chicago · judge Grok Bot · signers none
```

## Cell detail

### 1. Tracey (weight 14): 7.9

- `tracey query validate` at 7ecd88a: 0 errors on 3 spec/impl pairs.
- `tracey query status`: one spec (`steady-state`, 121 rules). rust-core implements 115 and verifies 105. rust-core-tests verifies 12. rust-cli implements 5 and verifies 5.
- Uncovered (no owner): 6 rules (`platform.aeron-out-of-scope-coverage` and five `tooling.cargo-*` rules, the latter owned only in rust-cli). Union of owners is 120 / 121.
- 6 process rules still have only text-check verify tests in `core/tests/tracey_process_contract.rs`: `verify.process.nextest`, `verify.process.llvm-cov`, `verify.process.tracey-gate`, `verify.process.file-size`, `verify.process.fuzz`, `platform.coverage-merge`.
- Ratio = 110 / 121 = 0.909. Formula: 8.0 + 16.0 × (0.909 − 0.9) = 8.1.
- Cap `language_gate`: the STE lint still fails (sample: `graph.shutdown.veto` is one sentence of 27 words). Tracey is at most 7.9.
- Cap `tracey.not_required_check`: GitHub run 46729094678 ran the Tracey steps, then printed "tracey CLI not installed; skipping validate" (and the same skip for the unmapped and untested gates). `main` has no branch protection (GitHub API: 404).
- Cap `tracey.text_verify` still applies. No kept delete-owner log, so 10.0 is not possible.

### 2. Spec (weight 13): 5.0

- R = 121 rule ids in `docs/spec/` (the `domain.requirement-id` example in `00-conventions.md` is not counted).
- T/R and O/R are unchanged (110/121 and 120/121).
- Ee/E is still below 0.5 on the same public-entry sample (`SteadyRunner`, `SendOutcome`, `AqueductBuilder`, `steady_select_two`, `Rx`, `Tx`, `ActorBuilder` have no rule). The 6.0 and 7.0 rows fail.
- P = 0: no red-team record.
- Language gate still binds. First row with all checks yes is 5.0 (R ≥ 1).

### 3. Security (weight 12): 6.0

- Fresh `cargo +stable audit` on 2026-12-01 (cargo-audit 0.22.2, advisory DB fetched, 1,594 advisories, 323 crates): exit 0, 0 vulnerabilities.
- 4 allowed warnings, all "unmaintained": `basic-toml` (RUSTSEC-2026-0374, via askama_derive, build time only), `chrono` (RUSTSEC-2026-0543), `humantime` (RUSTSEC-2026-0542), `memmap` (RUSTSEC-2020-0077). aeron 0.2.0 pulls in the last 3.
- No threat model, no secret inventory, no red-team report, no input and output scan.
- An audit output exists, so the 6.0 row applies. The 7.0 row needs a threat model at the commit.
- Caps that do not bind: `security.no_scan` (7.9), `security.no_isolation_test` (6.9).

### 4. SubsystemsDesign (weight 11): 7.9

- Production set from `sizes.sh` at 7ecd88a: 146 files (same exclusions as a74f067).
- Hard: 0. Heavy: 0. Soft: `graph_testing.rs` 25,290; `distributed/aeron_channel_structs.rs` 25,000; `cargo-steady-state/src/extract_details.rs` 24,511; `monitor_telemetry.rs` 23,254; `steady_actor_trait.rs` 22,075; `lib.rs` 21,377.
- Formula: 10.0 − 0.3 × 6 = 8.2.
- Cap `subsystems.module_comment_partial`: 63 of 146 files have no `//!` comment that says why the file exists. The cell is 7.9.

### 5. Properties (weight 10): 8.0

- Pre-publish nextest at this tree: 1,209 passed, 0 failed, 10 skipped (`ci-unit` profile). GitHub run 46729094678 also ran Gate A (1,209) and the Tokio pass (1,214).
- `core/proptest-regressions` has 19 files (Y = 1).
- The 9.0 row fails: `main` has no branch protection, so the test check does not block a merge (Z = 0).

### 6. SystemsDesign (weight 9): 7.0 provisional (5.0 if Proposed records are not accepted)

- Ds = 1: ADR 000 to ADR 006 and `docs/arch/failure-model.md` can be read. Each names code that exists.
- ADR 000 to 005: Date and Status: Accepted.
- Dr/D = 5/5 and Fm = 1 only if the Proposed records count: ADR 006 (Proposed) records language, executor, transport, wire format and public interface shape, each with a rejected choice and a reason. `docs/arch/failure-model.md` (Proposed) lists OS threads, the Aeron media driver, the telemetry TCP port, the history file system and the Lambda Runtime API.
- H = 1, Hj = 0. `no_local_run` is fixed. `other_language:py` is fixed: `scripts/check-no-python.sh` passed at 7ecd88a; no tracked `.py` files remain. The open heavy choice is `many_dependencies` (52 direct in `core/Cargo.toml`, 5 optional). The 8.0 row fails. Cap `systems.unjustified_heavy` stays.

### 7. Coverage (weight 9): 8.7 (was 8.6)

- Recorded run: pre-publish `scripts/run-llvm-cov-release.sh` at this tree (passes A, B and D; Gate C skipped by design). `lcov --summary merged.lcov`: 91.5% lines (25,205 of 27,555), 76.9% functions (17,263 of 22,460), 182 source files. The file has DA/LF/LH line records only (no BRDA or region records). The rubric prefers region coverage when the runner gives it, else line coverage.
- Ratio on SRC (production `.rs`, test-named files excluded): 15,080 / 16,984 = 0.8879 (88.8%). Score 2.0 + 7.6 × 0.8879 = 8.748, rounded half up to 8.7.
- The headline 91.5% includes 60 test files and must not be used as the cell ratio. 20 thin production files (re-exports, `build.rs`, the four `cargo-steady-state` sources) have no DA records in this core-lib run; they are not treated as uncovered lines.
- Why this is 0.1 above a74f067: that score used region coverage (23,962 / 27,599 = 86.82%) from `cargo llvm-cov nextest --workspace`. This score uses line coverage from the pre-publish merged lcov, as specified for this pre-release table.

### 8. Mutants (weight 8): 9.4

- Pre-publish ran `scripts/run-mutants-iterate.sh` on `dot_unify.rs` at this tree: caught 308, missed 0, timeout 8, unviable 32. `mutants.out/missed.txt` is empty. Timeouts count as killed. The iterate step then found 0 new mutants under the active filters (1,700 previously caught or unviable excluded).
- The run is still one file, not a required check. Caps: `mutants.partial_run` (9.4), `mutants.manual_run` (9.5).

### 9. DeliveryPipeline (weight 7): 7.0

- PF: `.github/workflows/rust.yml`, `aeron-integration.yml`, `manual.yml`.
- OC: run 46729094678 at `7ecd88a` (13:41–13:45 America/Chicago) on `ubuntu-latest` did a clean checkout, build, Gate A nextest, the Tokio nextest pass, and the file-size gate. Conclusion: success. https://github.com/kmf-lab/steady-state-stack/actions/runs/46729094678
- Local `./pre-publish.sh` also passed at this tree (13:17:34–13:40:10 America/Chicago): tests, fuzz, mutants, docs, audit, llvm-cov. It is the release gate, not a pipeline file.
- Lessons against local 0.4.0 (minimum, standard, performant, robust) ran clean; the official distributed runner moved messages over Aeron IPC. Those runs are not pipeline files.
- RF and RH are still missing. The 8.0 row fails.

### 10. Fuzz (weight 7): 6.0

- Pre-publish campaign complete (0 crashes) on the 4 targets. Each target has a corpus. Time budget was 20 s per target.
- Other byte inputs (telemetry HTTP, Aeron fragments) and the liveliness state machine still have no target (`It / I` is not 1.0). No scheduled fuzz workflow (`Qr = 0`). The 7.0 and 8.0 rows fail.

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
bash /path/to/sizes.sh
lcov --summary merged.lcov
cargo +stable audit
bash score.sh Tracey=7.9 Spec=5.0 Security=6.0 SubsystemsDesign=7.9 Properties=8.0 \
  SystemsDesign=7.0 Coverage=8.7 Mutants=9.4 DeliveryPipeline=7.0 Fuzz=6.0 \
  language_gate:Tracey language_gate:Spec tracey.text_verify tracey.not_required_check \
  security.no_scan security.no_isolation_test subsystems.module_comment_partial \
  systems.unjustified_heavy mutants.partial_run mutants.manual_run
```
