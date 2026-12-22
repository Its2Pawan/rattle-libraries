# Discord Bot Protocol Library for the Rattle Language — rattle-discord

![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-23%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

**rattle-discord is Discord gateway and REST protocol logic for the Rattle language — opcodes, intents, Identify/Heartbeat/Resume payloads, event parsing, rate-limit tracking, snowflakes and embed builders, std-only with zero external crates.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle).

> **Unofficial, not affiliated with Anthropic or Discord.** Protocol logic tested with `rustc` (plain Rust, std only, 23 tests); **not yet compiled or verified with the Rattle compiler, and it does not connect to Discord by itself.** A real connection also needs rattle-http (REST), rattle-websocket (gateway) and a TLS layer (Discord requires `https`/`wss`; rattle-tls is design-only). Never hardcode or log a bot token — examples use `YOUR_BOT_TOKEN`.

## Install rattle-discord

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-discord

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-discord

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-discord
```

## Features

- Gateway opcodes + intents, including privileged-intent detection (`GUILD_MEMBERS`, `GUILD_PRESENCES`, `MESSAGE_CONTENT` must be enabled in the Developer Portal)
- Payload builders: `identify`, `heartbeat`, `resume`, `presence_update` (JSON string output)
- Event envelope parser with `hello_heartbeat_interval` and READY `ready_info` (session id + resume URL)
- REST request builder: `send_message`, `create_slash_command`, `interaction_response`
- Rate-limit tracker (`RateBucket`, `retry_after_from_429`), snowflake validation + timestamp
- `MessageBuilder` / `EmbedBuilder` with Discord limits validated (content ≤ 2000, embed title ≤ 256, description ≤ 4096, ≤ 10 embeds)
- Standalone: built-in string escaper + minimal field extractor, no JSON-library dependency

## Usage — Discord gateway payloads and embeds

```rust
use rattle_discord::{combine_intents, GatewayOpcode, Intents};
use rattle_discord::{heartbeat, identify, presence_update, resume};
use rattle_discord::{hello_heartbeat_interval, parse_envelope};
use rattle_discord::{EmbedBuilder, MessageBuilder, RateBucket};

assert_eq!(GatewayOpcode::Hello.as_u64(), 10);
let intents = combine_intents(&[Intents::GUILDS, Intents::GUILD_MESSAGES, Intents::MESSAGE_CONTENT]);
assert!(intents.has_privileged());

let identify = identify("YOUR_BOT_TOKEN", Intents::GUILDS);
let beat = heartbeat(Some(42)); // {"op":1,"d":42}
let resume = resume("YOUR_BOT_TOKEN", "session-id", 42);
let presence = presence_update("online", Some("Rattle"));

let env = parse_envelope(r#"{"op":10,"d":{"heartbeat_interval":41250}}"#).unwrap();
assert_eq!(hello_heartbeat_interval(&env).unwrap(), 41250);

let json = MessageBuilder::new()
    .content("hello")
    .embed(EmbedBuilder::new().title("Title").color(0x5865F2))
    .to_json()
    .unwrap();
```

See [`examples/basic.rs`](examples/basic.rs) (placeholder token only).

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-discord-test && /tmp/rattle-discord-test
```

`BUILD.bazel` declares a `rattle_library` target named `rattle-discord` depending only on `@rattle//library/std`.

## FAQ — building a Discord bot in Rattle

**Can I run a live Discord bot in Rattle with this today?** Not yet end-to-end: this is the tested protocol logic (payloads, parsing, rate limits). Live `wss`/`https` needs a TLS backend, which is design-only in rattle-tls.

**How do Discord intents work here?** Combine them with `combine_intents(&[Intents::GUILDS, ...])`; privileged intents also need enabling in the Discord Developer Portal, and `has_privileged()` warns you.

**How are rate limits handled?** `RateBucket::update_from_headers` tracks limit/remaining/reset, `should_wait()` tells you to pause, and `retry_after_from_429` reads the retry delay from a 429 body.

**Is rattle-discord verified by the Rattle compiler?** No — `rustc`-tested (23 tests, std only). Unofficial community library, not affiliated with Anthropic or Discord.

## Keywords

`rattle-discord`, Discord bot Rattle language, Discord gateway opcodes intents, Discord REST API Rust, Identify heartbeat resume payload, Discord embed builder, snowflake, rate limit, Rattle libraries, Its2Pawan, RattleHub

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic or Discord.
