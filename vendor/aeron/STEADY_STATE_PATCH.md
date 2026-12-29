# steady_state_aeron: patched fork of the `aeron` crate

This fork is kept for reference only; `steady_state` 0.4.1 depends on mainline `aeron` 0.2.0 from crates.io.

Upstream: `aeron` 0.2.0 (Apache-2.0), from https://github.com/rafalpiotrowski/aeron-rs
at commit `a99fc8c7899e8d8c2428d217cbe4aae88c9b2661`. Original copyright: Copyright 2020
UT OVERSEAS INC. The original authors are listed in `Cargo.toml`, and the full license is
in `LICENSE`.

Modified by the Steady State project (https://github.com/kmf-lab/steady-state-stack).
This fork is packaged as `steady_state_aeron` 0.2.1. `steady_state` depends on it under the
name `aeron`, so existing `aeron::` imports are unchanged.

Changes:

- `src/concurrent/agent_runner.rs`, `AgentRunner::run`. The upstream code locked the
  conductor mutex in the `match` scrutinee, so the guard lived through the idle sleep. The
  conductor thread held the lock for nearly all of its time. Client calls such as
  `add_exclusive_publication` waited from 0.2 s to 10 s on an idle machine. The patch ends the
  guard before the idle sleep.
- `src/lib.rs`: added `#![allow(warnings)]` for warnings inherited from upstream.
- Packaging: renamed the crate, updated its metadata, and added this notice and the license.

Licensed under the Apache License, Version 2.0. See `LICENSE`.
