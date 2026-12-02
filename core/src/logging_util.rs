//! The `util` module provides helper functions and types for logging initialization,
//! in-memory log capturing, and assertion macros for testing within the Steady framework.
//!
//! This module enables per-test log capture, dynamic log level control, and
//! robust assertions on log output, supporting both serial and parallel test execution.

// ss[related philosophy.structural-hierarchy]
use flexi_logger::writers::*;
// ss[related philosophy.structural-hierarchy]
use flexi_logger::*;
// ss[related philosophy.structural-hierarchy]
use std::sync::{Mutex, Arc};
// ss[related philosophy.structural-hierarchy]
use std::error::Error;
// ss[related philosophy.structural-hierarchy]
use std::io;
#[allow(unused_imports)]
// ss[related philosophy.structural-hierarchy]
use log::*;
// ss[related philosophy.structural-hierarchy]
use crate::LogFileConfig;
// ss[related philosophy.structural-hierarchy]
use std::sync::atomic::{AtomicBool, Ordering};
// ss[related philosophy.structural-hierarchy]
use std::collections::HashMap;
// ss[related philosophy.structural-hierarchy]
use std::thread::{self, ThreadId};
// ss[related philosophy.structural-hierarchy]
use crate::LogLevel;
// ss[related philosophy.structural-hierarchy]
use lazy_static::lazy_static;

/// A simple memory writer that stores log messages per test context.
///
/// This writer is used to capture log output in memory for each test thread,
/// enabling assertions on log content during testing.
// ss[related philosophy.structural-hierarchy]
struct MemoryWriter {
    /// The formatting function used for log records.
    format: FormatFunction,
}

// ss[related philosophy.structural-hierarchy]
impl MemoryWriter {
    /// Creates a new `MemoryWriter` with the specified formatting function.
    // ss[related philosophy.structural-hierarchy]
    fn new(format: FormatFunction) -> Self {
        MemoryWriter { format }
    }
}

/// State for capturing logs in a test context.
///
/// Each test thread has its own capture state, including a flag for
/// whether capturing is active and a buffer for captured log messages.
#[derive(Clone)]
// ss[related philosophy.structural-hierarchy]
pub struct TestCaptureState {
    /// Indicates if log capturing is currently active for this test.
    is_capturing: Arc<AtomicBool>,
    /// Buffer holding captured log messages for this test.
    pub log_buffer: Arc<Mutex<Vec<String>>>, // pub for the macro
}

lazy_static! {
    /// Global map of test contexts keyed by test thread ID.
    ///
    /// Each entry holds the capture state for a test running on a given thread.
    // ss[related philosophy.structural-hierarchy]
    // ss[impl api.log-capture+2]
    pub static ref TEST_CONTEXTS: Arc<Mutex<HashMap<ThreadId, TestCaptureState>>> = Arc::new(Mutex::new(HashMap::new())); // pub for the macro

    /// Flag to track if the logger is in test mode.
    // ss[related philosophy.structural-hierarchy]
    static ref IS_TEST_MODE: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
}

// ss[related philosophy.structural-hierarchy]
impl LogWriter for MemoryWriter {
    /// Writes a log record to all active test contexts' buffers.
    ///
    /// This method is called by the logger for each log record. In test mode,
    /// it appends the formatted log message to the buffer of every active test context.
    // ss[related philosophy.structural-hierarchy]
    fn write(&self, now: &mut DeferredNow, record: &Record) -> io::Result<()> {
        let mut buffer = Vec::new();
        (self.format)(&mut buffer, now, record)?;
        let formatted = String::from_utf8_lossy(&buffer).to_string();
        // In test mode, write to ALL active test contexts
        if let Ok(contexts) = TEST_CONTEXTS.lock() {
            for (_key, test_state) in contexts.iter() {
                if test_state.is_capturing.load(Ordering::SeqCst) {
                    if let Ok(mut log_buf) = test_state.log_buffer.lock() {
                        log_buf.push(formatted.clone());
                    }
                }
            }
        } else {
            eprintln!("Error getting test contexts lock");
        }
        Ok(())
    }

    // ss[related philosophy.structural-hierarchy]
    fn flush(&self) -> io::Result<()> {
        Ok(())
    }

    // ss[related philosophy.structural-hierarchy]
    fn max_log_level(&self) -> LevelFilter {
        LevelFilter::max()
    }
}

