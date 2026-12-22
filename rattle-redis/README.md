# rattle-redis

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![License](https://img.shields.io/badge/license-MIT-blue)
![Status](https://img.shields.io/badge/status-research%20preview-yellow)

RESP2 protocol logic for Redis, for
[Rattle](https://github.com/anthropics/rattle) (the Rust-like verified
language, currently a research preview): a command encoder and an
incremental response parser. **Protocol logic only — no connection, no
TLS, no client.** The caller owns the socket: it writes the encoded
command bytes and feeds received bytes to the parser.

**Author:** Its2Pawan

## Status — read this first

> Logic tested with rustc (plain Rust, std only); not yet
> compiled/verified with the Rattle compiler.

The code is written in a plain-Rust subset (std only, **zero external
crates**) so it compiles and its test suite runs with `rustc` 1.75 today.
No claim is made that it has been compiled or verified by the Rattle
compiler — that step has not been done. It has also not been tested
against a live Redis server; the tests use hand-written RESP2 wire bytes.

Some functions carry Rattle-style `requires:` / `ensures:` lines in their
doc comments. Those are documentation only: they are **not** proved by
rustc and have **not** been verified by the Rattle compiler.

## What this is / is not

Included:

- Command encoder: `encode_command(&[&str])` and binary-safe
  `encode_command_bytes(&[&[u8]])`, both producing a RESP array of bulk
  strings
- Command builders: `ping()` / `ping_message()`, `get()`, `set()` /
  `set_bytes()`, `auth()` / `auth_user()` — bytes only, nothing is sent
- Incremental response parser: `parse(bytes)` returns
  `Ok(Some((value, consumed)))`, `Ok(None)` for incomplete input (read
  more and retry), or `Err(..)` for bytes that are not valid RESP2
- `Value`: `SimpleString`, `Error`, `Integer`, `BulkString(Option)`,
  `Array(Option)` — including nil bulk (`$-1`) and nil array (`*-1`),
  nested arrays, and binary-safe bulk payloads (CRLF/NUL inside are fine)
- `encode_value()` to turn a `Value` back into wire bytes
- Clear errors: `InvalidPrefix`, `InvalidLength`, `InvalidInteger`,
  `MissingCrlf`, `NestingTooDeep` (arrays capped at depth 128)

Not included (caller's job):

- TCP connection, TLS, reconnection, timeouts, connection pooling
- A client API, command/response matching, pub/sub handling
- RESP3 types (maps, sets, doubles, …) — their prefixes are rejected as
  `InvalidPrefix`

## API examples

```rust
use rattle_redis::{get, parse, set, Value};

// Bytes the caller writes to its own socket:
assert_eq!(set("greeting", "hello"),
    b"*3\r\n$3\r\nSET\r\n$8\r\ngreeting\r\n$5\r\nhello\r\n".to_vec());
let _ = get("greeting");

// Reply bytes the caller read back (may arrive in pieces):
assert_eq!(parse(b"$5\r\nhel"), Ok(None)); // incomplete: read more
let (value, consumed) = parse(b"$5\r\nhello\r\n").unwrap().unwrap();
assert_eq!(value, Value::BulkString(Some(b"hello".to_vec())));
assert_eq!(consumed, 11);
// Any tail after `consumed` is the next pipelined reply.
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program,
including the read-loop pattern (append chunks, drain consumed bytes).

## AUTH safety

`auth()` / `auth_user()` return bytes that **contain the password**.
Never log or print them. Load the password from your secret store; the
example and tests use a placeholder (`"placeholder-password"`) only.

## Build / test (plain rustc, no Cargo)

```sh
cd rattle-redis
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-redis-test
/tmp/rattle-redis-test

# Example:
rustc --edition 2021 --crate-type rlib --crate-name rattle_redis src/lib.rs -o /tmp/librattle_redis.rlib
rustc --edition 2021 examples/basic.rs --extern rattle_redis=/tmp/librattle_redis.rlib -o /tmp/rattle-redis-basic
/tmp/rattle-redis-basic
```

## Build (Rattle / Bazel)

`BUILD.bazel` declares the library with the Rattle rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-redis",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

This Bazel target has not been built with the Rattle toolchain yet (see
Status above).

## Notes / limitations

- RESP2 only. Simple strings / errors with non-UTF-8 bytes are decoded
  lossily; bulk strings keep exact bytes.
- A bare LF, or CR followed by a non-LF byte, is `MissingCrlf` once that
  byte is known; a trailing lone CR is treated as incomplete (`Ok(None)`)
  because its LF may still arrive.
- Claimed array lengths are not pre-allocated, so a hostile header cannot
  force a huge allocation; elements are collected as they arrive.
- An empty command encodes as `*0\r\n` — do not send it to a server.
- On a parse `Err`, the stream is desynchronised: drop the connection
  rather than trying to resync.

## License

MIT
