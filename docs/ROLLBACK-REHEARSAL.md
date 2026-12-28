# Rollback rehearsal log: steady_state 0.4.1

- **Date:** 2026-12-27 (America/Chicago, CST)
- **Procedure rehearsed:** `docs/ROLLBACK.md` (11 numbered steps)
- **Scenario:** 0.4.1 is treated as the bad version and 0.4.0 (commit `8ea852e`) as the last good version.
- **Where:** WSL `UbuntuRescue` on DESKTOP-BP6PHOP, repository `/home/user/git/steady-state-stack` on `main` at `1d658f2`, rustc 1.100.1.
- **Non-destructive:** no `cargo yank`, `cargo publish`, `git revert`, tag, commit, or push ran. The yank and publish steps were rehearsed as a dry run only, because a yank changes crates.io and 0.4.1 is not published yet (`cargo search` shows 0.4.0 as the newest version).

## Steps and exit status

| # | Procedure step | Command run in the rehearsal | Observed result | Exit status |
|---|----------------|------------------------------|-----------------|-------------|
| 1 | Record the bad version and the last good version | `grep -m1 '^version' core/Cargo.toml cargo-steady-state/Cargo.toml`; `git rev-parse --short HEAD` | Both manifests say `0.4.1`; HEAD `1d658f2`. Bad = 0.4.1, last good = 0.4.0. | 0 |
| 2 | Confirm the newest version on crates.io | `cargo search steady_state --limit 1`; `cargo search cargo-steady-state --limit 1` | `steady_state = "0.4.0"`, `cargo-steady-state = "0.4.0"`. 0.4.1 is not on crates.io, so there is nothing to yank today. | 0, 0 |
| 3 | Yank the bad version (dry run) | Not executed. Command checked: `cargo yank --help`. Planned commands: `cargo yank --version 0.4.1 steady_state` and `cargo yank --version 0.4.1 cargo-steady-state`. | `cargo yank` takes `--version <VERSION>` and `--undo`, and has no dry-run option, so the yank itself was not run. | 0 (help only; yank not run) |
| 4 | Confirm the yank on crates.io | Not executed, because step 3 was not run. | Not applicable in this rehearsal. | not run |
| 5 | Return to the last good code | `git worktree add --detach /tmp/sss9-rollback-040 8ea852e` (a temporary worktree; `main` is not changed) | `HEAD is now at 8ea852e`; `core/Cargo.toml` says `version = "0.4.0"`. | 0 |
| 5a | Build the last good code (first try) | `cargo check --workspace --all-targets` in the worktree | Failed: `error[E0277]: the trait bound R: Clone is not satisfied` in `async-ringbuf 0.4.0`, because `Cargo.lock` is gitignored and the fresh worktree resolved `ringbuf 0.6.1`. | 101 |
| 5b | Pin `ringbuf` to 0.6.0, as 0.4.1 does | `cargo update -p ringbuf --precise 0.6.0` | `Downgrading ringbuf v0.6.1 -> v0.6.0` | 0 |
| 5c | Build the last good code again | `cargo check --workspace --all-targets --locked` | `Finished dev profile`. The only warnings are the 3 sponsor-banner lines of the 0.4.0 build script. | 0 |
| 5d | Test the last good code | `cargo test -p steady_state --lib --locked` | `test result: ok. 1135 passed; 0 failed; 8 ignored` | 0 |
| 6 | Increase the patch version | Not executed (would change the release manifests). | Not applicable in this rehearsal. | not run |
| 7 | Run `./pre-publish.sh` | Not executed (full release gate; not part of a non-destructive rehearsal). | Not applicable in this rehearsal. | not run |
| 8 | `cargo publish --dry-run` | Not executed. | Not applicable in this rehearsal. | not run |
| 9 | Publish the fixed version | Not executed (changes crates.io). | Not applicable in this rehearsal. | not run |
| 10 | CHANGELOG entry | Not executed. | Not applicable in this rehearsal. | not run |
| 11 | Tell users to update, and pin users to the last good version | Consumer crate with `steady_state = "=0.4.0"`: `cargo metadata`, then `cargo check` | Resolved `steady_state 0.4.0`. The first `cargo check` failed (exit 101) with the same `ringbuf 0.6.1` error. After adding `ringbuf = "=0.6.0"` and `cargo update -p ringbuf --precise 0.6.0` (exit 0), `cargo check` exit 0 and `cargo run` exit 0. | 0 after the `ringbuf` pin |
| C1 | Clean up | `git worktree remove --force /tmp/sss9-rollback-040`; `rm -rf /tmp/sss9-pin-check` | Worktree list shows only `/home/user/git/steady-state-stack 1d658f2 [main]`. | 0 |

## Timing

- Worktree create plus the first (failed) check of 0.4.0: 93 s.
- `ringbuf` pin, 0.4.0 check, and 0.4.0 library tests: about 2 min of build and 79 s of tests.
- Consumer pin check, including the failed first try: 83 s, then 71 s for the pinned retry.
- Total hands-on rehearsal time: about 10 minutes, not counting two `cargo-steady-state` test runs that were stopped (see below).

## Findings

1. **Rolling back to 0.4.0 needs `ringbuf = "=0.6.0"`.** `Cargo.lock` is gitignored, and `ringbuf 0.6.1` on crates.io breaks `async-ringbuf 0.4.0`. A fresh checkout of 0.4.0, and a consumer that pins `steady_state = "=0.4.0"`, both resolve `ringbuf 0.6.1` and fail to compile. With `ringbuf` pinned to 0.6.0, both build. A real rollback to 0.4.0 must tell users to add `ringbuf = "=0.6.0"`, or the fix must be released as a new patch version (steps 6–9 of the procedure), which is the path the procedure already prefers.
2. The `cargo-steady-state` tests of 0.4.0 were not used as evidence. `cargo test --workspace` and `cargo test -p cargo-steady-state --bins` spent more than 10 minutes in `cargo install sccache`, started by the generated-project build tests (`RUSTC_WRAPPER=sccache`), and were stopped. `test_unnamed1_project` failed in the first of those runs. This is a test-environment issue of the rehearsal machine, not a rollback step.

## Recovery verification

- The last good version 0.4.0 builds (`cargo check --workspace --all-targets --locked`, exit 0) and its library tests pass (1135 passed, 0 failed) when `ringbuf` is 0.6.0.
- A consumer pinned to `steady_state = "=0.4.0"` builds and runs with `ringbuf = "=0.6.0"`.
- `main` stayed at `1d658f2`. No tag, commit, push, yank, or publish was made. The temporary worktree and the temporary consumer crate were removed.
