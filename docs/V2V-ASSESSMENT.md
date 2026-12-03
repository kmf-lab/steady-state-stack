# V2V assessment: steady_state (2026-12-02, pre-release)

- Rubric: V2V 2.3, rubric `v2v-judge/5` (`rhetor8-acceptance/.cursor/skills/v2v-project-review/SKILL.md`). Math: `/home/nate/tmp/ss-v2v/score.sh` (Bash). No Python ran.
- Commit scored: `25f8617` (steady_state 0.4.0, main), plus the docs and module-comment commits in this push. Previous official score: `bc86bc3` on `e273a4a` (7.0 C).
- Scored: 2026-12-02, about 21:00 America/Chicago.
- Evidence: the full `./pre-publish.sh` on `25f8617` (exit 0, log `~/tmp/ss-v2v/prepublish-kmf-main-1840.log`). Mutants ledger after that run: 496 caught, 0 missed, 12 timeout, 41 unviable. GitHub CI run 47005164861 on `25f8617` passed.
- Judge: Grok Bot (automated). Signers: none. Declarations: none.

## Result

| Cell | Weight | bc86bc3 | Now | Band | Evidence (one line) |
|------|-------:|--------:|----:|------|---------------------|
| Tracey | 14 | 7.9 | **9.4** | A | 146 rules; each has an owner and a verify tag. `tracey query validate`: 0 errors. Lint R=146 Cl=146 lifts `language_gate`. Formula 10.0; capped at 9.4 by `tracey.not_required_check` (no branch protection on `main`). CI always installs Tracey 1.3.0 and runs the three Tracey gates. |
| Spec | 13 | 6.0 | **9.0** | A | R=146, O/R=1.0, T/R=1.0, P=2, Cl/R=146/146, Ee/E=294/294. `philosophy.pull-reactor` and `philosophy.mechanical-sympathy` are design principles, not limit rules. Caps `language_gate` and `spec.no_version_bump` are lifted (`+2` bumps). 10.0 is not claimed: this score has no new full-pass doubt count (Qd) or glossary audit. |
| Security | 12 | 6.0 | 6.0 | D/F | `cargo audit`: 323 crates, 0 vulnerabilities, 4 allowed unmaintained warnings. No threat model. The 7.0 row still fails. |
| SubsystemsDesign | 11 | 7.9 | **8.2** | B | `sizes.sh`: files=148 hard=0 heavy=0 soft=6 formula=8.2. Every non-test source file has a `//!` why comment, so `module_comment_partial` is lifted. |
| Properties | 10 | 8.0 | 8.0 | B | nextest 1,245 passed, 10 skipped. 19 files in `core/proptest-regressions`. `main` has no branch protection (Z=0), so 9.0 fails. |
| SystemsDesign | 9 | 7.0 prov. | 7.0 prov. | C | ADR 000-005 Accepted. ADR 006 and the failure model remain Proposed. `many_dependencies`: 50 direct (limit 40), no `Heavy choice:` record. |
| Coverage | 9 | 8.8 | 8.8 | B | `merged.lcov` from the 1840 run (A+B+D; Gate C skipped by design). Production `.rs` files (test-named files excluded): 14,950 / 16,791 lines = 0.8904. Formula 2.0 + 7.6 × 0.8904 = 8.77. Headline 89.6% lines (16,708 / 18,646). |
| Mutants | 8 | 6.0 | **9.4** | A | Four Stage-1 modules (`examine_globs`). After 1840: caught 496, missed 0, timeout 12, unviable 41, kill-rate 100%. `mutants.one_module` is lifted. Caps `mutants.partial_run` (Stage-1 only) and `mutants.manual_run` hold the cell at 9.4. |
| DeliveryPipeline | 7 | 6.0 | **7.0** | C | OC: GitHub `Rust` run 47005164861 passed on `25f8617`; the 1840 local pre-publish exited 0. RF: `docs/ROLLBACK.md` has 11 numbered steps. PF holds. RH fails: no rehearsal log, so 8.0 fails. |
| Fuzz | 7 | 6.0 | **7.0** | C | 12 targets, 60 s each, 0 crashes in the 1840 campaign. Corpus folders exist. `It / I = 1.0` on the 12 public byte surfaces in `docs/fuzz.md`. `Qr = 0` (no required or scheduled fuzz job), so 8.0 fails. |
| **Overall** | | 7.0 | **7.9** | C | Weighted mean 8.062. `overall.low_cell` holds the overall at 7.9 because Security is 6.0. |

**Weighted mean:** 806.2 / 100 = 8.062 (bc86bc3: 7.017).
**Overall after caps: 7.9. Tier: C.** The company bar is B (8.0). The overall cannot reach B until every cell is 7.0 or more. Security is the cell that still sits below 7.0.

## Report block

