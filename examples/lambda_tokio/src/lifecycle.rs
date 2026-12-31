//! Lifecycle primitives for Lambda freeze/thaw detection, durable state persistence,
//! and Tokio-backed async external service calls.

use crate::types::{SandboxState, WorkItem};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Wall-clock source for thaw gap detection and invocation deadline budgeting.
pub trait Clock: Send + Sync + 'static {
    /// Current wall-clock timestamp in milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}

/// Production wall-clock backed by `SystemTime::now()`.
#[derive(Debug, Default, Clone)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Deterministic clock for tests to simulate arbitrary Lambda freeze durations instantly.
#[derive(Debug, Clone)]
pub struct ManualClock {
    now_ms: Arc<AtomicU64>,
}

impl ManualClock {
    /// Create a manual clock initialized to `start_ms`.
    pub fn new(start_ms: u64) -> Self {
        Self {
            now_ms: Arc::new(AtomicU64::new(start_ms)),
        }
    }

    /// Advance the simulated wall clock by `delta_ms` (e.g., to simulate a Lambda freeze).
    pub fn advance_ms(&self, delta_ms: u64) {
        self.now_ms.fetch_add(delta_ms, Ordering::SeqCst);
    }

    /// Set the simulated wall clock to an exact epoch millisecond value.
    pub fn set_ms(&self, value_ms: u64) {
        self.now_ms.store(value_ms, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> u64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

/// Result of observing an invoke timestamp against the prior invoke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThawEvent {
    /// True when the elapsed wall-clock gap exceeded the thaw threshold.
    pub thawed: bool,
    /// Elapsed milliseconds since the prior invoke when `thawed` is true (0 otherwise).
    pub frozen_ms: u64,
}

/// Detects wall-clock gaps caused by AWS Lambda sandbox freeze/thaw cycles (Moment 2).
#[derive(Debug, Clone)]
pub struct ThawDetector {
    threshold_ms: u64,
    last_invoke_ms: Option<u64>,
}

impl ThawDetector {
    /// Create a detector that flags a thaw whenever the gap between invokes >= `threshold_ms`.
    pub fn new(threshold_ms: u64) -> Self {
        Self {
            threshold_ms,
            last_invoke_ms: None,
        }
    }

    /// Record an invoke at `now_ms` and return whether a freeze/thaw gap occurred.
    pub fn observe(&mut self, now_ms: u64) -> ThawEvent {
        let event = match self.last_invoke_ms {
            None => ThawEvent {
                thawed: false,
                frozen_ms: 0,
            },
            Some(prev) => {
                let gap = now_ms.saturating_sub(prev);
                if gap >= self.threshold_ms {
                    ThawEvent {
                        thawed: true,
                        frozen_ms: gap,
                    }
                } else {
                    ThawEvent {
                        thawed: false,
                        frozen_ms: 0,
                    }
                }
            }
        };
        self.last_invoke_ms = Some(now_ms);
        event
    }
}

/// Pluggable durable backing store for Steady State's `new_persistent_state_with` (Moment 1).
///
/// In production Lambda, implement this over DynamoDB, S3, or EFS. Do NOT rely on
/// `/tmp` surviving a new sandbox.
pub trait StateStore: Send + Sync + 'static {
    /// Load persisted state during cold start, if any exists.
    fn load(&self) -> Option<SandboxState>;
    /// Persist state durably before replying to the Lambda Runtime API.
    fn save(&self, state: &SandboxState) -> io::Result<()>;
    /// Number of successful persist operations performed so far.
    fn persist_count(&self) -> u64;
}

/// In-memory durable store shared across simulated sandbox restarts in tests.
#[derive(Debug, Default, Clone)]
pub struct InMemoryStateStore {
    inner: Arc<Mutex<Option<SandboxState>>>,
    persists: Arc<AtomicU64>,
    fail_next_save: Arc<Mutex<bool>>,
}

impl InMemoryStateStore {
    /// Create an empty in-memory store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Force the next `save` call to return an I/O error (for failure-path tests).
    pub fn fail_next_save(&self) {
        if let Ok(mut guard) = self.fail_next_save.lock() {
            *guard = true;
        }
    }

