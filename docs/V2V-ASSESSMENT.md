# V2V assessment: steady_state (2026-12-02, pre-release)

- Rubric: V2V 2.3, rubric `v2v-judge/5` (`rhetor8-acceptance/.cursor/skills/v2v-project-review/SKILL.md`). Math: the section 12 `score.sh` (Bash). No Python ran.
- Commit scored: `e273a4a` (steady_state 0.4.0, main). Previous score: `7ecd88a` (7.2 C).
- Scored: 2026-12-02, about 15:50 America/Chicago.
- Evidence: the full `./pre-publish.sh` at this tree (exit 0, 1158 run, log `prepublish-kmf-main-1158.log`). No new pre-publish ran for this score.
- Judge: Grok Bot (automated). Signers: none. Declarations: none.

## Result

| Cell | Weight | 7ecd88a | e273a4a | Band | Evidence (one line) |
|------|-------:|--------:|--------:|------|---------------------|
| Tracey | 14 | 7.9 | 7.9 | C | 138 rules; every rule has an owner and a verify tag in one impl (138/138). `tracey query validate`: 0 errors. Formula 9.4 on 136/138 behavior tests; capped at 7.9 by `language_gate`. |
| Spec | 13 | 5.0 | **6.0** | D/F | R = 138, O/R = 1.0, T/R = 1.0 (machine), P = 2, Cl/R = 136/138. Ee/E = 151/152 at the crate root, so the 7.0 row fails. The 6.0 row passes. |
| Security | 12 | 6.0 | 6.0 | D/F | `cargo audit`: 323 crates, 0 vulnerabilities, 4 allowed unmaintained. No threat model. |
| SubsystemsDesign | 11 | 7.9 | 7.9 | C | 148 files: 0 hard, 0 heavy, 6 soft; formula 8.2. 62 files have no `//!` why comment, so capped at 7.9. |
| Properties | 10 | 8.0 | 8.0 | B | nextest 1,239 passed, 10 skipped. 19 files in `core/proptest-regressions`. `main` has no branch protection (Z = 0). |
| SystemsDesign | 9 | 7.0 prov. | 7.0 prov. | C | ADR 000-005 Accepted. ADR 006 and the failure model are Proposed. `many_dependencies`: 50 direct (was 52). |
| Coverage | 9 | 8.7 | **8.8** | B | merged.lcov, production `.rs` files: 14,871 / 16,704 lines = 0.8903. Formula 2.0 + 7.6 × 0.8903 = 8.77. Merged headline 89.6% lines (16,629 / 18,559). |
| Mutants | 8 | 9.4 | **6.0** | D/F | The run covers `dot_unify.rs` only (caught 308, missed 0, timeout 8, unviable 32). Strict reading: `mutants.one_module` caps at 6.0. |
| DeliveryPipeline | 7 | 7.0 | **6.0** | D/F | No passing GitHub run at `e273a4a`: the last 6 runs on `main` fail at Gate A. Local pre-publish is not a clean-runner log, so OC fails. PF holds. No RF or RH. |
| Fuzz | 7 | 6.0 | 6.0 | D/F | 6 targets, 60 s each, 0 crashes. Corpus exists. No scheduled or required fuzz run, and `It / I` is below 1.0. |

**Weighted mean:** 701.7 / 100 = 7.017 (7ecd88a: 7.220).
**Overall after caps: 7.0. Tier: C.** The company bar is B (8.0).

### Mutants: two readings

| Reading | Mutants | Weighted mean | Overall | Tier |
|---------|--------:|--------------:|--------:|------|
| Strict (official): `mutants.one_module` | 6.0 | 7.017 | **7.0** | C |
| Ledger: `docs/mutants.md` record (2026-09-17, `3fcdfd5`), caps `partial_run` and `manual_run` | 9.4 | 7.289 | 7.3 | C |

The official score uses the strict reading. The 1158 run covers one file. The ledger covers four modules, but it is stale (about 11 weeks, commit `3fcdfd5`). If DeliveryPipeline is also read as 7.0, the ledger reading gives 7.4. Tier stays C in every reading.

## Report block