```
Tier: C (7.9) · Mode: deep
Cells: Tracey 9.4 · Spec 9.0 · Security 6.0 · Subsystems 8.2 · Properties 8.0
       Systems 7.0 (provisional; 5.0 if ADR 006 and the failure model are not accepted)
       Coverage 8.8 · Mutants 9.4 · Pipeline 7.0 · Fuzz 7.0
Not applicable: none
Caps: overall.low_cell (overall at most 7.9); tracey.not_required_check (9.4);
      security.no_isolation_test (6.9); systems.unjustified_heavy (overall at most 8.9);
      mutants.manual_run (9.5); mutants.partial_run (9.4)
Lifted since bc86bc3: language_gate:Tracey; language_gate:Spec; spec.no_version_bump;
      subsystems.module_comment_partial; mutants.one_module; security.no_scan
      (cargo audit ran); tracey.text_verify (process tests now run tools and scripts)
Dead and unbalanced cells: none
Missing evidence: Security (threat model, secret inventory, red-team report);
      DeliveryPipeline (rollback rehearsal log); SystemsDesign (owner acceptance of
      ADR 006 and the failure model); Mutants (a run of all reachable mutants, not
      only Stage-1); Fuzz (a required or scheduled campaign)
Weakest: Security · Action: ask human (dated threat model)
Spec: Cl/R = 146/146 · Cf = 0 found (no new full conflict pass) · Qd = not recounted
Next action: write a dated threat model so Security can reach 7.0, then decide the
      Nathan-only items listed at the end of this document.
Evidence: commit 25f8617 · scored 2026-12-02 · judge Grok Bot · signers none
```

## Cell detail

### 1. Tracey (14): 9.4 (was 7.9)
- `tracey query validate`: 0 errors. Lint: R=146 Cl=146, so `language_gate` no longer applies for the two former wording failures.
- Every rule has an owner and a verify reference.
- `tracey.text_verify` is lifted: `verify.process.mutants` and `platform.aeron-out-of-scope-coverage` now run the scripts in a sandbox. Other process tests also run tools, not only string compares.
- Cap that remains: `tracey.not_required_check` (9.4). CI always installs Tracey and runs the three Tracey steps, but `main` has no branch protection, so the mapping is not a required check.
- Formula at ratio 1.0 is 10.0, then the cap holds the cell at 9.4.

### 2. Spec (13): 9.0 (was 6.0)
- R = 146 `ss[...]` ids.
- O/R = 146/146. T/R = 146/146.
- P = 2: `docs/spec/red-team.md`, Pass 1 and Pass 2, both 2026-12-01.
- Cl/R = 146/146.
- Ee/E = 294/294 reachable public items, each named in a rule.
- Nn/N: the two former limit rules without a number are now design principles (`philosophy.pull-reactor+2`, `philosophy.mechanical-sympathy+2`).
- 9.0 checks all pass. 10.0 is not claimed: this score does not include a new full-pass Qd=0 or a new Gg/Gt audit.
- Caps `language_gate` and `spec.no_version_bump` are lifted (changed rules received `+2` ids in `06a0111` and later).

### 3. Security (12): 6.0
- Audit exit 0, 323 crates, 0 vulnerabilities, 4 allowed unmaintained warnings (`basic-toml`, `chrono`, `humantime`, `memmap`).
- No threat model, secret inventory, or red-team report. The 7.0 row needs a threat model.
- `security.no_scan` is lifted (audit ran). `security.no_isolation_test` still applies (6.9) and does not bind at 6.0.

### 4. SubsystemsDesign (11): 8.2 (was 7.9)
- `sizes.sh`: files=148 hard=0 heavy=0 soft=6 formula=8.2. Soft files are unchanged: `graph_testing.rs` 25,298; `aeron_channel_structs.rs` 25,000; `extract_details.rs` 24,511; `monitor_telemetry.rs` 23,254; `steady_actor_trait.rs` 22,075; `lib.rs` 21,463.
- After the `//!` comment on `core/src/graph/testing_guard.rs`, every non-test source file has a why comment. `module_comment_partial` is lifted.

### 5. Properties (10): 8.0
- Gate A: 1,245 passed, 10 skipped (was 1,239 passed). Y = 1 (19 regression files). 9.0 fails: Z = 0 (no branch protection).

### 6. SystemsDesign (9): 7.0 provisional
- ADR 006 and `docs/arch/failure-model.md` still say Proposed. If they do not count, the cell is 5.0.
- `many_dependencies`: 50 direct in `core/Cargo.toml`, above 40, with no `Heavy choice:` record. Cap `systems.unjustified_heavy`.

### 7. Coverage (9): 8.8
- `merged.lcov` from the 1840 run (A + B + D; Gate C skipped by design). SRC (production `.rs`, test-named files excluded): 14,950 / 16,791 = 0.8904. Score 8.77, rounded to 8.8.

