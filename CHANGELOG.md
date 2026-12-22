# Changelog

All notable changes to Rattle Libraries are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning follows [Semantic Versioning](https://semver.org/).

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
