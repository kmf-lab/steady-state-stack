# V2V assessment: steady_state (2026-12-03, pre-release)

- Rubric: V2V 2.3, rubric `v2v-judge/5` (`rhetor8-acceptance/.cursor/skills/v2v-project-review/SKILL.md`). Math: `/home/nate/tmp/ss-v2v/score.sh` (Bash). No Python ran.
- Commit scored: `3813a8c` (steady_state 0.4.0, main), which includes the Aeron stall fix, the threat model, the DOT hang fix, and the unused-import cleanup. Previous official score: `d310d2b` on `25f8617` (7.9 C).
- Scored: 2026-12-03, about 00:02 America/Chicago (CST).
- Evidence: the full `./pre-publish.sh` on `3813a8c` (exit 0, log `~/tmp/ss-v2v/prepublish-kmf-main-2311.log`). A prior full run on `b178d25` also exited 0 (`~/tmp/ss-v2v/prepublish-kmf-main-2226.log`) but rustc warned on an unused `ast` import; that import was removed in `3813a8c` and the 2311 rerun has no code warnings.
- Judge: Grok Bot (automated). Signers: none. Declarations: none.

## Result

Two readings are required, because one Security cap depends on a fact only Nathan can confirm (single-tenant), and another cap needs a named person to accept the controls.

| Dimension | Weight | d310d2b | Official (pending confirmation) | If Nathan confirms single-tenant |
|---|---:|---:|---:|---:|
| Tracey | 14 | 9.4 | 9.4 | 9.4 |
| Spec | 13 | 9.0 | 9.0 | 9.0 |
| Security | 12 | 6.0 | **6.9** | **7.0** |
| SubsystemsDesign | 11 | 8.2 | 8.2 | 8.2 |
| Properties | 10 | 8.0 | 8.0 | 8.0 |
| SystemsDesign | 9 | 7.0 prov. | 7.0 prov. | 7.0 prov. |
| Coverage | 9 | 8.8 | 8.8 | 8.8 |
| Mutants | 8 | 9.4 | 9.4 | 9.4 |
| DeliveryPipeline | 7 | 7.0 | 7.0 | 7.0 |
| Fuzz | 7 | 7.0 | 7.0 | 7.0 |
| **Overall** | | **7.9 C** | **7.9 C** | **8.2 B** |

**Official overall: 7.9, tier C.** The company bar is B (8.0).

**Weighted mean (Security 6.9):** 817.0 / 100 = 8.170, held at 7.9 by `overall.low_cell`.
**Weighted mean (Security 7.0):** 818.2 / 100 = 8.182, overall 8.2, tier B. `overall.low_cell` does not apply.

`security.automated_red_team` (Security at most 7.9) applies on both readings: no named person has chosen the control for each boundary. It does not bind at 7.0 or 6.9.

## Report block

```
Official (single-tenant not yet confirmed):
Tier: C (7.9) · Mode: deep
Cells: Tracey 9.4 · Spec 9.0 · Security 6.9 · Subsystems 8.2 · Properties 8.0
       Systems 7.0 (provisional; 5.0 if ADR 006 and the failure model are not accepted)
       Coverage 8.8 · Mutants 9.4 · Pipeline 7.0 · Fuzz 7.0
If Nathan confirms the single-tenant declaration in docs/THREAT-MODEL.md:
Tier: B (8.2) · Security 7.0 · same other cells · overall.low_cell lifted
Not applicable: none
Caps (official): overall.low_cell (overall at most 7.9); security.no_isolation_test (6.9);
      security.automated_red_team (7.9, does not bind); systems.unjustified_heavy (overall at most 8.9);
      tracey.not_required_check (9.4); mutants.manual_run (9.5); mutants.partial_run (9.4)
Lifted since d310d2b: none official. The 7.0 Security row is satisfied on the page
      (dated TM, B=8, Bc/B=1, He=H) once St is confirmed.
Dead and unbalanced cells: none
Missing evidence: Security (Nathan confirmation of tenancy and stakeholders; a person
      accepting each control; secret inventory; tamper-detection test; red-team of the
      running system); DeliveryPipeline (rollback rehearsal log); SystemsDesign (owner
      acceptance of ADR 006 and the failure model); Mutants (all reachable mutants, not
      only Stage-1); Fuzz (a required or scheduled campaign)
Weakest: Security · Action: ask human (confirm single-tenant, or reject it)
Spec: Cl/R = 149/149 · Cf = 0 found (no new full conflict pass) · Qd = not recounted
Next action: Nathan confirms or corrects the single-tenant declaration and the
      assumed facts in docs/THREAT-MODEL.md.
Evidence: commit 3813a8c · scored 2026-12-03 · judge Grok Bot · signers none
```

