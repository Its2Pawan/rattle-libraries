# Lavalink v4 Client Protocol Library for the Rattle Language — rattle-lavalink

![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-28%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

**rattle-lavalink is Lavalink v4 client protocol logic for the Rattle language — node config, REST paths, loadtracks parsing, player update payloads, WebSocket event parsing and reconnect backoff, std-only with zero external crates.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle). Built for the Noor music bot.

> **Unofficial, not affiliated with Anthropic or Lavalink.** Protocol logic tested with `rustc` (plain Rust, std only, 28 tests); **not yet compiled or verified with the Rattle compiler, and it does not connect to a Lavalink node by itself.** A real client also needs rattle-http, rattle-websocket, and TLS when the node is `secure`. Never hardcode or log the node password — examples use `YOUR_LAVALINK_PASSWORD`, and `Debug` output masks it.

## Install rattle-lavalink

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-lavalink

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-lavalink

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-lavalink
```

## Features

- `NodeConfig` with validation, `ws_url()` / `http_base_url()`, auth headers + `redact_headers()` for log-safe output, placeholder-password detection
- REST paths: `load_tracks_path`, `player_path`, `session_path`, `info_path`, `stats_path`, `decode_track_path(s)`, `resuming_payload`
- `parse_load_tracks` for track/playlist/search/empty/error results with full track info (title, author, length, uri, artwork, isrc, source, stream/seekable)
- `PlayerUpdate` builder: play, volume (validated 0..=1000), position, filters, voice state; `pause_payload` / `stop_payload`
- `parse_ws_message`: Ready, PlayerUpdate, TrackEnd and other events, Stats; `ReconnectBackoff` with seeded deterministic jitter; `can_resume`
- Standalone built-in JSON parser/escaper — no dependency on rattle-json

## Usage — Lavalink node, search and player payloads

```rust
use rattle_lavalink::{redact_headers, NodeConfig, PLACEHOLDER_PASSWORD};
use rattle_lavalink::{load_tracks_path, parse_load_tracks, LoadType};
use rattle_lavalink::{PlayerUpdate, VoiceState};

let node = NodeConfig::new("localhost", 2333, PLACEHOLDER_PASSWORD, false)
    .with_user_id("123456789012345678")
    .with_client_name("Noor/1.0");
node.validate().unwrap();
assert_eq!(node.ws_url(), "ws://localhost:2333/v4/websocket");
let safe_to_log = redact_headers(&node.headers()); // password masked

let search = load_tracks_path("ytsearch:lofi beats").unwrap();
// /v4/loadtracks?identifier=ytsearch%3Alofi%20beats

let response = parse_load_tracks(response_body).unwrap();
match response.load_type {
    LoadType::Track => { let track = response.track.unwrap(); /* track.info.title */ }
    LoadType::Playlist | LoadType::Search => { /* response.tracks */ }
    LoadType::Empty | LoadType::Error | LoadType::Unknown(_) => {}
}

let body = PlayerUpdate::new()
    .play("ENCODED_TRACK")
    .volume(80)
    .position(15_000)
    .voice(VoiceState::new("YOUR_VOICE_TOKEN", "endpoint.example:443", "voice-session"))
    .to_json()
    .unwrap();
```

See [`examples/basic.rs`](examples/basic.rs) (offline, placeholder password only). Plain `http`/`ws` sends the password in clear text — trusted private network only; use `secure = true` elsewhere (needs TLS).

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-lavalink-test && /tmp/rattle-lavalink-test
```

`BUILD.bazel` declares a `rattle_library` target named `rattle-lavalink` depending only on `@rattle//library/std`.

## FAQ — Lavalink music bot in Rattle

**How do I connect a Rattle bot to Lavalink?** This library builds the URLs, headers, paths and payloads and parses responses/events; you wire it to rattle-http + rattle-websocket (plus TLS for secure nodes) for the actual connection.

**How do I search and play a track?** Build `load_tracks_path("ytsearch:...")`, parse the reply with `parse_load_tracks`, then send a `PlayerUpdate::play(encoded)` payload to `player_path(session, guild)`.

**Is the Lavalink password safe in logs?** `Debug` masks it and `redact_headers()` gives a log-safe header copy — but raw `headers()` contains the real password, so never log that.

**Is rattle-lavalink verified by the Rattle compiler?** No — `rustc`-tested protocol logic (28 tests). Unofficial, not affiliated with Anthropic or Lavalink.

## Keywords

`rattle-lavalink`, Lavalink v4 client Rattle language, Discord music bot Lavalink Rust, loadtracks parser, Lavalink player update, ytsearch, Noor music bot, Rattle libraries, Its2Pawan, RattleHub

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic or Lavalink.