```
Tier: C (7.0) · Mode: deep
Cells: Tracey 7.9 · Spec 6.0 · Security 6.0 · Subsystems 7.9 · Properties 8.0
       Systems 7.0 (provisional; 5.0 if ADR 006 and the failure model are not accepted)
       Coverage 8.8 · Mutants 6.0 · Pipeline 6.0 · Fuzz 6.0
Not applicable: none
Caps: overall.low_cell (overall at most 7.9); language_gate:Tracey (7.9);
      language_gate:Spec (7.9); spec.no_version_bump (7.9);
      tracey.text_verify (9.4); tracey.not_required_check (9.4);
      security.no_scan (7.9); security.no_isolation_test (6.9);
      subsystems.module_comment_partial (7.9); systems.unjustified_heavy (overall at most 8.9);
      mutants.one_module (6.0); mutants.manual_run (9.5)
Dead and unbalanced cells: none
Missing evidence: Security (threat model, secret inventory, red-team report);
      DeliveryPipeline (passing run at e273a4a, rollback procedure, rehearsal log);
      Mutants (multi-module run at this commit); SystemsDesign (owner acceptance of ADR 006 and the failure model)
Weakest: Spec · Action: work (see below)
Spec: Cl/R = 136/138 · Cf = 0 found (partial pass) · Qd = not counted
Next action: fix the Spec rows below, then fix the failing Gate A job on main.
Evidence: commit e273a4a · scored 2026-12-02 · judge Grok Bot · signers none
```

## Cell detail

### 1. Tracey (14): 7.9
- `tracey query validate`: 0 errors on 3 spec/impl pairs. Status: rust-core 133/138 impl, 127 verify. rust-cli 6 impl, 6 verify. rust-core-tests 13 verify.
- Union of impls: 138/138 rules have an impl reference and a verify reference (`tracey query rule` on each rule).
- Two verify tests only read text: `verify.process.mutants` and `platform.aeron-out-of-scope-coverage`. Judged ratio 136/138 = 0.986, formula 8.0 + 16 × 0.086 = 9.4.
- Caps: `language_gate` (7.9; two rule bodies fail the STE lint), `tracey.text_verify` (9.4), `tracey.not_required_check` (9.4: CI skips Tracey when the CLI is absent, and `main` has no branch protection).

### 2. Spec (13): 6.0 (was 5.0)
- R = 138 `ss[...]` ids (the `domain.requirement-id` example is not counted).
- O/R = 138/138. T/R = 138/138 by machine count (136/138 judged on behavior tests).
- P = 2: `docs/spec/red-team.md`, Pass 1 and Pass 2, both 2026-12-01.
- Cl/R = 136/138. Failing: `tooling.cargo-index-wait` (one sentence of 26 words) and `verify.process.fuzz` ("MAY").
- Ee/E: 151/152 crate-root exports are named in a rule (only `TEST_CONTEXTS` is not). With public items reachable through public modules: 163/215 = 0.758.
- Nn/N below 1.0: `philosophy.pull-reactor` and `philosophy.mechanical-sympathy` limit CPU with no number and unit.
- Rows: 9.0 fails (Cl/R, Nn/N). 8.0 fails (it needs 7.0). 7.0 fails (Ee/E is below 1.0). 6.0 passes (R ≥ 1, Ee/E ≥ 0.5).
- Caps: `language_gate` and `spec.no_version_bump` (about 10 rules changed from SHOULD or MAY to MUST in `b7a03aa` with no `+N` version). Both would hold Spec at 7.9.
- Work to reach 9.0 (about 4-6 hours): name or hide the 64 unnamed public items; reword the two lint failures; give the two limit rules a number and unit; add `+2` versions to about 10 changed rules.

### 3. Security (12): 6.0
- Audit exit 0, 0 vulnerabilities, 4 unmaintained warnings (`basic-toml`, `chrono`, `humantime`, `memmap`). Fresh resolve: rustls-ffi 0.15.7, rustls 0.23.46.
- No threat model, secret inventory, or red-team report. The 7.0 row needs a threat model.

