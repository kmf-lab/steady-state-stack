//! Aeron URI types (`Channel`, `Endpoint`, media and reliability options) and the media driver probe.

// ss[related distributed.aeron-uri]
use std::ffi::CString;
// ss[related philosophy.structural-hierarchy]
use std::fmt::Debug;
// ss[related philosophy.structural-hierarchy]
use std::net::{IpAddr};

// ss[related distributed.aeron-uri]
pub use aeron_utils::{
    media_driver_probe, media_driver_probe_default, media_driver_probe_with_reason,
    MediaDriverProbeError,
};

/// Aeron media driver connectivity helpers (CNC probe, context retry).
pub mod aeron_utils {
    // ss[related distributed.aeron-uri]
    use std::sync::Arc;
    // ss[related philosophy.structural-hierarchy]
    use futures_util::lock::Mutex;
    // ss[related philosophy.structural-hierarchy]
    use aeron::aeron::Aeron;
    // ss[related distributed.aeron-uri]
    use aeron::context::Context;
    // ss[related philosophy.structural-hierarchy]
    use aeron::utils::errors::AeronError;
    // ss[related philosophy.structural-hierarchy]
    use log::*;
    // ss[related distributed.aeron-uri]
    use std::time::Instant;
    // ss[related philosophy.structural-hierarchy]
    use std::fs::File;
    // ss[related philosophy.structural-hierarchy]
    use std::io::{Read, Seek, SeekFrom};
    // ss[related distributed.aeron-uri]
    use std::time::{Duration};
    // ss[related philosophy.structural-hierarchy]
    use std::path::Path;

    /// Handles Aeron errors by logging them at the warn level.
    ///
    /// # Arguments
    /// - `error`: The `AeronError` encountered during operation.
    // ss[related distributed.aeron-uri]
    fn error_handler(error: AeronError) {
        error!("Aeron Error: {:?}", error);
    }



    /// if this is still zero then the driver is not ready for use
    // ss[related distributed.aeron-uri]
    fn is_cnc_version_marker_set<P: AsRef<Path>>(cnc_path: P) -> bool {
        // The version marker is a 32-bit int at offset 0
        // ss[related philosophy.structural-hierarchy]
        const VERSION_OFFSET: u64 = 0;
        let mut file = match File::open(&cnc_path) {
            Ok(f) => f,
            Err(_) => return false,
        };

        if file.seek(SeekFrom::Start(VERSION_OFFSET)).is_err() {
            return false;
        }

        let mut buf = [0u8; 4];
        if file.read_exact(&mut buf).is_err() {
            return false;
        }

        let version = u32::from_le_bytes(buf);
        version != 0
    }

    // ss[related distributed.aeron-uri]
    pub(crate) fn aeron_context_with_retry(
        mut aeron_context: Context,
        max_wait: Duration,
        retry_interval: Duration,
    ) -> Option<Arc<Mutex<Aeron>>> {
        // Existing setup (error handler, directories, etc.)
        aeron_context.set_error_handler(Box::new(error_handler));
        aeron_context.set_pre_touch_mapped_memory(true);

        #[cfg(not(windows))]
        aeron_context.set_aeron_dir("/dev/shm/aeron-default".parse().unwrap());
        #[cfg(windows)]
        aeron_context.set_aeron_dir("C:\\Temp\\aeron".parse().unwrap());

        let start = Instant::now();
        let mut last_failure: String = String::from("CNC did not become ready");
        loop {
            if start.elapsed() >= max_wait {
                warn!(
                    "Aeron context unavailable after {:?}: {}. Is the Aeron media driver running? (check CNC / aeron dir, e.g. /dev/shm/aeron-default on Linux)",
                    max_wait, last_failure
                );
                return None;
            }
            match Aeron::new(aeron_context.clone()) {
                Ok(aeron) => {
                    let cnc_path = PathBuf::from(aeron.context().cnc_file_name());
                    if is_cnc_stable(&aeron, Duration::from_millis(300)) {
                        if is_cnc_version_marker_set(&cnc_path) {
                            trace!(
                                    "Aeron context created successfully. CNC file stable and version marker set. Client ID: {:?}",
                                    aeron.client_id()
                                );
                            return Some(Arc::new(Mutex::new(aeron)));
                        } else {
                            last_failure =
                                "CNC file version marker not set (driver still starting?)".to_string();
                            debug!("{}. Retrying in {:?}...", last_failure, retry_interval);
                        }
                    } else {
                        last_failure = "CNC file unstable (still changing)".to_string();
                        debug!("{}. Retrying in {:?}...", last_failure, retry_interval);
                    }
                    std::thread::sleep(retry_interval);
                }
                Err(e) => {
                    last_failure = format!("{:?}", e);
                    debug!(
                        "Failed to create Aeron context: {:?}. Retrying in {:?}...",
                        e, retry_interval
                    );
                    std::thread::sleep(retry_interval);
                }
            }
        }
    }

