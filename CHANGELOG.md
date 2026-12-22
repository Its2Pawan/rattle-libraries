# Changelog

![Version](https://img.shields.io/badge/version-0.3.0-blue)
![Libraries](https://img.shields.io/badge/libraries-15-informational)
![Tests](https://img.shields.io/badge/tests-362%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-green)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

All notable changes to Rattle Libraries are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning follows [Semantic Versioning](https://semver.org/).

> **Unofficial, not affiliated with Anthropic.** Rattle Libraries is a
> community project by Its2Pawan. Entries below record real releases;
> the current state is 15 libraries with 362 tests passing under
> `rustc` — rustc-tested, not Rattle-compiler verified — and
> `rattle-tls` is design-only.

## Current library snapshot (v0.3.0)

| Library | Purpose | Tests (rustc) |
|---|---|---|
| `rattle-json` | JSON parser + serializer | 28 |
| `rattle-http` | HTTP/1.1 request builder + response parser | 33 |
| `rattle-websocket` | RFC 6455 WebSocket frames + handshake | 33 |
| `rattle-discord` | Discord gateway/REST protocol logic | 23 |
| `rattle-tls` | TLS interface + FFI design (**design-only, no implementation**) | 9 |
| `rattle-lavalink` | Lavalink v4 client protocol logic | 28 |
| `rattle-queue` | Music queue: loop, shuffle, history, autoplay | 29 |
| `rattle-config` | `.env` parser + typed config getters | 31 |
| `rattle-logging` | Leveled logger, plain/JSON formats | 30 |
| `rattle-sha256` | SHA-256 one-shot + streaming (integrity only) | 12 |
| `rattle-uuid` | UUID v4 generation, parse, validate | 15 |
| `rattle-cache` | LRU cache with per-entry TTL + stats | 18 |
| `rattle-retry` | Retry policy, backoff, jitter, deadline | 24 |
| `rattle-redis` | Redis RESP2 encoder + response parser | 26 |
| `rattle-discord-commands` | Discord slash-command payload builders | 23 |
| **Total** | **15 libraries** | **362** |

All 362 tests pass with plain `rustc --test` (std only, zero external
crates). That is **rustc-tested, not Rattle-compiler verified**: nothing
here has been compiled or verified with the Rattle compiler yet, and
`rattle-tls` is design-only.

## How to install

```bash
# npx route (Node.js 18+; installs straight from GitHub, not npm)
npx -y github:Its2Pawan/rattle-libraries install

# pip route (Python 3.9+; installs straight from GitHub, not PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install
```

There is **no apt, npm, or PyPI package** for Rattle Libraries, and no
`rattle install` command — Rattle has no official package registry yet.
On Debian/Ubuntu, `apt` is only for the prerequisites, for example:

```bash
sudo apt update
sudo apt install -y git python3 python3-pip rustc nodejs
node --version   # must be 18+ for the npx route; distro versions can be older
python3 --version  # must be 3.9+ for the pip route
```

## Keywords

Rattle language libraries, Discord bot libraries for Rattle, JSON parser,
HTTP/1.1 client logic, WebSocket RFC 6455, Lavalink v4 client, music queue,
Redis RESP2 protocol, SHA-256 checksum, UUID v4, LRU cache with TTL, retry
with exponential backoff, `.env` config parser, structured logging, and
Bazel `rattle_library` targets — written in Rattle's Rust dialect, std only.

## FAQ

### How do I install the latest Rattle Libraries release?

Run `npx -y github:Its2Pawan/rattle-libraries install` (Node.js 18+) or
`pip install git+https://github.com/Its2Pawan/rattle-libraries` followed
by `rattle-libs install` (Python 3.9+). There is no apt, npm, or PyPI
package; on Debian/Ubuntu, `apt` is only for prerequisites.

### How many libraries and tests are in v0.3.0?

15 libraries and 362 tests passing with plain `rustc --test`, std only.
That is not Rattle-compiler verification — no release so far has been
compiled or verified with the Rattle compiler.

### Is TLS working in any release yet?

No. `rattle-tls` has been design-only in every release: an interface, an
always-erroring placeholder, and an FFI backend design. There is no fake
TLS code.

### Is Rattle Libraries an official Anthropic project?

No. It is unofficial and not affiliated with, endorsed by, or supported
by Anthropic.

## Links — more from Its2Pawan

- RattleHub (unofficial Rattle package index): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- Its2Pawan HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- GitHub: [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

> **Unofficial disclaimer:** Rattle Libraries is a community project by
> Its2Pawan. It is not affiliated with, endorsed by, or supported by
> Anthropic, and it is not an official Rattle package registry.

## [0.3.0] — 2026-12-22

### Added
- **rattle-sha256** — SHA-256 (FIPS 180-4) one-shot + streaming with hex
  output, verified against official test vectors. 12 tests.
  Checksum/integrity only, not password hashing.
- **rattle-uuid** — UUID v4 generation from caller-supplied randomness,
  parse/format/validate, nil UUID. 15 tests.
- **rattle-cache** — LRU cache with per-entry TTL and stats;
  caller-supplied time for deterministic tests. 18 tests.
- **rattle-retry** — retry policy calculator: exponential backoff,
  seeded jitter, deadline, error classification. No sleeping. 24 tests.
- **rattle-redis** — Redis RESP2 command encoder and incremental
  response parser. Protocol logic only, no connection/TLS. 26 tests.
- **rattle-discord-commands** — Discord slash-command and
  interaction-response JSON payload builders with validation. 23 tests.

Total: 15 libraries, 362 tests passing with rustc. Still not verified
with the Rattle compiler (see honest status in README).

## [0.2.0] — 2026-12-22

Built using the full anthropics/rattle source: the `rattle` and `antt`
Agent Skills, the language guide, examples, and the std library layout
were read first (see `docs/STD-AUDIT.md`), so the new libraries align
with what std actually provides (net/fs/thread/time/env/io/collections;
no TLS/HTTP/WebSocket/process spawning) instead of duplicating it.

### Added
- **rattle-lavalink** — Lavalink v4 client protocol logic for Noor:
  node config, REST paths, headers with masked password, loadtracks
  response parser, player update payloads, voice state, WebSocket
  event parser, reconnect backoff. 28 tests.
- **rattle-queue** — music queue core: loop modes (off/track/queue),
  seeded deterministic shuffle/unshuffle, history limit, autoplay,
  duration and progress-bar formatting, Rattle-style contract doc
  comments (documentation only, not proved). 29 tests.
- **rattle-config** — .env parser (quotes, comments, export prefix,
  `${VAR}` expansion), typed getters with defaults and errors,
  required-key validation, secret masking for logs. 31 tests.
- **rattle-logging** — leveled logger core: hand-written civil-date
  timestamp conversion (leap years correct, no crates), plain and
  JSON formats, optional ANSI colors, target filtering, ring buffer.
  30 tests.
- `docs/STD-AUDIT.md` — what Rattle std actually contains, guide rules,
  and known alignment issues.

### Changed
- Installers (npx + pip) now include all nine libraries.
- Total tests: **244 passing** with plain `rustc --test`.

### Honest status
- Still nothing compiled or verified with the Rattle compiler; the
  compiler cannot be built in this environment. Logic is rustc-tested.
- TLS remains design-only. Rattle is a research preview.

## [0.1.0] — 2026-12-22

First release, by Its2Pawan.

### Added
- **rattle-json** — full JSON parser + serializer: order-preserved objects,
  number string preservation, all escapes, `\uXXXX` with surrogate pairs,
  depth limit 128, positioned errors, pretty printing. 28 tests.
- **rattle-http** — HTTP/1.1 request builder + response parser
  (Content-Length and chunked), URL parser, percent/query codecs,
  CRLF-injection guard. 33 tests.
- **rattle-websocket** — RFC 6455 frame encode/decode: client masking,
  fragmentation, ping/pong/close, 126/127 payload lengths, handshake
  accept key with hand-written SHA-1 + Base64 (handshake only). 33 tests.
- **rattle-discord** — Discord protocol logic: gateway opcodes and
  intents, Identify/Heartbeat/Resume payload builders, event envelope
  parser, REST request builder, rate-limit tracker, snowflake validation,
  message/embed builders. 23 tests.
- **rattle-tls** — design only: `TlsStream` trait, config, hostname
  validation, and an FFI backend plan (rustls shims preferred, OpenSSL
  alternative). No TLS implementation, no fake crypto. 9 interface tests.
- Install routes that work straight from GitHub, since Rattle has no
  package registry yet:
  - `npx -y github:Its2Pawan/rattle-libraries install`
  - `pip install git+https://github.com/Its2Pawan/rattle-libraries`
  - Bazel `git_override` / `local_path_override` (see `docs/INSTALL.md`)

### Honest status
- 126 tests passing with plain `rustc --test` (std only, zero crates).
- Nothing has been compiled or verified with the Rattle compiler yet.
- Rattle itself is a research preview — not for production use.
