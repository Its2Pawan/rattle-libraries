# rattle-lavalink

![Rust](https://img.shields.io/badge/rust-std%20only-orange)
![Crates](https://img.shields.io/badge/external%20crates-zero-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-research%20preview-blue)
![License](https://img.shields.io/badge/license-MIT-lightgrey)

Lavalink v4 client **protocol logic** for the Rattle libraries monorepo,
by [Its2Pawan](https://github.com/Its2Pawan). Built for the Noor music bot.

> **Status:** Protocol logic tested with rustc; not yet verified with Rattle compiler; does not connect to a Lavalink node by itself yet.

Rattle ([anthropics/rattle](https://github.com/anthropics/rattle)) is a
Rust-like verified language in research preview. Its standard library has
no HTTP, JSON, WebSocket or TLS support, and the Rattle compiler cannot be
built in this environment yet. So this library is written in a Rattle
Rust-dialect compatible subset of Rust — plain `std` only, **zero external
crates**, standalone (no dependency on `rattle-json`) — and compiles/tests
with `rustc` 1.75. No claim of Rattle verification is made.

## Architecture note

This library is configuration, path/header building, payload builders and
response/event parsers only. A real Lavalink client additionally needs:

- `rattle-http` — HTTP client for the REST API,
- `rattle-websocket` — WebSocket client for `/v4/websocket`,
- a TLS layer underneath both when the node is `secure` (`https`/`wss`).

Until those are wired together, nothing here opens a socket. JSON handling
is a small built-in recursive-descent JSON value parser (objects, arrays,
strings with `\u`/surrogate escapes, numbers, booleans, null, depth-capped)
plus a string escaper, so the library compiles standalone.

## Password & TLS safety

- Never hardcode or log the node password. Examples use the placeholder
  `"YOUR_LAVALINK_PASSWORD"` only; load the real password from a secret
  store / environment at runtime. `NodeConfig::is_placeholder_password()`
  detects a forgotten placeholder.
- The password is masked (`***`) in `NodeConfig`'s `Debug` output, the
  voice token is masked in `VoiceState`'s `Debug`, and
  `redact_headers()` returns a log-safe copy of the headers. Raw
  `headers()` output contains the real password — do not log it.
- Plain `http`/`ws` sends the password in clear text. Use it only on a
  trusted private network (e.g. same host/VPC); set `secure = true` for
  `https`/`wss` anywhere else, which requires a TLS layer.

## API

### Node config & headers

```rust
use rattle_lavalink::{redact_headers, NodeConfig, PLACEHOLDER_PASSWORD};

let node = NodeConfig::new("localhost", 2333, PLACEHOLDER_PASSWORD, false)
    .with_user_id("123456789012345678")   // Discord bot user id
    .with_client_name("Noor/1.0");
node.validate().unwrap();
assert_eq!(node.ws_url(), "ws://localhost:2333/v4/websocket");
assert_eq!(node.http_base_url(), "http://localhost:2333");
// Authorization / User-Id / Client-Name — log only the redacted copy.
let safe_to_log = redact_headers(&node.headers());
```

### REST paths

```rust
use rattle_lavalink::{info_path, load_tracks_path, player_path, resuming_payload, session_path, stats_path};

let search = load_tracks_path("ytsearch:lofi beats").unwrap();
// /v4/loadtracks?identifier=ytsearch%3Alofi%20beats
let player = player_path("session-id", "987654321098765432").unwrap();
// /v4/sessions/session-id/players/987654321098765432  (GET/PATCH/DELETE)
let _ = (info_path(), stats_path(), session_path("session-id").unwrap());
let resume_body = resuming_payload(60); // PATCH session: {"resuming":true,"timeout":60}
```

Also `decode_track_path()` (`/v4/decodetrack?encodedTrack=...`),
`decode_tracks_path()` + `decode_tracks_body()` (`POST /v4/decodetracks`).

### loadtracks parsing

```rust
use rattle_lavalink::{parse_load_tracks, LoadType};

let response = parse_load_tracks(response_body).unwrap();
match response.load_type {
    LoadType::Track => { let track = response.track.unwrap(); /* track.info.title ... */ }
    LoadType::Playlist => { /* response.playlist + response.tracks */ }
    LoadType::Search => { /* response.tracks */ }
    LoadType::Empty => {}
    LoadType::Error => { let e = response.error.unwrap(); /* e.message/severity/cause */ }
    LoadType::Unknown(_) => {}
}
```

Track info fields: `identifier`, `title`, `author`, `length` (ms), `uri`,
`artwork_url`, `isrc`, `source_name`, `is_stream`, `is_seekable`,
`position` (ms).

### Player update payloads

```rust
use rattle_lavalink::{pause_payload, stop_payload, PlayerUpdate, VoiceState};

let body = PlayerUpdate::new()
    .play("ENCODED_TRACK")
    .volume(80)                 // validated 0..=1000 (or .volume_clamped(..))
    .position(15_000)
    .clear_filters()            // "filters":{} placeholder, or .filters_raw(json)
    .voice(VoiceState::new("YOUR_VOICE_TOKEN", "endpoint.example:443", "voice-session"))
    .to_json()
    .unwrap();
let _ = pause_payload(true);
let _ = stop_payload();         // {"track":{"encoded":null}}
```

### WebSocket messages, backoff, resuming

```rust
use rattle_lavalink::{can_resume, parse_ws_message, ReconnectBackoff, TrackEvent, WsMessage};

match parse_ws_message(text).unwrap() {
    WsMessage::Ready { session_id, resumed } => { /* store session_id */ }
    WsMessage::PlayerUpdate { guild_id, state } => { /* state.position/ping/connected */ }
    WsMessage::Event(TrackEvent::TrackEnd { reason, .. }) => { /* advance queue */ }
    WsMessage::Event(_) => {}
    WsMessage::Stats(stats) => { /* stats.players / memory / cpu */ }
    WsMessage::Unknown { .. } => {}
}

let mut backoff = ReconnectBackoff::with_seed(42); // 1s base, 30s cap, seeded jitter
let delay_ms = backoff.next_delay_ms();
let resumable = can_resume(disconnected_at_ms, now_ms, 60);
```

Backoff jitter is deterministic for a given seed (xorshift64), so reconnect
timing is unit-testable without OS randomness.

## Build & test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-lavalink-test
/tmp/rattle-lavalink-test
```

Example (`examples/basic.rs`) prints URLs, redacted headers, a parsed
sample search result and a player payload — all offline, placeholder
password only.

Bazel (for the Rattle monorepo): `BUILD.bazel` declares a
`rattle_library` named `rattle-lavalink` depending only on
`@rattle//library/std`.

## Author

Its2Pawan — https://github.com/Its2Pawan
