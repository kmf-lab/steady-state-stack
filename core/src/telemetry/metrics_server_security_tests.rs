//! Security tests for the built-in telemetry HTTP handler: unknown routes, path traversal, and read-only behavior.
//! Why: docs/THREAT-MODEL.md names these tests as the controls for the telemetry boundary.

#[cfg(all(test, any(feature = "telemetry_server_builtin", feature = "telemetry_server_cdn")))]
// ss[related telemetry.builtin-server+2]
mod telemetry_security_tests {
    use crate::telemetry::metrics_server::fuzz_serve_request;

    fn status_line(request: &str) -> String {
        let response = fuzz_serve_request(request.as_bytes());
        let text = String::from_utf8_lossy(&response).to_string();
        text.lines().next().unwrap_or("").to_string()
    }

    #[test]
    // ss[verify telemetry.builtin-server+2]
    fn traversal_and_unknown_paths_get_404_and_no_file_bytes() {
        for path in [
            "/etc/passwd",
            "/../../../etc/passwd",
            "/%2e%2e/%2e%2e/etc/passwd",
            "/..%2f..%2fetc%2fpasswd",
            "/nope",
            "/Cargo.toml",
            "//etc/passwd",
        ] {
            let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n");
            let response = fuzz_serve_request(request.as_bytes());
            let text = String::from_utf8_lossy(&response);
            assert!(text.starts_with("HTTP/1.1 404"), "path {path} gave {:?}", text.lines().next());
            assert!(!text.contains("root:"), "path {path} leaked file bytes");
            assert!(!text.contains("[package]"), "path {path} leaked file bytes");
        }
    }

    #[test]
    // ss[verify telemetry.builtin-server+2]
    fn other_methods_do_not_change_state_or_reach_files() {
        for method in ["POST", "PUT", "DELETE", "PATCH"] {
            let line = status_line(&format!("{method} /etc/passwd HTTP/1.1\r\n\r\n"));
            assert!(line.starts_with("HTTP/1.1 404"), "{method} gave {line}");
        }
        // The /set route accepts a query but changes nothing, so the config stays as served before.
        let before = fuzz_serve_request(b"GET /config HTTP/1.1\r\n\r\n");
        let set = status_line("GET /set?rankdir=LR&show=a HTTP/1.1\r\n\r\n");
        assert!(set.starts_with("HTTP/1.1 400"), "set gave {set}");
        let after = fuzz_serve_request(b"GET /config HTTP/1.1\r\n\r\n");
        assert_eq!(before, after, "/set must not change the served config");
    }

    #[test]
    // ss[verify telemetry.builtin-server+2]
    fn empty_and_garbage_requests_do_not_panic() {
        assert!(status_line("").starts_with("HTTP/1.1"));
        assert!(status_line("\u{0}\u{1}\u{2}").starts_with("HTTP/1.1"));
        let long = format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(5000));
        assert!(status_line(&long).starts_with("HTTP/1.1 404"));
    }
}
