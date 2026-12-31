//! Request, response, state, and error types for the `lambda_tokio` warm graph.

use serde::{Deserialize, Serialize};
use std::fmt;

/// One unit of work inside a batched Lambda invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkItem {
    /// Caller-assigned item identifier.
    pub id: String,
    /// Numeric payload processed by an async worker actor.
    pub value: i64,
    /// Optional simulated async I/O latency in milliseconds.
    #[serde(default)]
    pub simulate_delay_ms: u64,
    /// Optional flag to simulate a downstream async backend failure for this item.
    #[serde(default)]
    pub simulate_fail: bool,
}

/// Incoming AWS Lambda event payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LambdaRequest {
    /// Batch of items fanned out across worker actors and aggregated back.
    pub items: Vec<WorkItem>,
    /// Optional flag to force an immediate request-level validation error.
    #[serde(default)]
    pub fail_request: bool,
}

/// Processed result for a single `WorkItem`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemResult {
    /// Matching item identifier.
    pub id: String,
    /// Enriched output computed by the async backend.
    pub enriched_value: i64,
    /// Which worker actor processed this item (0 or 1).
    pub worker_slot: u8,
}

/// Outgoing AWS Lambda response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LambdaResponse {
    /// AWS Lambda request ID from `lambda_runtime::Context`.
    pub request_id: String,
    /// Per-item results in deterministic original batch order.
    pub results: Vec<ItemResult>,
    /// Sum of all `enriched_value` entries in this batch.
    pub batch_sum: i64,
    /// Total successful invokes persisted in durable `SandboxState`.
    pub sandbox_invokes: u64,
    /// Total items processed and persisted in durable `SandboxState`.
    pub sandbox_total_items: u64,
    /// Invokes observed since the most recent thaw (or cold start).
    pub window_invokes: u64,
    /// Whether this invoke detected a freeze/thaw wall-clock gap.
    pub thaw_detected: bool,
    /// Milliseconds elapsed since the prior invoke when thawed (0 otherwise).
    pub frozen_ms: u64,
    /// Current backend credential/connection epoch (increments on thaw refresh).
    pub credential_epoch: u64,
    /// Total actor startup count across the warm graph (proves no stall restarts on thaw).
    pub actor_starts: usize,
}

/// Durable state persisted via Steady State's `new_persistent_state_with` before every park.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxState {
    /// Total successful invokes completed.
    pub total_invokes: u64,
    /// Total batch items processed.
    pub total_items: u64,
    /// Most recent request ID processed.
    pub last_request_id: Option<String>,
    /// Number of clean shutdown final persists recorded (Moment 3).
    pub final_shutdown_persists: u64,
}

/// Structured errors returned to AWS Lambda without tearing down the warm graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LambdaGraphError {
    /// Caller supplied an invalid request payload (e.g., empty batch).
    InvalidInput(String),
    /// Downstream async backend returned an error.
    BackendFailure(String),
    /// Remaining AWS Lambda invocation deadline expired before the graph replied.
    DeadlineExceeded { budget_ms: u64 },
    /// Host bridge was closed (sandbox shutting down).
    BridgeClosed,
}

impl fmt::Display for LambdaGraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::BackendFailure(msg) => write!(f, "backend failure: {msg}"),
            Self::DeadlineExceeded { budget_ms } => {
                write!(f, "invocation deadline exceeded (budget {budget_ms} ms)")
            }
            Self::BridgeClosed => write!(f, "lambda host bridge closed during shutdown"),
        }
    }
}

impl std::error::Error for LambdaGraphError {}
