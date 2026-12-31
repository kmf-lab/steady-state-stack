//! Comprehensive integration & unit tests for `lambda_tokio`.
//!
//! Runs as part of `cargo nextest run --workspace --profile ci-unit` with no AWS
//! credentials and no `cargo-lambda` required.

use lambda_runtime::{Context, LambdaEvent};
use lambda_tokio::handler::{handle_event, run_lambda_with_shutdown, SIGTERM_DRAIN};
use lambda_tokio::{
    Clock, FileStateStore, GraphConfig, InMemoryStateStore, LambdaGraphError, LambdaRequest,
    LambdaResponse, ManualClock, SimulatedAwsBackend, StateStore, SystemClock, ThawDetector,
    WarmLambdaGraph, WorkItem,
};
use std::sync::Arc;
use std::time::Duration;

fn item(id: &str, value: i64) -> WorkItem {
    WorkItem {
        id: id.to_string(),
        value,
        simulate_delay_ms: 0,
        simulate_fail: false,
    }
}

fn test_config() -> GraphConfig {
    GraphConfig {
        pack_slots: Some(2),
        thaw_threshold_ms: 5_000,
        deadline_safety_margin_ms: 50,
        default_timeout_ms: 5_000,
        use_testing_builder: true,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn warm_graph_fan_out_fan_in_and_batching() {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let store = Arc::new(InMemoryStateStore::new());
    let backend = Arc::new(SimulatedAwsBackend::new());
    let graph = WarmLambdaGraph::start(test_config(), clock.clone(), store.clone(), backend);

    let req = LambdaRequest {
        items: vec![item("i0", 1), item("i1", 2), item("i2", 3), item("i3", 4)],
        fail_request: false,
    };
    let resp = graph
        .invoke(req, "req-batch-1".into(), None)
        .await
        .expect("batch invoke should succeed");

    assert_eq!(resp.request_id, "req-batch-1");
    assert_eq!(resp.results.len(), 4);
    assert_eq!(resp.results[0].id, "i0");
    assert_eq!(resp.results[0].worker_slot, 0);
    assert_eq!(resp.results[1].id, "i1");
    assert_eq!(resp.results[1].worker_slot, 1);
    assert_eq!(resp.results[2].id, "i2");
    assert_eq!(resp.results[2].worker_slot, 0);
    assert_eq!(resp.results[3].id, "i3");
    assert_eq!(resp.results[3].worker_slot, 1);
    // value*2 + epoch(1): 3 + 5 + 7 + 9 = 24
    assert_eq!(resp.batch_sum, 24);
    assert_eq!(resp.sandbox_invokes, 1);
    assert_eq!(resp.sandbox_total_items, 4);
    assert_eq!(resp.window_invokes, 1);
    assert!(!resp.thaw_detected);
    assert_eq!(resp.actor_starts, 4);

    // Second warm invoke reuses the exact same running graph.
    clock.advance_ms(100);
    let resp2 = graph
        .invoke(
            LambdaRequest {
                items: vec![item("i4", 10)],
                fail_request: false,
            },
            "req-batch-2".into(),
            None,
        )
        .await
        .expect("second warm invoke should succeed");
    assert_eq!(resp2.sandbox_invokes, 2);
    assert_eq!(resp2.sandbox_total_items, 5);
    assert_eq!(resp2.window_invokes, 2);
    assert_eq!(resp2.actor_starts, 4);
    assert_eq!(graph.actor_starts(), 4);
    assert_eq!(graph.store().persist_count(), 2);

    graph
        .shutdown(SIGTERM_DRAIN)
        .expect("clean shutdown should succeed");
}

#[tokio::test(flavor = "current_thread")]
async fn moment1_strict_persist_survives_simulated_kill_and_restart() {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let shared_store = Arc::new(InMemoryStateStore::new());
    let backend1 = Arc::new(SimulatedAwsBackend::new());

    // Sandbox 1 processes 3 invokes; each persists BEFORE replying (Moment 1).
    let graph1 = WarmLambdaGraph::start(test_config(), clock.clone(), shared_store.clone(), backend1);
    for i in 1..=3 {
        clock.advance_ms(50);
        let r = graph1
            .invoke(
                LambdaRequest {
                    items: vec![item(&format!("k{i}"), i)],
                    fail_request: false,
                },
                format!("sandbox1-{i}"),
                None,
            )
            .await
            .expect("invoke should succeed");
        assert_eq!(r.sandbox_invokes, i as u64);
        assert_eq!(shared_store.persist_count(), i as u64);
    }

    // Verify durable snapshot is already written before any shutdown occurs.
    let snap = shared_store.snapshot().expect("state must be persisted");
    assert_eq!(snap.total_invokes, 3);
    assert_eq!(snap.total_items, 3);
    assert_eq!(snap.last_request_id.as_deref(), Some("sandbox1-3"));

    // Simulate sandbox termination + fresh cold start on a new sandbox against the same store.
    graph1.shutdown(SIGTERM_DRAIN).expect("sandbox1 stop");

    let backend2 = Arc::new(SimulatedAwsBackend::new());
    let graph2 = WarmLambdaGraph::start(test_config(), clock.clone(), shared_store.clone(), backend2);
    let r4 = graph2
        .invoke(
            LambdaRequest {
                items: vec![item("k4", 50), item("k5", 60)],
                fail_request: false,
            },
            "sandbox2-1".into(),
            None,
        )
        .await
        .expect("fresh sandbox should resume persisted state");

    assert_eq!(r4.sandbox_invokes, 4);
    assert_eq!(r4.sandbox_total_items, 5);

    graph2.shutdown(SIGTERM_DRAIN).expect("sandbox2 stop");
}

#[tokio::test(flavor = "current_thread")]
async fn moment2_thaw_gap_refreshes_credentials_resets_window_without_actor_restart() {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let store = Arc::new(InMemoryStateStore::new());
    let backend = Arc::new(SimulatedAwsBackend::new());
    let graph = WarmLambdaGraph::start(test_config(), clock.clone(), store, backend.clone());

    let r1 = graph
        .invoke(
            LambdaRequest {
                items: vec![item("a", 5)],
                fail_request: false,
            },
            "pre-freeze-1".into(),
            None,
        )
        .await
        .expect("r1");
    assert!(!r1.thaw_detected);
    assert_eq!(r1.credential_epoch, 1);
    assert_eq!(r1.window_invokes, 1);

    clock.advance_ms(200);
    let r2 = graph
        .invoke(
            LambdaRequest {
                items: vec![item("b", 5)],
                fail_request: false,
            },
            "pre-freeze-2".into(),
            None,
        )
        .await
        .expect("r2");
    assert!(!r2.thaw_detected);
    assert_eq!(r2.window_invokes, 2);
    assert_eq!(backend.refresh_count(), 0);

    // Simulate a 10-minute AWS Lambda sandbox freeze.
    clock.advance_ms(600_000);
    let r3 = graph
        .invoke(
            LambdaRequest {
                items: vec![item("c", 5), item("d", 6)],
                fail_request: false,
            },
            "post-thaw-1".into(),
            None,
        )
        .await
        .expect("r3 after thaw");

    assert!(r3.thaw_detected);
    assert_eq!(r3.frozen_ms, 600_000);
    assert_eq!(r3.credential_epoch, 2);
    assert_eq!(backend.refresh_count(), 1);
    assert_eq!(r3.window_invokes, 1); // Telemetry window reset on thaw!
    assert_eq!(r3.actor_starts, 4); // Zero actor restarts / zero liveliness stalls!

    // Subsequent warm invoke sees normal non-thawed behavior with refreshed epoch.
    clock.advance_ms(50);
    let r4 = graph
        .invoke(
            LambdaRequest {
                items: vec![item("e", 5)],
                fail_request: false,
            },
            "post-thaw-2".into(),
            None,
        )
        .await
        .expect("r4");
    assert!(!r4.thaw_detected);
    assert_eq!(r4.frozen_ms, 0);
    assert_eq!(r4.credential_epoch, 2);
    assert_eq!(r4.window_invokes, 2);
    assert_eq!(r4.actor_starts, 4);

    graph.shutdown(SIGTERM_DRAIN).expect("clean stop");
}

#[tokio::test(flavor = "current_thread")]
async fn moment3_graceful_shutdown_via_runner_performs_final_persist() {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let store = Arc::new(InMemoryStateStore::new());
    let backend = Arc::new(SimulatedAwsBackend::new());
    let graph = Arc::new(WarmLambdaGraph::start(
        test_config(),
        clock,
        store.clone(),
        backend,
    ));

    let _ = graph
        .invoke(
            LambdaRequest {
                items: vec![item("x", 7)],
                fail_request: false,
            },
            "before-sigterm".into(),
            None,
        )
        .await
        .expect("invoke before shutdown");

    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let runtime_fut = async {
        // Simulate lambda_runtime::run waiting for the next invocation forever.
        std::future::pending::<Result<(), lambda_runtime::Error>>().await
    };
    let shutdown_signal = async move {
        let _ = rx.await;
    };

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(20)).await;
        let _ = tx.send(());
    });

    run_lambda_with_shutdown(graph, runtime_fut, shutdown_signal, SIGTERM_DRAIN)
        .await
        .expect("runner should exit cleanly on shutdown signal");

    let snap = store.snapshot().expect("final state persisted");
    assert_eq!(snap.total_invokes, 1);
    assert_eq!(snap.final_shutdown_persists, 1);
    assert_eq!(store.persist_count(), 2);
}

