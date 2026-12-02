#![no_main]

//! Coverage-guided fuzz of Kruskal incidence packing (no OS threads).

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use steady_state::fuzz_export::{pack_kruskal, BundleFamily, PackEdge};

#[derive(Arbitrary, Debug)]
struct FuzzEdge {
    from: u8,
    to: u8,
    capacity: u8,
    byte_extra: u8,
    with_bundle: bool,
    family_key: u8,
}

#[derive(Arbitrary, Debug)]
struct FuzzKruskal {
    ids: Vec<u8>,
    slots: u8,
    edges: Vec<FuzzEdge>,
}

fuzz_target!(|input: FuzzKruskal| {
    let mut ids: Vec<usize> = input.ids.into_iter().map(usize::from).take(32).collect();
    ids.sort_unstable();
    ids.dedup();
    let slots = (usize::from(input.slots) % 16) + 1;

    if ids.is_empty() {
        let clusters = pack_kruskal(&ids, &[], slots);
        assert!(clusters.is_empty());
        return;
    }

    let n = ids.len();
    let edges: Vec<PackEdge> = input
        .edges
        .into_iter()
        .take(64)
        .map(|e| {
            let from = ids[usize::from(e.from) % n];
            let to = ids[usize::from(e.to) % n];
            let capacity = (usize::from(e.capacity) % 64) + 1;
            PackEdge {
                from,
                to,
                capacity,
                byte_footprint: capacity.saturating_mul(8)
                    .saturating_add(usize::from(e.byte_extra)),
                bundle_family: if e.with_bundle {
                    Some(BundleFamily {
                        producer: from,
                        family_key: usize::from(e.family_key),
                    })
                } else {
                    None
                },
            }
        })
        .collect();

    let clusters = pack_kruskal(&ids, &edges, slots);
    assert!(
        clusters.len() <= slots.min(ids.len()),
        "kruskal cluster count {} > slots.min(n) {}",
        clusters.len(),
        slots.min(ids.len())
    );
    let mut flat: Vec<usize> = clusters.iter().flatten().copied().collect();
    flat.sort_unstable();
    assert_eq!(flat, ids, "pack_kruskal must cover each actor once");
});
