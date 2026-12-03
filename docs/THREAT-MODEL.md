# Threat model: steady_state 0.4.0

- **Date:** 2026-12-03 (America/Chicago). Written against the commit that adds this revision.
- **Author:** Grok Bot (automated), from the repository facts. No named person has reviewed the controls.
- **Status:** Draft. Each item marked **ASSUMED** waits for Nathan Tippy to confirm it.
- **Scope:** the `steady_state` library (`core/`) and the `cargo-steady-state` tool. It does not cover the programs that embed them.

## What this crate is

`steady_state` is a library crate. It is used in any number of applications, in any number of ways. That is a confirmed fact (Nathan Tippy, 2026-12-03). Tenancy, trust of the operator, and network exposure are choices of the embedding application and of the operating system. They are not facts about this crate.

The crate has no tenant type, no tenant identifier, and no access check that names a tenant (`rg -n tenant core/src` finds none). It therefore cannot declare itself single-tenant, and it cannot offer a cross-tenant refusal test. Under V2V 2.3 §9.3, `St = 0` and `Ti = 0`, so the cap `security.no_isolation_test` applies (Security at most 6.9).

## What the crate guarantees

These hold for every embedder, including one that runs several applications or several tenants in one process:

- A channel carries only the bytes that a sender on that channel writes. Two channels built separately do not share a ring buffer.
- Persistent state is stored only at the file path the embedder passes to `new_persistent_state`. A file that does not parse is ignored and the default is used.
- The telemetry HTTP handler does not read files from the request path. Unknown paths return 404. The `/set` route changes nothing.
- An Aeron message that is not larger than the subscriber's payload channel is completed. A larger message is discarded, with a rate-limited error log, and the stream continues.
- The DOT reader refuses a file whose brace depth (outside comments, quotes, and HTML labels) is greater than 8, so the parser is not called on that input.
- `cargo audit` must exit 0 in `pre-publish.sh` before a release.

## What the crate does not guarantee

These are not security boundaries of the crate. An embedder that places more than one tenant, or more than one application, in one process must provide its own isolation, or accept that there is none.

- **Actor or graph isolation inside one process is not a security boundary.** Two `Graph` values in one process have separate channel buffers and separate actor lists, but they share the process address space. A bug, an `unsafe` block, or code that the embedder writes can read or write the other graph's memory. This crate does not refuse, or even see, such access.
- **Shared process memory and process-wide state.** The logger (`RUST_LOG`, the flexi_logger handle), telemetry bind address and port (`TELEMETRY_SERVER_IP`, `TELEMETRY_SERVER_PORT`, default `0.0.0.0:9900`), environment variables, cgroup reads, and process-wide counters (for example the Aeron oversize-discard log counter) are shared by every graph in the process.
- **No authentication or encryption** on the telemetry server or on Aeron IPC/UDP. Any peer that can reach those endpoints can read telemetry or inject Aeron messages.
- **No integrity check** on persistent state files. A change to a valid file is not detected.
- **No secret store.** The crate does not keep credentials. If an embedder puts secrets in messages, logs, actor names, or telemetry labels, this crate will move or display them as ordinary bytes and names.

A test that two graphs do not share a channel object would only repeat the data-structure contract. It would not show that tenant A cannot read tenant B's data, so it is not scored as `Ti`. No such test is added.

## Assumptions

Confirmed: the crate is a library used in any number of applications in any number of ways.

The following remain **ASSUMED, awaiting Nathan's confirmation**:

1. The four stakeholder groups below are the right ones to list for this library.
2. When the crate is used with Aeron, the embedder treats the media driver and its peers as a trusted network or the same host, or accepts TM-3.
3. DOT files given to `cargo-steady-state` are treated as source code that the embedder trusts, or the embedder accepts TM-5.
4. TM-1 (default telemetry bind) is owned by Nathan Tippy, with review by 2027-03-02, unless he names another owner or date.

## Stakeholders and what each fears

**Builders** (developers who embed the library). They fear a bug that breaks their program, a vulnerable dependency, and a release that cannot be rolled back. They also fear that the crate is taken to be a tenant-isolation layer when it is not. Controls: tests, mutants, fuzz targets, `cargo audit`, `docs/ROLLBACK.md`, and this document.

**Users** (operators who run those programs). They fear an open telemetry port, a stalled stream, a flooded log, and a corrupted state file. They fear that two workloads in one process can see each other's data. Controls: see the boundaries below. Isolation between workloads is the embedder's job.

**Data subjects** (people whose data passes through a graph). The library does not interpret message content. It moves bytes and does not copy them for any other purpose. They fear that telemetry shows their data, or that another tenant in the same process can reach it. Telemetry carries counts, names, and timing, not message bytes. `/graph.dot`, `/config`, and `/metrics` show actor names, channel names, and rates. Cross-tenant isolation is not provided.

**Governments and agencies** (regulators, and the owners of the crates.io supply chain). They fear a release with a known vulnerability, or a claim of isolation that the crate does not keep. Control: `cargo audit` must exit 0 in `pre-publish.sh`. This model does not claim tenant isolation.

## Assets
- The availability of a graph that an embedder starts.
- The actor graph and the metric data that telemetry shows.
- State files that actors persist, at paths the embedder chooses.
- The integrity of the messages that pass through Aeron streams.
- The published crates and their dependency tree.

## Boundaries, threats, controls

Each control points to code and a test. "Test" means a test in the repository that runs in `pre-publish.sh`.

