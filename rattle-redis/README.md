# rattle-redis — Redis RESP2 Protocol Encoder & Parser for Rattle / Rust (std only)

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-std%20only%2C%20zero%20crates-green)
![Tests](https://img.shields.io/badge/tests-26%20passed%20(rustc)-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

> **Search description:** RESP2 protocol logic for Redis in the Rattle language and plain Rust: binary-safe command encoder (PING/GET/SET/AUTH builders) and an incremental response parser with pipelining support. Protocol only — no connection, no TLS, no client, and not tested against a live Redis server.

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

## Install

```bash
# RattleHub (unofficial community registry CLI):
npx -y github:Its2Pawan/rattlehub install rattle-redis

# Or straight from the monorepo installer:
npx -y github:Its2Pawan/rattle-libraries install --lib rattle-redis
```

> Honest note: there is **no official `rattle install rattle-redis` command yet** —
> Rattle has no official package registry. RattleHub is an unofficial,
> community-run index by Its2Pawan, not affiliated with Anthropic.
> Bazel target: `@rattle_libraries//rattle-redis:rattle-redis` (see `BUILD.bazel`;
> not yet built with the Rattle toolchain).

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

## Keywords

rattle, rust, redis, resp2, redis protocol, redis client, command encoder, response parser, pipelining, std only, zero dependencies

## FAQ

**Q: Does rattle-redis connect to a Redis server?**
A: No — protocol only, no live server. There is no TCP connection, TLS, pooling, reconnection or client API; the caller owns the socket, writes the encoded bytes, and feeds received bytes to `parse(...)`. It has not been tested against a live Redis server; tests use hand-written RESP2 wire bytes.

**Q: Is RESP3 supported?**
A: No, RESP2 only. RESP3 types (maps, sets, doubles, …) are rejected as `InvalidPrefix`. Nil bulk (`$-1`), nil array (`*-1`), nested arrays and binary-safe bulk payloads are supported.

**Q: How do I handle replies arriving in pieces?**
A: `parse(bytes)` returns `Ok(None)` for incomplete input (read more and retry), `Ok(Some((value, consumed)))` for a complete reply — any tail after `consumed` is the next pipelined reply — and `Err(..)` for invalid RESP2, after which the stream is desynchronised and the connection should be dropped.

**Q: Is AUTH safe to log?**
A: No. `auth()` / `auth_user()` return bytes containing the password — never log or print them, and load the password from your secret store.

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
