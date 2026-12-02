#![no_main]

//! Coverage-guided fuzz of the `RUST_LOG` level parser.

use libfuzzer_sys::fuzz_target;
use steady_state::fuzz_export::parse_rust_log_level;
use steady_state::LogLevel;

fuzz_target!(|data: &[u8]| {
    let slice = if data.len() > 256 { &data[..256] } else { data };
    let spec = String::from_utf8_lossy(slice);
    let level = parse_rust_log_level(&spec);
    // A bare level name, in any letter case, parses to that level.
    for (name, want) in [
        ("off", LogLevel::Off),
        ("error", LogLevel::Error),
        ("warn", LogLevel::Warn),
        ("info", LogLevel::Info),
        ("debug", LogLevel::Debug),
        ("trace", LogLevel::Trace),
    ] {
        let upper = name.to_ascii_uppercase();
        assert!(matches!(
            (parse_rust_log_level(name), parse_rust_log_level(&upper)),
            (a, b) if format!("{a:?}") == format!("{want:?}") && format!("{b:?}") == format!("{want:?}")
        ));
        // A spec for another module that names no level of its own never changes the first token rule.
        let with_prefix = format!("steady_state={name},other=trace");
        assert_eq!(format!("{:?}", parse_rust_log_level(&with_prefix)), format!("{want:?}"));
    }
    // The parser is a pure function of its input.
    assert_eq!(format!("{level:?}"), format!("{:?}", parse_rust_log_level(&spec)));
});