/// Initializes the FlexiLogger logger for the Steady framework.
///
/// This function sets up the logger with the specified log level, using a memory writer
/// for capturing logs and duplicating output to stderr. It is used internally by the
/// logger initialization routines.
// ss[related philosophy.structural-hierarchy]
fn steady_logging_init(level: LogLevel, file_config: Option<LogFileConfig>) -> Result<LoggerHandle, Box<dyn Error>> {
    let log_spec = LogSpecBuilder::new()
        .default(level.to_level_filter())
        .build();
    
    let mut logger = Logger::with(log_spec);

    if let Some(config) = file_config {
        logger = logger.log_to_file_and_writer(
            FileSpec::default().directory(config.directory).basename(config.base_name),
            Box::new(MemoryWriter::new(plain_with_thread))
        )
        .rotate(
            Criterion::Size(config.max_size_bytes),
            Naming::Numbers,
            Cleanup::KeepLogFiles(config.keep_count),
        );
        
        if !config.delete_old_on_start {
            logger = logger.append();
        }
    } else {
        logger = logger.log_to_writer(Box::new(MemoryWriter::new(plain_with_thread)));
    }

    logger = logger.duplicate_to_stderr(flexi_logger::Duplicate::All);

    logger
        .format(plain_with_thread)
        .format_for_stderr(colored_with_thread)
        .write_mode(WriteMode::Direct)
        .start()
        .map_err(|e| Box::new(e) as Box<dyn Error>)
}

/// Provides functions to initialize and manage the global logger, including log capturing for tests.
///
/// This submodule manages logger initialization, per-test log capture, and dynamic log level changes.
/// It is designed to support both normal operation and test environments.
pub mod steady_logger {
    // ss[related philosophy.structural-hierarchy]
    use super::*;
    // ss[related philosophy.structural-hierarchy]
    use lazy_static::lazy_static;

    lazy_static! {
        /// Holds the global logger handle, if initialized.
        // ss[related philosophy.structural-hierarchy]
        static ref LOGGER_HANDLE: Mutex<Option<LoggerHandle>> = Mutex::new(None);
    }

    /// Guard object for managing log capture in tests.
    ///
    /// When dropped, this guard stops capturing logs for the current thread.
    // ss[related philosophy.structural-hierarchy]
    // ss[impl api.log-capture+2]
    pub struct LogCaptureGuard {
        thread_id: ThreadId,
    }

    // ss[related philosophy.structural-hierarchy]
    impl Drop for LogCaptureGuard {
        /// Stops capturing logs when the guard is dropped.
        // ss[related philosophy.structural-hierarchy]
        fn drop(&mut self) {
            stop_capturing_logs(self.thread_id);
        }
    }

    /// Starts capturing logs for the current test thread and returns a guard.
    ///
    /// This function enables test mode, initializes the logger if needed,
    /// and registers a new capture state for the current thread.
    // ss[related philosophy.structural-hierarchy]
    // ss[impl api.log-capture+2]
    pub fn start_log_capture() -> LogCaptureGuard {
        let thread_id = thread::current().id();

        // Enable test mode when capture starts
        IS_TEST_MODE.store(true, Ordering::SeqCst);

        // Capture tests emit info! markers; bump the filter so assert_in_logs! still sees them
        // when the process default is RUST_LOG=warn (pre-publish / llvm-cov).
        let _ = initialize_with_level(LogLevel::Info);

        let test_state = TestCaptureState {
            is_capturing: Arc::new(AtomicBool::new(true)),
            log_buffer: Arc::new(Mutex::new(Vec::new())),
        };

        // Register this test context
        if let Ok(mut contexts) = TEST_CONTEXTS.lock() {
            contexts.insert(thread_id, test_state);
        }

        LogCaptureGuard { thread_id }
    }

    /// Initializes the logger with a default log level if not already initialized.
    ///
    /// This function is idempotent and safe to call multiple times.
    // ss[related philosophy.structural-hierarchy]
    // ss[impl api.log-capture+2]
    pub fn initialize() -> Result<(), Box<dyn Error>> {
        let mut logger_handle = LOGGER_HANDLE.lock().expect("log init");
        if logger_handle.is_none() {
            let level = log_level_from_env();
            let handle = steady_logging_init(level, None)?;
            *logger_handle = Some(handle);
        }
        Ok(())
    }

    /// Default log level: `RUST_LOG` when it names a known level, otherwise Info.
    fn log_level_from_env() -> LogLevel {
        std::env::var("RUST_LOG")
            .ok()
            .as_deref()
            .map(parse_rust_log_spec)
            .unwrap_or(LogLevel::Info)
    }

    // ss[related philosophy.structural-hierarchy]
    pub(crate) fn parse_rust_log_spec(spec: &str) -> LogLevel {
        let first = spec.split(',').next().unwrap_or(spec).trim();
        if first.is_empty() {
            return LogLevel::Info;
        }
        let token = match first.split_once('=') {
            Some((module, level))
                if module.is_empty() || module.eq_ignore_ascii_case("steady_state") =>
            {
                level.trim()
            }
            Some(_) => first,
            None => first,
        };
        match token.to_ascii_lowercase().as_str() {
            "off" => LogLevel::Off,
            "error" => LogLevel::Error,
            "warn" | "warning" => LogLevel::Warn,
            "info" => LogLevel::Info,
            "debug" => LogLevel::Debug,
            "trace" => LogLevel::Trace,
            _ => LogLevel::Info,
        }
    }