## Cell detail

### 1. Tracey (14): 9.4
- `tracey query validate`: 0 errors. Lint: R=149 Cl=149 (`distributed.defrag-progress`, `distributed.defrag-oversize`, `tooling.dot-reader-bound` added since the last official score).
- Every rule has an owner and a verify reference.
- Cap that remains: `tracey.not_required_check` (9.4). `main` has no branch protection, so the mapping is not a required check.
- Formula at ratio 1.0 is 10.0, then the cap holds the cell at 9.4.

### 2. Spec (13): 9.0
- R = 149 `ss[...]` ids. O/R = 149/149. T/R = 149/149. Cl/R = 149/149.
- P = 2: `docs/spec/red-team.md`, Pass 1 and Pass 2, both 2026-12-01 (spec only, not a system red-team).
- 9.0 checks all pass. 10.0 is not claimed: no new full-pass Qd=0 or glossary audit.
- New rules: `distributed.defrag-progress`, `distributed.defrag-oversize`, `tooling.dot-reader-bound`.

### 3. Security (12): 6.9 official, 7.0 if single-tenant is confirmed
- `docs/THREAT-MODEL.md` is dated 2026-12-02 and is on this commit. Boundaries B1–B8 each name a control that exists in code or tests (Bc/B = 8/8). No High or Critical finding is open (He = H). TM-1 and TM-3 are Medium.
- `cargo audit` in the 2311 run: 323 crates, 0 vulnerabilities, 4 allowed unmaintained warnings (`basic-toml`, `chrono`, `humantime`, `memmap`). A = 1. `security.no_scan` stays lifted.
- The 7.0 row (TM at the commit, B ≥ 1, Bc/B = 1.0, He = H) is met on the page.
- `security.no_isolation_test` (6.9) applies unless St = 1 or Ti = 1. The threat model declares single-tenant with a reason, and `rg` finds no tenant store in the code, but the declaration is marked **ASSUMED, awaiting Nathan's confirmation**. Until he confirms it, St is not scored as 1, Ti = 0, and the cap holds Security at 6.9. If he confirms it, St = 1, the cap does not apply, and Security is 7.0.
- 8.0 is not met on either reading: no person-checked secret inventory (I = 0), no tamper-detection test (Td = 0, residual TM-6). `security.automated_red_team` would cap Security at 7.9 until a named person accepts each control.
- Isolation and bind tests added: `metrics_server_security_tests.rs` (path traversal and unknown routes return 404 and no file bytes; other methods do not change state), `telemetry_bind_default_is_pinned` (`0.0.0.0:9900`).
- TM-1 (Medium, open): the default telemetry bind is `0.0.0.0:9900`, no login, `Access-Control-Allow-Origin: *`. The default was not changed. The five-part explanation and the recommendation to default to `127.0.0.1` are in the threat model. Risk owner and close date are assumed pending confirmation.

### 4. SubsystemsDesign (11): 8.2
- `sizes.sh`: files=148 hard=0 heavy=0 soft=6 formula=8.2. Soft files unchanged: `graph_testing.rs` 25,298; `aeron_channel_structs.rs` 25,000; `extract_details.rs` 24,511; `monitor_telemetry.rs` 23,254; `steady_actor_trait.rs` 22,075; `lib.rs` 21,463.
- `module_comment_partial` remains lifted.

### 5. Properties (10): 8.0
- Gate A: 1,259 passed, 10 skipped (was 1,245). Y = 1 (19 regression files). 9.0 fails: Z = 0 (no branch protection).

### 6. SystemsDesign (9): 7.0 provisional
- ADR 000-005 Accepted. ADR 006 and the failure model remain Proposed. `many_dependencies`: 50 direct (limit 40), no `Heavy choice:` record. `systems.unjustified_heavy` still caps the overall at 8.9.

