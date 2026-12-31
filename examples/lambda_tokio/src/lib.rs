//! Warm Steady State actor graph running inside AWS Lambda using `lambda_runtime`
//! and Steady State's `tokio` feature (current-thread Tokio reactor on SOLO/TROUP OS threads,
//! with zero work stealing).
//!
//! This crate is a production-oriented starting template demonstrating the three
//! critical AWS Lambda lifecycle moments:
//!
//! 1. **Before freeze (strict persist):** actors persist dirty `SteadyState` before
//!    replying to the handler and parking at 0% CPU.
//! 2. **On thaw (gap detection & refresh):** wall-clock gap detection refreshes stale
//!    connections/credentials and resets per-window telemetry without tripping actor
//!    liveliness or supervision restarts.
//! 3. **On shutdown (SIGTERM):** graceful shutdown closes the host bridge, drains
//!    the warm graph within Lambda's 500 ms SIGTERM window, and performs a final persist.

pub mod graph;
pub mod handler;
pub mod lifecycle;
pub mod types;

pub use graph::{GraphConfig, WarmLambdaGraph};
pub use handler::{handle_event, run_lambda_with_shutdown};
pub use lifecycle::{
    AsyncBackend, Clock, FileStateStore, InMemoryStateStore, ManualClock, SimulatedAwsBackend,
    StateStore, SystemClock, ThawDetector, ThawEvent,
};
pub use types::{
    ItemResult, LambdaGraphError, LambdaRequest, LambdaResponse, SandboxState, WorkItem,
};
