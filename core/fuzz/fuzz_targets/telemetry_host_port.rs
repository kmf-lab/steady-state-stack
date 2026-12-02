#![no_main]

//! Coverage-guided fuzz of the telemetry bind address parser (`host:port`).

use libfuzzer_sys::fuzz_target;
use steady_state::fuzz_export::parse_host_port;

fuzz_target!(|data: &[u8]| {
    let slice = if data.len() > 128 { &data[..128] } else { data };
    let addr = String::from_utf8_lossy(slice);
    if let Some((host, port)) = parse_host_port(&addr) {
        // A parsed address must format back to an address that parses the same way.
        let again = parse_host_port(&format!("{host}:{port}"));
        assert_eq!(again, Some((host, port)), "host:port round trip");
    }
});