### 7. Coverage (9): 8.8
- `merged.lcov` from the 2311 run (A+B+D; Gate C skipped by design). Production `.rs` files that appear in the lcov, using the `sizes.sh` test-name filter: 15,582 / 17,492 lines = 0.8908. Formula 2.0 + 7.6 × 0.8908 = 8.77, rounded to 8.8.
- Headline 89.7% lines (16,782 / 18,711). 25 production files from the `sizes.sh` list have no record in this merged lcov (the release coverage job is core-focused).

### 8. Mutants (8): 9.4
- Stage-1 `examine_globs`, iterate on 2311: missed.txt empty. Ledger: caught 496, missed 0, timeout 12, unviable 41, kill-rate 100%. The 2226 iterate also reported 3 additional timeouts that were not snapshotted into the committed ledger (still 12 timeout files). Timeouts count as killed. Caps `mutants.partial_run` (9.4) and `mutants.manual_run` (9.5) remain.

### 9. DeliveryPipeline (7): 7.0
- OC: GitHub `Rust` run 47040742106 passed on `3813a8c`; the 2311 local pre-publish exited 0, gate deprecated 0 / overfill 0.
- RF: `docs/ROLLBACK.md` has 11 numbered steps. RH fails: no rehearsal log, so 8.0 fails.

### 10. Fuzz (7): 7.0
- 12 of 12 targets, 60 s each, 0 crashes in the 2311 campaign, including `dot_project_model` in 61 s. Corpus folders exist. `It / I = 1.0`. `Qr = 0` (no required or scheduled fuzz job), so 8.0 fails.
- The Aeron reassembly target now uses the full contract (messages up to the payload channel; oversize messages must be discarded). Discard logs are rate-limited (powers of two): the 2311 log has 14 of those lines, not thousands.
- See the findings below for the Aeron stall (fixed in the product) and the DOT hang (fixed in the reader).

## Pre-publish 2311 (the clean rerun)

- Log: `~/tmp/ss-v2v/prepublish-kmf-main-2311.log`. `PREPUBLISH_EXIT=0`.
- Warning gate: rustc 'use of deprecated' = 0, testing_send_all overfill = 0.
- `fetch_update` = 0. "test data is larger" = 0. unused_import = 0.
- Distinct rustc `warning:` lines: the build-script sponsor banner, and rustup's "default toolchain implicitly overridden ... by environment variable". No unused-import or other code warnings.
- Tests: 1,259 passed, 10 skipped.
- Fuzz: 12/12 PASS, 0 crashes.
- Mutants iterate: missed.txt empty.
- Audit: 323 crates, 0 vulnerabilities, 4 allowed unmaintained.
- Coverage headline: 89.7% lines (16,782 / 18,711).

The 2226 run on `b178d25` also exited 0 with the same gate, but rustc warned `unused import: ast` at `cargo-steady-state/src/main.rs:17`. That warning is not in the gate, and Nathan requires no warnings, so it was removed in `3813a8c` and the suite was rerun.

## Product findings since d310d2b

### Aeron stall (fixed)

A legal message that fits the payload channel could stall forever. On a 4 × 32 byte channel, a 112-byte message in 8-byte fragments stopped at 104 bytes: 24 bytes vacant, floor(24 × 4 / 128) = 0, and a flush cannot free room for a partial message. A 128-byte message stalled at 97 bytes. A fragment larger than the vacant bytes was truncated (or asserted in debug). A 129-byte message stalled at 128 bytes.

Fix: `fd823ce`. The subscriber stops polling only when a flush can free room; a session with only a partial message gets one more fragment. Fragments are never cut (the session buffer grows). A message larger than the channel is discarded with an error log and the stream continues; that log is rate-limited to powers of two (`7f1a01c`). The 25f8617 fuzz workaround was reverted (`112d9c1`). Reproducers in `aqueduct_defrag_stall_tests.rs` failed on `d310d2b` and pass now. `aeron_fragments` 60 s, 0 crashes. The old crash artifact replays clean. Rules: `distributed.defrag-progress`, `distributed.defrag-oversize`.

