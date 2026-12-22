//! rattle-sha256 — SHA-256 (FIPS 180-4) for checksums and integrity.
//!
//! Written in plain Rust (std only, zero external crates) so the logic can be
//! compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! # Security scope — read this
//!
//! SHA-256 here is for **checksum / integrity** use (for example verifying a
//! downloaded file against a published digest). It is **not** password
//! hashing: it is fast and unsalted, so never store passwords with it — use
//! a dedicated password KDF (Argon2id, bcrypt, or scrypt) instead. A plain
//! hash is also not a MAC; authenticating messages needs HMAC or a signature.
//!
//! # Example
//! ```
//! // (illustrative; see examples/basic.rs for a runnable program)
//! // assert_eq!(
//! //     rattle_sha256::hash_hex(b"abc"),
//! //     "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
//! // );
//! ```

/// Length of a SHA-256 digest, in bytes.
pub const DIGEST_LEN: usize = 32;

/// Length of one SHA-256 compression block, in bytes.
pub const BLOCK_LEN: usize = 64;

/// Initial hash values: first 32 bits of the fractional parts of the square
/// roots of the first eight primes (FIPS 180-4 §5.3.3).
const INITIAL_STATE: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Round constants: first 32 bits of the fractional parts of the cube roots
/// of the first sixty-four primes (FIPS 180-4 §4.2.2).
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

/// Streaming SHA-256 hasher.
///
/// Feed input with [`Sha256::update`] in chunks of any size, then call
/// [`Sha256::finalize`] (or [`Sha256::finalize_hex`]) to get the digest.
/// Chunk boundaries never affect the result: hashing `a` then `b` gives the
/// same digest as hashing their concatenation at once.
#[derive(Debug, Clone)]
pub struct Sha256 {
    state: [u32; 8],
    /// Partial block waiting to be filled (first `buffer_len` bytes valid).
    buffer: [u8; BLOCK_LEN],
    buffer_len: usize,
    /// Total message bytes fed so far (before padding).
    total_len: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    /// Create a fresh hasher with no input.
    ///
    /// Ensures: `Sha256::new().finalize()` equals `hash(b"")`.
    pub fn new() -> Self {
        Sha256 {
            state: INITIAL_STATE,
            buffer: [0u8; BLOCK_LEN],
            buffer_len: 0,
            total_len: 0,
        }
    }

    /// Reset to the fresh, empty-input state so the hasher can be reused.
    ///
    /// Ensures: after `reset`, the hasher behaves exactly like `Sha256::new()`.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Feed the next chunk of input. Chunks may be empty and of any size.
    ///
    /// Requires: nothing — every byte slice is valid input.
    /// Ensures: the eventual digest equals the one-shot hash of all chunks
    /// concatenated in the order they were fed.
    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);

        // Top up a pending partial block first.
        if self.buffer_len > 0 {
            let take = core::cmp::min(BLOCK_LEN - self.buffer_len, data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            data = &data[take..];
            if self.buffer_len == BLOCK_LEN {
                let block = self.buffer;
                compress(&mut self.state, &block);
                self.buffer_len = 0;
            }
        }

        // Process whole blocks straight from the input.
        while data.len() >= BLOCK_LEN {
            let mut block = [0u8; BLOCK_LEN];
            block.copy_from_slice(&data[..BLOCK_LEN]);
            compress(&mut self.state, &block);
            data = &data[BLOCK_LEN..];
        }

        // Stash the remainder.
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffer_len = data.len();
        }
    }

    /// Finish hashing and return the 32-byte digest. Consumes the hasher, so
    /// input cannot be added after finalizing by mistake.
    ///
    /// Ensures: the result is the FIPS 180-4 SHA-256 of all bytes fed via
    /// `update`, including correct padding for every message length.
    pub fn finalize(mut self) -> [u8; DIGEST_LEN] {
        // Padding (FIPS 180-4 §5.1.1): append 0x80, then zeros until the
        // block has room for the 64-bit big-endian message bit length.
        let bit_len = self.total_len.wrapping_mul(8);
        self.update_padding_byte(0x80);
        while self.buffer_len != 56 {
            self.update_padding_byte(0x00);
        }
        for byte in bit_len.to_be_bytes() {
            self.update_padding_byte(byte);
        }
        debug_assert_eq!(self.buffer_len, 0);

        let mut digest = [0u8; DIGEST_LEN];
        for (i, word) in self.state.iter().enumerate() {
            digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        digest
    }

    /// Finish hashing and return the digest as 64 lowercase hex characters.
    ///
    /// Ensures: `finalize_hex()` equals `to_hex(&finalize())` for the same input.
    pub fn finalize_hex(self) -> String {
        to_hex(&self.finalize())
    }

    /// Push one padding byte through the block buffer without counting it in
    /// `total_len` (padding is not part of the message).
    fn update_padding_byte(&mut self, byte: u8) {
        self.buffer[self.buffer_len] = byte;
        self.buffer_len += 1;
        if self.buffer_len == BLOCK_LEN {
            let block = self.buffer;
            compress(&mut self.state, &block);
            self.buffer_len = 0;
        }
    }
}

/// One-shot SHA-256 of `data`.
///
/// Ensures: result equals streaming the same bytes through [`Sha256`] in any
/// chunking, and matches the FIPS 180-4 test vectors (see tests).
pub fn hash(data: &[u8]) -> [u8; DIGEST_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize()
}

