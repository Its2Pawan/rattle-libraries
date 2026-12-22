//! rattle-uuid: UUID values (RFC 9562, formerly RFC 4122) — pure
//! byte/string logic.
//!
//! Provides a 16-byte [`Uuid`] type with:
//!
//! - **v4 construction** from 16 random bytes supplied by the caller
//!   ([`Uuid::new_v4`]) — this library never gathers entropy itself,
//!   so where randomness comes from stays the caller's decision;
//! - a **seeded deterministic generator** ([`SeededUuidGenerator`],
//!   splitmix64 seeding + xorshift64*) for tests and reproducible
//!   fixtures — it is **not** cryptographically secure;
//! - **parsing** of the hyphenated (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`),
//!   simple (32 hex digits), braced (`{...}`) and URN
//!   (`urn:uuid:...`) forms, with typed errors;
//! - **formatting** as lowercase hyphenated text ([`core::fmt::Display`])
//!   plus simple/braced/URN variants;
//! - the **nil UUID**, `version()` / `variant()` inspection, and
//!   equality, hashing and total ordering over the raw bytes.
//!
//! Standard library only, zero external crates, so it compiles and
//! tests as plain Rust while staying in the Rust-like dialect Rattle
//! uses. No I/O anywhere in this library.
//!
//! Honest limits: only version 4 generation is provided (no v1/v3/v5/
//! v6/v7/v8 generators — other versions can still be parsed, stored
//! and inspected). Parsing is strict: no surrounding whitespace, and
//! hyphens are accepted only in the canonical positions.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

/// Errors returned by [`Uuid::parse`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The input was empty.
    Empty,
    /// After stripping an optional `{...}` wrapper or `urn:uuid:`
    /// prefix, the remaining text had the wrong length for both the
    /// hyphenated (36) and simple (32) forms.
    InvalidLength { len: usize },
    /// A character that is not a hex digit appeared where a hex digit
    /// was required. `index` is the byte index within the stripped
    /// (unwrapped) text.
    InvalidCharacter { index: usize, ch: char },
    /// In the 36-character form, a hyphen was missing at one of the
    /// canonical positions (8, 13, 18, 23) or a hyphen appeared
    /// somewhere else.
    InvalidHyphen { index: usize },
    /// The text started with `{` but did not end with `}` (or the
    /// reverse).
    UnbalancedBraces,
    /// The text started with `urn:` but not with the full
    /// case-insensitive `urn:uuid:` prefix.
    InvalidUrnPrefix,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => write!(f, "uuid parse error: empty input"),
            ParseError::InvalidLength { len } => write!(
                f,
                "uuid parse error: invalid length {len} (expected 32 hex digits or 36 hyphenated characters)"
            ),
            ParseError::InvalidCharacter { index, ch } => write!(
                f,
                "uuid parse error: invalid character {ch:?} at index {index} (expected a hex digit)"
            ),
            ParseError::InvalidHyphen { index } => write!(
                f,
                "uuid parse error: hyphen missing or misplaced at index {index} (expected hyphens at 8, 13, 18, 23)"
            ),
            ParseError::UnbalancedBraces => {
                write!(f, "uuid parse error: unbalanced braces")
            }
            ParseError::InvalidUrnPrefix => {
                write!(f, "uuid parse error: expected 'urn:uuid:' prefix")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// The variant of a UUID, from the top bits of byte 8
/// (RFC 9562 section 4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variant {
    /// `0xxx` — reserved for NCS backward compatibility.
    Ncs,
    /// `10xx` — the variant specified by RFC 9562 / RFC 4122.
    /// Every UUID this library generates has this variant.
    Rfc9562,
    /// `110x` — reserved for Microsoft backward compatibility.
    Microsoft,
    /// `111x` — reserved for future definition.
    Reserved,
}

/// A 128-bit universally unique identifier, stored as 16 bytes in
/// big-endian (network) order — the same order as the text form.
///
/// Equality, hashing and ordering are all defined over the raw
/// bytes, so two UUIDs are equal iff their bytes are equal,
/// regardless of which text form they were parsed from.
#[derive(Clone, Copy)]
pub struct Uuid([u8; 16]);

impl Uuid {
    /// The nil UUID: all 128 bits zero,
    /// `00000000-0000-0000-0000-000000000000`.
    pub const NIL: Uuid = Uuid([0; 16]);

