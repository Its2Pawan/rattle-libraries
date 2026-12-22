# rattle-sha256

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![License](https://img.shields.io/badge/license-MIT-blue)
![Status](https://img.shields.io/badge/status-research%20preview-yellow)

A small, dependency-free SHA-256 implementation (FIPS 180-4) for
[Rattle](https://github.com/anthropics/rattle) (the Rust-like verified
language, currently a research preview), whose standard library does not
yet include hashing.

**Author:** Its2Pawan

## Status — read this first

> Logic tested with rustc (plain Rust, std only); not yet
> compiled/verified with the Rattle compiler.

The code is written in a plain-Rust subset (std only, **zero external
crates**) so it compiles and its test suite runs with `rustc` today.
No claim is made that it has been compiled or verified by the Rattle
compiler — that step has not been done.

## Security scope — read this too

SHA-256 here is for **checksum / integrity** use: verifying that data is
unchanged, for example checking a downloaded file against a published
digest.

- **Not password hashing.** SHA-256 is fast and unsalted, which is exactly
  wrong for storing passwords. Use a dedicated password KDF instead
  (Argon2id, bcrypt, or scrypt).
- **Not a MAC.** A plain hash does not authenticate a message; anyone can
  recompute it. Use HMAC or a digital signature for authentication.
- This implementation has not had a side-channel or cryptographic audit.

## Features

- SHA-256 exactly as specified in FIPS 180-4 (initial values, round
  constants, message schedule, and padding)
- One-shot API: `hash(data) -> [u8; 32]` and `hash_hex(data) -> String`
- Streaming API: `Sha256` with `update(chunk)` / `finalize()`, accepting
  chunks of any size (including empty chunks and chunks that split blocks
  at any offset) — the digest depends only on the concatenated input
- `finalize_hex()` and `to_hex(&digest)` produce the standard 64-character
  lowercase hex form used for published checksums
- `reset()` to reuse a hasher; `finalize` consumes the hasher so input
  cannot be added after finalizing by mistake
- Constants `DIGEST_LEN` (32) and `BLOCK_LEN` (64)
- No allocation in the hashing path (`hash_hex`/`to_hex` allocate only the
  returned `String`)

## API examples

```rust
use rattle_sha256::{hash, hash_hex, to_hex, Sha256};

// One-shot, hex:
assert_eq!(
    hash_hex(b"abc"),
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
);

// One-shot, raw bytes:
let digest: [u8; 32] = hash(b"abc");
assert_eq!(to_hex(&digest), hash_hex(b"abc"));

// Streaming (e.g. a large file read piece by piece):
let mut hasher = Sha256::new();
hasher.update(b"ab");
hasher.update(b"c");
assert_eq!(hasher.finalize_hex(), hash_hex(b"abc"));
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program.

## Tests

The inline test suite checks the official FIPS 180-4 / NIST example
vectors — the empty string, `"abc"`, the 56-character message (which
exercises two-block padding), the 112-character message, and one million
`'a'` bytes fed through the streaming API — plus chunked-vs-one-shot
equality at many chunk sizes and every split point, padding-boundary
lengths, hex format, empty updates, and `reset` reuse.

## Build / test (plain rustc, no Cargo)

```sh
cd rattle-sha256
rustc --edition 2021 --test src/lib.rs -o /tmp/t-sha256
/tmp/t-sha256

# Example:
rustc --edition 2021 --crate-type rlib --crate-name rattle_sha256 src/lib.rs -o /tmp/librattle_sha256.rlib
rustc --edition 2021 examples/basic.rs --extern rattle_sha256=/tmp/librattle_sha256.rlib -o /tmp/rattle-sha256-basic
/tmp/rattle-sha256-basic
```

## Build (Rattle / Bazel)

`BUILD.bazel` declares the library with the Rattle rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(name = "rattle-sha256", deps = ["@rattle//library/std"])
```

This Bazel target has not been built with the Rattle toolchain yet (see
Status above).

## Notes / limitations

- Message length is tracked in a `u64` byte count, matching the 64-bit
  length field in SHA-256 padding; inputs of 2^61 bytes or more are out of
  scope for this implementation, as they are for the algorithm's padding
  format itself.
- Only SHA-256 is provided — no SHA-224/384/512, HMAC, or password KDF.

## License

MIT
