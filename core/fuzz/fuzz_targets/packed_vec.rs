#![no_main]

//! Coverage-guided fuzz of packed telemetry vector encode/decode.

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use steady_state::fuzz_export::packed_vec_round_trip;

#[derive(Arbitrary, Debug)]
struct FuzzPacked {
    first: Vec<i16>,
    second: Option<Vec<i16>>,
}

fuzz_target!(|input: FuzzPacked| {
    let first: Vec<i64> = input.first.into_iter().map(i64::from).take(32).collect();
    let second = input.second.map(|v| {
        v.into_iter().map(i64::from).take(32).collect::<Vec<i64>>()
    });
    packed_vec_round_trip(&first, second.as_deref());
});
