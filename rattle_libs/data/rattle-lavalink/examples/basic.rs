//! Basic example: build Lavalink URLs/headers/payloads and parse a sample
//! `loadtracks` response. No network connection is opened.
//!
//! The password below is a placeholder only. Never hardcode or log a real
//! Lavalink password; load it from a secret store / environment at runtime.
//!
//! Run with plain rustc (no external crates):
//!   rustc --edition 2021 --crate-type rlib src/lib.rs -o /tmp/librattle_lavalink.rlib
//!   rustc --edition 2021 examples/basic.rs --extern rattle_lavalink=/tmp/librattle_lavalink.rlib -o /tmp/basic && /tmp/basic

use rattle_lavalink::{
    load_tracks_path, parse_load_tracks, parse_ws_message, player_path, redact_headers,
    NodeConfig, PlayerUpdate, VoiceState, PLACEHOLDER_PASSWORD,
};

fn main() {
    // Placeholder password only — replace at runtime from a secret store.
    let node = NodeConfig::new("localhost", 2333, PLACEHOLDER_PASSWORD, false)
        .with_user_id("123456789012345678")
        .with_client_name("Noor/1.0");
    node.validate().expect("valid node config");
    println!("Node: {:?}", node); // password is masked in Debug
    println!("WebSocket URL: {}", node.ws_url());
    println!("Headers (redacted): {:?}", redact_headers(&node.headers()));

    let search = load_tracks_path("ytsearch:lofi beats").unwrap();
    println!("Load tracks URL: {}", node.rest_url(&search));
    println!(
        "Player path: {}",
        player_path("session-id", "987654321098765432").unwrap()
    );

    // Sample response parsing (offline fixture, not a live node).
    let sample = r#"{"loadType":"search","data":[{"encoded":"ENCODED_TRACK","info":{"identifier":"abc123","isSeekable":true,"author":"Example Artist","length":212000,"isStream":false,"position":0,"title":"Example Song","uri":"https://example.com/watch?v=abc123","sourceName":"youtube"}}]}"#;
    let response = parse_load_tracks(sample).unwrap();
    for track in &response.tracks {
        println!("Found: {} — {} ({} ms)", track.info.title, track.info.author, track.info.length);
    }

    let payload = PlayerUpdate::new()
        .play("ENCODED_TRACK")
        .volume(80)
        .voice(VoiceState::new(
            "YOUR_VOICE_TOKEN",
            "endpoint.example:443",
            "voice-session-id",
        ))
        .to_json()
        .unwrap();
    println!("Player update payload: {}", payload);

    let ready = parse_ws_message(r#"{"op":"ready","resumed":false,"sessionId":"session-id"}"#)
        .unwrap();
    println!("Ready message: {:?}", ready);
}
