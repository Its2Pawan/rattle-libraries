# rattle-discord-commands — Discord Slash Command & Interaction Payload Builders for Rattle / Rust

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-std%20only%2C%20zero%20crates-green)
![Tests](https://img.shields.io/badge/tests-23%20passed%20(rustc)-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

> **Search description:** Dependency-free Discord slash-command payload builders for the Rattle language and plain Rust: validated application-command JSON (options, choices, subcommands, groups), autocomplete and interaction-response payloads (pong, deferred, ephemeral). Payload builders only — no HTTP, does not connect to Discord by itself.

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

## Install

```bash
# RattleHub (unofficial community registry CLI):
npx -y github:Its2Pawan/rattlehub install rattle-discord-commands

# Or straight from the monorepo installer:
npx -y github:Its2Pawan/rattle-libraries install --lib rattle-discord-commands
```

> Honest note: there is **no official `rattle install rattle-discord-commands` command yet** —
> Rattle has no official package registry. RattleHub is an unofficial,
> community-run index by Its2Pawan, not affiliated with Anthropic.
> Bazel target: `@rattle_libraries//rattle-discord-commands:rattle-discord-commands` (see `BUILD.bazel`;
> not yet built with the Rattle toolchain).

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

## Keywords

rattle, rust, discord, slash commands, discord bot, application commands, interactions, autocomplete, subcommands, ephemeral, std only, zero dependencies

## FAQ

**Q: Does this connect my bot to Discord?**
A: No. It is payload builders only, no HTTP. A real bot also needs an HTTP client (e.g. `rattle-http`), a TLS layer underneath it (Discord requires `https`), and a Gateway/WebSocket or webhook endpoint to receive interactions.

**Q: What validation happens before JSON is emitted?**
A: Builders validate on `build()`: names 1–32 chars (ASCII lowercase/digits/`-`/`_`), descriptions 1–100 chars, at most 25 options/subcommands/choices, required options before optional ones, no duplicate names, finite number choices. A built command's `to_json()` is infallible and byte-for-byte deterministic.

**Q: Which interaction responses are included?**
A: `pong()`, `deferred()`, `deferred_ephemeral()`, `message_response(content, ephemeral)` and `AutocompleteBuilder` choices — all as ready-to-send JSON strings.

**Q: Is it verified with the Rattle compiler?**
A: No. Payload builders tested with rustc 1.75 (23 tests, std only, zero crates); not yet verified with the Rattle compiler.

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