#[tokio::test(flavor = "current_thread")]
async fn error_handling_keeps_warm_graph_healthy() {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let store = Arc::new(InMemoryStateStore::new());
    let backend = Arc::new(SimulatedAwsBackend::new());
    let graph = WarmLambdaGraph::start(test_config(), clock, store.clone(), backend);

    // 1. Empty batch
    let err = graph
        .invoke(
            LambdaRequest {
                items: vec![],
                fail_request: false,
            },
            "err-empty".into(),
            None,
        )
        .await
        .expect_err("empty batch must fail");
    assert!(matches!(err, LambdaGraphError::InvalidInput(_)));

    // 2. Oversized batch (> 64)
    let big_batch = (0..65).map(|i| item(&format!("b{i}"), i)).collect();
    let err = graph
        .invoke(
            LambdaRequest {
                items: big_batch,
                fail_request: false,
            },
            "err-big".into(),
            None,
        )
        .await
        .expect_err("oversized batch must fail");
    assert!(matches!(err, LambdaGraphError::InvalidInput(_)));

    // 3. Explicit fail_request
    let err = graph
        .invoke(
            LambdaRequest {
                items: vec![item("a", 1)],
                fail_request: true,
            },
            "err-flag".into(),
            None,
        )
        .await
        .expect_err("fail_request must fail");
    assert!(matches!(err, LambdaGraphError::InvalidInput(_)));

    // 4. Downstream async backend failure
    let err = graph
        .invoke(
            LambdaRequest {
                items: vec![WorkItem {
                    id: "bad".into(),
                    value: 1,
                    simulate_delay_ms: 0,
                    simulate_fail: true,
                }],
                fail_request: false,
            },
            "err-backend".into(),
            None,
        )
        .await
        .expect_err("backend failure must propagate");
    assert!(matches!(err, LambdaGraphError::BackendFailure(_)));

    // 5. StateStore persist failure
    store.fail_next_save();
    let err = graph
        .invoke(
            LambdaRequest {
                items: vec![item("persist-err", 3)],
                fail_request: false,
            },
            "err-persist".into(),
            None,
        )
        .await
        .expect_err("persist failure must propagate");
    assert!(matches!(err, LambdaGraphError::BackendFailure(_)));

    // 6. Subsequent valid invoke still succeeds on the same warm graph!
    let ok = graph
        .invoke(
            LambdaRequest {
                items: vec![item("ok", 10)],
                fail_request: false,
            },
            "ok-after-errors".into(),
            None,
        )
        .await
        .expect("graph must remain healthy after errors");
    assert_eq!(ok.actor_starts, 4);
    assert_eq!(ok.results.len(), 1);

    graph.shutdown(SIGTERM_DRAIN).expect("clean stop");
}

