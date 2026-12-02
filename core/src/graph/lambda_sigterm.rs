//! SIGTERM shutdown for Lambda sandboxes (`lambda` feature, Unix).
//!
//! AWS Lambda sends SIGKILL 500 milliseconds after SIGTERM to the function
//! runtime. The handler requests graph shutdown and drains for at most that
//! bound (or a shorter timeout already set on the graph).
//!
//! The signal handler only stores an atomic flag. A waiter thread started at
//! install time performs the shutdown, matching the Ctrl-C path's work without
//! doing that work inside the signal handler.

// ss[impl graph.lambda.sigterm-shutdown]
#[cfg(any(test, all(unix, feature = "lambda")))]
use super::liveliness::GraphLiveliness;
// ss[impl graph.lambda.sigterm-shutdown]
#[cfg(any(test, all(unix, feature = "lambda")))]
use super::shutdown::watch_shutdown;
// ss[related philosophy.structural-hierarchy]
#[cfg(any(test, all(unix, feature = "lambda")))]
use crate::core_exec;
// ss[related philosophy.structural-hierarchy]
#[cfg(all(unix, feature = "lambda"))]
use log::warn;
// ss[related philosophy.structural-hierarchy]
#[cfg(any(test, all(unix, feature = "lambda")))]
use parking_lot::RwLock;
// ss[related philosophy.structural-hierarchy]
#[cfg(all(unix, feature = "lambda"))]
use std::sync::atomic::{AtomicBool, Ordering};
// ss[related philosophy.structural-hierarchy]
#[cfg(any(test, all(unix, feature = "lambda")))]
use std::sync::Arc;
// ss[related philosophy.structural-hierarchy]
use std::time::Duration;
#[cfg(any(test, all(unix, feature = "lambda")))]
use std::time::Instant;

/// Drain bound for a Lambda SIGTERM (500 milliseconds).
///
/// This matches the AWS Lambda function window between SIGTERM and SIGKILL.
// ss[impl graph.lambda.sigterm-shutdown]
pub const LAMBDA_SIGTERM_DRAIN: Duration = Duration::from_millis(500);

#[cfg(all(unix, feature = "lambda"))]
static SIGTERM_FLAG: AtomicBool = AtomicBool::new(false);

/// Request shutdown and drain for the Lambda SIGTERM budget.
// ss[impl graph.lambda.sigterm-shutdown]
#[cfg(any(test, all(unix, feature = "lambda")))]
pub(crate) fn request_stop_and_drain_for_lambda_sigterm(
    runtime_state: Arc<RwLock<GraphLiveliness>>,
    tel_prod_rate: Duration,
) {
    let now = Instant::now();
    let timeout = {
        let value1 = runtime_state.clone();
        let value2 = runtime_state.clone();
        core_exec::block_on(
            async move { GraphLiveliness::internal_request_shutdown(value1).await },
        );
        match value2.read().shutdown_timeout {
            Some(t) if t < LAMBDA_SIGTERM_DRAIN => t,
            _ => LAMBDA_SIGTERM_DRAIN,
        }
    };
    let _ = watch_shutdown(timeout, now, runtime_state, tel_prod_rate);
}

/// Install a Unix SIGTERM handler that drains the graph (Lambda feature only).
// ss[impl graph.lambda.sigterm-shutdown]
#[cfg(all(unix, feature = "lambda"))]
pub(crate) fn install_lambda_sigterm_handler(
    runtime_state: Arc<RwLock<GraphLiveliness>>,
    tel_prod_rate: Duration,
) {
    SIGTERM_FLAG.store(false, Ordering::SeqCst);
    // Waiter starts before the handler is armed.
    std::thread::Builder::new()
        .name("ss-lambda-sigterm".into())
        .spawn(move || {
            while !SIGTERM_FLAG.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
            }
            request_stop_and_drain_for_lambda_sigterm(runtime_state, tel_prod_rate);
        })
        .map_err(|e| {
            warn!("failed to start Lambda SIGTERM waiter: {e}");
            e
        })
        .ok();

    unsafe {
        extern "C" fn on_sigterm(_: libc::c_int) {
            SIGTERM_FLAG.store(true, Ordering::SeqCst);
        }
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = on_sigterm as extern "C" fn(libc::c_int) as libc::sighandler_t;
        act.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut act.sa_mask);
        let rc = libc::sigaction(libc::SIGTERM, &act, std::ptr::null_mut());
        if rc != 0 {
            warn!("failed to install Lambda SIGTERM handler (sigaction rc={rc})");
        }
    }
}

#[cfg(test)]
// ss[related graph.lambda.sigterm-shutdown]
mod tests {
    // ss[related philosophy.structural-hierarchy]
    use super::*;
    // ss[related philosophy.structural-hierarchy]
    use crate::graph::builder::GraphBuilder;
    // ss[related graph.lambda.sigterm-shutdown]
    use crate::graph::state::GraphLivelinessState;

    // ss[verify graph.lambda.sigterm-shutdown]
    #[test]
    fn lambda_sigterm_drain_is_500_milliseconds() {
        assert_eq!(LAMBDA_SIGTERM_DRAIN, Duration::from_millis(500));
    }

    // ss[verify graph.lambda.sigterm-shutdown]
    #[test]
    fn with_lambda_sigterm_hook_sets_the_builder_flag() {
        assert!(!GraphBuilder::for_testing().lambda_sigterm);
        assert!(
            GraphBuilder::for_testing()
                .with_lambda_sigterm_hook()
                .lambda_sigterm
        );
    }

    // ss[verify graph.lambda.sigterm-shutdown]
    #[test]
    fn sigterm_drain_requests_stop_on_a_running_graph() {
        let graph = GraphBuilder::for_testing().build(());
        graph.runtime_state.write().state = GraphLivelinessState::Running;
        let tel = Duration::from_millis(graph.telemetry_production_rate_ms);
        request_stop_and_drain_for_lambda_sigterm(graph.runtime_state.clone(), tel);
        let state = graph.runtime_state.read().state.clone();
        assert!(
            state == GraphLivelinessState::StopRequested
                || state == GraphLivelinessState::Stopped
                || state == GraphLivelinessState::StoppedUncleanly,
            "SIGTERM drain must request stop, got {state:?}"
        );
    }

    // ss[verify graph.lambda.sigterm-shutdown]
    #[cfg(all(unix, feature = "lambda"))]
    #[test]
    fn sigterm_signal_requests_stop_in_a_child_process() {
        if std::env::var("SS_LAMBDA_SIGTERM_CHILD").as_deref() == Ok("1") {
            let graph = GraphBuilder::for_testing()
                .with_lambda_sigterm_hook()
                .build(());
            graph.runtime_state.write().state = GraphLivelinessState::Running;
            let rc = unsafe { libc::raise(libc::SIGTERM) };
            if rc != 0 {
                std::process::exit(2);
            }
            let start = Instant::now();
            loop {
                let state = graph.runtime_state.read().state.clone();
                if state != GraphLivelinessState::Running {
                    std::process::exit(0);
                }
                if start.elapsed() > Duration::from_secs(2) {
                    std::process::exit(3);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        let exe = std::env::current_exe().expect("test exe");
        let output = std::process::Command::new(exe)
            .env("SS_LAMBDA_SIGTERM_CHILD", "1")
            .args([
                "graph::lambda_sigterm::tests::sigterm_signal_requests_stop_in_a_child_process",
                "--exact",
                "--nocapture",
            ])
            .output()
            .expect("spawn SIGTERM child");
        assert!(
            output.status.success(),
            "child must exit 0 after SIGTERM (status {:?})\nstdout:\n{}\nstderr:\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
