# V2V assessment: steady_state (2026-12-03, library threat-model revision)

- Rubric: V2V 2.3, rubric `v2v-judge/5` (`rhetor8-acceptance/.cursor/skills/v2v-project-review/SKILL.md`). Math: `/home/nate/tmp/ss-v2v/score.sh` (Bash). No Python ran.
- Commit scored: the commit that revises `docs/THREAT-MODEL.md` and this file, on main after `1b227c8`. Previous official score: `1b227c8` (7.9 C, with a second reading of 8.2 B if the crate were declared single-tenant). That second reading is withdrawn.
- Scored: 2026-12-03, about 06:00 America/Chicago (CST).
- Evidence: threat-model revision (docs only). Test, fuzz, audit, and coverage counts are unchanged from the full `./pre-publish.sh` on `3813a8c` (exit 0, log `~/tmp/ss-v2v/prepublish-kmf-main-2311.log`). Tracey validate: 0 errors. Lint: R=149 Cl=149.
- Judge: Grok Bot (automated). Signers: none. Declarations: none.

## Result

**Official overall: 7.9, tier C.** Security is **6.9**. The company bar is B (8.0).

Nathan confirmed on 2026-12-03 that `steady_state` is a crate used in any number of applications in any number of ways. Tenancy is a choice of the embedding application, not a fact about the crate. The earlier single-tenant declaration was wrong in kind and has been removed.

V2V 2.3 §9.3: `St = 1` only when the threat model declares the project single-tenant with a reason, and no code stores data for more than one tenant. `Ti = 1` only when a test acts as tenant A and asserts that tenant B data is refused. With `St = 1`, `Ti` is treated as yes and `security.no_isolation_test` does not apply. The cap `security.no_isolation_test` is: Security at most 6.9 when `Ti = 0` and `St = 0`.

The crate has no tenant type and no tenant check. Declaring it single-tenant would be false. A test that two `Graph` values do not share a channel object would not show that tenant A cannot read tenant B's data: they share process memory, the logger, telemetry bind, environment variables, cgroup reads, and process-wide counters. Actor isolation inside one process is not a security boundary. So `St = 0`, `Ti = 0`, and **`security.no_isolation_test` applies**. The 7.0 row (dated TM, B ≥ 1, Bc/B = 1.0, He = H) is still met on the page; the cap holds the cell at 6.9. This is not a second reading. There is no allowed path to 7.0 or to overall 8.2 while this cap applies.

`security.automated_red_team` still caps Security at 7.9 until a named person accepts each control. It does not bind at 6.9.

| Dimension | Weight | 1b227c8 official | Now |
|---|---:|---:|---:|
| Tracey | 14 | 9.4 | 9.4 |
| Spec | 13 | 9.0 | 9.0 |
| Security | 12 | 6.9 | **6.9** |
| SubsystemsDesign | 11 | 8.2 | 8.2 |
| Properties | 10 | 8.0 | 8.0 |
| SystemsDesign | 9 | 7.0 prov. | 7.0 prov. |
| Coverage | 9 | 8.8 | 8.8 |
| Mutants | 8 | 9.4 | 9.4 |
| DeliveryPipeline | 7 | 7.0 | 7.0 |
| Fuzz | 7 | 7.0 | 7.0 |
| **Overall** | | **7.9 C** | **7.9 C** |

**Weighted mean:** 817.0 / 100 = 8.170, held at 7.9 by `overall.low_cell` because Security is 6.9.

## Report block

```
Tier: C (7.9) · Mode: deep
Cells: Tracey 9.4 · Spec 9.0 · Security 6.9 · Subsystems 8.2 · Properties 8.0
       Systems 7.0 (provisional; 5.0 if ADR 006 and the failure model are not accepted)
       Coverage 8.8 · Mutants 9.4 · Pipeline 7.0 · Fuzz 7.0
Not applicable: none
Caps: overall.low_cell (overall at most 7.9); security.no_isolation_test (6.9);
      security.automated_red_team (7.9, does not bind); systems.unjustified_heavy (overall at most 8.9);
      tracey.not_required_check (9.4); mutants.manual_run (9.5); mutants.partial_run (9.4)
Withdrawn: the 1b227c8 second reading (Security 7.0 / overall 8.2 B if the crate were
      declared single-tenant). Nathan rejected that framing. The cap is applied.
Dead and unbalanced cells: none
Missing evidence: Security (a person accepting each control; secret inventory;
      tamper-detection test; red-team of the running system). Tenant isolation is
      out of scope for the crate, not missing evidence. DeliveryPipeline (rollback
      rehearsal log); SystemsDesign (owner acceptance of ADR 006 and the failure
      model); Mutants (all reachable mutants, not only Stage-1); Fuzz (a required
      or scheduled campaign)
Weakest: Security · Action: the 6.9 cap holds until Ti or St can be scored honestly,
      which this library as specified cannot do. Remaining human items: accept
      controls, TM-1, stakeholders.
Spec: Cl/R = 149/149 · Cf = 0 found (no new full conflict pass) · Qd = not recounted
Next action: leave Security at 6.9 under security.no_isolation_test; ask Nathan
      only for the remaining assumed facts (stakeholders, TM-1 owner/date, controls).
Evidence: threat-model revision after 1b227c8 · scored 2026-12-03 · judge Grok Bot · signers none
```