    /// The nil UUID (same value as [`Uuid::NIL`]).
    pub fn nil() -> Uuid {
        Uuid::NIL
    }

    /// Wrap raw bytes exactly as given, with no version/variant bits
    /// forced. Use this for UUIDs of any version received from
    /// elsewhere; use [`Uuid::new_v4`] to mint a new random UUID.
    ///
    /// Contract: `Uuid::from_bytes(u.as_bytes()) == u` for every `u`.
    pub fn from_bytes(bytes: [u8; 16]) -> Uuid {
        Uuid(bytes)
    }

    /// The raw 16 bytes, in the same order as the text form.
    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// The raw 16 bytes by value.
    pub fn into_bytes(self) -> [u8; 16] {
        self.0
    }

    /// Build a version-4 (random) UUID from 16 random bytes supplied
    /// by the caller.
    ///
    /// The version nibble (high nibble of byte 6) is forced to `4`
    /// and the variant bits (top two bits of byte 8) are forced to
    /// `10`, per RFC 9562 section 5.4; the other 122 bits are taken
    /// from `random` unchanged.
    ///
    /// Contract: the result always satisfies `version() == 4`,
    /// `variant() == Variant::Rfc9562` and `is_v4()`, for **any**
    /// input bytes. Uniqueness is only as good as the caller's
    /// randomness — feed it bytes from a real CSPRNG in production.
    pub fn new_v4(random: [u8; 16]) -> Uuid {
        let mut bytes = random;
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Uuid(bytes)
    }

    /// True iff this is the nil UUID (all bits zero).
    pub fn is_nil(&self) -> bool {
        self.0 == [0; 16]
    }

    /// The version number: the high nibble of byte 6.
    ///
    /// `4` for UUIDs from [`Uuid::new_v4`], `0` for the nil UUID.
    /// Other values mean the UUID was created by some other method
    /// (or is not a well-formed RFC 9562 UUID at all).
    pub fn version(&self) -> u8 {
        self.0[6] >> 4
    }

    /// The variant, from the top bits of byte 8.
    pub fn variant(&self) -> Variant {
        match self.0[8] {
            b if b & 0x80 == 0x00 => Variant::Ncs,
            b if b & 0xc0 == 0x80 => Variant::Rfc9562,
            b if b & 0xe0 == 0xc0 => Variant::Microsoft,
            _ => Variant::Reserved,
        }
    }

    /// True iff this UUID claims to be version 4 with the RFC 9562
    /// variant (`version() == 4 && variant() == Variant::Rfc9562`).
    pub fn is_v4(&self) -> bool {
        self.version() == 4 && self.variant() == Variant::Rfc9562
    }

    /// Parse a UUID from text.
    ///
    /// Accepted forms (hex digits are case-insensitive):
    ///
    /// - hyphenated: `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` (36 chars)
    /// - simple: 32 hex digits, no hyphens
    /// - braced: `{` + hyphenated or simple + `}`
    /// - URN: `urn:uuid:` (prefix case-insensitive) + hyphenated or simple
    ///
    /// Contract: parsing is strict — surrounding whitespace, hyphens
    /// in non-canonical positions, and any non-hex character are
    /// rejected with a typed [`ParseError`], never silently repaired.
    /// For every UUID `u`, `Uuid::parse(&u.to_string()) == Ok(u)`,
    /// and the same holds for the simple, braced and URN renderings.
    pub fn parse(text: &str) -> Result<Uuid, ParseError> {
        if text.is_empty() {
            return Err(ParseError::Empty);
        }

        let mut inner = text;

        // Optional URN prefix (case-insensitive "urn:uuid:").
        if inner.len() >= 4 && inner[..4].eq_ignore_ascii_case("urn:") {
            if inner.len() >= 9 && inner[..9].eq_ignore_ascii_case("urn:uuid:") {
                inner = &inner[9..];
            } else {
                return Err(ParseError::InvalidUrnPrefix);
            }
        }

        // Optional braces.
        let starts = inner.starts_with('{');
        let ends = inner.ends_with('}');
        if starts != ends {
            return Err(ParseError::UnbalancedBraces);
        }
        if starts {
            inner = &inner[1..inner.len() - 1];
        }

        let bytes = inner.as_bytes();
        let mut out = [0u8; 16];
        match bytes.len() {
            32 => {
                for i in 0..16 {
                    out[i] = hex_pair(bytes, i * 2)?;
                }
            }
            36 => {
                // Hyphens must sit exactly at 8, 13, 18, 23 and
                // nowhere else.
                let mut nibble = 0usize; // hex digits consumed so far
                for (index, &b) in bytes.iter().enumerate() {
                    if matches!(index, 8 | 13 | 18 | 23) {
                        if b != b'-' {
                            return Err(ParseError::InvalidHyphen { index });
                        }
                    } else if b == b'-' {
                        return Err(ParseError::InvalidHyphen { index });
                    } else {
                        let value = hex_value(b).ok_or(ParseError::InvalidCharacter {
                            index,
                            ch: b as char,
                        })?;
                        if nibble % 2 == 0 {
                            out[nibble / 2] = value << 4;
                        } else {
                            out[nibble / 2] |= value;
                        }
                        nibble += 1;
                    }
                }
            }
            len => return Err(ParseError::InvalidLength { len }),
        }
        Ok(Uuid(out))
    }

