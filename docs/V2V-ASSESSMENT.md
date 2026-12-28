# V2V assessment: steady_state 0.4.1 (2026-12-27)

- Rubric: V2V 2.3, rubric `v2v-judge/5`. `St` follows the updated §9.3 in `eclipse-terra-arch/docs/v2v/SKILL.md` (`v2v-wave-1`, `654e799`/`fca748f`): `St = 1` when the threat model declares single-tenant, or an in-process library with no tenant model or multi-tenant data store, with a reason, and no code stores data for more than one tenant.
- Math: `eclipse-terra-arch/docs/v2v/score.sh` (Bash). No Python ran.
- Commit scored: the 0.4.1 commit on `main` that carries this file, after `1d658f2`. Previous official score: the 2026-12-03 library threat-model revision after `1b227c8`, **7.9 C**.
- Scored: 2026-12-27 (America/Chicago, CST).
- Judge: Grok Bot (automated). Signer: Nathan Tippy (owner), 2026-12-27, for ADR 006, the failure model, and `docs/THREAT-MODEL.md`.

## Result

**Official overall: 8.7, tier B.** The company bar is B (8.0).

**8.8, tier B**, once a `kmf-lab` admin enables branch protection on `main` requiring the `build` status check. `tracey` runs inside the `build` job of `.github/workflows/rust.yml`, so `build` is the only required check needed. That lifts `tracey.not_required_check` (Tracey 9.4 to 10.0) and sets Properties `Z = 1` (8.0 to 9.0). The `nathantippy` account has write, not admin, on `kmf-lab/steady-state-stack`, so an admin must make this change.

| Dimension | Weight | Previous official (7.9 C) | 0.4.1 |
|---|---:|---:|---:|
| Tracey | 14 | 9.4 | 9.4 (10.0 with branch protection) |
| Spec | 13 | 9.0 | 9.0 |
| Security | 12 | 6.9 | **8.0** |
| SubsystemsDesign | 11 | 8.2 | **10.0** |
| Properties | 10 | 8.0 | 8.0 (9.0 with branch protection) |
| SystemsDesign | 9 | 7.0 prov. | **8.0** |
| Coverage | 9 | 8.8 | 8.8 |
| Mutants | 8 | 9.4 | 9.4 |
| DeliveryPipeline | 7 | 7.0 | **8.0** |
| Fuzz | 7 | 7.0 | 7.0 |
| **Overall** | | **7.9 C** | **8.7 B** (**8.8 B** with branch protection) |

**Weighted mean:** 8.7. No overall cap binds: `security.no_isolation_test` does not apply under `St = 1`, `systems.unjustified_heavy` is lifted by the `Heavy choice:` record, and no cell is below 7.0.

## Report block

```
Tier: B (8.7) · Mode: deep · 8.8 B once main branch protection requires the build check
Cells: Tracey 9.4 · Spec 9.0 · Security 8.0 · Subsystems 10.0 · Properties 8.0
       Systems 8.0 · Coverage 8.8 · Mutants 9.4 · Pipeline 8.0 · Fuzz 7.0
Not applicable: Ti (St = 1, in-process library with no tenant model)
Caps: tracey.not_required_check (9.4); mutants.manual_run (9.5); mutants.partial_run (9.4)
Lifted: security.no_isolation_test (St = 1); security.automated_red_team (owner accepted B1-B8);
        systems.unjustified_heavy (Heavy choice: many_dependencies record; 30 active direct deps)
Dead and unbalanced cells: none
Missing evidence: Mutants (all reachable mutants, not only Stage-1); Fuzz (a required or
      scheduled campaign); branch protection on main (needs a kmf-lab admin)
Weakest: Security · Action: none required for B; a kmf-lab admin enabling branch protection
      on main raises the overall to 8.8.
Spec: Cl/R = 149/149
Evidence: 0.4.1 working tree after 1d658f2 · scored 2026-12-27 · judge Grok Bot · signer Nathan Tippy
```

## Owner sign-offs (Nathan Tippy, 2026-12-27)

- **ADR 006** (`docs/arch/006-hard-to-undo-choices.md`): Accepted.
- **Failure model** (`docs/arch/failure-model.md`): Accepted.
- **Threat model** (`docs/THREAT-MODEL.md`): Accepted. Controls B1–B8 accepted; stakeholders are Builders, Users, Data subjects, and Governments/agencies; TM-1 owned by Nathan Tippy with review date 2027-03-02, and the default telemetry bind stays `0.0.0.0:9900`; TM-3 (Aeron peers on a trusted network, or the embedder accepts the risk) and TM-5 (DOT files treated as trusted source) confirmed; discard plus a rate-limited error log accepted as the contract for oversize Aeron messages.
- **Tenant isolation:** use `St = 1` in `docs/THREAT-MODEL.md` (section "No tenant model (in-process library)") and widen the §9.3 wording. TerraArch made the §9.3 change.

