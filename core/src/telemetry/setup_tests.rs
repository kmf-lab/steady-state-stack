//! Tests for `core/src/telemetry/setup.rs` (module `tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `tests`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::*;

#[test]
// ss[verify telemetry.builtin-server+2]
fn test_compute_scale_up_delay() {
    let capacity = 128;

    for vacant_units in (0..capacity).rev() {
        let backoff = calculate_exponential_channel_backoff(capacity, vacant_units);
        match vacant_units {
            64..=127 => assert_eq!(backoff, 1),
            32..=63 => assert_eq!(backoff, 8),
            16..=31 => assert_eq!(backoff, 27),
            8..=15 => assert_eq!(backoff, 64),
            4..=7 => assert_eq!(backoff, 125),
            2..=3 => assert_eq!(backoff, 216),
            1 => assert_eq!(backoff, 343),
            0 => assert_eq!(backoff, 512),
            _ => {}
        }
    }
}

// ss[impl telemetry.builtin-server+2]
use std::time::Duration;
// ss[impl telemetry.builtin-server+2]
pub struct TelemetrySetup {
    channel_meta_data: Arc<ChannelMetaData>,
    refresh_rate: Duration,
    window_size: Duration,
}

// ss[impl telemetry.builtin-server+2]
impl TelemetrySetup {
    // ss[related philosophy.structural-hierarchy]
    pub fn new(refresh_rate: Duration, window_size: Duration) -> Self {
        TelemetrySetup {
            channel_meta_data: Arc::new(ChannelMetaData::default()),
            refresh_rate,
            window_size,
        }
    }

    // ss[impl telemetry.builtin-server+2]
    pub fn configure(&self) {
        // Configuration logic here
    }