#[tokio::test(flavor = "current_thread")]
async fn deadline_timeout_and_lambda_event_handler() {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let store = Arc::new(InMemoryStateStore::new());
    let backend = Arc::new(SimulatedAwsBackend::new());
    let graph = Arc::new(WarmLambdaGraph::start(
        test_config(),
        clock.clone(),
        store,
        backend,
    ));

    // Already-expired deadline returns DeadlineExceeded immediately.
    let expired = graph
        .invoke(
            LambdaRequest {
                items: vec![item("fast", 1)],
                fail_request: false,
            },
            "dl-expired".into(),
            Some(clock.now_ms() + 10), // less than 50ms safety margin
        )
        .await
        .expect_err("expired deadline must fail");
    assert_eq!(expired, LambdaGraphError::DeadlineExceeded { budget_ms: 0 });

    // Slow item exceeds tight deadline budget via tokio::time::timeout.
    let slow = graph
        .invoke(
            LambdaRequest {
                items: vec![WorkItem {
                    id: "slow".into(),
                    value: 1,
                    simulate_delay_ms: 250,
                    simulate_fail: false,
                }],
                fail_request: false,
            },
            "dl-slow".into(),
            Some(clock.now_ms() + 90), // 90 - 50 safety margin = 40ms budget
        )
        .await
        .expect_err("slow item must trip deadline timeout");
    assert_eq!(slow, LambdaGraphError::DeadlineExceeded { budget_ms: 40 });

    // Wait briefly for the timed-out worker item to finish draining before next invoke.
    tokio::time::sleep(Duration::from_millis(260)).await;

    // Test lambda_runtime::LambdaEvent handler integration (with deadline > 0 and deadline == 0).
    let mut ctx = Context::default();
    ctx.request_id = "lambda-ctx-1".to_string();
    ctx.deadline = clock.now_ms() + 5_000;
    let event = LambdaEvent::new(
        LambdaRequest {
            items: vec![item("h1", 7)],
            fail_request: false,
        },
        ctx,
    );
    let resp = handle_event(graph.clone(), event)
        .await
        .expect("handle_event with deadline should succeed");
    assert_eq!(resp.request_id, "lambda-ctx-1");

    let mut ctx2 = Context::default();
    ctx2.request_id = "lambda-ctx-2".to_string();
    ctx2.deadline = 0;
    let event2 = LambdaEvent::new(
        LambdaRequest {
            items: vec![item("h2", 8)],
            fail_request: false,
        },
        ctx2,
    );
    let resp2 = handle_event(graph.clone(), event2)
        .await
        .expect("handle_event with deadline=0 should succeed");
    assert_eq!(resp2.request_id, "lambda-ctx-2");

    Arc::try_unwrap(graph)
        .ok()
        .expect("sole graph owner")
        .shutdown(SIGTERM_DRAIN)
        .expect("clean stop");
}