    /// True iff `text` parses as a UUID in any accepted form.
    /// Equivalent to `Uuid::parse(text).is_ok()`.
    pub fn validate(text: &str) -> bool {
        Uuid::parse(text).is_ok()
    }

    /// Lowercase hyphenated form, e.g.
    /// `00010203-0405-4607-8809-0a0b0c0d0e0f`. Same as `Display`.
    pub fn to_hyphenated_string(&self) -> String {
        let mut s = String::with_capacity(36);
        for (i, byte) in self.0.iter().enumerate() {
            if matches!(i, 4 | 6 | 8 | 10) {
                s.push('-');
            }
            push_hex_byte(&mut s, *byte);
        }
        s
    }

    /// Lowercase simple form: 32 hex digits, no hyphens.
    pub fn to_simple_string(&self) -> String {
        let mut s = String::with_capacity(32);
        for byte in self.0.iter() {
            push_hex_byte(&mut s, *byte);
        }
        s
    }

    /// Braced form: `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}`.
    pub fn to_braced_string(&self) -> String {
        format!("{{{}}}", self.to_hyphenated_string())
    }

    /// URN form: `urn:uuid:xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
    pub fn to_urn_string(&self) -> String {
        format!("urn:uuid:{}", self.to_hyphenated_string())
    }
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn hex_pair(bytes: &[u8], index: usize) -> Result<u8, ParseError> {
    let hi = hex_value(bytes[index]).ok_or(ParseError::InvalidCharacter {
        index,
        ch: bytes[index] as char,
    })?;
    let lo = hex_value(bytes[index + 1]).ok_or(ParseError::InvalidCharacter {
        index: index + 1,
        ch: bytes[index + 1] as char,
    })?;
    Ok((hi << 4) | lo)
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn push_hex_byte(s: &mut String, byte: u8) {
    s.push(HEX[(byte >> 4) as usize] as char);
    s.push(HEX[(byte & 0x0f) as usize] as char);
}

impl fmt::Display for Uuid {
    /// Lowercase hyphenated form (see [`Uuid::to_hyphenated_string`]).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hyphenated_string())
    }
}

impl fmt::Debug for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Uuid({})", self.to_hyphenated_string())
    }
}

impl FromStr for Uuid {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Uuid, ParseError> {
        Uuid::parse(s)
    }
}

impl PartialEq for Uuid {
    fn eq(&self, other: &Uuid) -> bool {
        self.0 == other.0
    }
}

impl Eq for Uuid {}

