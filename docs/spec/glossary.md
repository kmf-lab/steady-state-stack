# Glossary

Each term below has one meaning in `docs/spec/` rule text. If a rule uses the
term, this is the meaning.

| Term | Meaning |
|------|---------|
| Actor | A scheduled unit with `run` (orchestration) and `internal_behavior` (domain logic). |
| Graph | The owned topology of actors and channels; started and stopped as one system. |
| Channel | A typed ring between a sender and a receiver, lazy until clone establishes it. |
| Bundle | A fixed-girth set of channels treated as parallel lanes. |
| Lane | One channel inside a bundle. |
| Girth | The const generic lane count `GIRTH` of a bundle. |
| Troupe | A set of packable actors that share one OS thread after start. |
| Dynamic troupe | A build-time bag of packable actors, split at `start` into at most `slots` OS troupes. |
| Slot | One OS thread the packer may create for packed actors. |
| Incidence | Build-time record of local channel ends and capacity, used as packing edges. |
| SoloAct | Schedule that gives an actor its own OS thread. |
| MemberOf | Schedule that places an actor in a troupe guard. |
| Veto | An actor vote that refuses shutdown while remaining work exists. |
| Liveliness | Shared shutdown and running state negotiated by graph voters. |
| Shadow | The pre-monitor actor handle (`SteadyActorShadow` / `SteadyContext`). |
| Spotlight | The in-loop monitor handle (`SteadyActorSpotlight`). |
| Park | The actor wait point where the future yields until a registered condition is ready. |
| Persist-before-park | The requirement to call `persist()` before returning to that wait point. |
| Dirty bit | StateGuard flag set on `DerefMut` and cleared on a successful `persist()`. |
| Aqueduct | The bridge that moves a stream between the graph and Aeron. |
| Media driver | The Aeron process that owns the transport. |
| Host bridge | Blocking inject and wait-output into a running lambda-mode graph. |
| Warm graph | One graph that lives for the Lambda sandbox lifetime across invokes. |
| StageManager | The test backplane that injects and observes messages without a full run loop. |
| `run` | Actor orchestration entry that owns the wait loop. |
| `internal_behavior` | Actor domain logic that tests can call without graph wiring. |
| Lazy channel | A channel blueprint that allocates only when `.clone()` establishes it on a thread. |
| Requirement | A testable MUST in this spec, marked `ss[id]`. |
| Tier 0 | A release-blocking requirement that needs an impl and a behavior test. |
| Tracey | The traceability tool that reads `.config/tracey/config.styx`. |
| Pack | The startup assignment of packable actors onto OS threads. |
| Kruskal packing | Union-find clustering of packable actors by channel capacity. |
| Linedance order | Producer-before-consumer poll order inside a packed sub-troupe. |
| Sub-troupe | One OS thread that the packer makes from a dynamic troupe at `start`. |
| Gate A | The `ci-unit` nextest run of unit and integration tests. It excludes the live Aeron suite. |
| Gate B | The release `llvm-cov` run and merged LCOV. It excludes the live Aeron suite. |
| Gate C | The live Aeron integration suite. It runs only when `SS_AERON_GATE_C=1`. |
| OnEvent | A `cargo-steady-state` driver kind that wakes an actor when an input channel has data. |
| OnCapacity | A `cargo-steady-state` driver kind that wakes an actor when an output channel has room. |
| AtMostEvery / AtLeastEvery | `cargo-steady-state` periodic driver kinds with a time bound. |