## Cell detail

### 1. Tracey (14): 9.4
- `tracey query validate`: 0 errors. `tracey query stale`: 0 stale rules. Unmapped gate: 93% mapped (3,083/3,307).
- Cap that remains: `tracey.not_required_check` (9.4). `main` has no branch protection. With it, Tracey is 10.0.

### 2. Spec (13): 9.0
- R = 149. Cl/R = 149/149. Unchanged.

### 3. Security (12): 8.0
- `docs/THREAT-MODEL.md` is dated 2026-12-27 and Accepted by the owner. Boundaries B1–B8 each name a control that exists (Bc/B = 8/8). No High or Critical finding is open (He = H).
- `St = 1`: the section "No tenant model (in-process library)" declares the crate an in-process library with no tenant model and no multi-tenant data store. `Ti` is not applicable, and `security.no_isolation_test` does not apply.
- `I = 1`: "Credential & Environment-Variable Inventory" lists the credentials (`GITHUB_TOKEN`, `CARGO_REGISTRY_TOKEN`; the runtime reads none) and the environment variables, with storage, owner, and rotation.
- `Td = 1`: `new_persistent_state` writes a SHA-256 sidecar `<file_path>.sha256` (`core/src/state_integrity.rs`, pure Rust). The tamper tests `tamper_of_persisted_json_is_detected_and_falls_back_to_default` and `tamper_of_sha256_sidecar_is_detected_and_falls_back_to_default` change stored bytes and assert that the change is detected.
- `security.automated_red_team` is lifted: the named owner accepted each control.
- `cargo audit`: 0 vulnerabilities.

### 4. SubsystemsDesign (11): 10.0
- The 9 soft-limit production files in `core/src` and `cargo-steady-state/src` were split into new modules.
- Size check (effective bytes, the smaller of the file bytes and 80 bytes per line): `files=150 hard=0 heavy=0 soft=0`. Formula 10.0. The largest production file is `core/src/dot_unify.rs` at 20,384 effective bytes, under 20,480.

### 5. Properties (10): 8.0
- `Y = 1`. 9.0 fails because `Z = 0` (no branch protection on `main`). With branch protection, Properties is 9.0.

### 6. SystemsDesign (9): 8.0
- ADR 000–006 and the failure model are Accepted.
- `core/Cargo.toml` has 30 active direct `[dependencies]` (5 optional). The 18 stale commented-out dependency lines were removed, so the rubric count is 30, not above 40.
- `docs/arch/006-hard-to-undo-choices.md` has the record `Heavy choice: many_dependencies` with a `Measured need:` line. `systems.unjustified_heavy` no longer applies.

### 7. Coverage (9): 8.8
- Unchanged. Production lines 15,582 / 17,492 = 0.8908; formula 8.77, rounded to 8.8.

### 8. Mutants (8): 9.4
- Unchanged. Caps `mutants.partial_run` (9.4) and `mutants.manual_run` (9.5) remain.

### 9. DeliveryPipeline (7): 8.0
- `RH = 1`: `docs/ROLLBACK-REHEARSAL.md` records a non-destructive rehearsal of the 11-step procedure in `docs/ROLLBACK.md` on 2026-12-27, with each command and exit status. `docs/ROLLBACK.md` links to it.
- Finding: rolling back to 0.4.0 needs `ringbuf = "=0.6.0"`, because `Cargo.lock` is gitignored and `ringbuf 0.6.1` breaks `async-ringbuf 0.4.0`.

### 10. Fuzz (7): 7.0
- Unchanged. `Qr = 0`, so 8.0 fails.

## Commands (repeat this score)

```bash
bash eclipse-terra-arch/docs/v2v/score.sh Tracey=9.4 Spec=9.0 Security=8.0 SubsystemsDesign=10.0 Properties=8.0 \
  SystemsDesign=8.0 Coverage=8.8 Mutants=9.4 DeliveryPipeline=8.0 Fuzz=7.0 \
  tracey.not_required_check mutants.manual_run mutants.partial_run
# Overall: 8.7  Tier: B

# With branch protection on main requiring the build check:
bash eclipse-terra-arch/docs/v2v/score.sh Tracey=10.0 Spec=9.0 Security=8.0 SubsystemsDesign=10.0 Properties=9.0 \
  SystemsDesign=8.0 Coverage=8.8 Mutants=9.4 DeliveryPipeline=8.0 Fuzz=7.0 \
  mutants.manual_run mutants.partial_run
# Overall: 8.8  Tier: B
```
