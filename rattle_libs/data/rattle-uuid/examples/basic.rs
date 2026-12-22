//! Mint, parse and inspect UUIDs. The seeded generator makes this
//! example print the same values on every run; in production, feed
//! `Uuid::new_v4` 16 bytes from a real CSPRNG instead.
//!
//! Run with plain rustc:
//!   rustc --edition 2021 --crate-type rlib --crate-name rattle_uuid src/lib.rs -o /tmp/librattle_uuid.rlib
//!   rustc --edition 2021 examples/basic.rs --extern rattle_uuid=/tmp/librattle_uuid.rlib -o /tmp/rattle-uuid-basic
//!   /tmp/rattle-uuid-basic

use rattle_uuid::{SeededUuidGenerator, Uuid, Variant};

fn main() {
    // Deterministic generator: same seed, same sequence (great for
    // tests and fixtures; NOT cryptographically secure).
    let mut gen = SeededUuidGenerator::new(42);
    let id = gen.next_uuid();
    println!("generated   = {id}");
    println!("version     = {}", id.version());
    println!("variant     = {:?}", id.variant());
    assert_eq!(id.version(), 4);
    assert_eq!(id.variant(), Variant::Rfc9562);
    assert!(id.is_v4());

    // v4 from caller-supplied random bytes: version/variant bits are
    // forced, the other 122 bits pass through unchanged.
    let from_bytes = Uuid::new_v4([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    println!("from bytes  = {from_bytes}");
    assert_eq!(from_bytes.to_string(), "00010203-0405-4607-8809-0a0b0c0d0e0f");

    // Every accepted text form parses back to the same value.
    for text in [
        id.to_hyphenated_string(),
        id.to_simple_string(),
        id.to_braced_string(),
        id.to_urn_string(),
    ] {
        println!("parse {text} -> {}", Uuid::parse(&text).unwrap());
        assert_eq!(Uuid::parse(&text).unwrap(), id);
    }

    // Nil UUID and validation.
    println!("nil         = {} (is_nil: {})", Uuid::NIL, Uuid::NIL.is_nil());
    println!("validate ok = {}", Uuid::validate("00010203-0405-4607-8809-0a0b0c0d0e0f"));
    println!("validate bad= {}", Uuid::validate("not-a-uuid"));
    match Uuid::parse("00010203-0405-4607-8809-0a0b0c0d0e0g") {
        Ok(u) => println!("unexpectedly parsed {u}"),
        Err(e) => println!("rejected    = {e}"),
    }
}
