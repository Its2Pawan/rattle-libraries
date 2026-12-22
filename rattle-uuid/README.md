# rattle-uuid — UUID v4 Generator, Parser & Validator for Rattle / Rust (RFC 9562, std only)

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-std%20only%2C%20zero%20crates-green)
![Tests](https://img.shields.io/badge/tests-15%20passed%20(rustc)-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

> **Search description:** Dependency-free UUID library for the Rattle language and plain Rust: 16-byte Uuid type, version-4 construction from caller-supplied random bytes, strict hyphenated/simple/braced/URN parsing, validation, nil UUID and lowercase formatting. Pure byte/string logic, no I/O.

UUID values (RFC 9562, formerly RFC 4122) for
[Rattle](https://github.com/anthropics/rattle) programs: a 16-byte
`Uuid` type, version-4 construction from caller-supplied random
bytes, a seeded deterministic generator for tests, strict parsing of
the hyphenated / simple / braced / URN text forms, and lowercase
hyphenated formatting — as **pure byte/string logic** with no I/O.

**Author:** Its2Pawan

## Status

Logic tested with rustc (plain Rust, std only); not yet
compiled/verified with the Rattle compiler.

The code uses only the standard library and zero external crates,
and the test suite (15 tests) passes under
`rustc 1.75 --edition 2021`. Rattle is a research preview and its
compiler was not available in the build environment, so no claim of
Rattle verification is made.

## Install

```bash
# RattleHub (unofficial community registry CLI):
npx -y github:Its2Pawan/rattlehub install rattle-uuid

# Or straight from the monorepo installer:
npx -y github:Its2Pawan/rattle-libraries install --lib rattle-uuid
```

> Honest note: there is **no official `rattle install rattle-uuid` command yet** —
> Rattle has no official package registry. RattleHub is an unofficial,
> community-run index by Its2Pawan, not affiliated with Anthropic.
> Bazel target: `@rattle_libraries//rattle-uuid:rattle-uuid` (see `BUILD.bazel`;
> not yet built with the Rattle toolchain).

## Features

- **`Uuid` type** — wraps `[u8; 16]` in big-endian (text) order,
  with equality, hashing and total ordering over the raw bytes.
  `from_bytes` / `as_bytes` / `into_bytes` convert without touching
  any bits, so UUIDs of any version can be stored and inspected.
- **Version 4 from your randomness** — `Uuid::new_v4(random)` takes
  16 bytes from the caller, forces the version nibble to `4` and
  the variant bits to `10xx`, and passes the other 122 bits through
  unchanged. This library never gathers entropy itself; feed it a
  real CSPRNG in production.
- **Seeded generator for tests** — `SeededUuidGenerator::new(seed)`
  (splitmix64 seeding + xorshift64*) produces a reproducible
  sequence of v4 UUIDs: same seed, same sequence, every platform.
  **Not cryptographically secure** — never use it for tokens or
  anything security-sensitive.
- **Strict parsing** — hyphenated
  (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`), simple (32 hex digits),
  braced (`{...}`) and URN (`urn:uuid:...`) forms; hex digits and
  the URN prefix are case-insensitive. Surrounding whitespace,
  misplaced hyphens and non-hex characters are rejected with a
  typed `ParseError`, never silently repaired. `Uuid::validate(s)`
  is the boolean shortcut, and `FromStr` is implemented.
- **Formatting** — `Display` / `to_hyphenated_string()` give the
  canonical lowercase hyphenated form; `to_simple_string()`,
  `to_braced_string()` and `to_urn_string()` give the other forms.
  Every rendering parses back to the same UUID.
- **Inspection** — `Uuid::NIL` / `Uuid::nil()` / `is_nil()`,
  `version()` (high nibble of byte 6), `variant()` (`Ncs` /
  `Rfc9562` / `Microsoft` / `Reserved` from the top bits of byte 8),
  and `is_v4()`.

## Usage

```rust
use rattle_uuid::{SeededUuidGenerator, Uuid, Variant};

fn main() {
    // Deterministic generator (tests/fixtures; not secure).
    let mut gen = SeededUuidGenerator::new(42);
    let id = gen.next_uuid();
    assert_eq!(id.version(), 4);
    assert_eq!(id.variant(), Variant::Rfc9562);
    assert!(id.is_v4());

    // v4 from caller-supplied random bytes (use a CSPRNG for real).
    let from_bytes =
        Uuid::new_v4([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    assert_eq!(from_bytes.to_string(), "00010203-0405-4607-8809-0a0b0c0d0e0f");

    // All accepted text forms parse to the same value.
    assert_eq!(Uuid::parse(&id.to_string()).unwrap(), id);
    assert_eq!(Uuid::parse(&id.to_simple_string()).unwrap(), id);
    assert_eq!(Uuid::parse(&id.to_braced_string()).unwrap(), id);
    assert_eq!(Uuid::parse(&id.to_urn_string()).unwrap(), id);

    assert!(Uuid::NIL.is_nil());
    assert!(Uuid::validate("00010203-0405-4607-8809-0a0b0c0d0e0f"));
    assert!(!Uuid::validate("not-a-uuid"));
}
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable example.

## API summary

| Item | Purpose |
| --- | --- |
| `Uuid::new_v4([u8; 16])` | v4 UUID from caller-supplied random bytes |
| `SeededUuidGenerator::new(seed)` / `next_uuid()` | Deterministic v4 sequence for tests |
| `Uuid::parse(&str)` / `Uuid::validate(&str)` | Parse / check any accepted text form |
| `Uuid::NIL` / `Uuid::nil()` / `is_nil()` | The all-zero nil UUID |
| `version()` / `variant()` / `is_v4()` | Inspect version and variant bits |
| `to_hyphenated_string()` / `Display` | Canonical lowercase hyphenated form |
| `to_simple_string()` / `to_braced_string()` / `to_urn_string()` | Other text forms |
| `from_bytes` / `as_bytes` / `into_bytes` | Raw `[u8; 16]` conversion |
| `ParseError` / `Variant` | Typed parse errors / variant classification |

## Building and testing

With plain Rust (how this library was verified):

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-uuid-test
/tmp/rattle-uuid-test
```

With Bazel in a Rattle workspace, `BUILD.bazel` declares:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-uuid",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

## Limits

- Only version 4 **generation** is provided — no v1/v3/v5/v6/v7/v8
  generators. UUIDs of other versions can still be parsed, stored,
  compared and inspected.
- No entropy gathering: production randomness is the caller's job
  (`Uuid::new_v4` takes the bytes). The seeded generator is
  deterministic by design and must not be used where unpredictability
  matters.
- Parsing is strict: no surrounding whitespace, no hyphens outside
  the canonical positions, no partial/short forms.
- No serde or other serialization support (zero external crates);
  store the 16 bytes or the hyphenated string.

## Keywords

rattle, rust, uuid, uuid v4, guid, rfc 9562, uuid parser, uuid validator, nil uuid, unique id, std only, zero dependencies

## FAQ

**Q: Where does the randomness come from?**
A: From the caller: `Uuid::new_v4(random)` takes 16 bytes and forces the version/variant bits. This library never gathers entropy itself — feed it a real CSPRNG in production.

**Q: Is the seeded generator safe for tokens?**
A: No. `SeededUuidGenerator` (splitmix64 + xorshift64*) is deterministic for tests/fixtures and is not cryptographically secure — never use it for tokens or anything security-sensitive.

**Q: Which UUID versions and text forms are supported?**
A: Only v4 generation (no v1/v3/v5/v6/v7/v8 generators), but UUIDs of any version can be parsed/stored/inspected. Parsing is strict: hyphenated, simple, braced and URN forms; whitespace or misplaced hyphens are rejected.

**Q: Is it verified with the Rattle compiler?**
A: No. Logic tested with rustc 1.75 (15 tests, std only); not yet compiled/verified with the Rattle compiler.

## Links — Its2Pawan

- Author: **Its2Pawan** — GitHub: https://github.com/Its2Pawan
- HQ: https://its2pawan.github.io/its2pawan-hq/
- Portfolio: https://its2pawan.us.ci
- RattleHub (unofficial registry): https://github.com/Its2Pawan/rattlehub
- Rattle Libraries monorepo: https://github.com/Its2Pawan/rattle-libraries
- Rattle language (upstream, Anthropic): https://github.com/anthropics/rattle

> Unofficial community project by Its2Pawan — not affiliated with,
> endorsed by, or supported by Anthropic, Discord, or Redis.
> Logic tested with rustc; not yet verified with the Rattle compiler.