### B1. Telemetry HTTP server (network)
- **Threat:** a network peer reads the actor graph and metrics, sends malformed or huge requests, tries to read files by path traversal, or opens many connections. In a shared process, one listener is shared by every graph that enables the server.
- **Controls that exist:**
  - Every route returns bytes built into the binary. The handler never opens a file for a request. Code: `core/src/telemetry/metrics_server_http.rs`.
  - Unknown paths get 404. The handler reads at most 1,024 bytes of a request.
  - The `/set` route changes nothing.
  - The only disk write is `logs/graph.dot`. It happens at most once in 10 seconds.
- **Tests:** `metrics_server_security_tests.rs` (traversal and unknown paths get 404 and no file bytes, other methods do not change state, garbage requests do not panic). `telemetry_bind_default_is_pinned` in `core/src/steady_config.rs`. The fuzz target `telemetry_http` runs the handler on random requests.
- **Residual risks:**
  - **TM-1 (Medium, open): the default bind address is `0.0.0.0:9900`.** Any peer that can reach the host can read the telemetry. There is no login. Responses send `Access-Control-Allow-Origin: *`, so any web page in a browser on that network can read them.
    - *What it is:* an open read-only listener by default.
    - *Why the fix waits, and what ends the wait:* the default is a product decision for the crate and for each embedder. A change to `127.0.0.1` stops remote viewing and Prometheus scraping unless `TELEMETRY_SERVER_IP` is set. It ends when the owner decides.
    - *Control while open:* the embedder sets `TELEMETRY_SERVER_IP=127.0.0.1`, or a firewall closes the port.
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
  - **TM-3 (Medium):** Aeron IPC and UDP in this library have no authentication or encryption. Any peer that can publish to the channel can inject messages. The embedder must keep the channel on a trusted network, or accept this risk (assumption 2).
  - **TM-4 (Low):** each new session id allocates one defrag buffer of the payload channel size. A peer that uses many session ids can use much memory. There is no limit on the session count.
  - Log-flood: closed for the discard messages by the rate limit. Other log lines on this path are not rate-limited. The drop counter is process-wide.

### B3. DOT files and the command line (`cargo-steady-state`)
- **Threat:** a crafted DOT file makes the tool crash, or puts hostile text into generated code.
- **Controls that exist:** the DOT reader returns errors for bad input. Fuzz target `dot_project_model` runs it. The reader refuses brace depth greater than 8 before it calls the parser (`dot_input.rs`, rule `tooling.dot-reader-bound`). The fuzz campaign of 2026-12-02 found two inputs that hung `dot-parser` 0.6.1 for more than 5 seconds (95 and 15 unclosed braces). Those inputs are now refused in well under 200 ms.
- **Residual risk (TM-5, Low):** the tool writes names from the DOT file into generated Rust code. Treat DOT files as trusted source (assumption 3). No test asserts that hostile names are refused. A Pest hang that does not come from brace depth is still possible at depth 8 or less; no such input is known.

### B4. Persistent state files
- **Threat:** a file that is corrupt, or changed by someone with write access. If two embedders choose the same path, they share the file; the crate does not lock tenants apart.
- **Controls that exist:** `new_persistent_state` ignores a file that does not parse and starts from the default. Code: `core/src/state_management.rs`. Fuzz target `persistent_state`.
- **Residual risk (TM-6, Low):** there is no integrity check. A change to a valid file is not detected. File permissions are the operating system's job, or the embedder's. There is no tamper-detection test.

### B5. `RUST_LOG`
- **Threat:** a hostile value for the variable. The logger is process-wide, so one embedder's setting applies to every graph in the process.
- **Controls that exist:** the parser returns a log level for any text. Fuzz target `rust_log_spec`.

### B6. Dependencies and supply chain
- **Threat:** a dependency with a known vulnerability, or one that nobody maintains.
- **Controls that exist:** `pre-publish.sh` runs `cargo audit` and stops on a failure. Last recorded run on 2026-12-03 (log `prepublish-kmf-main-2311.log`): 323 crates, 0 vulnerabilities. `rustls` is pinned to 0.23.46, which holds the fixes for RUSTSEC-2026-0346 to 0349.
- **Residual risks:**
  - **TM-7 (Low):** 4 crates are unmaintained: `basic-toml`, `chrono`, `humantime`, `memmap`. These are warnings, not vulnerabilities.
  - There are 50 direct dependencies.
  - `cargo audit` runs in `pre-publish.sh` and not in the GitHub CI workflow. A new advisory between releases is not caught.

### B7. Lambda mode
- **Threat:** a hostile reply from the runtime API.
- **Controls that exist:** the endpoint comes from `AWS_LAMBDA_RUNTIME_API`, which the Lambda environment sets when this mode is used. Code: `core/src/lambda_runtime_api.rs`. Unit tests use a local listener.
- **Residual risk:** none beyond the environment the embedder gives this mode.

### B8. Unsafe code
- **Threat:** memory errors, including reads or writes that cross graph or tenant data in the same process.
- **Controls that exist:** 43 uses of `unsafe` in 16 non-test files (`rg -c unsafe core/src`). They are in the channel, stream and executor code. The test suite, 496 mutants and the fuzz targets run through them.
- **Residual risk (TM-8, Low):** the `unsafe` code is not run under Miri or a sanitizer. `unsafe` is one reason that two graphs in one process are not a security boundary.

## Open findings

No High or Critical finding is open. TM-1 and TM-3 are Medium.

## What this document does not have
- No secret inventory. The library stores no secrets itself. This has not been checked by a person.
- No dated red-team report of the running system. `docs/spec/red-team.md` covers the spec only.
- No test that a change to stored data is detected (TM-6).
- No cross-tenant isolation test, and no single-tenant declaration, for the reasons at the top of this file (`Ti = 0`, `St = 0`).
- No named person has chosen the control for each boundary (rubric cap `security.automated_red_team`).