    // ss[related distributed.aeron-uri]
    use std::path::PathBuf;

    /// Checks if the CNC file's modification time has stabilized for `stabilization_period`.
    // ss[related distributed.aeron-uri]
    fn is_cnc_stable(aeron: &Aeron, stabilization_period: Duration) -> bool {
        // ss[related philosophy.structural-hierarchy]
        use std::fs;
        // Convert String to PathBuf correctly
        let cnc_path = PathBuf::from(aeron.context().cnc_file_name());

        // Get initial metadata and modification time
        let initial_metadata = match fs::metadata(&cnc_path) {
            Ok(meta) => meta,
            Err(_) => return false,
        };
        let initial_mtime = match initial_metadata.modified() {
            Ok(mtime) => mtime,
            Err(_) => return false,
        };

        // Wait for the stabilization period
        std::thread::sleep(stabilization_period);

        // Get new metadata and modification time
        let new_metadata = match fs::metadata(&cnc_path) {
            Ok(meta) => meta,
            Err(_) => return false,
        };
        let new_mtime = match new_metadata.modified() {
            Ok(mtime) => mtime,
            Err(_) => return false,
        };

        // Check if the modification time has remained the same
        new_mtime == initial_mtime
    }

    // ss[related distributed.aeron-uri]
    fn default_aeron_dir() -> String {
        #[cfg(not(windows))]
        {
            "/dev/shm/aeron-default".to_string()
        }
        #[cfg(windows)]
        {
            "C:\\Temp\\aeron".to_string()
        }
    }

    /// Detailed reason when the media driver is not reachable.
    #[derive(Debug, Clone)]
    // ss[related distributed.aeron-uri]
    pub struct MediaDriverProbeError {
        /// Last CNC or context creation failure observed during probing.
        pub last_failure: String,
        /// Wall time spent probing before giving up.
        pub elapsed: Duration,
        /// Aeron directory path used for the probe (e.g. `/dev/shm/aeron-default`).
        pub aeron_dir: String,
    }

    // ss[related distributed.aeron-uri]
    impl MediaDriverProbeError {
        /// Operator-facing hint for starting or fixing the media driver.
        // ss[related philosophy.structural-hierarchy]
        pub fn hint(&self) -> String {
            format!(
                "Is aeronmd running? CNC/aeron dir: {}. Last error: {}. \
                 Install: core/routing_service/aeron/README_linux.md. \
                 Set SS_AERON_REQUIRED=1 to fail tests instead of skipping when the driver is down.",
                self.aeron_dir, self.last_failure
            )
        }
    }

    // ss[related distributed.aeron-uri]
    impl std::fmt::Display for MediaDriverProbeError {
        // ss[related philosophy.structural-hierarchy]
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(
                f,
                "Aeron media driver not available after {:?}: {} (dir: {})",
                self.elapsed, self.last_failure, self.aeron_dir
            )
        }
    }

    // ss[related distributed.aeron-uri]
    impl std::error::Error for MediaDriverProbeError {}

    /// Probes for a running media driver; returns a detailed error when unavailable.
    // ss[impl distributed.media-driver-testing]
    pub fn media_driver_probe_with_reason(max_wait: Duration) -> Result<(), MediaDriverProbeError> {
        let aeron_dir = default_aeron_dir();
        let mut aeron_context = Context::new();
        aeron_context.set_error_handler(Box::new(error_handler));
        aeron_context.set_pre_touch_mapped_memory(true);
        #[cfg(not(windows))]
        let _ = aeron_context.set_aeron_dir(aeron_dir.parse().unwrap());
        #[cfg(windows)]
        let _ = aeron_context.set_aeron_dir(aeron_dir.parse().unwrap());

        let start = Instant::now();
        let retry_interval = Duration::from_millis(100);
        let mut last_failure = String::from("CNC did not become ready");

        loop {
            if start.elapsed() >= max_wait {
                return Err(MediaDriverProbeError {
                    last_failure,
                    elapsed: start.elapsed(),
                    aeron_dir,
                });
            }
            match Aeron::new(aeron_context.clone()) {
                Ok(aeron) => {
                    let cnc_path = PathBuf::from(aeron.context().cnc_file_name());
                    if is_cnc_stable(&aeron, Duration::from_millis(300)) {
                        if is_cnc_version_marker_set(&cnc_path) {
                            return Ok(());
                        }
                        last_failure =
                            "CNC file version marker not set (driver still starting?)".to_string();
                    } else {
                        last_failure = "CNC file unstable (still changing)".to_string();
                    }
                    std::thread::sleep(retry_interval);
                }
                Err(e) => {
                    last_failure = format!("{e:?}");
                    std::thread::sleep(retry_interval);
                }
            }
        }
    }

    /// Returns true when an Aeron media driver is reachable within `max_wait`.
    // ss[related distributed.aeron-uri]
    pub fn media_driver_probe(max_wait: Duration) -> bool {
        media_driver_probe_with_reason(max_wait).is_ok()
    }

    /// Default probe budget (5 seconds) for local integration tests.
    // ss[related distributed.aeron-uri]
    pub fn media_driver_probe_default() -> bool {
        media_driver_probe(Duration::from_secs(5))
    }
}

