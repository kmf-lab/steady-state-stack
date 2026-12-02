# Telemetry and observability

**Who should read this:** Operators enabling Prometheus, DOT export, and shutdown metrics.

**See also:** [Telemetry stub](../telemetry.md), `core/src/telemetry/`, `dot.rs`.

---

ss[telemetry.prometheus-metrics]

With `prometheus_metrics` feature, channel and actor stats MUST expose Prometheus-compatible collectors.

**Tier:** 1

---

ss[telemetry.builtin-server+2]

When graph config enables the builtin metrics HTTP server, the framework MUST start it. When `TELEMETRY_SERVER_PORT` is unset, the default port is 9900. If that bind fails with `Address already in use`, the server MUST walk the next ports, one at a time. The walk MUST cover at most 256 ports and MUST stay below port 32768. The process MUST log the port used for that run. When `TELEMETRY_SERVER_PORT` is set, the bind MUST NOT scan to other ports.

**Tier:** 1

---

ss[telemetry.dot-export+2]

Graph DOT export MUST include each actor node and each channel edge so a reader can rebuild the topology.

**Tier:** 1

---

ss[telemetry.shutdown-complete]

Shutdown telemetry MUST record completion or veto reasons for unclean stops.

**Tier:** 1

---

ss[telemetry.channel-labels]

Prometheus label suffix behavior for channel stats MUST remain stable for dashboards (see channel_stats tests).

**Tier:** 1

---

ss[telemetry.live-title+2]

The builtin telemetry viewer title MUST start as a loading placeholder. It MUST show **Live Telemetry** only after a successful recent `/graph.dot` pull that produced SVG. A failed pull MUST set the title to **Snapshot** and MUST NOT include the word Live. A failed pull MUST NOT replace the last successfully rendered diagram.

**Tier:** 1

---

## Requirement index

| ID | Summary | Tier |
|----|---------|------|
| `telemetry.prometheus-metrics` | Prometheus feature | 1 |
| `telemetry.builtin-server` | HTTP metrics server | 1 |
| `telemetry.dot-export` | DOT graphs | 1 |
| `telemetry.shutdown-complete` | Stop telemetry | 1 |
| `telemetry.channel-labels` | Label stability | 1 |
| `telemetry.live-title` | Live vs Snapshot title | 1 |
