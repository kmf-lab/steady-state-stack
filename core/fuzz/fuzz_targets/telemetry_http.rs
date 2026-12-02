#![no_main]

//! Coverage-guided fuzz of the built-in telemetry HTTP request handler.

use libfuzzer_sys::fuzz_target;
use steady_state::fuzz_export::telemetry_http_response;

fn content_length(head: &str) -> Option<usize> {
    head.lines()
        .find_map(|l| l.strip_prefix("Content-Length: "))
        .and_then(|v| v.trim().parse().ok())
}

fuzz_target!(|data: &[u8]| {
    let slice = if data.len() > 2048 { &data[..2048] } else { data };
    let response = telemetry_http_response(slice);
    assert!(response.starts_with(b"HTTP/1.1 "), "every request gets an HTTP/1.1 status line");
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("response has a header terminator");
    let head = String::from_utf8_lossy(&response[..split]);
    if let Some(len) = content_length(&head) {
        assert_eq!(response.len() - split - 4, len, "body length matches Content-Length");
    }
});