#[test]
fn lifecycle_unit_tests_clock_thaw_file_store_and_errors() {
    // SystemClock
    assert!(SystemClock.now_ms() > 1_600_000_000_000);

    // ManualClock set_ms
    let mc = ManualClock::new(100);
    assert_eq!(mc.now_ms(), 100);
    mc.set_ms(500);
    assert_eq!(mc.now_ms(), 500);

    // ThawDetector boundary
    let mut det = ThawDetector::new(1_000);
    assert!(!det.observe(10_000).thawed);
    assert!(!det.observe(10_999).thawed);
    let t = det.observe(11_999);
    assert!(t.thawed);
    assert_eq!(t.frozen_ms, 1_000);

    // FileStateStore roundtrip
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("state.json");
    let fs = FileStateStore::new(&path);
    assert!(fs.load().is_none());
    let st = lambda_tokio::SandboxState {
        total_invokes: 9,
        total_items: 42,
        last_request_id: Some("r9".into()),
        final_shutdown_persists: 1,
    };
    fs.save(&st).expect("save file state");
    assert_eq!(fs.persist_count(), 1);
    assert_eq!(fs.load(), Some(st));

    // Error Display coverage
    assert!(LambdaGraphError::InvalidInput("x".into()).to_string().contains("invalid input"));
    assert!(LambdaGraphError::BackendFailure("y".into()).to_string().contains("backend failure"));
    assert!(LambdaGraphError::DeadlineExceeded { budget_ms: 10 }.to_string().contains("10 ms"));
    assert!(LambdaGraphError::BridgeClosed.to_string().contains("bridge closed"));
}