/// Specifies the type of media transport for an Aeron channel.
///
/// Aeron supports different kinds of communication, depending on the use case.
/// Each type is represented by this enum.
///
/// # Variants
/// - `Udp`: Standard UDP channel for unicast or multicast communication.
/// - `Ipc`: Inter-Process Communication channel for processes on the same machine.
/// - `SpyUdp`: Observes traffic on a UDP channel without sending or receiving.
/// - `SpyIpc`: Observes traffic on an IPC channel without sending or receiving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// ss[related distributed.aeron-uri]
pub enum MediaType {
    /// Standard UDP channel: used for point-to-point or multicast communication.
    /// Example: `aeron:udp?endpoint=127.0.0.1:40456`
    Udp,
    /// IPC channel: used for high-speed communication between processes on the same host.
    /// Example: `aeron:ipc`
    Ipc,
    /// Spy on an existing UDP channel: monitors traffic without participating.
    /// Example: `aeron-spy:aeron:udp?endpoint=127.0.0.1:40456`
    SpyUdp,
    /// Spy on an existing IPC channel: monitors IPC traffic without participating.
    /// Example: `aeron-spy:aeron:ipc`
    SpyIpc,
}

/// Specifies how control messages are handled in multicast communication.
///
/// Control messages in multicast are used to coordinate the distribution of data.
/// The mode determines whether control is handled automatically or manually.
///
/// # Variants
/// - `Dynamic`: Control messages are managed automatically by Aeron.
/// - `Manual`: The user must manage control messages manually.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// ss[related distributed.aeron-uri]
// ss[impl api.aeron-channel-config]
pub enum ControlMode {
    /// Control messages are managed automatically by Aeron.
    /// This is the most common mode and is easier to use for most applications.
    Dynamic,
    /// The user must manage control messages manually.
    /// This mode provides more fine-grained control over the multicast setup.
    Manual,
}

/// Represents an endpoint in Aeron communication, consisting of an IP address and port.
///
/// An endpoint is the destination or source of data in a channel. For example, when
/// sending or receiving data, the endpoint specifies the IP address and port where
/// the communication will take place.
///
/// # Fields
/// - `ip`: The IP address of the endpoint.
/// - `port`: The port number associated with the endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// ss[related distributed.aeron-uri]
pub struct Endpoint {
    /// The IP address of the endpoint (e.g., `127.0.0.1` or `::1`).
    pub ip: IpAddr,
    /// The port number for communication (e.g., `40456`).
    pub port: u16,
}

/// Represents a network interface for binding UDP traffic.
///
/// The interface is used to specify which network card or IP address to use when
/// sending or receiving UDP traffic. This is particularly useful when a machine
/// has multiple network interfaces.
///
/// # Fields
/// - `ip`: The IP address of the interface.
/// - `port`: The port number for the interface.
#[derive(Debug, Clone, Copy)]
// ss[related distributed.aeron-uri]
// ss[impl api.aeron-channel-config]
pub struct Interface {
    /// The IP address of the network interface (e.g., `192.168.1.1`).
    pub ip: IpAddr,
    /// The port number for the interface. Typically `0` for default binding.
    pub port: u16,
}

/// Configuration for multicast communication, including control messages and Time-to-Live (TTL).
///
/// Multicast is a method of sending data to multiple receivers at once. This struct
/// provides configuration options for multicast channels.
///
/// # Fields
/// - `control`: The control endpoint that manages the multicast session.
/// - `ttl`: The Time-to-Live (TTL) value for multicast packets.
///
/// # Notes on TTL
/// TTL is measured in "hops." Each hop represents a router or device that forwards
/// the multicast packet. A TTL of `0` means the packet stays on the host, while
/// higher values allow it to travel further.
#[derive(Debug, Clone, Copy)]
// ss[related distributed.aeron-uri]
// ss[impl api.aeron-channel-config]
pub struct MulticastConfig {
    /// The control endpoint used to manage the multicast group.
    pub control: Endpoint,
    /// Time-to-Live in hops (e.g., `Some(1)` limits to the local subnet).
    pub ttl: Option<u8>,
}

