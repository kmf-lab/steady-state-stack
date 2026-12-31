//! AWS Lambda entrypoint for `lambda_tokio`.

use lambda_runtime::{service_fn, Error};
use lambda_tokio::{
    handle_event, run_lambda_with_shutdown, FileStateStore, GraphConfig, LambdaRequest,
    ManualClock, SimulatedAwsBackend, StateStore, SystemClock, WarmLambdaGraph, WorkItem,
};
use std::sync::Arc;
use std::time::Duration;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--demo") {
        return run_local_demo().await;
    }

    let state_path = std::env::var("SS_LAMBDA_STATE_PATH")
        .unwrap_or_else(|_| "/tmp/steady_lambda_tokio_state.json".to_string());
    let thaw_threshold_ms = std::env::var("SS_THAW_THRESHOLD_MS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(5_000);

    let config = GraphConfig {
        pack_slots: None,
        thaw_threshold_ms,
        ..GraphConfig::default()
    };

    let clock = Arc::new(SystemClock);
    let store = Arc::new(FileStateStore::new(state_path));
    let backend = Arc::new(SimulatedAwsBackend::new());
    let graph = Arc::new(WarmLambdaGraph::start(config, clock, store, backend));

    let handler_graph = graph.clone();
    let runtime_fut = lambda_runtime::run(service_fn(move |event| {
        let g = handler_graph.clone();
        async move { handle_event(g, event).await }
    }));

    let shutdown_signal = async {
        #[cfg(unix)]
        {
            if let Ok(mut sigterm) =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            {
                sigterm.recv().await;
                return;
            }
        }
        let _ = tokio::signal::ctrl_c().await;
    };

    run_lambda_with_shutdown(
        graph,
        runtime_fut,
        shutdown_signal,
        lambda_tokio::handler::SIGTERM_DRAIN,
    )
    .await
}

async fn run_local_demo() -> Result<(), Error> {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let store = Arc::new(lambda_tokio::InMemoryStateStore::new());
    let backend = Arc::new(SimulatedAwsBackend::new());
    let config = GraphConfig {
        pack_slots: Some(2),
        thaw_threshold_ms: 5_000,
        ..GraphConfig::default()
    };

    let graph = WarmLambdaGraph::start(config, clock.clone(), store.clone(), backend);

    let req1 = LambdaRequest {
        items: vec![
            WorkItem { id: "a".into(), value: 10, simulate_delay_ms: 1, simulate_fail: false },
            WorkItem { id: "b".into(), value: 20, simulate_delay_ms: 1, simulate_fail: false },
        ],
        fail_request: false,
    };
    let r1 = graph.invoke(req1, "demo-1".into(), None).await?;
    println!("Invoke 1 (cold->warm): {}", serde_json::to_string(&r1)?);

    clock.advance_ms(60_000);
    let req2 = LambdaRequest {
        items: vec![
            WorkItem { id: "c".into(), value: 30, simulate_delay_ms: 1, simulate_fail: false },
        ],
        fail_request: false,
    };
    let r2 = graph.invoke(req2, "demo-2".into(), None).await?;
    println!("Invoke 2 (after 60s thaw): {}", serde_json::to_string(&r2)?);

    graph.shutdown(Duration::from_millis(500)).map_err(Error::from)?;
    println!("Shutdown complete; persists={}", store.persist_count());
    Ok(())
}