/// Real end-to-end test: spawns the compiled `lambda_tokio` binary against an in-process
/// mock AWS Lambda Runtime API HTTP server, sends 2 real invocations through `lambda_runtime`,
/// then delivers a real Unix `SIGTERM` and verifies clean exit + Moment 3 final persist.
#[cfg(unix)]
#[tokio::test(flavor = "current_thread")]
async fn end_to_end_runtime_api_and_real_unix_sigterm() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let dir = tempfile::tempdir().expect("tempdir");
    let state_file = dir.path().join("e2e_state.json");

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock api");
    let addr = listener.local_addr().expect("local addr");

    let bin = env!("CARGO_BIN_EXE_lambda_tokio");
    let mut child = tokio::process::Command::new(bin)
        .env("AWS_LAMBDA_RUNTIME_API", addr.to_string())
        .env("AWS_LAMBDA_FUNCTION_NAME", "lambda_tokio_e2e")
        .env("AWS_LAMBDA_FUNCTION_VERSION", "$LATEST")
        .env("AWS_LAMBDA_FUNCTION_MEMORY_SIZE", "256")
        .env("SS_LAMBDA_STATE_PATH", &state_file)
        .env("SS_THAW_THRESHOLD_MS", "5000")
        .spawn()
        .expect("spawn lambda_tokio binary");

    let child_pid = child.id().expect("child pid") as libc::pid_t;

    let mut responses: Vec<LambdaResponse> = Vec::new();
    for invoke_idx in 1..=2u32 {
        // 1. Accept GET /2018-06-01/runtime/invocation/next
        let (mut sock, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
            .await
            .expect("accept next timeout")
            .expect("accept next");
        let mut buf = [0u8; 2048];
        let _ = sock.read(&mut buf).await.expect("read next req");

        let body = format!(
            r#"{{"items":[{{"id":"e{invoke_idx}","value":{}}}]}}"#,
            invoke_idx * 10
        );
        let req_id = format!("e2e-req-{invoke_idx}");
        let http_resp = format!(
            "HTTP/1.1 200 OK\r\nLambda-Runtime-Aws-Request-Id: {req_id}\r\nLambda-Runtime-Deadline-Ms: 4102444800000\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        sock.write_all(http_resp.as_bytes()).await.expect("write next");
        drop(sock);

        // 2. Accept POST /2018-06-01/runtime/invocation/{req_id}/response
        let (mut sock, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
            .await
            .expect("accept post timeout")
            .expect("accept post");
        let mut post_buf = Vec::new();
        let mut tmp = [0u8; 4096];
        loop {
            let n = sock.read(&mut tmp).await.expect("read post");
            if n == 0 {
                break;
            }
            post_buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = post_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&post_buf[..pos]);
                let cl: usize = headers
                    .lines()
                    .find_map(|l| {
                        let lower = l.to_ascii_lowercase();
                        lower
                            .strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse().ok())
                    })
                    .unwrap_or(0);
                if post_buf.len() >= pos + 4 + cl {
                    let json_body = &post_buf[pos + 4..pos + 4 + cl];
                    let parsed: LambdaResponse =
                        serde_json::from_slice(json_body).expect("parse LambdaResponse");
                    responses.push(parsed);
                    break;
                }
            }
        }
        let ack = "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        sock.write_all(ack.as_bytes()).await.expect("write ack");
        drop(sock);
    }

    assert_eq!(responses.len(), 2);
    assert_eq!(responses[0].sandbox_invokes, 1);
    assert_eq!(responses[1].sandbox_invokes, 2);
    assert_eq!(responses[1].actor_starts, 4);

    // 3. Accept the 3rd GET /next and hold it open while we send real SIGTERM (Moment 3).
    let (_held_sock, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .expect("accept 3rd next timeout")
        .expect("accept 3rd next");

    // SAFETY: child_pid is a live child process we spawned above.
    unsafe {
        libc::kill(child_pid, libc::SIGTERM);
    }

    let status = tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .expect("child should exit cleanly after SIGTERM")
        .expect("wait child");
    assert!(status.success(), "child exited with {status}");

    // Verify Moment 3 final persist landed in the state file.
    let store = FileStateStore::new(&state_file);
    let final_state = store.load().expect("state file must exist after SIGTERM");
    assert_eq!(final_state.total_invokes, 2);
    assert_eq!(final_state.final_shutdown_persists, 1);
}

#[tokio::test(flavor = "current_thread")]
async fn handler_supports_cargo_lambda_relative_deadlines() {
    let clock = Arc::new(ManualClock::new(1_700_000_000_000));
    let graph = Arc::new(WarmLambdaGraph::start(
        test_config(),
        clock,
        Arc::new(InMemoryStateStore::new()),
        Arc::new(SimulatedAwsBackend::new()),
    ));

    let mut ctx = Context::default();
    ctx.request_id = "relative-ok".into();
    ctx.deadline = 600_000;
    let resp = handle_event(
        graph.clone(),
        LambdaEvent::new(
            LambdaRequest {
                items: vec![item("a", 10)],
                fail_request: false,
            },
            ctx,
        ),
    )
    .await
    .expect("relative deadline should succeed");
    assert_eq!(resp.request_id, "relative-ok");

    let mut ctx = Context::default();
    ctx.request_id = "relative-expired".into();
    ctx.deadline = 10;
    let err = handle_event(
        graph.clone(),
        LambdaEvent::new(
            LambdaRequest {
                items: vec![item("b", 20)],
                fail_request: false,
            },
            ctx,
        ),
    )
    .await
    .expect_err("relative deadline shorter than safety margin must fail");
    assert!(err.to_string().contains("invocation deadline exceeded"));

    Arc::try_unwrap(graph)
        .ok()
        .expect("sole graph owner")
        .shutdown(SIGTERM_DRAIN)
        .expect("clean stop");
}
