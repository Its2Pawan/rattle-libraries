// Runnable example. With plain rustc (no Cargo):
//   rustc --edition 2021 --crate-type rlib --crate-name rattle_sha256 src/lib.rs -o /tmp/librattle_sha256.rlib
//   rustc --edition 2021 examples/basic.rs --extern rattle_sha256=/tmp/librattle_sha256.rlib -o /tmp/rattle-sha256-basic
//   /tmp/rattle-sha256-basic

use rattle_sha256::{hash, hash_hex, to_hex, Sha256};

fn main() {
    // One-shot hashing, as hex (the usual published-checksum format).
    println!("sha256(\"\")    = {}", hash_hex(b""));
    println!("sha256(\"abc\") = {}", hash_hex(b"abc"));

    // One-shot hashing as raw bytes.
    let digest = hash(b"abc");
    println!("digest bytes  = {} bytes, hex {}", digest.len(), to_hex(&digest));

    // Streaming: feed the input in chunks of any size. The result is the
    // same as hashing the whole input at once — handy for large files read
    // piece by piece.
    let mut hasher = Sha256::new();
    for chunk in [b"ab".as_slice(), b"c".as_slice()] {
        hasher.update(chunk);
    }
    let streamed = hasher.finalize_hex();
    println!("streamed      = {}", streamed);
    assert_eq!(streamed, hash_hex(b"abc"));

    // Integrity check against a known-good checksum.
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    if hash_hex(b"abc") == expected {
        println!("checksum OK: input matches the published digest");
    } else {
        println!("checksum MISMATCH: do not trust this input");
    }
}
