//! Aeron media driver connectivity helpers (CNC probe, context retry).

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