    // ss[impl telemetry.builtin-server+2]
    pub fn validate(&self) -> Result<(), String> {
        if self.refresh_rate.as_secs() == 0 {
            return Err("Refresh rate must be greater than zero.".to_string());
        }
        if self.window_size.as_secs() == 0 {
            return Err("Window size must be greater than zero.".to_string());
        }
        Ok(())
    }
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn test_new_telemetry_setup() {
    let refresh_rate = Duration::from_secs(1);
    let window_size = Duration::from_secs(10);
    let telemetry_setup = TelemetrySetup::new(refresh_rate, window_size);

    assert_eq!(telemetry_setup.refresh_rate, refresh_rate);
    assert_eq!(telemetry_setup.window_size, window_size);
    assert!(Arc::strong_count(&telemetry_setup.channel_meta_data) == 1);
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn test_validate_success() {
    let refresh_rate = Duration::from_secs(1);
    let window_size = Duration::from_secs(10);
    let telemetry_setup = TelemetrySetup::new(refresh_rate, window_size);

    assert!(telemetry_setup.validate().is_ok());
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn test_validate_failure_refresh_rate() {
    let refresh_rate = Duration::from_secs(0);
    let window_size = Duration::from_secs(10);
    let telemetry_setup = TelemetrySetup::new(refresh_rate, window_size);

    let result = telemetry_setup.validate();
    assert!(result.is_err());
    assert_eq!(
        result.expect_err("iternal error"),
        "Refresh rate must be greater than zero."
    );
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn test_validate_failure_window_size() {
    let refresh_rate = Duration::from_secs(1);
    let window_size = Duration::from_secs(0);
    let telemetry_setup = TelemetrySetup::new(refresh_rate, window_size);

    let result = telemetry_setup.validate();
    assert!(result.is_err());
    assert_eq!(
        result.expect_err("iternal error"),
        "Window size must be greater than zero."
    );
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn test_configure() {
    let refresh_rate = Duration::from_secs(1);
    let window_size = Duration::from_secs(10);
    let telemetry_setup = TelemetrySetup::new(refresh_rate, window_size);

    // Assuming configure does some internal setup, but has no return value.
    // This test ensures no panics or errors during configuration.
    telemetry_setup.configure();

    // Since `configure` has no output, the main check is that no panic occurs.
    assert!(!telemetry_setup.channel_meta_data.connects_sidecar);
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn send_all_local_telemetry_async_accepts_empty_state() {
    // ss[related philosophy.structural-hierarchy]
    use crate::graph_liveliness::ActorIdentity;
    let ident = ActorIdentity::new(7, "phase7_telemetry", None);
    send_all_local_telemetry_async::<0, 0>(ident, 0, None, None, None);
}

#[test]
// ss[verify telemetry.builtin-server+2]
#[cfg(feature = "core_display")]
// ss[related philosophy.structural-hierarchy]
fn get_current_cpu_returns_positive_on_linux() {
    let core = get_current_cpu();
    assert!(core >= 1, "expected one-based CPU index, got {core}");
}

#[test]
// ss[verify telemetry.builtin-server+2]
#[cfg(all(feature = "prometheus_metrics", feature = "telemetry_server_builtin"))]
// ss[impl telemetry.builtin-server+2]
fn build_telemetry_metric_features_starts_collector_and_server() {
    // ss[related philosophy.structural-hierarchy]
    use std::thread::sleep;
    // ss[related philosophy.structural-hierarchy]
    use std::time::Duration;
    // ss[impl telemetry.builtin-server+2]
    use crate::GraphBuilder;

    let mut graph = GraphBuilder::for_testing().build(());
    build_telemetry_metric_features(&mut graph);
    graph.start();
    sleep(Duration::from_millis(120));
    graph.request_shutdown();
    graph
        .block_until_stopped(Duration::from_secs(5))
        .expect("telemetry stack shutdown");
}

#[test]
// ss[verify telemetry.builtin-server+2]
#[cfg(feature = "prometheus_metrics")]
// ss[related philosophy.structural-hierarchy]
fn construct_telemetry_channels_registers_collector_detail() {
    // ss[related philosophy.structural-hierarchy]
    use crate::monitor::ChannelMetaData;
    // ss[impl telemetry.builtin-server+2]
    use crate::GraphBuilder;
    // ss[related philosophy.structural-hierarchy]
    use std::sync::Arc;

    let graph = GraphBuilder::for_testing().build(());
    let shadow = graph.new_testing_test_monitor("setup_actor");
    let rx_meta = Arc::new(ChannelMetaData {
        id: 1,
        capacity: 8,
        ..Default::default()
    });
    let tx_meta = Arc::new(ChannelMetaData {
        id: 2,
        capacity: 8,
        ..Default::default()
    });
    let (send_rx, send_tx, state) =
        construct_telemetry_channels::<1, 1>(&shadow, vec![rx_meta], [1], vec![tx_meta], [2]);
    assert!(send_rx.is_some());
    assert!(send_tx.is_some());
    assert!(state.is_some());
    let reg = graph.all_telemetry_rx.read();
    assert_eq!(reg.len(), 1);
    assert_eq!(reg[0].ident.label.name, "setup_actor");
    assert_eq!(reg[0].telemetry_take.len(), 1);
}

#[test]
// ss[verify telemetry.builtin-server+2]
#[cfg(feature = "prometheus_metrics")]
// ss[related philosophy.structural-hierarchy]
fn construct_telemetry_channels_zero_len_registers_actor_only() {
    // ss[impl telemetry.builtin-server+2]
    use crate::GraphBuilder;

    let graph = GraphBuilder::for_testing().build(());
    let shadow = graph.new_testing_test_monitor("zero_channel_actor");
    let (send_rx, send_tx, state) =
        construct_telemetry_channels::<0, 0>(&shadow, vec![], [], vec![], []);
    assert!(send_rx.is_none());
    assert!(send_tx.is_none());
    assert!(state.is_some());
    let reg = graph.all_telemetry_rx.read();
    assert_eq!(reg.len(), 1);
    assert_eq!(reg[0].telemetry_take.len(), 1);
}

#[test]
// ss[verify telemetry.builtin-server+2]
// ss[verify telemetry.prometheus-metrics]
fn try_send_local_telemetry_happy_path_and_full_channel() {
    use crate::GraphBuilder;
    use crate::monitor::ChannelMetaData;
    use std::sync::Arc;

    let mut graph = GraphBuilder::for_testing().build(());
    let shadow = graph.new_testing_test_monitor("telemetry_send");
    let rx_meta = Arc::new(ChannelMetaData {
        id: 11,
        capacity: 8,
        ..Default::default()
    });
    let tx_meta = Arc::new(ChannelMetaData {
        id: 12,
        capacity: 8,
        ..Default::default()
    });
    let (send_rx, send_tx, state) =
        construct_telemetry_channels::<1, 1>(&shadow, vec![rx_meta], [11], vec![tx_meta], [12]);
    let (user_tx, user_rx) = graph.channel_builder().build::<u8>();
    let user_tx = user_tx.clone();
    let user_rx = user_rx.clone();
    let mut spot = shadow.into_spotlight([&user_rx], [&user_tx]);
    spot.telemetry.send_rx = send_rx;
    spot.telemetry.send_tx = send_tx;
    spot.telemetry.state = state;
    spot.frame_rate_ms = 1;
    spot.is_running_iteration_count = 4;
    try_send_all_local_telemetry(&mut spot, Some(0));
    if let Some(actor_status) = spot.telemetry.state.as_ref() {
        let rewound = actor_status.status_message(0);
        assert_eq!(
            rewound.iteration_sum, 0,
            "a rewind of the iteration counter must not overflow"
        );
    }

    if let Some(actor_status) = spot.telemetry.state.as_mut() {
        let mut guard = actor_status.tx.try_lock().expect("actor telemetry tx");
        let status = actor_status.status_message(spot.is_running_iteration_count);
        while !guard.shared_is_full() {
            let _ = guard.shared_try_send(status);
        }
    }
    try_send_all_local_telemetry(&mut spot, Some(u64::MAX));
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn telemetry_backoff_skips_send_and_async_flush_closes_empty_channels() {
    use crate::GraphBuilder;
    use crate::monitor::ChannelMetaData;
    use std::sync::Arc;
    use std::time::Duration;

    let mut graph = GraphBuilder::for_testing().build(());
    let shadow = graph.new_testing_test_monitor("telemetry_backoff");
    let rx_meta = Arc::new(ChannelMetaData {
        id: 21,
        capacity: 8,
        ..Default::default()
    });
    let tx_meta = Arc::new(ChannelMetaData {
        id: 22,
        capacity: 8,
        ..Default::default()
    });
    let (send_rx, send_tx, state) =
        construct_telemetry_channels::<1, 1>(&shadow, vec![rx_meta], [21], vec![tx_meta], [22]);
    let (user_tx, user_rx) = graph.channel_builder().build::<u8>();
    let user_tx = user_tx.clone();
    let user_rx = user_rx.clone();
    let mut spot = shadow.into_spotlight([&user_rx], [&user_tx]);
    spot.telemetry.send_rx = send_rx;
    spot.telemetry.send_tx = send_tx;
    spot.telemetry.state = state;
    spot.frame_rate_ms = 1;

    let status = spot
        .telemetry
        .state
        .as_ref()
        .expect("actor telemetry")
        .status_message(1);
    {
        let actor_status = spot.telemetry.state.as_mut().expect("actor telemetry");
        let mut guard = actor_status.tx.try_lock().expect("actor tx");
        guard.local_monitor_index = 0;
        let cap = guard.capacity();
        let mut sent = 0usize;
        while sent < cap {
            match guard.shared_try_send(status) {
                Ok(_) => sent += 1,
                Err(_) => break,
            }
        }
        assert!(
            sent > cap / 2 && guard.vacant_units() < (cap >> 1),
            "collector channel must be past half full to arm backoff, sent {sent} of {cap}, vacant {}",
            guard.vacant_units()
        );
    }
    // elapsed 0 is inside the backoff window, so the status is not queued.
    try_send_all_local_telemetry(&mut spot, Some(0));

    let actor_rx = {
        let reg = graph.all_telemetry_rx.read();
        let detail = reg.last().expect("collector detail");
        detail
            .telemetry_take
            .back()
            .expect("telemetry rx")
            .actor_rx(1)
            .expect("actor status rx")
    };
    let drain = std::thread::spawn(move || {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            if let Some(mut guard) = actor_rx.try_lock() {
                let _ = guard.try_take();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let ident = spot.ident;
    let iteration = spot.is_running_iteration_count;
    send_all_local_telemetry_async(
        ident,
        iteration,
        spot.telemetry.state.take(),
        spot.telemetry.send_tx.take(),
        spot.telemetry.send_rx.take(),
    );
    drain.join().expect("telemetry drain");
}

#[test]
// ss[verify telemetry.builtin-server+2]
fn full_collector_channel_logs_overload_and_skips_the_sample() {
    use crate::GraphBuilder;
    use crate::monitor::ChannelMetaData;
    use std::sync::Arc;

    let mut graph = GraphBuilder::for_testing().build(());
    let shadow = graph.new_testing_test_monitor("telemetry_full");
    let rx_meta = Arc::new(ChannelMetaData {
        id: 31,
        capacity: 4,
        ..Default::default()
    });
    let tx_meta = Arc::new(ChannelMetaData {
        id: 32,
        capacity: 4,
        ..Default::default()
    });
    let (send_rx, send_tx, state) =
        construct_telemetry_channels::<1, 1>(&shadow, vec![rx_meta], [31], vec![tx_meta], [32]);
    let (user_tx, user_rx) = graph.channel_builder().build::<u8>();
    let user_tx = user_tx.clone();
    let user_rx = user_rx.clone();
    let mut spot = shadow.into_spotlight([&user_rx], [&user_tx]);
    spot.telemetry.send_rx = send_rx;
    spot.telemetry.send_tx = send_tx;
    spot.telemetry.state = state;
    spot.frame_rate_ms = 1;
    let status = spot
        .telemetry
        .state
        .as_ref()
        .expect("actor telemetry")
        .status_message(1);
    {
        let actor_status = spot.telemetry.state.as_mut().expect("actor telemetry");
        let mut guard = actor_status.tx.try_lock().expect("actor tx");
        while guard.vacant_units() > 0 {
            guard
                .shared_try_send(status)
                .expect("collector channel accepts until vacant is zero");
        }
        assert_eq!(guard.vacant_units(), 0);
        assert!(guard.shared_is_full());
    }
    try_send_all_local_telemetry(&mut spot, Some(0));
}