    /// Initializes the logger with a specific log level, or changes the level if already initialized.
    ///
    /// This function allows dynamic adjustment of the log level at runtime.
    // ss[related philosophy.structural-hierarchy]
    // ss[impl api.log-capture+2]
    pub fn initialize_with_level(level: LogLevel) -> Result<(), Box<dyn Error>> {
        initialize_with_level_and_file(level, None)
    }

    /// Initializes the logger with a specific log level and optional file rotation.
    // ss[related philosophy.structural-hierarchy]
    pub fn initialize_with_level_and_file(level: LogLevel, file_config: Option<LogFileConfig>) -> Result<(), Box<dyn Error>> {
        let mut logger_handle = LOGGER_HANDLE.lock().expect("log init with level");
        if let Some(handle) = logger_handle.as_ref() {
            // Dynamically adjust the log level
            handle.set_new_spec(
                LogSpecBuilder::new()
                    .default(level.to_level_filter())
                    .build()
            );
            Ok(())
        } else {
            let handle = steady_logging_init(level, file_config)?;
            *logger_handle = Some(handle);
            Ok(())
        }
    }

    /// Stops capturing logs and removes the test's log buffer for the given thread.
    ///
    /// This function is called automatically when a `LogCaptureGuard` is dropped.
    // ss[related philosophy.structural-hierarchy]
    fn stop_capturing_logs(thread_id: ThreadId) {
        if let Ok(mut contexts) = TEST_CONTEXTS.lock() {
            if let Some(test_state) = contexts.get(&thread_id) {
                test_state.is_capturing.store(false, Ordering::SeqCst);
            }
            contexts.remove(&thread_id);
        }
    }
}

