//! rattle-redis — RESP2 protocol logic for Redis (encoder + parser).
//!
//! Written in plain Rust (std only, zero external crates) so the logic can be
//! compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! This is RESP protocol logic only: **no connection, no TLS, no client**.
//! The caller owns the socket — it writes the bytes from [`encode_command`]
//! (or the `ping` / `get` / `set` / `auth` builders) and feeds received
//! bytes to [`parse`], keeping any unconsumed tail for the next read.
//! Reconnects, timeouts, pooling, and RESP3 are the caller's problem.
//!
//! # Contracts note
//! Some functions carry Rattle-style `requires:` / `ensures:` lines in their
//! doc comments. These are documentation only — they are **not** proved by
//! rustc and have **not** been verified by the Rattle compiler.
//!
//! # Example
//! ```
//! // (illustrative; see examples/basic.rs for a runnable program)
//! // let bytes = rattle_redis::get("greeting");
//! // // caller writes `bytes` to its own socket, reads a reply, then:
//! // let (value, consumed) = rattle_redis::parse(b"$5\r\nhello\r\n")
//! //     .unwrap().unwrap();
//! // assert_eq!(value, rattle_redis::Value::BulkString(Some(b"hello".to_vec())));
//! // assert_eq!(consumed, 11);
//! ```

use std::fmt;

/// Maximum array nesting depth accepted by [`parse`]. Deeper input is
/// rejected with [`Error::NestingTooDeep`] instead of recursing without
/// bound on hostile/corrupt bytes.
pub const MAX_DEPTH: usize = 128;

/// One RESP2 value, as sent by a Redis server in a reply.
///
/// Bulk strings keep raw bytes (binary-safe: they may contain CRLF and
/// NUL). Simple strings and errors are text per the RESP2 spec; non-UTF-8
/// bytes there are decoded lossily rather than rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// `+OK\r\n`
    SimpleString(String),
    /// `-ERR unknown command\r\n`
    Error(String),
    /// `:1000\r\n`
    Integer(i64),
    /// `$5\r\nhello\r\n`; `None` is the nil bulk string `$-1\r\n`.
    BulkString(Option<Vec<u8>>),
    /// `*2\r\n...`; `None` is the nil array `*-1\r\n`.
    Array(Option<Vec<Value>>),
}

impl Value {
    /// True for the nil bulk string and the nil array.
    pub fn is_nil(&self) -> bool {
        matches!(self, Value::BulkString(None) | Value::Array(None))
    }

    /// Bulk-string payload bytes, if this is a non-nil bulk string.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Value::BulkString(Some(bytes)) => Some(bytes),
            _ => None,
        }
    }

    /// Text view of a simple string, error, or bulk string (bulk payload
    /// must be valid UTF-8). `None` for integers, arrays, and nil values.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::SimpleString(s) | Value::Error(s) => Some(s),
            Value::BulkString(Some(bytes)) => std::str::from_utf8(bytes).ok(),
            _ => None,
        }
    }
}

/// Why a byte stream is not valid RESP2.
///
/// Incomplete input is **not** an error: [`parse`] returns `Ok(None)` so
/// the caller can read more bytes and retry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// First byte is not one of `+ - : $ *` (RESP2 has no other prefixes).
    InvalidPrefix(u8),
    /// A `$` / `*` length is not a number, is below -1, or overflows.
    InvalidLength,
    /// A `:` integer payload is not a valid signed decimal integer.
    InvalidInteger,
    /// A line or bulk payload is not terminated by CRLF (bare LF, or CR
    /// followed by something other than LF, once that byte is known).
    MissingCrlf,
    /// Arrays nested deeper than [`MAX_DEPTH`].
    NestingTooDeep,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidPrefix(b) => {
                write!(f, "invalid RESP prefix byte 0x{:02x}", b)
            }
            Error::InvalidLength => write!(f, "invalid RESP bulk/array length"),
            Error::InvalidInteger => write!(f, "invalid RESP integer"),
            Error::MissingCrlf => write!(f, "RESP line not terminated by CRLF"),
            Error::NestingTooDeep => {
                write!(f, "RESP arrays nested deeper than {}", MAX_DEPTH)
            }
        }
    }
}

impl std::error::Error for Error {}

// ---------------------------------------------------------------------------
// Encoding
// ---------------------------------------------------------------------------

