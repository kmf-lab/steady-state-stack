//! Configuration options for the SteadyState project.
//!
//! Provides compile-time and runtime configuration for telemetry, debugging behavior,
//! and other internal system settings.

// ss[related philosophy.structural-hierarchy]
use std::env;

/// Whether the telemetry server is enabled.
/// Enabled if any of the features:
/// - `telemetry_server_cdn`
/// - `telemetry_server_builtin`
/// - `prometheus_metrics`
#[cfg(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin", feature = "prometheus_metrics"))]
// ss[related philosophy.structural-hierarchy]
pub const TELEMETRY_SERVER: bool = true;

#[cfg(not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin", feature = "prometheus_metrics")))]
// ss[related philosophy.structural-hierarchy]
pub const TELEMETRY_SERVER: bool = false;

/// Capacity of the backplane channel for test messages.
// ss[related philosophy.structural-hierarchy]
pub const BACKPLANE_CAPACITY: usize = 32;

/// Whether telemetry history is enabled (controlled by `telemetry_history` feature).
#[cfg(feature = "telemetry_history")]
// ss[related philosophy.structural-hierarchy]
pub const TELEMETRY_HISTORY: bool = true;

#[cfg(not(feature = "telemetry_history"))]
// ss[related philosophy.structural-hierarchy]
pub const TELEMETRY_HISTORY: bool = false;

/// Maximum seconds between repeated telemetry error reports.
// ss[related philosophy.structural-hierarchy]
pub const MAX_TELEMETRY_ERROR_RATE_SECONDS: usize = 20;

/// Number of slots in the real channel for telemetry collection.
// ss[related philosophy.structural-hierarchy]
pub const REAL_CHANNEL_LENGTH_TO_COLLECTOR: usize = 256;

/// Number of telemetry samples to send per frame.
/// This defines the Nyquist resolution for motion capture.
// ss[related philosophy.structural-hierarchy]
pub const TELEMETRY_SAMPLES_PER_FRAME: usize = 4;

/// Maximum messages pulled from each telemetry ring (actor / take / send) per metrics-collector wake.
/// Bounded at `2 * TELEMETRY_SAMPLES_PER_FRAME` so one backlog-heavy actor does not starve others
/// within the same frame; backlog drains across subsequent wakes.
// ss[related philosophy.structural-hierarchy]
pub const TELEMETRY_COLLECTOR_SLICE_MAX: usize = 2 * TELEMETRY_SAMPLES_PER_FRAME;


//should be big enought to hold one message for every actor, on graph def we need this much space
//for large graphs this will be fine as we consume and produce and await until it is done.
//this must be large enought to hold all actors which may panic at the same moment.
// ss[related philosophy.structural-hierarchy]
// Used only when a telemetry feature is on.
#[allow(dead_code)]
pub const REAL_CHANNEL_LENGTH_TO_FEATURE: usize = 256;

/// Threshold for aggregating parallel edges into a single logical bundle.
#[allow(dead_code)]
// ss[related philosophy.structural-hierarchy]
pub(crate) const AGGREGATION_THRESHOLD: usize = 4;

// Default values for runtime configuration
// ss[related philosophy.structural-hierarchy]
const DEFAULT_TELEMETRY_SERVER_PORT: u16 = 9900;

/// Serializes process-wide `TELEMETRY_SERVER_IP` / `TELEMETRY_SERVER_PORT` env mutations across tests.
pub(crate) static TELEMETRY_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
// ss[related philosophy.structural-hierarchy]
const DEFAULT_TELEMETRY_SERVER_IP: &str = "0.0.0.0";

/// Maximum ports to walk when scanning for a free telemetry bind (default port only).
// ss[related philosophy.structural-hierarchy]
pub(crate) const TELEMETRY_PORT_SCAN_MAX_WALK: u16 = 256;

/// Stop telemetry port scan before trying this port (32K ceiling).
// ss[related philosophy.structural-hierarchy]
pub(crate) const TELEMETRY_PORT_SCAN_CEILING: u16 = 32768;