/// Configuration for a point-to-point communication channel.
///
/// Point-to-point channels can use either unicast UDP or IPC. This struct
/// provides additional configuration options for binding and reliability.
///
/// # Fields
/// - `interface`: An optional network interface for binding.
/// - `reliable`: An optional setting for reliable communication.
#[derive(Debug, Clone, Copy)]
// ss[related distributed.aeron-uri]
// ss[impl api.aeron-channel-config]
pub struct PointServiceConfig {
    /// Optional network interface for binding the channel.
    pub interface: Option<Interface>,
    /// Optional reliability setting (`true` for reliable, `false` for unreliable).
    pub reliable: Option<bool>,
}

/// Specifies the reliability configuration for a channel.
///
/// Reliability determines whether lost packets are retransmitted.
///
/// # Variants
/// - `Reliable`: Ensures reliable communication with retransmissions.
/// - `Unreliable`: Best-effort communication without retransmissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// ss[related distributed.aeron-uri]
// ss[impl api.aeron-channel-config]
pub enum ReliableConfig {
    /// Ensures reliable communication. Lost packets are retransmitted.
    Reliable,
    /// Best-effort communication. Packets may be lost if the network drops them.
    Unreliable,
}

/// Represents all forms of Aeron channels.
///
/// Channels define the communication path for data. Aeron supports point-to-point
/// (unicast or IPC) and multicast communication, as well as spy channels for monitoring.
///
/// # Variants
/// - `PointToPoint`: Used for unicast or IPC communication.
/// - `Multicast`: Used for multicast communication.
#[derive(Debug, Clone)]
// ss[related distributed.aeron-uri]
pub enum Channel {
    /// Represents a point-to-point unicast or IPC channel.
    ///
    /// # Fields
    /// - `media_type`: The type of media transport.
    /// - `endpoint`: The target endpoint for communication.
    /// - `interface`: An optional source interface for UDP communication.
    /// - `reliability`: An optional reliability setting.
    /// - `term_length`: An optional term length for the channel.
    PointToPoint {
        /// Specifies the transport type (e.g., `Udp` or `Ipc`).
        media_type: MediaType,
        /// The target endpoint (e.g., `127.0.0.1:40123`).
        endpoint: Endpoint,
        /// Optional source interface for UDP communication.
        interface: Option<Endpoint>,
        /// Optional reliability configuration.
        reliability: Option<ReliableConfig>,
        /// Optional term length for the channel buffer (e.g., `65536`).
        term_length: Option<usize>,
    },
    /// Represents a multicast communication channel.
    ///
    /// # Fields
    /// - `media_type`: The type of media transport.
    /// - `endpoint`: The multicast group endpoint.
    /// - `config`: Configuration for multicast, including control and TTL.
    /// - `control_mode`: How control messages are managed.
    /// - `term_length`: An optional term length for the channel.
    Multicast {
        /// Specifies the transport type (typically `Udp` for multicast).
        media_type: MediaType,
        /// The multicast group endpoint (e.g., `224.0.1.1:40456`).
        endpoint: Endpoint,
        /// Configuration for multicast, including control and TTL.
        config: MulticastConfig,
        /// Specifies how control messages are managed.
        control_mode: ControlMode,
        /// Optional term length for the channel buffer (e.g., `65536`).
        term_length: Option<usize>,
    },
}