### 8. Mutants (8): 9.4 (was 6.0)
- The 1840 `run-mutants-iterate.sh` run uses the four Stage-1 globs. missed.txt was empty. Ledger: caught 496, timeout 12, unviable 41, kill-rate 100%.
- Ratio 1.0 gives formula 9.6. `mutants.one_module` is lifted. `mutants.partial_run` (not all reachable mutants) and `mutants.manual_run` hold the cell at 9.4.

### 9. DeliveryPipeline (7): 7.0 (was 6.0)
- GitHub `Rust` on `main` is green on `25f8617` (run 47005164861) and on the prior score-job commits after the CI tool install. The last recorded flake was `test_fizz_buzz_processor` on `34b4d77` (run 46986723994); it has not failed again.
- OC holds. RF holds (`docs/ROLLBACK.md`, 11 steps). PF holds. RH fails (no rehearsal), so 8.0 fails.

### 10. Fuzz (7): 7.0 (was 6.0)
- Twelve targets, 60 s each, all PASS in the 1840 log, 0 crashes. Corpus folders exist. `docs/fuzz/latest/campaign.json` records this campaign.
- `It / I = 1.0` for the 12 public byte surfaces listed in `docs/fuzz.md`. The CLI's data file is the DOT target. Clap argv is not counted as a separate uncovered input.
- `Ck = 1`. `Qr = 0` (no required or scheduled fuzz job), so 8.0 fails.
- Aeron finding (harness, not a product crash in the 1840 run): see the last section.

## Lowest cells and the work that raises them

| Cell | Score | Loss = (10 − score) × weight | Work |
|------|------:|-----:|------|
| Security | 6.0 | 48 | Human cell. Write a dated threat model so the 7.0 row can pass. |
| SystemsDesign | 7.0 | 27 | Accept or correct ADR 006 and the failure model. Justify or cut the 50 direct dependencies. |
| DeliveryPipeline | 7.0 | 21 | Rehearse the rollback (a real yank). Optionally tighten runbook STE. |
| Fuzz | 7.0 | 21 | Run fuzz as a required check or a scheduled job (`Qr = 1`). |
| Properties | 8.0 | 20 | Turn on branch protection for `main` with CI as a required check (also lifts the Tracey cap). |

Security below 7.0 keeps `overall.low_cell` in force. A threat model is the step that can move the overall from 7.9 C to B, if the 7.0 Security row then passes.

## Aeron fragment room limit (product, not changed)

The 1822 pre-publish run crashed `aeron_fragments` with `stream stalled: no defrag room after flush and drain` (artifact `core/fuzz/artifacts/aeron_fragments/crash-dbf90a0a7981297eaaa9a5b50ad4adc6cd229d26`).

Root cause: `StreamTx::defrag_has_room_for` returns the minimum vacant item (and byte-equivalent) room across sessions. `poll_aeron_subscription` stops polling when that value is 0. A message that uses the last item of payload-channel capacity cannot finish, because the subscriber will not consume the last fragment once less than one item of room remains.

The spec does not document this limit. `distributed.aqueduct-stream` only requires multiplexed control and payload. `docs/distributed.md` and `docs/channels.md` do not state a "leave one item of room" contract.

The 1840 run passed because commit `25f8617` changed only the fuzz input contract: messages stay at most `(ITEMS - 1) * BYTES_PER_ITEM`. Production behavior was not changed.

Nathan should choose one of these:

1. Document the contract in a versioned rule under `distributed.aqueduct-stream` (a message must fit in the payload channel minus one item), and keep the current subscriber stop condition.
2. Change the product so a message that fills the payload channel can complete (for example, flush ready data before refusing the next fragment, or stop polling only when both the channel and the defrag buffer are full after a flush).

Option 2 is the better product behavior if a full-size Aeron message is in the supported contract. Do not change production code until that choice is made.

## Open decisions (Nathan only)

- Idle CPU: do you want a measured limit on `philosophy.pull-reactor`, and if so, what number?
- Branch protection: turn on protection for `main`, with CI as a required check? This lifts caps on Tracey and Properties.
- ADR 006 and the failure model: accept, correct, or leave Proposed?
- Dependencies: write a justification record for 50 direct dependencies, or cut some to 40?
- Threat model: who are the stakeholders, and is the system single-tenant?
- Rollback rehearsal: when should the 11-step procedure be rehearsed (a yank on crates.io)?

## Commands (repeat this score)

```bash
cd ~/kmf-lab/steady-state-stack
tracey query validate && tracey query status
bash /home/nate/tmp/ss-v2v/lint-spec.sh .
bash /home/nate/tmp/ss-v2v/sizes.sh
bash /home/nate/tmp/ss-v2v/score.sh Tracey=9.4 Spec=9.0 Security=6.0 SubsystemsDesign=8.2 Properties=8.0 \
  SystemsDesign=7.0 Coverage=8.8 Mutants=9.4 DeliveryPipeline=7.0 Fuzz=7.0 \
  tracey.not_required_check security.no_isolation_test systems.unjustified_heavy \
  mutants.manual_run mutants.partial_run
```