### 4. SubsystemsDesign (11): 7.9
- `sizes.sh`: files=148 hard=0 heavy=0 soft=6 formula=8.2. Soft: `graph_testing.rs` 25,298; `aeron_channel_structs.rs` 25,000; `extract_details.rs` 24,511; `monitor_telemetry.rs` 23,254; `steady_actor_trait.rs` 22,075; `lib.rs` 21,463.
- 62 non-test files have no `//!` comment in the first 15 lines. Cap `module_comment_partial`.

### 5. Properties (10): 8.0
- Gate A: 1,239 passed, 10 skipped. Y = 1 (19 regression files). 9.0 fails: Z = 0.

### 6. SystemsDesign (9): 7.0 provisional
- ADR 006 and `docs/arch/failure-model.md` still say Proposed. If they do not count, the cell is 5.0 and the overall falls by about 0.2.
- `many_dependencies`: 50 direct in `core/Cargo.toml`, above 40, with no `Heavy choice:` record. Cap `systems.unjustified_heavy`.

### 7. Coverage (9): 8.8
- `merged.lcov` from the 1158 run (A + B + D; Gate C skipped by design). SRC (non-test `.rs`): 14,871 / 16,704 = 0.8903. Score 8.77, rounded to 8.8.

### 8. Mutants (8): 6.0 strict
- The 1158 `run-mutants-iterate.sh` run mutates `**/dot_unify.rs` only. The ratio is 1.0, but `mutants.one_module` caps the cell at 6.0.
- Ledger reading: `docs/mutants.md` (2026-09-17, `3fcdfd5`, four modules, kill-rate 100%) gives 9.4 with caps `partial_run` and `manual_run`. It is stale.

### 9. DeliveryPipeline (7): 6.0 (was 7.0)
- GitHub `Rust` runs on `main` fail at "Run tests (Gate A)" for `bfd6218`, `e594f16`, `ab50c8d`, `f556296`, `6995413` and `e273a4a`. The last passing runs are `48221a0` and `7ecd88a`. I did not find the failure cause (the failed-step log was empty).
- OC needs a passing clean-runner log or a fresh-clone log at the commit. None exists, so the 7.0 row fails. PF holds (6.0).

### 10. Fuzz (7): 6.0
- Targets: `aeron_channel_uri`, `fast_protocol_packed`, `cgroup_quota`, `pack_even_split`, `pack_kruskal`, `packed_vec`. 60 s each, 0 crashes. Corpus folders exist.
- No required or scheduled fuzz run. Telemetry HTTP and Aeron fragment inputs have no target.

## Lowest cells and the work that raises them

| Cell | Score | Loss = (10 − score) × weight | Work |
|------|------:|-----:|------|
| Spec | 6.0 | 52 | See Spec detail. Ee/E = 1.0 gives 7.0 only after the two caps are cleared. |
| Security | 6.0 | 48 | Human cell. Write a dated threat model. |
| Mutants | 6.0 | 32 | Run `cargo mutants` on all Stage-1 modules at one commit. |
| Fuzz | 6.0 | 28 | Add targets for telemetry HTTP and Aeron fragments. Run fuzz on a schedule. |
| DeliveryPipeline | 6.0 | 28 | Fix Gate A on `main`. Add a rollback procedure with numbered steps. |

Each cell below 7.0 caps the overall at 7.9. The overall cannot reach B (8.0) until Spec, Security, Mutants, DeliveryPipeline and Fuzz are 7.0 or more.

## Commands (repeat this score)

```bash
cd ~/kmf-lab/steady-state-stack
tracey query validate && tracey query status
bash /path/to/sizes.sh
bash /path/to/lint-spec.sh .
cargo +stable audit
bash score.sh Tracey=7.9 Spec=6.0 Security=6.0 SubsystemsDesign=7.9 Properties=8.0 \
  SystemsDesign=7.0 Coverage=8.8 Mutants=6.0 DeliveryPipeline=6.0 Fuzz=6.0 \
  language_gate:Tracey language_gate:Spec spec.no_version_bump tracey.text_verify \
  tracey.not_required_check security.no_scan security.no_isolation_test \
  subsystems.module_comment_partial systems.unjustified_heavy mutants.one_module mutants.manual_run
```
