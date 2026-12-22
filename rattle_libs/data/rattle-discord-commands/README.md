# rattle-discord-commands

![Rust](https://img.shields.io/badge/rust-std%20only-orange)
![Crates](https://img.shields.io/badge/external%20crates-zero-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-research%20preview-blue)
![License](https://img.shields.io/badge/license-MIT-lightgrey)

Discord **slash-command payload builders** for the Rattle libraries
monorepo, by [Its2Pawan](https://github.com/Its2Pawan). Companion to
`rattle-discord` (gateway/REST protocol logic).

> **Status:** Payload builders tested with rustc; not yet verified with
> Rattle compiler; does not connect to Discord by itself.

Rattle ([anthropics/rattle](https://github.com/anthropics/rattle)) is a
Rust-like verified language in research preview. Its standard library has
no Discord, HTTP, JSON, WebSocket or TLS support, and the Rattle compiler
cannot be built in this environment yet. So this library is written in a
Rattle Rust-dialect compatible subset of Rust — plain `std` only, **zero
external crates** — and compiles/tests with `rustc` 1.75. No claim of
Rattle verification is made.

## Architecture note

This library is **payload builders only, no HTTP**. It validates and
serializes the JSON strings for registering application (slash) commands
and for answering interactions. A real bot additionally needs:

- `rattle-http` — HTTP client to POST the registration/response payloads,
- a TLS layer underneath it (Discord requires `https`),
- a Gateway/WebSocket (`rattle-websocket`) or webhook endpoint to
  receive interactions in the first place.

JSON output uses a small built-in string escaper, so the library is
standalone with no dependency on `rattle-json` or `rattle-discord`.
Builders validate on `build()` and return `Result` with clear errors;
a built `SlashCommand` is always valid, so its `to_json()` is infallible.
JSON field order is fixed, so payloads are byte-for-byte deterministic.

## API

### Slash commands

```rust
use rattle_discord_commands::{CommandOption, OptionType, SlashCommandBuilder};

let cmd = SlashCommandBuilder::new("play", "Play a song")
    .option(CommandOption::new("query", "Song name or URL", OptionType::String).required(true))
    .option(
        CommandOption::new("source", "Where to search", OptionType::String)
            .choice("YouTube", "youtube")
            .choice("SoundCloud", "soundcloud"),
    )
    .dm_permission(false)
    .default_member_permissions(8) // emitted as "8", as Discord expects
    .build()
    .unwrap();

assert_eq!(
    cmd.to_json(),
    "{\"name\":\"play\",\"description\":\"Play a song\",\"type\":1,\"options\":[\
     {\"name\":\"query\",\"description\":\"Song name or URL\",\"type\":3,\"required\":true},\
     {\"name\":\"source\",\"description\":\"Where to search\",\"type\":3,\"choices\":[\
     {\"name\":\"YouTube\",\"value\":\"youtube\"},\
     {\"name\":\"SoundCloud\",\"value\":\"soundcloud\"}]}],\"dm_permission\":false,\
     \"default_member_permissions\":\"8\"}"
);
```

### Subcommands and groups

A command holds either plain options **or** subcommands/groups, never
both. Groups hold 1–25 subcommands; groups cannot nest.

```rust
use rattle_discord_commands::{SlashCommandBuilder, SubCommand, SubCommandGroup};

let json = SlashCommandBuilder::new("admin", "Admin tools")
    .group(
        SubCommandGroup::new("user", "Manage users")
            .subcommand(SubCommand::new("ban", "Ban a user"))
            .subcommand(SubCommand::new("kick", "Kick a user")),
    )
    .to_json() // convenience: build() + to_json()
    .unwrap();
```

### Option types

| Variant | Discord code | Choices / autocomplete |
| --- | --- | --- |
| `String` | 3 | yes |
| `Integer` | 4 | yes |
| `Boolean` | 5 | no |
| `User` | 6 | no |
| `Channel` | 7 | no |
| `Role` | 8 | no |
| `Mentionable` | 9 | no |
| `Number` | 10 | yes |
| `Attachment` | 11 | no |

Subcommand is type 1 and subcommand group is type 2, modelled by
`SubCommand` / `SubCommandGroup`. Choice values must match the option
type (an integer value also fits a `Number` option). Choices and
autocomplete cannot be combined on one option.

### Interaction responses

```rust
use rattle_discord_commands::{deferred, deferred_ephemeral, message_response, pong, AutocompleteBuilder};

assert_eq!(pong(), "{\"type\":1}");
assert_eq!(deferred(), "{\"type\":5}");
assert_eq!(deferred_ephemeral(), "{\"type\":5,\"data\":{\"flags\":64}}");
assert_eq!(
    message_response("hello", true).unwrap(),
    "{\"type\":4,\"data\":{\"content\":\"hello\",\"flags\":64}}"
);
assert_eq!(
    AutocompleteBuilder::new().choice("Apple", "apple").to_json().unwrap(),
    "{\"type\":8,\"data\":{\"choices\":[{\"name\":\"Apple\",\"value\":\"apple\"}]}}"
);
```

### Validation rules

All enforced at `build()` (or `to_json()` for responses), as `Error`s:

- Names: 1–32 chars, ASCII lowercase letters, digits, `-`, `_` only.
  Stricter than Discord's Unicode rule — anything accepted here,
  Discord accepts.
- Descriptions: 1–100 chars. Message content: 1–2000 chars.
- At most 25 options/subcommands at any level, 25 choices per option
  or autocomplete result; duplicate names at one level are rejected.
- Required options must come before optional ones.
- Choice names 1–100 chars, string values ≤ 100 chars, number values
  finite (NaN/infinity never serialize).

## Build & test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-discord-commands-test
/tmp/rattle-discord-commands-test
```

Example (`examples/basic.rs`) prints a registration payload, a
subcommand command, and the interaction-response payloads.

Bazel (for the Rattle monorepo): `BUILD.bazel` declares a
`rattle_library` named `rattle-discord-commands` depending only on
`@rattle//library/std`.

## Author

Its2Pawan — https://github.com/Its2Pawan