/// Encode a command as a RESP array of bulk strings, ready to write to a
/// socket the caller owns.
///
/// `encode_command(&["SET", "k", "v"])` is
/// `*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$1\r\nv\r\n`.
///
/// An empty slice encodes as `*0\r\n`; do not send that to a server.
///
/// requires: args are the full command, name first
/// ensures: result is one RESP array whose elements are exactly `args`
pub fn encode_command(args: &[&str]) -> Vec<u8> {
    let byte_args: Vec<&[u8]> = args.iter().map(|a| a.as_bytes()).collect();
    encode_command_bytes(&byte_args)
}

/// Binary-safe variant of [`encode_command`]: arguments may contain any
/// bytes, including CRLF and NUL, because bulk strings are length-prefixed.
///
/// requires: args are the full command, name first
/// ensures: result is one RESP array whose elements are exactly `args`
pub fn encode_command_bytes(args: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(format!("*{}\r\n", args.len()).as_bytes());
    for arg in args {
        out.extend_from_slice(format!("${}\r\n", arg.len()).as_bytes());
        out.extend_from_slice(arg);
        out.extend_from_slice(b"\r\n");
    }
    out
}

/// Encode any [`Value`] back to its RESP2 wire bytes (inverse of [`parse`]
/// for values the parser can produce).
///
/// ensures: parse(&encode_value(v)) == Ok(Some((v.clone(), encoded_len)))
pub fn encode_value(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    encode_value_into(value, &mut out);
    out
}

