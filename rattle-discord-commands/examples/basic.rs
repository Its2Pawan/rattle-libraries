//! Basic example: build a slash command payload and interaction responses.
//!
//! Payload builders only — nothing here talks to Discord. Sending these
//! JSON strings needs an HTTP client + TLS (see rattle-http / rattle-tls).
//!
//! Run with plain rustc (no external crates):
//!   rustc --edition 2021 --crate-type rlib src/lib.rs -o /tmp/librattle_discord_commands.rlib
//!   rustc --edition 2021 examples/basic.rs --extern rattle_discord_commands=/tmp/librattle_discord_commands.rlib -o /tmp/basic && /tmp/basic

use rattle_discord_commands::{
    deferred_ephemeral, message_response, pong, AutocompleteBuilder, CommandOption,
    OptionType, SlashCommandBuilder, SubCommand,
};

fn main() {
    // A command with a required option, choices and DM/permission settings.
    let play = SlashCommandBuilder::new("play", "Play a song")
        .option(
            CommandOption::new("query", "Song name or URL", OptionType::String).required(true),
        )
        .option(
            CommandOption::new("source", "Where to search", OptionType::String)
                .choice("YouTube", "youtube")
                .choice("SoundCloud", "soundcloud"),
        )
        .dm_permission(false)
        .build();
    match play {
        Ok(cmd) => println!("Register /play: {}", cmd.to_json()),
        Err(e) => eprintln!("command error: {}", e),
    }

    // A command with subcommands instead of plain options.
    let music = SlashCommandBuilder::new("music", "Music controls")
        .subcommand(SubCommand::new("skip", "Skip the current song"))
        .subcommand(SubCommand::new("stop", "Stop playback"))
        .to_json();
    match music {
        Ok(json) => println!("Register /music: {}", json),
        Err(e) => eprintln!("command error: {}", e),
    }

    // Invalid input is rejected at build time with a clear error.
    let bad = SlashCommandBuilder::new("Bad Name", "Nope").build();
    println!("Invalid command rejected: {:?}", bad.unwrap_err().to_string());

    // Interaction responses.
    println!("Pong: {}", pong());
    println!("Deferred ephemeral: {}", deferred_ephemeral());
    match message_response("Now playing!", true) {
        Ok(json) => println!("Message response: {}", json),
        Err(e) => eprintln!("response error: {}", e),
    }
    match AutocompleteBuilder::new()
        .choice("Apple", "apple")
        .choice("Banana", "banana")
        .to_json()
    {
        Ok(json) => println!("Autocomplete: {}", json),
        Err(e) => eprintln!("autocomplete error: {}", e),
    }
}