/// Asserts that the given sequence of texts appears in the captured logs in order.
///
/// This macro is intended for use in tests. It checks that each string in the provided
/// slice appears in the log buffer for the current test thread, in the specified order.
/// If any expected text is missing, the macro panics and prints the captured logs for debugging.
#[macro_export]
// ss[related philosophy.structural-hierarchy]
macro_rules! assert_in_logs {
    ($texts:expr) => {{
        // Add a small delay to ensure all async logs are processed
        std::thread::sleep(std::time::Duration::from_millis(10));

        let thread_id = std::thread::current().id();

        let logged_messages = if let Ok(contexts) = TEST_CONTEXTS.lock() {
            if let Some(test_state) = contexts.get(&thread_id) {
                if let Ok(buf) = test_state.log_buffer.lock() {
                    buf.clone()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let texts = $texts;
        let mut text_index = 0;
        for msg in logged_messages.iter() {
            if text_index < texts.len() && msg.contains(texts[text_index]) {
                text_index += 1;
            }
        }
        if text_index < texts.len() {
            for (i, msg) in logged_messages.iter().enumerate() {
                eprintln!("[{}]: {}", i, msg);
            }
            eprintln!("Expected texts: {:?}", texts);
            eprintln!("Found {} out of {} expected texts.", text_index, texts.len());

            panic!(
                "Assertion failed at {}:{}: expected texts {:?} in logs {:?}",
                file!(),
                line!(),
                texts,
                logged_messages
            );
        }
    }};
}

/// Formats log records without ANSI colors, suitable for file output.
// ss[related philosophy.structural-hierarchy]
pub fn plain_with_thread(
    w: &mut dyn std::io::Write,
    now: &mut DeferredNow,
    record: &Record,
) -> Result<(), std::io::Error> {
    write!(
        w,
        "[{}] T[{}] {} [{}:{}] {}",
        now.format(TS_DASHES),
        thread::current().name().unwrap_or("<unnamed>"),
        record.level(),
        record.file().unwrap_or("<unnamed>"),
        record.line().unwrap_or(0),
        &record.args()
    )
}

/// Formats log records with ANSI colors, suitable for terminal output.
// ss[related philosophy.structural-hierarchy]
pub fn colored_with_thread(
    w: &mut dyn std::io::Write,
    now: &mut DeferredNow,
    record: &Record,
) -> Result<(), std::io::Error> {
    let level = record.level();
    let style = style(level);
    write!(
        w,
        "[{}] T[{}] {} [{}:{}] {}",
        style.paint(now.format(TS_DASHES).to_string()),
        style.paint(thread::current().name().unwrap_or("<unnamed>")),
        style.paint(record.level().to_string()),
        record.file().unwrap_or("<unnamed>"),
        record.line().unwrap_or(0),
        style.paint(&record.args().to_string())
    )
}

/// Timestamp format used in logging.
// ss[related philosophy.structural-hierarchy]
pub const TS_DASHES: &str = "%Y-%m-%d %H:%M:%S%.6f %:z";

#[cfg(test)]
// ss[related philosophy.structural-hierarchy]
mod tests {
    // ss[related philosophy.structural-hierarchy]
    use super::*;
    // ss[related philosophy.structural-hierarchy]
    use crate::logging_util::steady_logger::{
        initialize, initialize_with_level, initialize_with_level_and_file, start_log_capture,
    };
    // ss[related philosophy.structural-hierarchy]
    use crate::{LogFileConfig, LogLevel};

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn file_logging_init_applies_rotation_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = LogFileConfig {
            directory: dir.path().display().to_string(),
            base_name: "ss-cov".to_string(),
            max_size_bytes: 4096,
            keep_count: 1,
            delete_old_on_start: false,
        };
        let _ = super::steady_logging_init(LogLevel::Error, Some(cfg));
        let cfg_reset = LogFileConfig {
            directory: dir.path().display().to_string(),
            base_name: "ss-cov".to_string(),
            max_size_bytes: 4096,
            keep_count: 1,
            delete_old_on_start: true,
        };
        let _ = super::steady_logging_init(LogLevel::Error, Some(cfg_reset));
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn log_level_from_env_maps_bare_and_crate_specs() {
        assert_eq!(
            super::steady_logger::parse_rust_log_spec("warn"),
            LogLevel::Warn
        );
        assert_eq!(
            super::steady_logger::parse_rust_log_spec("steady_state=debug"),
            LogLevel::Debug
        );
        assert_eq!(
            super::steady_logger::parse_rust_log_spec("nope"),
            LogLevel::Info
        );
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn log_capture_records_active_thread_messages() {
        let _guard = start_log_capture();
        info!("phase7-log-capture-marker");
        assert_in_logs!(["phase7-log-capture-marker"]);
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn initialize_is_idempotent_and_level_can_change() {
        initialize().expect("first init");
        initialize_with_level(LogLevel::Warn).expect("set warn");
        initialize_with_level(LogLevel::Trace).expect("set trace");
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn initialize_with_rotating_file_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = LogFileConfig {
            directory: dir.path().to_string_lossy().into_owned(),
            base_name: "phase7".into(),
            max_size_bytes: 4096,
            keep_count: 2,
            delete_old_on_start: true,
        };
        initialize_with_level_and_file(LogLevel::Debug, Some(cfg)).expect("file logging");
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn plain_with_thread_formats_record_line() {
        // ss[related philosophy.structural-hierarchy]
        use flexi_logger::DeferredNow;
        let mut buf = Vec::new();
        let mut now = DeferredNow::default();
        let record = log::Record::builder()
            .args(format_args!("phase7-plain-marker"))
            .level(log::Level::Info)
            .target("steady_state::logging_util")
            .build();
        plain_with_thread(&mut buf, &mut now, &record).expect("format line");
        let text = String::from_utf8(buf).expect("utf8 output");
        assert!(text.contains("phase7-plain-marker"));
        assert!(text.contains("INFO"));
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn colored_with_thread_formats_record_line() {
        // ss[related philosophy.structural-hierarchy]
        use flexi_logger::DeferredNow;
        let mut buf = Vec::new();
        let mut now = DeferredNow::default();
        let record = log::Record::builder()
            .args(format_args!("phase7-colored-marker"))
            .level(log::Level::Warn)
            .target("steady_state::logging_util")
            .build();
        colored_with_thread(&mut buf, &mut now, &record).expect("format line");
        let text = String::from_utf8(buf).expect("utf8 output");
        assert!(text.contains("phase7-colored-marker"));
        assert!(text.contains("WARN"));
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn log_capture_guard_drop_stops_capture() {
        let thread_id = std::thread::current().id();
        {
            let _guard = start_log_capture();
            info!("phase7-guard-drop-marker");
        }
        let logged = if let Ok(contexts) = TEST_CONTEXTS.lock() {
            contexts.get(&thread_id).is_some()
        } else {
            false
        };
        assert!(!logged, "capture context removed after guard drop");
    }

    #[test]
    // ss[verify philosophy.structural-hierarchy]
    fn log_capture_records_warn_and_error_levels() {
        let _guard = start_log_capture();
        warn!("phase7-warn-marker");
        error!("phase7-error-marker");
        assert_in_logs!(["phase7-warn-marker", "phase7-error-marker"]);
    }
}