/// One-shot SHA-256 of `data` as 64 lowercase hex characters.
///
/// Ensures: result equals `to_hex(&hash(data))` and has length 64.
pub fn hash_hex(data: &[u8]) -> String {
    to_hex(&hash(data))
}

/// Encode a digest as 64 lowercase hex characters, most significant nibble
/// first — the usual published-checksum format.
///
/// Ensures: output length is exactly 64 and every character is in
/// `0-9a-f`.
pub fn to_hex(digest: &[u8; DIGEST_LEN]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(DIGEST_LEN * 2);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

/// The SHA-256 compression function over one 64-byte block
/// (FIPS 180-4 §6.2.2). All additions wrap modulo 2^32.
fn compress(state: &mut [u32; 8], block: &[u8; BLOCK_LEN]) {
    // Message schedule: 16 big-endian words, expanded to 64.
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (
        state[0], state[1], state[2], state[3], state[4], state[5], state[6], state[7],
    );

    for i in 0..64 {
        let big_s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(big_s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let big_s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = big_s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

#[cfg(test)]
mod tests {
    use super::*;

    // Official FIPS 180-4 / NIST example vectors.

    #[test]
    fn empty_input_vector() {
        assert_eq!(
            hash_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn abc_vector() {
        assert_eq!(
            hash_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn fifty_six_char_vector() {
        // 56 bytes: padding no longer fits in the same block (56 + 1 + 8 > 64),
        // so this exercises the two-block padding path.
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(msg.len(), 56);
        assert_eq!(
            hash_hex(msg),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn one_hundred_twelve_char_vector() {
        let msg = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmno\
                    ijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        assert_eq!(msg.len(), 112);
        assert_eq!(
            hash_hex(msg),
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
        );
    }

    #[test]
    fn million_a_streaming_vector() {
        // One million 'a' bytes, fed in 1,000-byte chunks.
        let mut hasher = Sha256::new();
        let chunk = [b'a'; 1000];
        for _ in 0..1000 {
            hasher.update(&chunk);
        }
        assert_eq!(
            hasher.finalize_hex(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn chunked_equals_one_shot() {
        // Deterministic pseudo-random-ish input, longer than several blocks.
        let data: Vec<u8> = (0..10_000u32).map(|i| (i.wrapping_mul(31) >> 3) as u8).collect();
        let expected = hash(&data);
        for chunk_size in [1usize, 2, 3, 7, 55, 56, 63, 64, 65, 127, 128, 1000, 9999] {
            let mut hasher = Sha256::new();
            for chunk in data.chunks(chunk_size) {
                hasher.update(chunk);
            }
            assert_eq!(hasher.finalize(), expected, "chunk_size={chunk_size}");
        }
    }

    #[test]
    fn every_split_point_equals_one_shot() {
        let data: Vec<u8> = (0u8..=255).collect();
        let expected = hash(&data);
        for split in 0..=data.len() {
            let mut hasher = Sha256::new();
            hasher.update(&data[..split]);
            hasher.update(&data[split..]);
            assert_eq!(hasher.finalize(), expected, "split={split}");
        }
    }

    #[test]
    fn padding_boundary_lengths() {
        // Lengths around the 55/56/64-byte padding boundaries, two blocks
        // included: streaming one byte at a time must match one-shot.
        for len in [0usize, 1, 54, 55, 56, 57, 63, 64, 65, 118, 119, 120, 121, 127, 128, 129] {
            let data = vec![b'x'; len];
            let mut hasher = Sha256::new();
            for byte in &data {
                hasher.update(&[*byte]);
            }
            assert_eq!(hasher.finalize(), hash(&data), "len={len}");
        }
    }

    #[test]
    fn hex_format() {
        let hex = hash_hex(b"abc");
        assert_eq!(hex.len(), 64);
        assert!(hex.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
        assert_eq!(hex, to_hex(&hash(b"abc")));
        // Known byte-to-hex mapping, including leading zeros.
        let mut digest = [0u8; DIGEST_LEN];
        digest[0] = 0x00;
        digest[1] = 0x0f;
        digest[2] = 0xa5;
        digest[31] = 0xff;
        let encoded = to_hex(&digest);
        assert!(encoded.starts_with("000fa5"));
        assert!(encoded.ends_with("ff"));
        assert_eq!(encoded.len(), 64);
    }

    #[test]
    fn empty_updates_are_noops() {
        let mut hasher = Sha256::new();
        hasher.update(b"");
        hasher.update(b"ab");
        hasher.update(b"");
        hasher.update(b"c");
        hasher.update(b"");
        assert_eq!(hasher.finalize(), hash(b"abc"));
    }

    #[test]
    fn reset_reuses_hasher() {
        let mut hasher = Sha256::new();
        hasher.update(b"some earlier input that must be forgotten");
        hasher.reset();
        hasher.update(b"abc");
        assert_eq!(hasher.finalize(), hash(b"abc"));

        let mut fresh = Sha256::default();
        fresh.update(b"abc");
        assert_eq!(fresh.finalize_hex(), hash_hex(b"abc"));
    }

    #[test]
    fn digest_is_32_bytes_and_input_sensitive() {
        assert_eq!(hash(b"abc").len(), DIGEST_LEN);
        assert_ne!(hash(b"abc"), hash(b"abd"));
        assert_ne!(hash(b"abc"), hash(b"abc\x00"));
    }
}
