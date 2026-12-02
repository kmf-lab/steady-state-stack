#![no_main]

//! Coverage-guided fuzz of Aeron fragment reassembly into a stream channel.

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use steady_state::fuzz_export::{aeron_fragments_reassemble, AeronFragment};

#[derive(Arbitrary, Debug)]
struct Frag {
    session: u8,
    payload: Vec<u8>,
    is_end: bool,
}

fuzz_target!(|frags: Vec<Frag>| {
    let fragments: Vec<AeronFragment> = frags
        .into_iter()
        .take(256)
        .map(|f| AeronFragment {
            session: i32::from(f.session % 4),
            payload: f.payload,
            is_end: f.is_end,
        })
        .collect();
    aeron_fragments_reassemble(&fragments);
});
