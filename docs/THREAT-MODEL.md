# Threat model: steady_state 0.4.0

- **Date:** 2026-12-02 (America/Chicago). Written against the commit that adds this file.
- **Author:** Grok Bot (automated), from the repository facts. No named person has reviewed it.
- **Status:** Draft. Each item marked **ASSUMED** waits for Nathan Tippy to confirm it.
- **Scope:** the `steady_state` library (`core/`) and the `cargo-steady-state` tool. It does not cover the programs that users build with them.

## Single-tenant declaration

`steady_state` is single-tenant. **ASSUMED, awaiting Nathan's confirmation.**

Reason: the library runs inside one operating-system process for one application. One graph of actors belongs to one owner. No code stores data for more than one tenant. The channels, the state files and the telemetry data all belong to the process that created them. Tenant isolation is the job of the application and the operating system. So a cross-tenant test does not apply.

Check: `rg -n "tenant" core/src` finds no tenant concept in the code.

## Assumptions

All of these are **ASSUMED, awaiting Nathan's confirmation**:
1. One application per process. The operator who starts the process is trusted.
2. Network exposure is set by the operator. The operator chooses the telemetry bind address and the Aeron channel.
3. The Aeron media driver and its peers are on a trusted network or on the same host.
4. DOT files, state files and environment variables come from the operator.
5. The four stakeholders are as listed in the next section.

## Stakeholders and what each fears

**Builders** (developers who build with the library). They fear a bug in the library that breaks their program, a vulnerable dependency, and a release that cannot be rolled back. Controls: tests, mutants, fuzz targets, `cargo audit`, `docs/ROLLBACK.md`.

**Users** (operators who run those programs). They fear an open telemetry port, a stalled stream, a flooded log, and a corrupted state file. Controls: see the boundaries below.

**Data subjects** (people whose data passes through a graph). The library does not read message content. It moves bytes and never copies them for any other purpose. They fear that telemetry shows their data. Telemetry carries counts, names and timing, not message bytes. `/graph.dot`, `/config` and `/metrics` show actor names, channel names and rates.

**Governments and agencies** (regulators, and the owners of the crates.io supply chain). They fear a release with a known vulnerability. Control: `cargo audit` must exit 0 in `pre-publish.sh`.

## Assets
- The availability of the running graph.
- The actor graph and the metric data that telemetry shows.
- State files that actors persist.
- The integrity of the messages that pass through Aeron streams.
- The published crates and their dependency tree.

## Boundaries, threats, controls

Each control points to code and a test. "Test" means a test in the repository that runs in `pre-publish.sh`.

### B1. Telemetry HTTP server (network)
- **Threat:** a network peer reads the actor graph and metrics, sends malformed or huge requests, tries to read files by path traversal, or opens many connections.
- **Controls that exist:**
  - Every route returns bytes built into the binary. The handler never opens a file for a request. Code: `core/src/telemetry/metrics_server_http.rs`.
  - Unknown paths get 404. The handler reads at most 1,024 bytes of a request.
  - The `/set` route changes nothing.
  - The only disk write is `logs/graph.dot`. It happens at most once in 10 seconds.
- **Tests:** `metrics_server_security_tests.rs` (traversal and unknown paths get 404 and no file bytes, other methods do not change state, garbage requests do not panic). `telemetry_bind_default_is_pinned` in `core/src/steady_config.rs`. The fuzz target `telemetry_http` runs the handler on random requests.
- **Residual risks:**
  - **TM-1 (Medium, open): the default bind address is `0.0.0.0:9900`.** Any peer that can reach the host can read the telemetry. There is no login. Responses send `Access-Control-Allow-Origin: *`, so any web page in a browser on that network can read them.
    - *What it is:* an open read-only listener by default.
    - *Why the fix waits, and what ends the wait:* the default is a product decision. A change to `127.0.0.1` stops remote viewing and Prometheus scraping unless the operator sets `TELEMETRY_SERVER_IP`. It ends when the owner decides.
    - *Control while open:* the operator sets `TELEMETRY_SERVER_IP=127.0.0.1`, or a firewall closes the port.
    - *Owner of the risk:* Nathan Tippy. **ASSUMED, awaiting Nathan's confirmation.**
    - *Date after which it is not accepted:* 2027-03-02.
    - *Recommendation:* make `127.0.0.1` the default.
    This is Medium, so the rubric does not require the five parts. They are written here so the risk is on record.
  - **TM-2 (Low):** there is no limit on the number of open connections. Each connection gets one task.