impl PartialOrd for Uuid {
    fn partial_cmp(&self, other: &Uuid) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Uuid {
    /// Lexicographic ordering over the raw bytes — the same order as
    /// comparing the lowercase hyphenated strings.
    fn cmp(&self, other: &Uuid) -> Ordering {
        self.0.cmp(&other.0)
    }
}

impl Hash for Uuid {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// A deterministic UUID generator for tests and reproducible
/// fixtures, seeded with a single `u64`.
///
/// The seed is expanded with splitmix64 and the stream is produced
/// by xorshift64*; each [`next_uuid`](SeededUuidGenerator::next_uuid)
/// draws 16 bytes and forces the v4 version/variant bits, exactly
/// like [`Uuid::new_v4`].
///
/// Contract: two generators created with the same seed produce the
/// same sequence, forever, on every platform (all arithmetic is
/// wrapping `u64`). Different seeds produce different sequences.
///
/// **Not cryptographically secure.** Anyone who knows or guesses the
/// seed can predict every UUID. Never use this for session tokens,
/// capability URLs, or anything security-sensitive — in production,
/// feed [`Uuid::new_v4`] bytes from a real CSPRNG instead.
#[derive(Debug, Clone)]
pub struct SeededUuidGenerator {
    state: u64,
}

impl SeededUuidGenerator {
    /// Create a generator from `seed`. Every seed value is valid,
    /// including `0`.
    pub fn new(seed: u64) -> SeededUuidGenerator {
        // splitmix64 finalizer over the seed; xorshift state must be
        // non-zero, so map the (astronomically unlikely) zero to a
        // fixed non-zero constant.
        let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        if z == 0 {
            z = 0x2545_f491_4f6c_dd1d;
        }
        SeededUuidGenerator { state: z }
    }

