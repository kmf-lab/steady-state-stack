//! SHA-256 sidecar digest for persistent state files, so a change to stored bytes is detected on load.

// ss[related state.persistent-load]
use std::fs;
// ss[related state.persistent-load]
use std::path::{Path, PathBuf};

/// Round constants of SHA-256 (FIPS 180-4, section 4.2.2).
// ss[related state.persistent-load]
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Pure-Rust SHA-256 of `data`, as 64 lowercase hex characters. No new dependency.
// ss[impl state.persistent-load]
pub(super) fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    let mut out = String::with_capacity(64);
    for v in h {
        out.push_str(&format!("{v:08x}"));
    }
    out
}

/// Path of the sidecar digest file: `<file_path>.sha256`.
// ss[related state.persistent-load]
pub(super) fn sidecar_path(file_path: &Path) -> PathBuf {
    let mut name = file_path.as_os_str().to_os_string();
    name.push(".sha256");
    PathBuf::from(name)
}

/// Write the sidecar digest of the bytes just written to `file_path`.
// ss[impl state.persistent-load]
pub(super) fn write_sidecar(file_path: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let mut hex = sha256_hex(bytes);
    hex.push('\n');
    fs::write(sidecar_path(file_path), hex)
}

/// True when the file may be loaded.
///
/// A legacy file with no sidecar loads as before. When the sidecar exists, the SHA-256 of
/// `bytes` must equal the stored digest; otherwise the change is logged and the file is rejected.
// ss[impl state.persistent-load]
pub(super) fn sidecar_accepts(file_path: &Path, bytes: &[u8]) -> bool {
    let sidecar = sidecar_path(file_path);
    if !sidecar.exists() {
        return true;
    }
    let stored = match fs::read_to_string(&sidecar) {
        Ok(text) => text.trim().to_ascii_lowercase(),
        Err(e) => {
            log::error!(
                "persistent state integrity: cannot read sidecar {}: {e}; rejecting {}",
                sidecar.display(),
                file_path.display()
            );
            return false;
        }
    };
    let actual = sha256_hex(bytes);
    if stored == actual {
        true
    } else {
        log::error!(
            "persistent state integrity: SHA-256 of {} does not match sidecar {} (tamper or corruption detected); rejecting file",
            file_path.display(),
            sidecar.display()
        );
        false
    }
}