fn encode_value_into(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::SimpleString(s) => {
            out.push(b'+');
            out.extend_from_slice(s.as_bytes());
            out.extend_from_slice(b"\r\n");
        }
        Value::Error(s) => {
            out.push(b'-');
            out.extend_from_slice(s.as_bytes());
            out.extend_from_slice(b"\r\n");
        }
        Value::Integer(n) => {
            out.extend_from_slice(format!(":{}\r\n", n).as_bytes());
        }
        Value::BulkString(None) => out.extend_from_slice(b"$-1\r\n"),
        Value::BulkString(Some(bytes)) => {
            out.extend_from_slice(format!("${}\r\n", bytes.len()).as_bytes());
            out.extend_from_slice(bytes);
            out.extend_from_slice(b"\r\n");
        }
        Value::Array(None) => out.extend_from_slice(b"*-1\r\n"),
        Value::Array(Some(items)) => {
            out.extend_from_slice(format!("*{}\r\n", items.len()).as_bytes());
            for item in items {
                encode_value_into(item, out);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Command builders (bytes only — the caller sends them)
// ---------------------------------------------------------------------------

/// `PING` — server replies `+PONG`, or the message as a bulk string for
/// [`ping_message`].
pub fn ping() -> Vec<u8> {
    encode_command(&["PING"])
}

/// `PING <message>`.
pub fn ping_message(message: &str) -> Vec<u8> {
    encode_command(&["PING", message])
}

/// `GET <key>` — reply is a bulk string, or nil bulk if the key is absent.
pub fn get(key: &str) -> Vec<u8> {
    encode_command(&["GET", key])
}

/// `SET <key> <value>` — reply is `+OK` on success.
pub fn set(key: &str, value: &str) -> Vec<u8> {
    encode_command(&["SET", key, value])
}

/// Binary-safe `SET <key> <value>`.
pub fn set_bytes(key: &[u8], value: &[u8]) -> Vec<u8> {
    encode_command_bytes(&[b"SET", key, value])
}

/// `AUTH <password>` (default user).
///
/// The returned bytes contain the password: **never log them**, and pass a
/// password loaded from the caller's secret store — never a literal in
/// source. Examples in this crate use a placeholder only.
pub fn auth(password: &str) -> Vec<u8> {
    encode_command(&["AUTH", password])
}

/// `AUTH <username> <password>` (Redis 6+ ACL users).
///
/// Same secrecy rule as [`auth`]: never log the returned bytes.
pub fn auth_user(username: &str, password: &str) -> Vec<u8> {
    encode_command(&["AUTH", username, password])
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

/// Parse one RESP2 value from the front of `bytes`.
///
/// - `Ok(Some((value, consumed)))` — one complete value; `consumed` bytes
///   belong to it. Any tail (`&bytes[consumed..]`) is the next pipelined
///   reply and should be parsed (or kept) separately.
/// - `Ok(None)` — incomplete input: read more bytes, append, and retry.
///   This includes empty input and a trailing lone `\r` whose `\n` may
///   still arrive.
/// - `Err(..)` — the bytes are not valid RESP2 and more bytes will not
///   fix that; the stream is desynchronised and should be dropped.
///
/// requires: bytes are the unconsumed head of a RESP2 reply stream
/// ensures: on Ok(Some((_, n))), 0 < n <= bytes.len()
pub fn parse(bytes: &[u8]) -> Result<Option<(Value, usize)>, Error> {
    parse_at(bytes, 0)
}

fn parse_at(bytes: &[u8], depth: usize) -> Result<Option<(Value, usize)>, Error> {
    if bytes.is_empty() {
        return Ok(None);
    }
    match bytes[0] {
        b'+' | b'-' | b':' => {
            let (line, consumed) = match read_line(bytes)? {
                Some(pair) => pair,
                None => return Ok(None),
            };
            let text = &line[1..];
            let value = match bytes[0] {
                b'+' => Value::SimpleString(String::from_utf8_lossy(text).into_owned()),
                b'-' => Value::Error(String::from_utf8_lossy(text).into_owned()),
                _ => Value::Integer(parse_integer(text)?),
            };
            Ok(Some((value, consumed)))
        }
        b'$' => {
            let (line, header_len) = match read_line(bytes)? {
                Some(pair) => pair,
                None => return Ok(None),
            };
            let len = parse_length(&line[1..])?;
            if len < 0 {
                return Ok(Some((Value::BulkString(None), header_len)));
            }
            let len = len as usize;
            let payload_start = header_len;
            let payload_end = match payload_start.checked_add(len) {
                Some(end) => end,
                None => return Err(Error::InvalidLength),
            };
            // Need payload + CRLF. Distinguish "not arrived yet" from
            // "arrived and wrong" so streaming callers can retry.
            if bytes.len() < payload_end {
                return Ok(None);
            }
            match bytes.get(payload_end..payload_end + 2) {
                None => {
                    // 0 or 1 terminator bytes present.
                    if bytes.len() == payload_end + 1 && bytes[payload_end] != b'\r' {
                        return Err(Error::MissingCrlf);
                    }
                    Ok(None)
                }
                Some(b"\r\n") => Ok(Some((
                    Value::BulkString(Some(bytes[payload_start..payload_end].to_vec())),
                    payload_end + 2,
                ))),
                Some(_) => Err(Error::MissingCrlf),
            }
        }
        b'*' => {
            if depth >= MAX_DEPTH {
                return Err(Error::NestingTooDeep);
            }
            let (line, header_len) = match read_line(bytes)? {
                Some(pair) => pair,
                None => return Ok(None),
            };
            let len = parse_length(&line[1..])?;
            if len < 0 {
                return Ok(Some((Value::Array(None), header_len)));
            }
            // Do not pre-allocate `len`: a hostile header could claim a
            // huge array. Grow only as elements actually arrive.
            let mut items = Vec::new();
            let mut offset = header_len;
            for _ in 0..len {
                match parse_at(&bytes[offset..], depth + 1)? {
                    Some((item, consumed)) => {
                        items.push(item);
                        offset += consumed;
                    }
                    None => return Ok(None),
                }
            }
            Ok(Some((Value::Array(Some(items)), offset)))
        }
        other => Err(Error::InvalidPrefix(other)),
    }
}

/// Read one CRLF-terminated line. Returns the line without CRLF and the
/// total consumed count including CRLF, or `None` if the terminator has
/// not fully arrived yet.
fn read_line(bytes: &[u8]) -> Result<Option<(&[u8], usize)>, Error> {
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                // LF not preceded by CR (a preceding CR would have been
                // handled in the previous iteration).
                return Err(Error::MissingCrlf);
            }
            b'\r' => {
                if i + 1 >= bytes.len() {
                    return Ok(None); // lone trailing CR: LF may still come
                }
                if bytes[i + 1] != b'\n' {
                    return Err(Error::MissingCrlf);
                }
                return Ok(Some((&bytes[..i], i + 2)));
            }
            _ => i += 1,
        }
    }
    Ok(None)
}

/// Parse a `$` / `*` length: `-1` (nil) or a non-negative decimal.
fn parse_length(text: &[u8]) -> Result<i64, Error> {
    if text == b"-1" {
        return Ok(-1);
    }
    if text.is_empty() || !text.iter().all(|b| b.is_ascii_digit()) {
        return Err(Error::InvalidLength);
    }
    let mut value: i64 = 0;
    for &b in text {
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add((b - b'0') as i64))
            .ok_or(Error::InvalidLength)?;
    }
    Ok(value)
}

