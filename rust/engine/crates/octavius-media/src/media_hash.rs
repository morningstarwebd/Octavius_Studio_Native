//! Content-hash an asset on disk. Native mirror of `media/storage/hashing.ts`
//! `hashFile` (uses `crypto.subtle.digest('SHA-256', ...)` in the browser).
//! The runtime audio mixer already resolves `runtime://sha256:<hash>` assets
//! against `assets_dir/<hash>` + extension fallbacks; this writer produces
//! the `<hash>` half of that contract.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};

/// Streaming SHA-256 over the file contents.
pub fn sha256_of_file(path: &Path) -> Result<String> {
    let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).with_context(|| "read")?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.hex_digest())
}

/// Minimal pure-Rust SHA-256. Hashes are stable across chunk boundaries
/// and produce the canonical 64-char hex digest the runtime expects.
pub struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    bit_count: u64,
}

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

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buffer: [0u8; 64],
            buffer_len: 0,
            bit_count: 0,
        }
    }

    pub fn update(&mut self, chunk: &[u8]) {
        self.bit_count = self.bit_count.wrapping_add((chunk.len() as u64) * 8);
        for byte in chunk {
            self.buffer[self.buffer_len] = *byte;
            self.buffer_len += 1;
            if self.buffer_len == 64 {
                self.consume_block();
                self.buffer_len = 0;
            }
        }
    }

    pub fn hex_digest(self) -> String {
        let mut s = self;
        let bit_count = s.bit_count;
        let pad_start = s.buffer_len;
        s.buffer[pad_start] = 0x80;
        if pad_start >= 56 {
            for i in (pad_start + 1)..64 {
                s.buffer[i] = 0;
            }
            s.consume_block();
            for i in 0..56 {
                s.buffer[i] = 0;
            }
        } else {
            for i in (pad_start + 1)..56 {
                s.buffer[i] = 0;
            }
        }
        s.buffer[56..64].copy_from_slice(&bit_count.to_be_bytes());
        s.consume_block();
        let mut out = String::with_capacity(64);
        for word in s.state.iter() {
            for byte in word.to_be_bytes() {
                out.push_str(&format!("{byte:02x}"));
            }
        }
        out
    }

    fn consume_block(&mut self) {
        let mut w = [0u32; 64];
        for (i, chunk) in self.buffer.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];
        let mut e = self.state[4];
        let mut f = self.state[5];
        let mut g = self.state[6];
        let mut h = self.state[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let mj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(mj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_string_digest_is_known_constant() {
        let h = Sha256::new().hex_digest();
        assert_eq!(
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            h
        );
    }

    #[test]
    fn abc_digest_matches_fips() {
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            h.hex_digest()
        );
    }

    #[test]
    fn multi_block_update_matches_one_shot() {
        let bytes: Vec<u8> = (0u8..=200).cycle().take(1024).collect();
        let mut once = Sha256::new();
        once.update(&bytes);
        let one = once.hex_digest();

        let mut chunked = Sha256::new();
        for c in bytes.chunks(37) {
            chunked.update(c);
        }
        let two = chunked.hex_digest();
        assert_eq!(one, two);
    }

    #[test]
    fn sha256_of_file_streaming_matches_one_shot() {
        let dir = std::env::temp_dir().join("octavius-sha-file");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bytes.bin");
        std::fs::write(&path, &{
            let mut v = Vec::new();
            for i in 0..(128 * 1024 + 17) {
                v.push((i % 251) as u8);
            }
            v
        })
        .unwrap();
        let hash = sha256_of_file(&path).unwrap();
        assert_eq!(hash.len(), 64);
        // Verify via one-shot equivalent.
        let bytes = std::fs::read(&path).unwrap();
        let mut h = Sha256::new();
        h.update(&bytes);
        assert_eq!(hash, h.hex_digest());
    }
}
