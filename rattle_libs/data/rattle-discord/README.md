# rattle-discord

![Rust](https://img.shields.io/badge/rust-std%20only-orange)
![Crates](https://img.shields.io/badge/external%20crates-zero-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-research%20preview-blue)
![License](https://img.shields.io/badge/license-MIT-lightgrey)

Discord **protocol logic** for the Rattle libraries monorepo, by
[Its2Pawan](https://github.com/Its2Pawan).

> **Status:** Protocol logic tested with rustc; not yet verified with Rattle compiler; does not connect to Discord by itself yet.

Rattle ([anthropics/rattle](https://github.com/anthropics/rattle)) is a
Rust-like verified language in research preview. Its standard library has
no Discord, HTTP, JSON, WebSocket or TLS support, and the Rattle compiler
cannot be built in this environment yet. So this library is written in a
Rattle Rust-dialect compatible subset of Rust — plain `std` only, **zero
external crates** — and compiles/tests with `rustc` 1.75. No claim of
Rattle verification is made.

## Architecture note

This library is payload builders/parsers and request-text building only.
A real Discord connection additionally needs:

- `rattle-http` — HTTP client for the REST API,
- `rattle-websocket` — WebSocket client for the Gateway,
- a TLS layer underneath both (Discord requires `https`/`wss`).

Until those exist, nothing here opens a socket. JSON handling is a small
built-in string escaper plus a minimal, string-aware field extractor, so
the library compiles standalone with no dependency on a JSON library.

Never hardcode or log a bot token. Examples use the placeholder
`"YOUR_BOT_TOKEN"` only; load the real token from a secret store at runtime.

## API

### Gateway opcodes & intents

```rust
use rattle_discord::{combine_intents, GatewayOpcode, Intents};

assert_eq!(GatewayOpcode::Hello.as_u64(), 10);
let intents = combine_intents(&[
    Intents::GUILDS,
    Intents::GUILD_MESSAGES,
    Intents::MESSAGE_CONTENT, // privileged — enable in the Developer Portal
]);
assert!(intents.has_privileged());
```

Privileged intents (`GUILD_MEMBERS`, `GUILD_PRESENCES`, `MESSAGE_CONTENT`)
must also be enabled for the application in the Discord Developer Portal.

### Payload builders (JSON string output)

```rust
use rattle_discord::{heartbeat, identify, presence_update, resume, Intents};

let identify = identify("YOUR_BOT_TOKEN", Intents::GUILDS);
let beat = heartbeat(None);            // {"op":1,"d":null}
let beat = heartbeat(Some(42));        // {"op":1,"d":42}
let resume = resume("YOUR_BOT_TOKEN", "session-id", 42);
let presence = presence_update("online", Some("Rattle"));
```

### Envelope parsing

```rust
use rattle_discord::{hello_heartbeat_interval, parse_envelope, ready_info};

let env = parse_envelope(r#"{"op":10,"d":{"heartbeat_interval":41250}}"#).unwrap();
assert_eq!(hello_heartbeat_interval(&env).unwrap(), 41250);

// On a READY dispatch, ready_info(&env) gives session_id +
// resume_gateway_url for a later Resume. env.d_raw is the raw JSON
// slice of `d`, extracted with string-aware brace matching.
```

### REST request building

```rust
use rattle_discord::{create_slash_command, interaction_response, send_message};

let body = r#"{"content":"hello"}"#;
let request_text = send_message("123456789012345678")
    .build("YOUR_BOT_TOKEN", Some(body));
// POST /api/v10/channels/.../messages HTTP/1.1
// Host: discord.com
// Authorization: Bot <token>          (do not log this string)
// User-Agent: DiscordBot (https://github.com/Its2Pawan, 0.1.0)
// ...
let _ = create_slash_command("app-id");
let _ = interaction_response("interaction-id", "interaction-token");
```

### Rate limits, snowflakes, embeds

```rust
use rattle_discord::{
    is_valid_snowflake, retry_after_from_429, snowflake_timestamp_ms,
    EmbedBuilder, MessageBuilder, RateBucket,
};

let mut bucket = RateBucket::default();
bucket.update_from_headers("x-ratelimit-limit: 5\nx-ratelimit-remaining: 0\nx-ratelimit-reset-after: 2.5");
assert!(bucket.should_wait());
assert_eq!(retry_after_from_429(r#"{"retry_after":1.25}"#), Some(1.25));

assert!(is_valid_snowflake("123456789012345678"));
let _created_ms = snowflake_timestamp_ms("123456789012345678");

let json = MessageBuilder::new()
    .content("hello")
    .embed(EmbedBuilder::new().title("Title").color(0x5865F2))
    .to_json()
    .unwrap();
```

Discord limits are validated with errors: content ≤ 2000 chars, embed
title ≤ 256, embed description ≤ 4096, ≤ 10 embeds per message.

## Build & test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-discord-test
/tmp/rattle-discord-test
```

Example (`examples/basic.rs`) prints an Identify payload and embed JSON
with a placeholder token.

Bazel (for the Rattle monorepo): `BUILD.bazel` declares a
`rattle_library` named `rattle-discord` depending only on
`@rattle//library/std`.

## Author

Its2Pawan — https://github.com/Its2Pawan
