//! Parse a sample `.env` text (placeholder values only) and read it
//! back with typed getters. Secrets are only ever printed masked.
//!
//! Run with plain rustc:
//!   rustc --edition 2021 --crate-type rlib --crate-name rattle_config src/lib.rs -o /tmp/librattle_config.rlib
//!   rustc --edition 2021 examples/basic.rs --extern rattle_config=/tmp/librattle_config.rlib -o /tmp/rattle-config-basic
//!   /tmp/rattle-config-basic

use rattle_config::{mask_secret, Config};

fn main() {
    let text = "\
# sample config - placeholder values only
export HOST=example.com
PORT=8080
URL=https://${HOST}:${PORT}/api
DEBUG=yes
TAGS=alpha, beta, gamma
TIMEOUT=30s
API_TOKEN=placeholder-token-value
";
    let config = Config::parse(text).unwrap();
    config.require(&["HOST", "PORT", "API_TOKEN"]).unwrap();

    println!("host    = {}", config.get_string("HOST", "localhost"));
    println!(
        "port    = {}",
        config.get_int_in_range("PORT", 80, 1, 65535).unwrap()
    );
    println!("url     = {}", config.get_string("URL", ""));
    println!("debug   = {}", config.get_bool("DEBUG", false).unwrap());
    println!("tags    = {:?}", config.get_list("TAGS", &[]));
    println!(
        "timeout = {} ms",
        config.get_duration_ms("TIMEOUT", 5_000).unwrap()
    );
    // Never print a secret raw: mask it, or print the whole config
    // through Debug / to_redacted_string(), which mask for you.
    println!(
        "token   = {}",
        mask_secret(config.get("API_TOKEN").unwrap_or(""))
    );
    println!("--- redacted config (log-safe) ---");
    println!("{}", config.to_redacted_string());
}
