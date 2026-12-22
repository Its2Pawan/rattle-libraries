//! Basic example: print an Identify payload and an embed message JSON.
//!
//! The token below is a placeholder only. Never hardcode or log a real
//! bot token; load it from a secret store / environment at runtime.
//!
//! Run with plain rustc (no external crates):
//!   rustc --edition 2021 --crate-type rlib src/lib.rs -o /tmp/librattle_discord.rlib
//!   rustc --edition 2021 examples/basic.rs --extern rattle_discord=/tmp/librattle_discord.rlib -o /tmp/basic && /tmp/basic

use rattle_discord::{
    combine_intents, heartbeat, identify, EmbedBuilder, Intents, MessageBuilder,
};

fn main() {
    let intents = combine_intents(&[
        Intents::GUILDS,
        Intents::GUILD_MESSAGES,
        Intents::MESSAGE_CONTENT, // privileged: enable in Developer Portal
    ]);

    // Placeholder only — replace at runtime from a secret store, never commit.
    let payload = identify("YOUR_BOT_TOKEN", intents);
    println!("Identify payload: {}", payload);
    println!("Heartbeat payload: {}", heartbeat(None));

    let message = MessageBuilder::new()
        .content("Hello from rattle-discord!")
        .embed(
            EmbedBuilder::new()
                .title("Rattle Discord")
                .description("Protocol logic only — transport needs rattle-http + rattle-websocket + TLS.")
                .color(0x5865F2)
                .field("Status", "tested with rustc", true)
                .footer("by Its2Pawan"),
        );
    match message.to_json() {
        Ok(json) => println!("Message JSON: {}", json),
        Err(e) => eprintln!("message error: {}", e),
    }
}