/// Parse a `:` integer payload: optional `-`, then at least one digit.
fn parse_integer(text: &[u8]) -> Result<i64, Error> {
    let digits = if text.first() == Some(&b'-') {
        &text[1..]
    } else {
        text
    };
    if digits.is_empty() || !digits.iter().all(|b| b.is_ascii_digit()) {
        return Err(Error::InvalidInteger);
    }
    // Range-check via i128 accumulation is overkill; checked i64 math on
    // the magnitude would reject i64::MIN, so parse with sign applied
    // per digit.
    let negative = text.first() == Some(&b'-');
    let mut value: i64 = 0;
    for &b in digits {
        let digit = (b - b'0') as i64;
        value = value
            .checked_mul(10)
            .and_then(|v| {
                if negative {
                    v.checked_sub(digit)
                } else {
                    v.checked_add(digit)
                }
            })
            .ok_or(Error::InvalidInteger)?;
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(bytes: &[u8]) -> (Value, usize) {
        parse(bytes).expect("no error").expect("complete value")
    }

    // -- encoding: exact bytes -------------------------------------------

    #[test]
    fn encode_ping_exact() {
        assert_eq!(ping(), b"*1\r\n$4\r\nPING\r\n".to_vec());
        assert_eq!(encode_command(&["PING"]), b"*1\r\n$4\r\nPING\r\n".to_vec());
    }

    #[test]
    fn encode_set_get_exact() {
        assert_eq!(
            set("greeting", "hello"),
            b"*3\r\n$3\r\nSET\r\n$8\r\ngreeting\r\n$5\r\nhello\r\n".to_vec()
        );
        assert_eq!(get("greeting"), b"*2\r\n$3\r\nGET\r\n$8\r\ngreeting\r\n".to_vec());
    }

    #[test]
    fn encode_auth_and_ping_message_exact() {
        // Placeholder password only — never a real secret in tests either.
        assert_eq!(
            auth("placeholder-password"),
            b"*2\r\n$4\r\nAUTH\r\n$20\r\nplaceholder-password\r\n".to_vec()
        );
        assert_eq!(
            auth_user("alice", "placeholder-password"),
            b"*3\r\n$4\r\nAUTH\r\n$5\r\nalice\r\n$20\r\nplaceholder-password\r\n".to_vec()
        );
        assert_eq!(
            ping_message("hi"),
            b"*2\r\n$4\r\nPING\r\n$2\r\nhi\r\n".to_vec()
        );
    }

    #[test]
    fn encode_empty_and_empty_arg() {
        assert_eq!(encode_command(&[]), b"*0\r\n".to_vec());
        assert_eq!(
            encode_command(&["SET", "k", ""]),
            b"*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$0\r\n\r\n".to_vec()
        );
    }

    #[test]
    fn encode_bytes_binary_safe() {
        let raw: &[u8] = b"a\r\nb\x00c";
        assert_eq!(
            encode_command_bytes(&[b"SET", b"k", raw]),
            b"*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$6\r\na\r\nb\x00c\r\n".to_vec()
        );
        assert_eq!(set_bytes(b"k", raw), encode_command_bytes(&[b"SET", b"k", raw]));
    }

    // -- parsing: each type ----------------------------------------------

    #[test]
    fn parse_simple_string() {
        assert_eq!(parsed(b"+OK\r\n"), (Value::SimpleString("OK".into()), 5));
        assert_eq!(parsed(b"+PONG\r\n").0.as_str(), Some("PONG"));
    }

    #[test]
    fn parse_error_value() {
        let (v, n) = parsed(b"-ERR unknown command\r\n");
        assert_eq!(v, Value::Error("ERR unknown command".into()));
        assert_eq!(n, 22);
    }

    #[test]
    fn parse_integers() {
        assert_eq!(parsed(b":1000\r\n").0, Value::Integer(1000));
        assert_eq!(parsed(b":-42\r\n").0, Value::Integer(-42));
        assert_eq!(parsed(b":0\r\n").0, Value::Integer(0));
        assert_eq!(
            parsed(b":-9223372036854775808\r\n").0,
            Value::Integer(i64::MIN)
        );
    }

    #[test]
    fn parse_bulk_string() {
        let (v, n) = parsed(b"$5\r\nhello\r\n");
        assert_eq!(v, Value::BulkString(Some(b"hello".to_vec())));
        assert_eq!(n, 11);
        assert_eq!(v.as_bytes(), Some(&b"hello"[..]));
        assert_eq!(v.as_str(), Some("hello"));
    }

    #[test]
    fn parse_empty_bulk_and_empty_array() {
        assert_eq!(parsed(b"$0\r\n\r\n").0, Value::BulkString(Some(Vec::new())));
        assert_eq!(parsed(b"*0\r\n").0, Value::Array(Some(Vec::new())));
    }

    #[test]
    fn parse_nil_bulk_and_nil_array() {
        let (v, n) = parsed(b"$-1\r\n");
        assert_eq!(v, Value::BulkString(None));
        assert!(v.is_nil());
        assert_eq!(n, 5);
        let (v, n) = parsed(b"*-1\r\n");
        assert_eq!(v, Value::Array(None));
        assert!(v.is_nil());
        assert_eq!(n, 5);
    }

    #[test]
    fn parse_array_of_bulk_strings() {
        let (v, _) = parsed(b"*2\r\n$3\r\nfoo\r\n$3\r\nbar\r\n");
        assert_eq!(
            v,
            Value::Array(Some(vec![
                Value::BulkString(Some(b"foo".to_vec())),
                Value::BulkString(Some(b"bar".to_vec())),
            ]))
        );
    }

    #[test]
    fn parse_nested_arrays_mixed() {
        // *2, then *2 (:1 :2), then $-1
        let (v, n) = parsed(b"*2\r\n*2\r\n:1\r\n:2\r\n$-1\r\n");
        assert_eq!(
            v,
            Value::Array(Some(vec![
                Value::Array(Some(vec![Value::Integer(1), Value::Integer(2)])),
                Value::BulkString(None),
            ]))
        );
        assert_eq!(n, 21);
    }

    #[test]
    fn parse_binary_bulk_with_crlf_and_nul_inside() {
        // Payload is exactly "a\r\nb\x00c" (6 bytes): inner CRLF must not
        // be mistaken for the terminator.
        let (v, n) = parsed(b"$6\r\na\r\nb\x00c\r\n");
        assert_eq!(v, Value::BulkString(Some(b"a\r\nb\x00c".to_vec())));
        assert_eq!(n, 12);
        // NUL is valid UTF-8, so the text view works too:
        assert_eq!(v.as_str(), Some("a\r\nb\x00c"));
    }

    // -- incremental / pipelining ----------------------------------------

    #[test]
    fn incomplete_inputs_return_none() {
        for partial in [
            &b""[..],
            b"+",
            b"+OK",
            b"+OK\r",
            b"$5\r\nhel",
            b"$5\r\nhello",
            b"$5\r\nhello\r",
            b"$",
            b"$-",
            b"*2\r\n$3\r\nfoo\r\n",
            b"*2\r\n$3\r\nfoo\r\n$3\r\nba",
            b":12",
        ] {
            assert_eq!(parse(partial), Ok(None), "input: {:?}", partial);
        }
    }

    #[test]
    fn pipelined_two_responses_consumed_correctly() {
        let wire = b"+OK\r\n:42\r\n";
        let (first, n1) = parsed(wire);
        assert_eq!(first, Value::SimpleString("OK".into()));
        assert_eq!(n1, 5);
        let (second, n2) = parsed(&wire[n1..]);
        assert_eq!(second, Value::Integer(42));
        assert_eq!(n1 + n2, wire.len());
    }

    #[test]
    fn pipelined_bulk_then_nil() {
        let wire = b"$3\r\nfoo\r\n$-1\r\n";
        let (_, n1) = parsed(wire);
        assert_eq!(n1, 9);
        assert_eq!(parsed(&wire[n1..]).0, Value::BulkString(None));
    }

    #[test]
    fn byte_by_byte_feed_eventually_parses() {
        let wire = b"*2\r\n$3\r\nfoo\r\n:7\r\n";
        for end in 0..wire.len() {
            assert_eq!(parse(&wire[..end]), Ok(None), "prefix len {}", end);
        }
        assert_eq!(parsed(wire).1, wire.len());
    }

    // -- errors ------------------------------------------------------------

    #[test]
    fn invalid_prefix_errors() {
        assert_eq!(parse(b"!OK\r\n"), Err(Error::InvalidPrefix(b'!')));
        assert_eq!(parse(b"OK\r\n"), Err(Error::InvalidPrefix(b'O')));
        // RESP3 prefixes are not RESP2:
        assert_eq!(parse(b"%1\r\n"), Err(Error::InvalidPrefix(b'%')));
    }

    #[test]
    fn invalid_length_errors() {
        assert_eq!(parse(b"$-2\r\n"), Err(Error::InvalidLength));
        assert_eq!(parse(b"*-2\r\n"), Err(Error::InvalidLength));
        assert_eq!(parse(b"$abc\r\n"), Err(Error::InvalidLength));
        assert_eq!(parse(b"$\r\n"), Err(Error::InvalidLength));
        assert_eq!(parse(b"$+5\r\nhello\r\n"), Err(Error::InvalidLength));
        assert_eq!(
            parse(b"$99999999999999999999\r\n"),
            Err(Error::InvalidLength)
        );
    }

    #[test]
    fn invalid_integer_errors() {
        assert_eq!(parse(b":abc\r\n"), Err(Error::InvalidInteger));
        assert_eq!(parse(b":\r\n"), Err(Error::InvalidInteger));
        assert_eq!(parse(b":-\r\n"), Err(Error::InvalidInteger));
        assert_eq!(parse(b":1.5\r\n"), Err(Error::InvalidInteger));
        assert_eq!(
            parse(b":99999999999999999999\r\n"),
            Err(Error::InvalidInteger)
        );
    }

    #[test]
    fn missing_crlf_errors() {
        assert_eq!(parse(b"+OK\n"), Err(Error::MissingCrlf)); // bare LF
        assert_eq!(parse(b"+OK\rX"), Err(Error::MissingCrlf)); // CR then junk
        assert_eq!(parse(b"$5\r\nhelloXX"), Err(Error::MissingCrlf));
        assert_eq!(parse(b"$5\r\nhello\rX"), Err(Error::MissingCrlf));
        assert_eq!(parse(b"$5\r\nhelloX"), Err(Error::MissingCrlf));
        assert_eq!(parse(b"$3\nfoo\r\n"), Err(Error::MissingCrlf));
    }

    #[test]
    fn nesting_too_deep_errors() {
        let mut wire = Vec::new();
        for _ in 0..(MAX_DEPTH + 1) {
            wire.extend_from_slice(b"*1\r\n");
        }
        wire.extend_from_slice(b":1\r\n");
        assert_eq!(parse(&wire), Err(Error::NestingTooDeep));
    }

    #[test]
    fn error_display_is_clear() {
        assert!(Error::InvalidPrefix(b'!').to_string().contains("0x21"));
        assert!(Error::MissingCrlf.to_string().contains("CRLF"));
    }

    // -- round trip ---------------------------------------------------------

    #[test]
    fn encode_value_round_trips() {
        let values = vec![
            Value::SimpleString("OK".into()),
            Value::Error("ERR nope".into()),
            Value::Integer(-7),
            Value::BulkString(None),
            Value::BulkString(Some(b"a\r\nb".to_vec())),
            Value::Array(None),
            Value::Array(Some(vec![
                Value::Integer(1),
                Value::Array(Some(vec![Value::BulkString(Some(b"x".to_vec()))])),
            ])),
        ];
        for v in values {
            let wire = encode_value(&v);
            assert_eq!(parsed(&wire), (v, wire.len()));
        }
    }

    #[test]
    fn encoded_command_parses_as_array_of_bulks() {
        let wire = set("k", "v");
        assert_eq!(
            parsed(&wire).0,
            Value::Array(Some(vec![
                Value::BulkString(Some(b"SET".to_vec())),
                Value::BulkString(Some(b"k".to_vec())),
                Value::BulkString(Some(b"v".to_vec())),
            ]))
        );
    }
}
