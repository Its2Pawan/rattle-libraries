# Rattle Libraries

![Rattle](https://img.shields.io/badge/language-Rattle%20(Rust%20dialect)-orange)
![Status](https://img.shields.io/badge/status-logic%20tested%20with%20rustc-blue)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![Version](https://img.shields.io/badge/version-0.3.0-blue)
![License](https://img.shields.io/badge/license-MIT-green)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)
![Libraries](https://img.shields.io/badge/libraries-15-informational)
![Tests](https://img.shields.io/badge/tests-362%20passing%20(rustc)-brightgreen)

New libraries for the [Rattle language](https://github.com/anthropics/rattle)
(Anthropic's Rust-like, dependently-typed, verified systems language — a
research preview), built to fill the gaps that block writing a Discord bot:
Rattle's standard library has TCP/UDP sockets, threads and files, but no
JSON, HTTP, WebSocket, or TLS.

By **Its2Pawan** — https://github.com/Its2Pawan

> **Unofficial, not affiliated with Anthropic.** This is a community
> project by Its2Pawan; it is not affiliated with, endorsed by, or
> supported by Anthropic.

## Install (v0.3.0)

Rattle has no package registry yet, so there is no `rattle install`
command. These libraries are not published on npm or PyPI either. Instead,
three routes work today, all straight from GitHub:

**1. npx (npm-style, needs Node 18+)**

```bash
npx -y github:Its2Pawan/rattle-libraries install
```

This copies the libraries into `./rattle-libraries/`. Options:
`install [target-dir] [--lib rattle-json ...] [--force]`, plus
`npx -y github:Its2Pawan/rattle-libraries list` and `... test`.

**2. pip (needs Python 3.9+)**

```bash
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install
```

The libraries are bundled inside the Python package, so `rattle-libs
install [target-dir] [--lib ...] [--force]` and `rattle-libs list` work
offline after installing.

**3. Bazel / git (the native Rattle way)**

Add this repo as a Bazel module dependency with `git_override` (or
`local_path_override` for a local checkout) and depend on targets like
`@rattle_libraries//rattle-json:rattle-json`. Full `MODULE.bazel` and
`BUILD.bazel` examples are in [docs/INSTALL.md](docs/INSTALL.md). This
route is **not yet verified with the Rattle compiler** — see the honest
status below.

**Prerequisites on Debian/Ubuntu (apt):** there is no apt, npm, or PyPI
package for Rattle Libraries itself. `apt` only installs the tools the
routes above need, and distro versions can be older than required, so
check them:

```bash
sudo apt update
sudo apt install -y git python3 python3-pip rustc nodejs
node --version     # 18+ needed for the npx route
python3 --version  # 3.9+ needed for the pip route
```

## Honest status — read this first

- Every library's **logic is real and tested**: the code is written in
  Rattle's Rust dialect (`.rs` files, std only, zero external crates) and
  the exact same source compiles and passes unit tests with plain
  `rustc --test`. Run `./run-tests.sh` to see it.
- **Nothing here has been compiled or verified with the Rattle compiler.**
  Building that compiler takes roughly 4–6 hours on 12 cores with 32 GiB
  RAM, which this environment does not have. When a compiler is available,
  each crate already ships a `BUILD.bazel` with a `rattle_library` rule so
  it can drop into a Rattle monorepo.
- **TLS is design-only.** Writing cryptography from scratch would be
  irresponsible, so `rattle-tls` contains an interface, a placeholder that
  always errors, and a design document for an FFI backend (rustls shims
  preferred, OpenSSL alternative). There is no fake TLS code.
- Rattle itself is a research preview: not maintained, not security
  audited, with known holes. Do not use any of this in production.

## Libraries

| Library | What it does | Tests (rustc) | Rattle-verified? |
|---|---|---|---|
| [rattle-json](rattle-json/) | Full JSON parser + serializer: order-preserved objects, number string preservation, escapes, `\uXXXX` + surrogate pairs, depth limit, positioned errors, pretty printing | 28 pass | No |
| [rattle-http](rattle-http/) | HTTP/1.1 request builder + response parser (Content-Length + chunked), URL parser, percent/query codecs, CRLF-injection guard | 33 pass | No |
| [rattle-websocket](rattle-websocket/) | RFC 6455 frame encode/decode (client masking, fragmentation, ping/pong/close, 126/127 lengths), handshake accept key, own SHA-1 + Base64 (handshake only, not security crypto) | 33 pass | No |
| [rattle-discord](rattle-discord/) | Discord protocol logic: gateway opcodes/intents, Identify/Heartbeat/Resume payloads, event envelope parser, REST request builder, rate-limit tracker, snowflakes, message/embed builders | 23 pass | No |
| [rattle-tls](rattle-tls/) | **Design only.** `TlsStream` trait, config, hostname validation, FFI backend plan. No TLS implementation | 9 pass (interface) | No |
| [rattle-lavalink](rattle-lavalink/) | Lavalink v4 client protocol logic: REST paths, loadtracks parser, player update payloads, WebSocket event parser, reconnect backoff | 28 pass | No |
| [rattle-queue](rattle-queue/) | Music queue core: loop modes, seeded deterministic shuffle/unshuffle, history, autoplay, duration/progress formatting | 29 pass | No |
| [rattle-config](rattle-config/) | .env parser with expansion, typed getters with defaults/errors, secret masking for logs | 31 pass | No |
| [rattle-logging](rattle-logging/) | Leveled logger core: hand-written civil-date timestamps, plain/JSON formats, ANSI colors, ring buffer | 30 pass | No |
| [rattle-sha256](rattle-sha256/) | SHA-256 (FIPS 180-4) one-shot + streaming, hex output; checksum/integrity only, not password hashing | 12 pass | No |
| [rattle-uuid](rattle-uuid/) | UUID v4 from caller randomness, parse/format/validate, nil UUID | 15 pass | No |
| [rattle-cache](rattle-cache/) | LRU cache with per-entry TTL and hit/miss/eviction stats, caller-supplied time | 18 pass | No |
| [rattle-retry](rattle-retry/) | Retry policy: exponential backoff, seeded jitter, deadline, error classification; no sleeping | 24 pass | No |
| [rattle-redis](rattle-redis/) | Redis RESP2 command encoder + incremental response parser; protocol only, no connection/TLS | 26 pass | No |
| [rattle-discord-commands](rattle-discord-commands/) | Discord slash-command and interaction-response JSON payload builders with validation | 23 pass | No |

Total: **362 tests passing** with rustc 1.75, std only.

## How a Discord bot would fit together

```
                        Discord
              ┌───────────────────────────┐
              │  Gateway (wss)   REST API │
              └──────▲──────────────▲─────┘
                     │              │
              TLS layer (rattle-tls design → rustls/OpenSSL FFI)   ← not built yet
                     │              │
        rattle-websocket      rattle-http
        (frames, handshake)   (request build / response parse)
                     │              │
                     └──────┬───────┘
                     rattle-discord
              (opcodes, intents, payloads,
               envelope parse, rate limits,
               embeds, snowflakes)
                            │
                     rattle-json
              (parse gateway events, build payloads)

        Transport: Rattle std TCP sockets (already in std)
```

The protocol logic layers (JSON → HTTP/WebSocket → Discord) are written and
tested. The missing piece for a real connection is TLS, because Discord
only speaks `https://` and `wss://`. That piece must come from a vetted
library through FFI — see [rattle-tls/DESIGN.md](rattle-tls/DESIGN.md).
Note that FFI calls become axioms in Rattle: proofs stop at that boundary.

## Using these libraries

Today (plain Rust, for testing the logic):

```bash
./run-tests.sh                 # compile + run every library's tests
rustc --edition 2021 --test rattle-json/src/lib.rs -o /tmp/t && /tmp/t
```

Each library folder also has an `examples/basic.rs`; the exact rustc
commands to build and run it are in the comment at the top of that file
(build the library as an rlib first, then link the example against it).

Later (with the Rattle compiler): copy the library folder into your Rattle
Bazel workspace; each `BUILD.bazel` already declares

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-json",
    deps = ["@rattle//library/std"],
)
```

Then add the target to your binary's `deps`. Expect proof work: the Rust
dialect proves memory safety, but contracts/proofs for full verification
still have to be written, and IO code will be `#[unconfined]`.

## Limits, plainly

- No Rattle compiler verification yet (see above).
- No TLS implementation — no real Discord connection is possible until the
  FFI backend in the design doc is built.
- No voice support (Opus/UDP encryption) — a music bot needs much more.
- SHA-1 in rattle-websocket exists only because RFC 6455 requires it for
  the handshake. Never use it for security.
- `rattle-discord` never stores or logs your bot token; examples use the
  placeholder `YOUR_BOT_TOKEN`. Keep real tokens out of source code.

## FAQ

### How do I install Rattle Libraries?

Use `npx -y github:Its2Pawan/rattle-libraries install` (Node.js 18+) or
`pip install git+https://github.com/Its2Pawan/rattle-libraries` followed by
`rattle-libs install` (Python 3.9+). Both install straight from GitHub;
there is no apt, npm, or PyPI package and no `rattle install` command yet.
See [docs/INSTALL.md](docs/INSTALL.md) for the Bazel route too.

### Is Rattle Libraries official, or affiliated with Anthropic?

No. It is an unofficial community project by Its2Pawan, not affiliated
with, endorsed by, or supported by Anthropic. Rattle itself is an
Anthropic research preview.

### Are these libraries verified with the Rattle compiler?

Not yet. The logic is tested with plain `rustc --test` — 362 tests across
15 libraries, std only — but nothing has been compiled or verified with
the Rattle compiler. Do not use this in production.

### Does rattle-tls give me working TLS / HTTPS / WSS?

No. TLS is design-only: an interface, an always-erroring placeholder, and
an FFI backend design (rustls shims preferred, OpenSSL alternative). A
real Discord connection needs that backend first, because Discord only
speaks `https://` and `wss://`.

### What libraries are included for a Discord music bot?

`rattle-discord`, `rattle-discord-commands`, `rattle-websocket`,
`rattle-http`, `rattle-json`, `rattle-lavalink`, and `rattle-queue` cover
the protocol and queue logic, with `rattle-config` and `rattle-logging`
for bot configuration and logs. Voice (Opus/UDP encryption) is not
included.

## Keywords

Rattle language libraries, Discord bot libraries for Rattle, JSON parser,
HTTP/1.1 client logic, WebSocket RFC 6455, Lavalink v4 client, music queue,
Redis RESP2 protocol, SHA-256 checksum, UUID v4, LRU cache with TTL, retry
with exponential backoff, `.env` config parser, structured logging, and
Bazel `rattle_library` targets — written in Rattle's Rust dialect, std only.

## Author / Links

Made by **Its2Pawan**:

- GitHub: [github.com/Its2Pawan](https://github.com/Its2Pawan)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)
- RattleHub: [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- Sponsor: [github.com/sponsors/ALLAY-XD-20](https://github.com/sponsors/ALLAY-XD-20)

Unofficial, not affiliated with Anthropic.

## License

MIT. Author: Its2Pawan.