    /// The next raw `u64` from the xorshift64* stream.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// The next UUID in the sequence. Always a well-formed v4 UUID
    /// (`is_v4()` holds).
    pub fn next_uuid(&mut self) -> Uuid {
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&self.next_u64().to_be_bytes());
        bytes[8..].copy_from_slice(&self.next_u64().to_be_bytes());
        Uuid::new_v4(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn known_bytes_to_known_string_with_v4_bits_forced() {
        // Bytes 0x00..=0x0f: byte 6 (0x06) -> 0x46, byte 8 (0x08) -> 0x88.
        let u = Uuid::new_v4([
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        ]);
        assert_eq!(u.to_string(), "00010203-0405-4607-8809-0a0b0c0d0e0f");
        assert_eq!(u.version(), 4);
        assert_eq!(u.variant(), Variant::Rfc9562);
        assert!(u.is_v4());
    }

    #[test]
    fn v4_bits_forced_for_extreme_inputs() {
        assert_eq!(
            Uuid::new_v4([0x00; 16]).to_string(),
            "00000000-0000-4000-8000-000000000000"
        );
        assert_eq!(
            Uuid::new_v4([0xff; 16]).to_string(),
            "ffffffff-ffff-4fff-bfff-ffffffffffff"
        );
        // Only the version/variant bits change; all other bits pass through.
        let raw = [0xabu8; 16];
        let u = Uuid::new_v4(raw);
        for (i, (got, want)) in u.as_bytes().iter().zip(raw.iter()).enumerate() {
            match i {
                6 => assert_eq!(*got, (want & 0x0f) | 0x40),
                8 => assert_eq!(*got, (want & 0x3f) | 0x80),
                _ => assert_eq!(got, want),
            }
        }
    }

    #[test]
    fn roundtrip_all_text_forms() {
        let u = Uuid::new_v4([
            0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66,
            0x77, 0x88,
        ]);
        assert_eq!(Uuid::parse(&u.to_string()), Ok(u));
        assert_eq!(Uuid::parse(&u.to_hyphenated_string()), Ok(u));
        assert_eq!(Uuid::parse(&u.to_simple_string()), Ok(u));
        assert_eq!(Uuid::parse(&u.to_braced_string()), Ok(u));
        assert_eq!(Uuid::parse(&u.to_urn_string()), Ok(u));
        // FromStr goes through the same parser.
        assert_eq!(u.to_string().parse::<Uuid>(), Ok(u));
    }

    #[test]
    fn text_forms_have_expected_shape() {
        let u = Uuid::parse("00010203-0405-4607-8809-0a0b0c0d0e0f").unwrap();
        assert_eq!(u.to_simple_string(), "000102030405460788090a0b0c0d0e0f");
        assert_eq!(
            u.to_braced_string(),
            "{00010203-0405-4607-8809-0a0b0c0d0e0f}"
        );
        assert_eq!(
            u.to_urn_string(),
            "urn:uuid:00010203-0405-4607-8809-0a0b0c0d0e0f"
        );
        assert_eq!(format!("{u:?}"), "Uuid(00010203-0405-4607-8809-0a0b0c0d0e0f)");
    }

    #[test]
    fn parse_is_case_insensitive_and_output_is_lowercase() {
        let upper = Uuid::parse("00010203-0405-4607-8809-0A0B0C0D0E0F").unwrap();
        assert_eq!(upper.to_string(), "00010203-0405-4607-8809-0a0b0c0d0e0f");
        let urn_upper = Uuid::parse("URN:UUID:00010203-0405-4607-8809-0A0B0C0D0E0F").unwrap();
        assert_eq!(urn_upper, upper);
        let braced_simple = Uuid::parse("{000102030405460788090A0B0C0D0E0F}").unwrap();
        assert_eq!(braced_simple, upper);
    }

    #[test]
    fn nil_uuid() {
        assert!(Uuid::NIL.is_nil());
        assert!(Uuid::nil().is_nil());
        assert_eq!(Uuid::nil(), Uuid::NIL);
        assert_eq!(
            Uuid::NIL.to_string(),
            "00000000-0000-0000-0000-000000000000"
        );
        assert_eq!(Uuid::parse("00000000-0000-0000-0000-000000000000"), Ok(Uuid::NIL));
        assert_eq!(Uuid::NIL.version(), 0);
        assert!(!Uuid::NIL.is_v4());
        assert!(!Uuid::new_v4([0; 16]).is_nil());
    }

    #[test]
    fn invalid_strings_are_rejected() {
        let bad = [
            "",
            "not-a-uuid",
            "00010203-0405-4607-8809-0a0b0c0d0e0",   // too short
            "00010203-0405-4607-8809-0a0b0c0d0e0f00", // too long
            "000102030405460788090a0b0c0d0e0",        // 31 hex digits
            "000102030405460788090a0b0c0d0e0f00",     // 34 hex digits
            "00010203-0405-4607-8809-0a0b0c0d0e0g",   // non-hex digit
            "zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz",   // no hex at all
            "000102030-405-4607-8809-0a0b0c0d0e0f",   // hyphen misplaced
            "00010203_0405_4607_8809_0a0b0c0d0e0f",   // underscores, not hyphens
            "00010203-0405-4607-8809-0a0b0c0d0e-f",   // hyphen in last group
            "{00010203-0405-4607-8809-0a0b0c0d0e0f",  // missing closing brace
            "00010203-0405-4607-8809-0a0b0c0d0e0f}",  // missing opening brace
            "urn:guid:00010203-0405-4607-8809-0a0b0c0d0e0f", // wrong URN kind
            "urn:uuid:",                              // prefix only
            " 00010203-0405-4607-8809-0a0b0c0d0e0f",  // leading space
            "00010203-0405-4607-8809-0a0b0c0d0e0f ",  // trailing space
            "00010203-0405-4607-8809-0a0b0c0d0e0f\n", // trailing newline
        ];
        for s in bad {
            assert!(Uuid::parse(s).is_err(), "should reject {s:?}");
            assert!(!Uuid::validate(s), "validate should reject {s:?}");
        }
    }

    #[test]
    fn parse_errors_are_typed() {
        assert_eq!(Uuid::parse(""), Err(ParseError::Empty));
        assert_eq!(
            Uuid::parse("abc"),
            Err(ParseError::InvalidLength { len: 3 })
        );
        assert_eq!(
            Uuid::parse("{00010203-0405-4607-8809-0a0b0c0d0e0f"),
            Err(ParseError::UnbalancedBraces)
        );
        assert_eq!(
            Uuid::parse("urn:guid:00010203-0405-4607-8809-0a0b0c0d0e0f"),
            Err(ParseError::InvalidUrnPrefix)
        );
        assert!(matches!(
            Uuid::parse("000102030-405-4607-8809-0a0b0c0d0e0f"),
            Err(ParseError::InvalidHyphen { .. })
        ));
        assert!(matches!(
            Uuid::parse("00010203-0405-4607-8809-0a0b0c0d0e0g"),
            Err(ParseError::InvalidCharacter { ch: 'g', .. })
        ));
        // Display messages are human-readable and mention the problem.
        assert!(ParseError::Empty.to_string().contains("empty"));
    }

    #[test]
    fn validate_accepts_every_form() {
        for s in [
            "00010203-0405-4607-8809-0a0b0c0d0e0f",
            "000102030405460788090a0b0c0d0e0f",
            "{00010203-0405-4607-8809-0a0b0c0d0e0f}",
            "urn:uuid:00010203-0405-4607-8809-0a0b0c0d0e0f",
            "00000000-0000-0000-0000-000000000000",
        ] {
            assert!(Uuid::validate(s), "{s}");
        }
    }

    #[test]
    fn version_and_variant_inspection() {
        // Hand-built bytes for each variant class.
        let mut bytes = [0u8; 16];
        bytes[6] = 0x40;
        bytes[8] = 0x00;
        assert_eq!(Uuid::from_bytes(bytes).variant(), Variant::Ncs);
        bytes[8] = 0x80;
        assert_eq!(Uuid::from_bytes(bytes).variant(), Variant::Rfc9562);
        bytes[8] = 0xbf;
        assert_eq!(Uuid::from_bytes(bytes).variant(), Variant::Rfc9562);
        bytes[8] = 0xc0;
        assert_eq!(Uuid::from_bytes(bytes).variant(), Variant::Microsoft);
        bytes[8] = 0xe0;
        assert_eq!(Uuid::from_bytes(bytes).variant(), Variant::Reserved);
        bytes[8] = 0xff;
        assert_eq!(Uuid::from_bytes(bytes).variant(), Variant::Reserved);

        // A v1-shaped UUID parses and reports version 1, not v4.
        let v1 = Uuid::parse("6ba7b810-9dad-11d1-80b4-00c04fd430c8").unwrap();
        assert_eq!(v1.version(), 1);
        assert_eq!(v1.variant(), Variant::Rfc9562);
        assert!(!v1.is_v4());
    }

    #[test]
    fn equality_hash_and_ordering() {
        let a = Uuid::parse("00010203-0405-4607-8809-0a0b0c0d0e0f").unwrap();
        let same_other_form = Uuid::parse("{000102030405460788090A0B0C0D0E0F}").unwrap();
        let b = Uuid::parse("00010203-0405-4607-8809-0a0b0c0d0e10").unwrap();

        assert_eq!(a, same_other_form);
        assert_ne!(a, b);
        assert!(a < b);
        assert!(b > a);
        assert_eq!(a.cmp(&same_other_form), Ordering::Equal);

        let mut set = HashSet::new();
        set.insert(a);
        set.insert(same_other_form); // duplicate via another text form
        set.insert(b);
        set.insert(Uuid::NIL);
        assert_eq!(set.len(), 3);
        assert!(set.contains(&a));

        // Ordering matches lexicographic order of the text form.
        let mut v = vec![b, Uuid::NIL, a];
        v.sort();
        assert_eq!(v, vec![Uuid::NIL, a, b]);
    }

    #[test]
    fn bytes_roundtrip() {
        let raw = [
            0xde, 0xad, 0xbe, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32,
            0x54, 0x76,
        ];
        let u = Uuid::from_bytes(raw);
        assert_eq!(u.as_bytes(), &raw);
        assert_eq!(u.into_bytes(), raw);
        assert_eq!(Uuid::from_bytes(u.into_bytes()), u);
    }

    #[test]
    fn seeded_generator_is_deterministic() {
        let mut g1 = SeededUuidGenerator::new(42);
        let mut g2 = SeededUuidGenerator::new(42);
        for _ in 0..100 {
            assert_eq!(g1.next_uuid(), g2.next_uuid());
        }
        // Different seeds diverge immediately.
        let mut g3 = SeededUuidGenerator::new(43);
        let mut g4 = SeededUuidGenerator::new(42);
        assert_ne!(g3.next_uuid(), g4.next_uuid());
        // Seed 0 is valid and deterministic too.
        let mut z1 = SeededUuidGenerator::new(0);
        let mut z2 = SeededUuidGenerator::new(0);
        assert_eq!(z1.next_uuid(), z2.next_uuid());
    }

    #[test]
    fn seeded_generator_uniqueness_over_1000() {
        let mut gen = SeededUuidGenerator::new(0x5eed);
        let mut seen = HashSet::new();
        for _ in 0..1000 {
            let u = gen.next_uuid();
            assert!(u.is_v4(), "{u} must be a v4 UUID");
            assert!(!u.is_nil());
            assert!(seen.insert(u), "duplicate UUID generated: {u}");
        }
        assert_eq!(seen.len(), 1000);
    }

    #[test]
    fn generated_uuids_roundtrip_through_text() {
        let mut gen = SeededUuidGenerator::new(7);
        for _ in 0..50 {
            let u = gen.next_uuid();
            assert_eq!(Uuid::parse(&u.to_string()), Ok(u));
            assert_eq!(Uuid::parse(&u.to_urn_string()), Ok(u));
        }
    }
}