/// Returns the telemetry port from `TELEMETRY_SERVER_PORT` when set and parseable.
// ss[related philosophy.structural-hierarchy]
pub(crate) fn telemetry_server_port_from_env() -> Option<u16> {
    env::var("TELEMETRY_SERVER_PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
}

/// Retrieves the telemetry server port, reading from the `TELEMETRY_SERVER_PORT` environment
/// variable. Falls back to a sensible default if the variable is unset or invalid.
///
/// # Behavior
/// - If `TELEMETRY_SERVER_PORT` is unset, returns `DEFAULT_TELEMETRY_SERVER_PORT`.
/// - If the variable is set but cannot be parsed as `u16`, returns the default.
// ss[related philosophy.structural-hierarchy]
pub(crate) fn telemetry_server_port() -> u16 {
    telemetry_server_port_from_env().unwrap_or(DEFAULT_TELEMETRY_SERVER_PORT)
}

/// Whether binding may scan to the next port when the requested port is in use.
///
/// Scanning applies only when the default port (9900) is requested and
/// `TELEMETRY_SERVER_PORT` is unset.
// ss[related philosophy.structural-hierarchy]
pub(crate) fn telemetry_port_scan_enabled(requested_port: u16) -> bool {
    requested_port == DEFAULT_TELEMETRY_SERVER_PORT && telemetry_server_port_from_env().is_none()
}

/// Retrieves the telemetry server IP address, reading from the `TELEMETRY_SERVER_IP`
/// environment variable. Falls back to a sensible default if the variable is unset.
///
/// # Behavior
/// - If `TELEMETRY_SERVER_IP` is unset, returns `DEFAULT_TELEMETRY_SERVER_IP`.
// ss[related philosophy.structural-hierarchy]
pub(crate) fn telemetry_server_ip() -> String {
    env::var("TELEMETRY_SERVER_IP").unwrap_or_else(|_| DEFAULT_TELEMETRY_SERVER_IP.to_string())
}

#[cfg(test)]
// ss[related philosophy.structural-hierarchy]
mod tests {
    // ss[related philosophy.structural-hierarchy]
    use super::*;
    // ss[related philosophy.structural-hierarchy]
    use std::env;

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn test_default_constants() {
        // `TELEMETRY_*` toggles follow `#[cfg(feature = ...)]`; builds may use
        // `--all-features`, `cargo mutants`, etc., so assert consistency with the active set.
        assert_eq!(
            TELEMETRY_SERVER,
            cfg!(any(
                feature = "telemetry_server_cdn",
                feature = "telemetry_server_builtin",
                feature = "prometheus_metrics"
            ))
        );
        assert_eq!(BACKPLANE_CAPACITY, 32);
        assert_eq!(TELEMETRY_HISTORY, cfg!(feature = "telemetry_history"));
        assert_eq!(MAX_TELEMETRY_ERROR_RATE_SECONDS, 20);
        assert_eq!(REAL_CHANNEL_LENGTH_TO_COLLECTOR, 256);
        assert_eq!(TELEMETRY_SAMPLES_PER_FRAME, 4);
        assert_eq!(TELEMETRY_COLLECTOR_SLICE_MAX, 8);
        assert_eq!(REAL_CHANNEL_LENGTH_TO_FEATURE, 256);
        assert_eq!(AGGREGATION_THRESHOLD, 4);
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn test_telemetry_server_port_env_handling() {
        let _env_guard = TELEMETRY_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            env::remove_var("TELEMETRY_SERVER_PORT");
            assert_eq!(telemetry_server_port(), DEFAULT_TELEMETRY_SERVER_PORT);
            assert_eq!(telemetry_server_port_from_env(), None);

            env::set_var("TELEMETRY_SERVER_PORT", "9100");
            assert_eq!(telemetry_server_port(), 9100);
            assert_eq!(telemetry_server_port_from_env(), Some(9100));

            env::set_var("TELEMETRY_SERVER_PORT", "not_a_number");
            // invalid values fall back to default
            assert_eq!(telemetry_server_port(), DEFAULT_TELEMETRY_SERVER_PORT);
            assert_eq!(telemetry_server_port_from_env(), None);
            assert!(telemetry_port_scan_enabled(DEFAULT_TELEMETRY_SERVER_PORT));

            env::set_var("TELEMETRY_SERVER_PORT", "9900");
            assert!(!telemetry_port_scan_enabled(DEFAULT_TELEMETRY_SERVER_PORT));

            env::remove_var("TELEMETRY_SERVER_PORT");
            assert!(!telemetry_port_scan_enabled(9901));
        }
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn test_telemetry_server_ip_env_handling() {
        let _env_guard = TELEMETRY_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            env::remove_var("TELEMETRY_SERVER_IP");
            assert_eq!(telemetry_server_ip(), DEFAULT_TELEMETRY_SERVER_IP);

            env::set_var("TELEMETRY_SERVER_IP", "127.0.0.1");
            assert_eq!(telemetry_server_ip(), "127.0.0.1");
            env::remove_var("TELEMETRY_SERVER_IP");
        }
    }

    #[test]
    // ss[verify telemetry.builtin-server+2]
    fn telemetry_bind_default_is_pinned() {
        // Pinned on purpose: the default listens on all interfaces. See docs/THREAT-MODEL.md,
        // finding TM-1. Changing it is a product decision for the owner; update the threat model with it.
        assert_eq!(DEFAULT_TELEMETRY_SERVER_IP, "0.0.0.0");
        assert_eq!(DEFAULT_TELEMETRY_SERVER_PORT, 9900);
    }
}
