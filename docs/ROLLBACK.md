# Rollback procedure: steady_state and cargo-steady-state

This procedure removes a bad release from use. The crates are libraries and a
code generator on crates.io. There is no server to roll back. A rollback
stops new builds from picking the bad version, and gives users a fixed version.

Owner: the crates.io owner of `steady_state` and `cargo-steady-state` (Nathan Tippy).

## When to use this procedure

Use it when a published version has one of these faults:

- A test in `./pre-publish.sh` fails on the published tag.
- A user reports data loss, a hang at shutdown, or a panic in framework code.
- `cargo audit` reports a High or Critical advisory in a dependency of the release.

## Procedure

1. Record the bad version, for example `0.4.0`, and the last good version, for example `0.3.1`.
2. Run `cargo search steady_state --limit 1` and confirm that the bad version is the newest one.
3. Yank the bad version of each crate: `cargo yank --version 0.4.0 steady_state` and `cargo yank --version 0.4.0 cargo-steady-state`. A yank stops new lock files from selecting the version. It does not delete the version.
4. Run `cargo search steady_state --limit 1` again and confirm that crates.io shows the yank.
5. On `main`, run `git revert` for each commit that caused the fault. Do not rewrite history on `main`.
6. Increase the patch version in `core/Cargo.toml` and `cargo-steady-state/Cargo.toml`, for example to `0.4.1`.
7. Run `./pre-publish.sh` with no skips. Continue only if it exits 0 and the warning gate shows 0/0.
8. Run `cargo publish --dry-run` for each crate. Continue only if both exit 0.
9. Publish the fixed version: `cargo publish -p steady_state`, then `cargo publish -p cargo-steady-state`.
10. Add a CHANGELOG entry that names the yanked version, the fault, and the fixed version.
11. Tell users in the GitHub release notes to run `cargo update -p steady_state`.

## Undo a yank

If step 3 was a mistake, run `cargo yank --undo --version <version> <crate>`.

## Rehearsal

A non-destructive rehearsal was run on 2026-12-27. See
`docs/ROLLBACK-REHEARSAL.md` for the date, each command, the exit status of
each step, and the finding that a rollback to 0.4.0 needs `ringbuf = "=0.6.0"`.
