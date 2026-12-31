//! `lambda_runtime` handler integration and SIGTERM graceful shutdown runner (Moment 3).

use crate::graph::WarmLambdaGraph;
use crate::types::{LambdaRequest, LambdaResponse};
use lambda_runtime::{Error, LambdaEvent};
use log::info;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

/// Default AWS Lambda SIGTERM drain budget (matches `steady_state::LAMBDA_SIGTERM_DRAIN`).
pub const SIGTERM_DRAIN: Duration = Duration::from_millis(500);

/// Handle one AWS Lambda event by bridging asynchronously to the warm Steady State graph.
pub async fn handle_event(
    graph: Arc<WarmLambdaGraph>,
    event: LambdaEvent<LambdaRequest>,
) -> Result<LambdaResponse, Error> {
    let request_id = event.context.request_id;
    let deadline = event.context.deadline;
    let deadline_ms = if deadline == 0 {
        None
    } else if deadline < 1_000_000_000_000 {
        // AWS Lambda sends an absolute Unix timestamp in milliseconds.
        // cargo-lambda 1.9.1 sends a relative duration instead (for example 600000 ms).
        Some(graph.now_ms().saturating_add(deadline))
    } else {
        Some(deadline)
    };

    graph
        .invoke(event.payload, request_id, deadline_ms)
        .await
        .map_err(|e| Error::from(e.to_string()))
}

/// Run an async runtime loop until either `runtime_fut` finishes or `shutdown_signal` fires,
/// then cleanly shut down the warm Steady State graph (Moment 3).
pub async fn run_lambda_with_shutdown<F, S>(
    graph: Arc<WarmLambdaGraph>,
    runtime_fut: F,
    shutdown_signal: S,
    drain: Duration,
) -> Result<(), Error>
where
    F: Future<Output = Result<(), Error>>,
    S: Future<Output = ()>,
{
    let run_res = tokio::select! {
        res = runtime_fut => res,
        () = shutdown_signal => {
            info!("Moment 3: shutdown signal received; draining warm Steady State graph");
            Ok(())
        }
    };

    match Arc::try_unwrap(graph) {
        Ok(owned) => {
            owned.shutdown(drain).map_err(Error::from)?;
        }
        Err(shared) => {
            tokio::task::yield_now().await;
            if let Ok(owned) = Arc::try_unwrap(shared) {
                owned.shutdown(drain).map_err(Error::from)?;
            }
        }
    }

    run_res
}