## Cell detail

### 1. Tracey (14): 9.4
- `tracey query validate`: 0 errors. Lint: R=149 Cl=149.
- Every rule has an owner and a verify reference.
- Cap that remains: `tracey.not_required_check` (9.4). `main` has no branch protection.

### 2. Spec (13): 9.0
- R = 149. O/R = 149/149. T/R = 149/149. Cl/R = 149/149.
- P = 2: `docs/spec/red-team.md`, Pass 1 and Pass 2, both 2026-12-01 (spec only).
- 9.0 checks all pass. 10.0 is not claimed: no new full-pass Qd=0 or glossary audit.

### 3. Security (12): 6.9
- `docs/THREAT-MODEL.md` is dated 2026-12-03 and scopes the crate as a library. Boundaries B1–B8 each name a control that exists (Bc/B = 8/8). No High or Critical finding is open (He = H). TM-1 and TM-3 are Medium.
- The 7.0 row is met on the page. The cell is 6.9 because `security.no_isolation_test` applies (`Ti = 0` and `St = 0`). See the Result section for the rubric text.
- `cargo audit` (2311 run): 323 crates, 0 vulnerabilities, 4 allowed unmaintained warnings. A = 1. `security.no_scan` stays lifted.
- 8.0 is not met: I = 0, Td = 0, Ti = 0, and the 6.9 cap already binds.
- Isolation of request paths and the pinned bind default remain as tests of the telemetry handler, not as `Ti`.

### 4. SubsystemsDesign (11): 8.2
- `sizes.sh`: files=148 hard=0 heavy=0 soft=6 formula=8.2. Soft files unchanged.
- `module_comment_partial` remains lifted.

### 5. Properties (10): 8.0
- Gate A from 2311: 1,259 passed, 10 skipped. Y = 1. 9.0 fails: Z = 0 (no branch protection). Unchanged in this docs-only revision.

### 6. SystemsDesign (9): 7.0 provisional
- ADR 000-005 Accepted. ADR 006 and the failure model remain Proposed. 50 direct dependencies, no `Heavy choice:` record. `systems.unjustified_heavy` still caps the overall at 8.9.

### 7. Coverage (9): 8.8
- Unchanged from the 2311 `merged.lcov` (A+B+D). Production lines in the lcov, `sizes.sh` filter: 15,582 / 17,492 = 0.8908. Formula 8.77, rounded to 8.8. Headline 89.7% (16,782 / 18,711).

### 8. Mutants (8): 9.4
- Unchanged. Ledger: caught 496, missed 0, timeout 12, unviable 41. Caps `mutants.partial_run` (9.4) and `mutants.manual_run` (9.5) remain.

### 9. DeliveryPipeline (7): 7.0
- OC: GitHub `Rust` run 47047115778 passed on `1b227c8`; 2311 local pre-publish exited 0, gate 0/0. This revision is docs only; CI must be green on the new commit. RH fails: no rehearsal log.

### 10. Fuzz (7): 7.0
- Unchanged: 12 of 12 targets, 0 crashes in 2311. `Qr = 0`, so 8.0 fails.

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

Single-tenant status of the crate is settled: it is not a crate fact. The items below remain.

1. **Stakeholders:** builders, users, data subjects, governments and agencies, as written. Confirm or name the real list.
2. **TM-1:** keep the telemetry default at `0.0.0.0:9900`, or later change it to `127.0.0.1`. Confirm the risk owner and the 2027-03-02 review date.
3. **Controls:** accept, or replace, the control named for each boundary. Until a named person does that, `security.automated_red_team` caps Security at 7.9 (it does not bind at 6.9).
4. **Oversize Aeron messages:** accept discard-plus-error-log as the contract for a message larger than the payload channel.
5. Aeron peers on a trusted network (TM-3), and DOT files treated as trusted source (TM-5), or accept those residual risks.
6. Idle CPU: a measured limit on `philosophy.pull-reactor`, and if so, what number?
7. Branch protection on `main`, with CI as a required check? This lifts caps on Tracey and Properties.
8. ADR 006 and the failure model: accept, correct, or leave Proposed?
9. Dependencies: write a justification record for 50 direct dependencies, or cut some to 40?
10. Rollback rehearsal: when should the 11-step procedure be rehearsed (a yank on crates.io)?

## Commands (repeat this score)

```bash
cd ~/kmf-lab/steady-state-stack
tracey query validate && bash /home/nate/tmp/ss-v2v/lint-spec.sh .
bash /home/nate/tmp/ss-v2v/score.sh Tracey=9.4 Spec=9.0 Security=6.9 SubsystemsDesign=8.2 Properties=8.0 \
  SystemsDesign=7.0 Coverage=8.8 Mutants=9.4 DeliveryPipeline=7.0 Fuzz=7.0 \
  security.no_isolation_test security.automated_red_team systems.unjustified_heavy \
  tracey.not_required_check mutants.manual_run mutants.partial_run
```
