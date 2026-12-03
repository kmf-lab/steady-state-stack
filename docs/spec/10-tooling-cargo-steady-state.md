# cargo-steady-state tooling

**Who should read this:** Contributors to the CLI/codegen crate.

**See also:** `cargo-steady-state/src/`, CHANGELOG **Unreleased** / **0.3.1** tooling section.

---

ss[tooling.cargo-driver-strings]

Generated actors MUST emit waits per the current driver contract:

- **Single lane:** `wait_avail` / `wait_vacant`.
- **Multi-lane OnEvent with no third field** (ready count defaults to 1): `wait_for_index!(actor.wait_avail_index(&mut name_rx, &index_wait_counts_uniform_usize(threshold, GIRTH)) => name_idx)`.
- **Multi-lane OnEvent/OnCapacity with a third field** (percent or explicit count): deprecated `wait_*_bundle` (K-of-N). Generated `internal_behavior` carries `#[allow(deprecated)]`.
- **Multi-lane OnCapacity with no third field:** full-girth `wait_vacant_bundle`. MUST NOT map to `wait_vacant_index`.
- MUST NOT emit `wait_avail_vacant_index`.

**Tier:** 0 (CLI impl)

---

ss[tooling.cargo-percent-parse]

`extract_percent` and bundle percent parsing MUST handle decimal edge cases without panicking on short driver vectors. Ready counts from percent or explicit third fields MUST clamp to `[1, girth]`.

**Tier:** 0

---

ss[tooling.cargo-bundle-codegen]

CapacityDriven / EventDriven bundle codegen MUST NOT read past the end of the driver vector (use `v.get(1)` / `v.get(2)`; no `v[2]` when len == 2). Suffix actors MUST match `display_name` + `display_suffix` (formal name), not the bare display name against a unified node id.

**Tier:** 0

---

ss[tooling.cargo-capacity-driven]

`build_driver_block` MUST cover `AtMostEvery`, `Other`, and `AtLeastEvery` + `EventDriven` combinations used in production templates. `await_for_all_or_proceed_upon!` MUST stay within 5 futures (nest extras in `wait_for_all!` with a warning).

**Tier:** 1

---

ss[tooling.dot-reader-bound]

The DOT reader MUST refuse a file whose brace depth, outside comments and quoted or HTML labels, is greater than 8. The reader MUST return an error and MUST NOT call the parser on that file. This bound exists because the DOT parser can run without returning on nested braces. All project DOT files in this repository have a brace depth of 2 or less.

**Tier:** 1

---

ss[tooling.cargo-index-wait]

For multi-lane OnEvent with no third field, codegen MUST emit `wait_for_index!`, `wait_avail_index`, and `index_wait_counts_uniform_usize`. For percent, explicit K-of-N, and full-girth OnCapacity, codegen MUST keep the deprecated `wait_*_bundle` calls.

**Tier:** 1

---

## Requirement index

| ID | Summary | Tier |
|----|---------|------|
| `tooling.cargo-driver-strings` | Driver string emission | 0 |
| `tooling.cargo-percent-parse` | Percent parsing | 0 |
| `tooling.cargo-bundle-codegen` | Safe bundle codegen | 0 |
| `tooling.cargo-capacity-driven` | CapacityDriven blocks | 1 |
| `tooling.cargo-index-wait` | Index wait emission | 1 |
| `tooling.dot-reader-bound` | DOT reader refuses brace depth greater than 8 | 1 |
