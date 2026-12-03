# Local patch of the `aeron` crate

Upstream: `aeron` 0.2.0 (Apache-2.0), crates.io. This copy is used through `[patch.crates-io]`
in the workspace `Cargo.toml`.

Change: `src/concurrent/agent_runner.rs`, `AgentRunner::run`. The upstream code locked the
conductor mutex in the `match` scrutinee, so the guard lived through the idle sleep. The
conductor thread held the lock for nearly all of its time. Client calls such as
`add_exclusive_publication` waited from 0.2 s to 10 s on an idle machine. The patch ends the
guard before the idle sleep.

Remove this copy when a released `aeron` (or the project fork) contains the same change.
Published `steady_state` crates ignore `[patch]`, so downstream users need the upstream fix.