    /// Read a snapshot of the currently persisted state.
    pub fn snapshot(&self) -> Option<SandboxState> {
        self.load()
    }
}

impl StateStore for InMemoryStateStore {
    fn load(&self) -> Option<SandboxState> {
        self.inner.lock().ok().and_then(|g| g.clone())
    }

    fn save(&self, state: &SandboxState) -> io::Result<()> {
        if let Ok(mut fail) = self.fail_next_save.lock()
            && *fail
        {
            *fail = false;
            return Err(io::Error::other("simulated state store write failure"));
        }
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| io::Error::other("state store lock poisoned"))?;
        *guard = Some(state.clone());
        self.persists.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn persist_count(&self) -> u64 {
        self.persists.load(Ordering::SeqCst)
    }
}

/// Local JSON file store for `cargo lambda watch` / local demos.
///
/// Warning: `/tmp` is sandbox-local on AWS Lambda and does NOT survive cold starts
/// on a fresh sandbox. Use DynamoDB, S3, or EFS in production.
#[derive(Debug, Clone)]
pub struct FileStateStore {
    path: PathBuf,
    persists: Arc<AtomicU64>,
}

impl FileStateStore {
    /// Create a file-backed store at `path`.
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            persists: Arc::new(AtomicU64::new(0)),
        }
    }
}

impl StateStore for FileStateStore {
    fn load(&self) -> Option<SandboxState> {
        let bytes = std::fs::read(&self.path).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn save(&self, state: &SandboxState) -> io::Result<()> {
        let bytes = serde_json::to_vec(state).map_err(io::Error::other)?;
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, &self.path)?;
        self.persists.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn persist_count(&self) -> u64 {
        self.persists.load(Ordering::SeqCst)
    }
}

/// Async external service called from worker actors running on Steady State's
/// current-thread Tokio reactor (`features = ["tokio"]`, no work stealing).
///
/// Replace `SimulatedAwsBackend` with `aws-sdk-dynamodb`, `aws-sdk-s3`, or `reqwest`
/// in real deployments.
pub trait AsyncBackend: Send + Sync + 'static {
    /// Perform an async call for one `WorkItem`.
    fn process_item<'a>(
        &'a self,
        item: &'a WorkItem,
        credential_epoch: u64,
    ) -> Pin<Box<dyn Future<Output = Result<i64, String>> + Send + 'a>>;

    /// Refresh stale connections / AWS credentials after a Lambda thaw (Moment 2).
    fn refresh_credentials(&self) -> Pin<Box<dyn Future<Output = u64> + Send + '_>>;

    /// Return the current credential epoch.
    fn credential_epoch(&self) -> u64;
}

/// Simulated AWS SDK backend using `tokio::time::sleep` inside Steady's current-thread reactor.
#[derive(Debug, Clone)]
pub struct SimulatedAwsBackend {
    epoch: Arc<AtomicU64>,
    refresh_calls: Arc<AtomicU64>,
}

impl Default for SimulatedAwsBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedAwsBackend {
    /// Create a simulated backend starting at credential epoch 1.
    pub fn new() -> Self {
        Self {
            epoch: Arc::new(AtomicU64::new(1)),
            refresh_calls: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Number of times `refresh_credentials` has been invoked after thaw events.
    pub fn refresh_count(&self) -> u64 {
        self.refresh_calls.load(Ordering::SeqCst)
    }
}

impl AsyncBackend for SimulatedAwsBackend {
    fn process_item<'a>(
        &'a self,
        item: &'a WorkItem,
        credential_epoch: u64,
    ) -> Pin<Box<dyn Future<Output = Result<i64, String>> + Send + 'a>> {
        Box::pin(async move {
            if item.simulate_delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(item.simulate_delay_ms)).await;
            }
            if item.simulate_fail {
                return Err(format!("downstream async call failed for item '{}'", item.id));
            }
            Ok(item
                .value
                .saturating_mul(2)
                .saturating_add(credential_epoch as i64))
        })
    }

    fn refresh_credentials(&self) -> Pin<Box<dyn Future<Output = u64> + Send + '_>> {
        Box::pin(async move {
            tokio::task::yield_now().await;
            self.refresh_calls.fetch_add(1, Ordering::SeqCst);
            self.epoch.fetch_add(1, Ordering::SeqCst) + 1
        })
    }

    fn credential_epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }
}