### DOT reader hang (fixed)

The 2121 pre-publish sat in `dot_project_model` for 24 minutes because `max_total_time` is only checked between inputs and the default unit timeout was 1200 s. The 2201 run failed with libFuzzer exit 70 (unit timeout). Artifacts:

- `timeout-bba23e5c…` (1,162 bytes): a run of 95 `{` (`TimerActor -> Con{{{{…`). 98 opens, 0 closes. Replayed: hung more than 5 s.
- `slow-unit-ea98158e…` (1,906 bytes): 15 unclosed `{`. Also hung more than 5 s.

Cause: `dot-parser` 0.6.1 (Pest). Nested braces are parsed by recursion, and the time grows without a bound. Closed depth 8 parses in about 0.14 s; depth 14 already exceeds 3 seconds. Repository project graphs have depth 2 or less.

Fix: `b178d25`. The reader measures brace depth outside comments, quoted strings, and HTML labels, and refuses a depth greater than 8 before it calls the parser (`cargo-steady-state/src/dot_input.rs`, rule `tooling.dot-reader-bound`). The two artifacts are fixtures and are refused in well under 200 ms. The fuzz target uses the same guard. `scripts/run-fuzz.sh` now passes `-timeout=30` (`72d0d7d`) so a hang leaves an artifact. Proof: 2311 `PASS dot_project_model (~61s wall)`, 0 crashes.

Residual: a Pest hang that is not driven by brace depth is still possible at depth 8 or less; none is known.

## Open decisions (Nathan only)

These are the facts that change the official score, plus the earlier undecided items:

1. **Single-tenant declaration** in `docs/THREAT-MODEL.md`: confirm or correct. Confirming lifts `security.no_isolation_test` and takes Security to 7.0 and the overall to 8.2 B.
2. **Assumptions** in that document: one application per process, operator trusted, network exposure set by configuration, Aeron peers on a trusted network, DOT/state/env from the operator.
3. **Stakeholders:** builders, users, data subjects, governments and agencies, as written. Confirm or name the real list.
4. **TM-1:** keep the telemetry default at `0.0.0.0:9900`, or later change it to `127.0.0.1`. The default was not changed in this work. Confirm the risk owner and the 2027-03-02 review date.
5. **Controls:** accept, or replace, the control named for each boundary. Until a named person does that, `security.automated_red_team` caps Security at 7.9.
6. **Oversize Aeron messages:** accept discard-plus-error-log as the contract for a message larger than the payload channel.
7. Idle CPU: a measured limit on `philosophy.pull-reactor`, and if so, what number?
8. Branch protection on `main`, with CI as a required check? This lifts caps on Tracey and Properties.
9. ADR 006 and the failure model: accept, correct, or leave Proposed?
10. Dependencies: write a justification record for 50 direct dependencies, or cut some to 40?
11. Rollback rehearsal: when should the 11-step procedure be rehearsed (a yank on crates.io)?

## Commands (repeat this score)

```bash
cd ~/kmf-lab/steady-state-stack
tracey query validate && bash /home/nate/tmp/ss-v2v/lint-spec.sh .
bash /home/nate/tmp/ss-v2v/sizes.sh
# Official, until single-tenant is confirmed:
bash /home/nate/tmp/ss-v2v/score.sh Tracey=9.4 Spec=9.0 Security=6.9 SubsystemsDesign=8.2 Properties=8.0 \
  SystemsDesign=7.0 Coverage=8.8 Mutants=9.4 DeliveryPipeline=7.0 Fuzz=7.0 \
  security.no_isolation_test security.automated_red_team systems.unjustified_heavy \
  tracey.not_required_check mutants.manual_run mutants.partial_run
# If Nathan confirms the single-tenant declaration:
bash /home/nate/tmp/ss-v2v/score.sh Tracey=9.4 Spec=9.0 Security=7.0 SubsystemsDesign=8.2 Properties=8.0 \
  SystemsDesign=7.0 Coverage=8.8 Mutants=9.4 DeliveryPipeline=7.0 Fuzz=7.0 \
  security.automated_red_team systems.unjustified_heavy \
  tracey.not_required_check mutants.manual_run mutants.partial_run
```
