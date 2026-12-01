# Spec red-team record

Each pass has a date, the challenges, and a resolution for each challenge.
These passes review the specification, not the product threat model.

## Pass 1 — 2026-12-01 (morning, America/Chicago)

Challenges:

1. Public entry coverage: V2V 2.3 scored Ee/E = 18/59 (0.31). Named examples with no rule included `SteadyRunner`, `SendOutcome`, `AqueductBuilder`, `steady_select_two`, `Rx`, `Tx`, and `ActorBuilder`. The 6.0 row requires Ee/E ≥ 0.5, and the 7.0 row requires Ee/E = 1.0.
2. STE / language gate: 23 of 121 rule bodies failed the section 9.2 lint (sentences longer than 25 words, or vague words including MAY, SHOULD, sufficient, and/or, and the word "fast" inside fail-fast). That cap holds Spec at 7.9.
3. No dated red-team record existed, so P = 0 and the 8.0 row failed.
4. Process verifies in `core/tests/tracey_process_contract.rs` only checked that files exist or contain a string. They did not execute the process under test.

Resolutions:

1. Added `docs/spec/15-public-api.md`. Every first-party crate-root export, plus `ActorBuilder`, `ChannelBuilder`, `TroupeGuard`, `TroupeKind`, `LocalCLIBuilder`, CLI flags, and telemetry routes, is named in a rule. Third-party convenience re-exports stay out of E.
2. Rewrote the 23 failing rule bodies in plain English (MUST / MUST NOT, sentences of 25 words or fewer, no lint vague words). `Cl/R` is 1.0 on the full rule set after the new rules were added.
3. This file is the red-team record. This pass is P entry 1.
4. Process contract tests were upgraded to run the scripts and tools (see Pass 2 and `core/tests/tracey_process_contract.rs`).

## Pass 2 — 2026-12-01 (afternoon, America/Chicago)

Challenges:

1. Adding rules without behavior tests would drop T/R. At 110/121, T/R cannot reach 0.95 unless the 11 rules with no behavior test also gain one.
2. `graph.lambda.shutdown-hook` said Lambda graphs "SHOULD" register a SIGTERM / extension Shutdown path with a "sub-second" drain bound. The tagged impl is the `GraphBuilder::build` Ctrl-C handler, and the default drain bound is 1 second when no timeout is set. "Sub-second" conflicts with the code.
3. Several limit rules used soft words (SHOULD, sub-second) without a number and a unit, so Nn/N was not 1.0.
4. Special terms (veto, park, incidence, spotlight) had only a short README table, not one glossary entry per term.
5. Linedance and explicit-core used SHOULD, but `core/src/actor_builder/pack.rs` already implements and tests both.

Resolutions:

1. Added `ss[impl]` / `ss[verify]` for every new `api.*` rule and for the previously untested product and process rules. Process tests now execute the file-size gate, nextest, Tracey validate, lcov merge fixtures, and fuzz target layout.
2. The rule now records the implemented Ctrl-C path and the 1 second default drain bound. Whether Lambda also needs a SIGTERM / extension Shutdown path is question 1 in `~/tmp/ss-v2v/SPEC-QUESTIONS.md`.
3. Limit rules now state a number and a unit (9900 and 256 ports, 20 seconds, 1,200 and 1,800 lines, 64 items, 256 KiB, 2048 cases, 1 second).
4. Added `docs/spec/glossary.md` with one meaning per special term.
5. Those two rules now use MUST, matching the packer and its tests.

No remaining rule-to-rule conflict was recorded in this pass (`Cf = 0`). Open design intent is listed in SPEC-QUESTIONS.md, not written as a guessed MUST.