### B2. Aeron and distributed input (network or shared memory)
- **Threat:** a peer sends fragments that are out of order, too large, or from many sessions.
- **Controls that exist:** rules `distributed.defrag-progress` and `distributed.defrag-oversize`. A message larger than the payload channel is discarded and the stream continues. A fragment is never cut. Fragments without a begin fragment are skipped. Code: `core/src/distributed/aqueduct_stream_tx.rs`. The discard log is rate-limited: it writes at the 1st, 2nd, 4th, 8th discard and so on, so 1,000,000 discards write 20 lines (`should_log_drop`).
- **Tests:** `aqueduct_defrag_stall_tests.rs`, `drop_log_is_logarithmic`, and the fuzz target `aeron_fragments`.
- **Residual risks:**
  - **TM-3 (Medium):** Aeron IPC and UDP in this library have no authentication or encryption. Any peer that can publish to the channel can inject messages. Control: keep the channel on a trusted network (assumption 3).
  - **TM-4 (Low):** each new session id allocates one defrag buffer of the payload channel size. A peer that uses many session ids can use much memory. There is no limit on the session count.
  - Log-flood: closed for the discard messages by the rate limit. Other log lines on this path are not rate-limited.

### B3. DOT files and the command line (`cargo-steady-state`)
- **Threat:** a crafted DOT file makes the tool crash, or puts hostile text into generated code.
- **Controls that exist:** the DOT reader returns errors for bad input. Fuzz target `dot_project_model` runs it.
- **Controls added 2026-12-02:** the reader refuses brace depth greater than 8 before it calls the parser (`dot_input.rs`, rule `tooling.dot-reader-bound`). The fuzz campaign of 2026-12-02 found two inputs that hung `dot-parser` 0.6.1 for more than 5 seconds (95 and 15 unclosed braces). Those inputs are now refused in well under 200 ms.
- **Residual risk (TM-5, Low):** the tool writes names from the DOT file into generated Rust code. Treat DOT files as trusted source (assumption 4). No test asserts that hostile names are refused. A Pest hang that does not come from brace depth is still possible at depth 8 or less; no such input is known.

### B4. Persistent state files
- **Threat:** a file that is corrupt, or changed by someone with write access.
- **Controls that exist:** `new_persistent_state` ignores a file that does not parse and starts from the default. Code: `core/src/state_management.rs`. Fuzz target `persistent_state`.
- **Residual risk (TM-6, Low):** there is no integrity check. A change to a valid file is not detected. File permissions are the operating system's job. There is no tamper-detection test.

### B5. `RUST_LOG`
- **Threat:** a hostile value for the variable.
- **Controls that exist:** the parser returns a log level for any text. Fuzz target `rust_log_spec`. The variable comes from the operator.

### B6. Dependencies and supply chain
- **Threat:** a dependency with a known vulnerability, or one that nobody maintains.
- **Controls that exist:** `pre-publish.sh` runs `cargo audit` and stops on a failure. Last run on 2026-12-02: 323 crates, 0 vulnerabilities. `rustls` is pinned to 0.23.46, which holds the fixes for RUSTSEC-2026-0346 to 0349.
- **Residual risks:**
  - **TM-7 (Low):** 4 crates are unmaintained: `basic-toml`, `chrono`, `humantime`, `memmap`. These are warnings, not vulnerabilities.
  - There are 50 direct dependencies.
  - `cargo audit` runs in `pre-publish.sh` and not in the GitHub CI workflow. A new advisory between releases is not caught.

### B7. Lambda mode
- **Threat:** a hostile reply from the runtime API.
- **Controls that exist:** the endpoint comes from `AWS_LAMBDA_RUNTIME_API`, which the AWS environment sets (assumption 4). Code: `core/src/lambda_runtime_api.rs`. Unit tests use a local listener.
- **Residual risk:** none beyond a trusted environment.

### B8. Unsafe code
- **Threat:** memory errors.
- **Controls that exist:** 43 uses of `unsafe` in 16 non-test files (`rg -c unsafe core/src`). They are in the channel, stream and executor code. The test suite, 496 mutants and the fuzz targets run through them.
- **Residual risk (TM-8, Low):** the `unsafe` code is not run under Miri or a sanitizer.

## Open findings

No High or Critical finding is open. TM-1 and TM-3 are Medium.

## What this document does not have
- No secret inventory. The library stores no secrets itself. This has not been checked by a person.
- No dated red-team report of the running system. `docs/spec/red-team.md` covers the spec only.
- No test that a change to stored data is detected (TM-6).
- No named person has chosen the control for each boundary (rubric cap `security.automated_red_team`).