// ss[related distributed.aeron-uri]
impl Channel {
    /// Builds a valid Aeron channel string according to official docs.
    ///
    /// Generates a channel URI based on the configuration:
    /// - `Udp`: Produces `aeron:udp?endpoint=host:port`.
    /// - `Ipc`: Produces `aeron:ipc`.
    /// - `SpyUdp`: Produces `aeron-spy:aeron:udp?endpoint=...`.
    /// - `SpyIpc`: Produces `aeron-spy:aeron:ipc`.
    ///
    /// For multicast, additional parameters like `control`, `control-mode`, and `ttl` are appended.
    ///
    /// # Returns
    /// A `CString` representing the Aeron channel URI.
    ///
    /// # Note
    /// For IPv6, the current implementation produces `endpoint=[::1]40123`, which omits the colon
    /// before the port. The correct format should be `endpoint=[::1]:40123`.
    // ss[related distributed.aeron-uri]
    pub fn cstring(&self) -> CString {
        let channel_str = match self {
            Channel::PointToPoint {
                media_type,
                endpoint,
                interface,
                reliability,
                term_length
            } => {
                let mut s = match media_type {
                    MediaType::Udp => {
                        // Construct base UDP URI with endpoint
                        let base = "aeron:udp".to_string();
                        let mut query = format!("?endpoint={}{}", ip_to_string(&endpoint.ip), endpoint.port);

                        // Append interface if provided
                        if let Some(iface) = interface {
                            query.push_str(&format!(
                                "|interface={}{}",
                                ip_to_string(&iface.ip),
                                iface.port
                            ));
                        }

                        // Append reliability setting if provided
                        if let Some(rel_cfg) = reliability {
                            let reliable_str = match rel_cfg {
                                ReliableConfig::Reliable => "true",
                                ReliableConfig::Unreliable => "false",
                            };
                            query.push_str(&format!("|reliable={}", reliable_str));
                        }

                        format!("{}{}", base, query)
                    }
                    MediaType::Ipc => "aeron:ipc".to_string(),
                    MediaType::SpyUdp => {
                        // Construct spy UDP URI with endpoint
                        let base = "aeron-spy:aeron:udp".to_string();
                        let mut query = format!("?endpoint={}{}", ip_to_string(&endpoint.ip), endpoint.port);

                        if let Some(iface) = interface {
                            query.push_str(&format!(
                                "|interface={}{}",
                                ip_to_string(&iface.ip),
                                iface.port
                            ));
                        }

                        if let Some(rel_cfg) = reliability {
                            let reliable_str = match rel_cfg {
                                ReliableConfig::Reliable => "true",
                                ReliableConfig::Unreliable => "false",
                            };
                            query.push_str(&format!("|reliable={}", reliable_str));
                        }

                        format!("{}{}", base, query)
                    }
                    MediaType::SpyIpc => "aeron-spy:aeron:ipc".to_string(),
                };

                // Append term length if specified
                if let Some(term_length) = term_length {
                    s.push_str(&format!("|term-length={}", term_length));
                }

                s
            }
            Channel::Multicast {
                media_type,
                endpoint,
                config,
                control_mode,
                term_length
            } => {
                // Determine prefix and base media type for multicast
                let (prefix, base_media) = match media_type {
                    MediaType::Udp => ("aeron:", "udp"),
                    MediaType::Ipc => ("aeron:", "ipc"), // Allowed but unusual for multicast
                    MediaType::SpyUdp => ("aeron-spy:aeron:", "udp"),
                    MediaType::SpyIpc => ("aeron-spy:aeron:", "ipc"),
                };

                // Construct base multicast URI with endpoint
                let mut s = format!(
                    "{}{}?endpoint={}{}",
                    prefix,
                    base_media,
                    ip_to_string(&endpoint.ip),
                    endpoint.port
                );

                // Append control endpoint
                s.push_str(&format!(
                    "|control={}{}",
                    ip_to_string(&config.control.ip),
                    config.control.port
                ));

                // Append control mode
                let mode_str = match control_mode {
                    ControlMode::Dynamic => "dynamic",
                    ControlMode::Manual => "manual",
                };
                s.push_str(&format!("|control-mode={}", mode_str));

                // Append TTL if specified
                if let Some(ttl_val) = config.ttl {
                    s.push_str(&format!("|ttl={}", ttl_val));
                }

                // Append term length if specified
                if let Some(term_length) = term_length {
                    s.push_str(&format!("|term-length={}", term_length));
                }

                s
            }
        };
        CString::new(channel_str).expect("Failed to create CString from channel string")
    }
}

/// Converts an IP address into a string format suitable for Aeron channel URIs.
///
/// - For IPv4, appends a colon (e.g., `127.0.0.1:`).
/// - For IPv6, encloses the address in brackets (e.g., `[::1]`).
///
/// # Arguments
/// - `ip`: The IP address to convert.
///
/// # Returns
/// A `String` representing the formatted IP address.
// ss[related distributed.aeron-uri]
fn ip_to_string(ip: &IpAddr) -> String {
    match ip {
        IpAddr::V4(ipv4) => format!("{}:", ipv4),
        IpAddr::V6(ipv6) => format!("[{}]", ipv6),
    }
}


#[cfg(test)]
// ss[related distributed.aeron-uri]
#[path = "aeron_channel_structs_tests.rs"]
mod aeron_channel_structs_tests;
