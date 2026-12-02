#![no_main]

//! Coverage-guided fuzz of the persistent-state JSON load.

use libfuzzer_sys::fuzz_target;
use steady_state::fuzz_export::load_persistent_state;

fuzz_target!(|data: &[u8]| {
    let slice = if data.len() > 4096 { &data[..4096] } else { data };
    let loaded = load_persistent_state(slice);
    // Load must agree with the JSON reader: a file loads when, and only when, it parses.
    let direct = serde_json::from_slice::<Vec<i64>>(slice).ok();
    assert_eq!(loaded, direct, "state load must match a plain JSON parse");
});
