//! rattle-json — a small, dependency-free JSON parser and serializer.
//!
//! Written in plain Rust (std only, zero external crates) so the logic can be
//! compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! # Example
//! ```
//! // (illustrative; see examples/basic.rs for a runnable program)
//! // let v = rattle_json::parse(r#"{"name":"Pawan","age":25}"#).unwrap();
//! // assert_eq!(v.get("name").unwrap().as_str(), Some("Pawan"));
//! ```

use std::fmt;

/// Default maximum nesting depth for arrays/objects.
pub const DEFAULT_MAX_DEPTH: usize = 128;

/// A parsed JSON value.
///
/// Objects preserve insertion order (`Vec` of pairs, not a hash map).
/// Numbers preserve their original textual representation, so `1.0`,
/// `1e2` and `100` stay distinct when serialized back.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// Original number text, exactly as it appeared in the input
    /// (or as formatted by a `From` conversion).
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// Build an object from ordered key/value pairs.
    pub fn object(pairs: Vec<(String, Value)>) -> Value {
        Value::Object(pairs)
    }

    /// Build an array.
    pub fn array(items: Vec<Value>) -> Value {
        Value::Array(items)
    }

    /// Look up `key` in an object. Returns `None` for non-objects or
    /// missing keys. If a key occurs more than once, the first wins
    /// (parsing preserves all pairs; lookup is first-match).
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Index into an array.
    pub fn get_index(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(items) => items.get(index),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Original number text, if this is a number.
    pub fn as_number_str(&self) -> Option<&str> {
        match self {
            Value::Number(n) => Some(n),
            _ => None,
        }
    }

    /// Number as `f64`. `None` for non-numbers.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => n.parse::<f64>().ok(),
            _ => None,
        }
    }

    /// Number as `i64`. Returns `Some` only when the value is integral
    /// and fits in `i64` (so `1e3` gives `Some(1000)`, `1.5` gives `None`).
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Number(n) => {
                if let Ok(v) = n.parse::<i64>() {
                    return Some(v);
                }
                let f = n.parse::<f64>().ok()?;
                if f.is_finite() && f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
                    Some(f as i64)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Compact JSON serialization (same as `Display` / `to_string()`).
    pub fn to_compact(&self) -> String {
        let mut out = String::new();
        self.write_compact(&mut out);
        out
    }

    /// Pretty-printed JSON with `indent` spaces per nesting level.
    /// Empty arrays/objects stay as `[]` / `{}`.
    pub fn to_pretty(&self, indent: usize) -> String {
        let mut out = String::new();
        self.write_pretty(&mut out, indent, 0);
        out
    }

    fn write_compact(&self, out: &mut String) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Bool(true) => out.push_str("true"),
            Value::Bool(false) => out.push_str("false"),
            Value::Number(n) => out.push_str(n),
            Value::String(s) => write_json_string(s, out),
            Value::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_compact(out);
                }
                out.push(']');
            }
            Value::Object(pairs) => {
                out.push('{');
                for (i, (k, v)) in pairs.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_json_string(k, out);
                    out.push(':');
                    v.write_compact(out);
                }
                out.push('}');
            }
        }
    }

    fn write_pretty(&self, out: &mut String, indent: usize, level: usize) {
        match self {
            Value::Array(items) if !items.is_empty() => {
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    push_indent(out, indent, level + 1);
                    item.write_pretty(out, indent, level + 1);
                    if i + 1 < items.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                push_indent(out, indent, level);
                out.push(']');
            }
            Value::Object(pairs) if !pairs.is_empty() => {
                out.push_str("{\n");
                for (i, (k, v)) in pairs.iter().enumerate() {
                    push_indent(out, indent, level + 1);
                    write_json_string(k, out);
                    out.push_str(": ");
                    v.write_pretty(out, indent, level + 1);
                    if i + 1 < pairs.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                push_indent(out, indent, level);
                out.push('}');
            }
            _ => self.write_compact(out),
        }
    }
}

fn push_indent(out: &mut String, indent: usize, level: usize) {
    for _ in 0..indent * level {
        out.push(' ');
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_compact())
    }
}

// --- Convenience conversions -------------------------------------------------

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::String(s.to_string())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::String(s)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}
impl From<i64> for Value {
    fn from(n: i64) -> Value {
        Value::Number(n.to_string())
    }
}
impl From<i32> for Value {
    fn from(n: i32) -> Value {
        Value::Number(n.to_string())
    }
}
impl From<u64> for Value {
    fn from(n: u64) -> Value {
        Value::Number(n.to_string())
    }
}
impl From<usize> for Value {
    fn from(n: usize) -> Value {
        Value::Number(n.to_string())
    }
}
/// Non-finite floats (NaN, infinities) have no JSON representation and
/// become `Null`, matching common JSON library behaviour.
impl From<f64> for Value {
    fn from(n: f64) -> Value {
        if n.is_finite() {
            // Rust's Display for f64 never uses exponent-only forms that
            // JSON would reject, and always includes a digit before '.'.
            let mut s = n.to_string();
            if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                s.push_str(".0");
            }
            Value::Number(s)
        } else {
            Value::Null
        }
    }
}
impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Value {
        Value::Array(v)
    }
}
impl From<Vec<(String, Value)>> for Value {
    fn from(v: Vec<(String, Value)>) -> Value {
        Value::Object(v)
    }
}
impl From<Vec<(&str, Value)>> for Value {
    fn from(v: Vec<(&str, Value)>) -> Value {
        Value::Object(v.into_iter().map(|(k, val)| (k.to_string(), val)).collect())
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(o: Option<T>) -> Value {
        match o {
            Some(v) => v.into(),
            None => Value::Null,
        }
    }
}

// --- Errors ------------------------------------------------------------------

/// A parse error with byte position plus 1-based line/column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Byte offset into the input where the error was detected.
    pub position: usize,
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number (in bytes from the start of the line).
    pub column: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at line {}, column {} (byte {})",
            self.message, self.line, self.column, self.position
        )
    }
}

impl std::error::Error for Error {}

// --- Parser ------------------------------------------------------------------

/// Parse a JSON document with the default depth limit (128).
pub fn parse(input: &str) -> Result<Value, Error> {
    parse_with_max_depth(input, DEFAULT_MAX_DEPTH)
}

/// Parse a JSON document with a custom maximum nesting depth.
/// Nesting deeper than `max_depth` is a clean error, never a stack overflow
/// for inputs anywhere near the limit.
pub fn parse_with_max_depth(input: &str, max_depth: usize) -> Result<Value, Error> {
    let mut p = Parser {
        input,
        bytes: input.as_bytes(),
        pos: 0,
        max_depth,
    };
    p.skip_ws();
    let value = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(p.error_at(p.pos, "trailing content after JSON value"));
    }
    Ok(value)
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    max_depth: usize,
}

impl<'a> Parser<'a> {
    fn error_at(&self, position: usize, message: &str) -> Error {
        let upto = &self.input[..position.min(self.input.len())];
        let line = upto.matches('\n').count() + 1;
        let column = match upto.rfind('\n') {
            Some(idx) => position - idx,
            None => position + 1,
        };
        Error {
            position,
            line,
            column,
            message: message.to_string(),
        }
    }

    fn error(&self, message: &str) -> Error {
        self.error_at(self.pos, message)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_literal(&mut self, literal: &str, value: Value) -> Result<Value, Error> {
        if self.input[self.pos..].starts_with(literal) {
            self.pos += literal.len();
            Ok(value)
        } else {
            Err(self.error("invalid literal"))
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, Error> {
        match self.peek() {
            None => Err(self.error("unexpected end of input")),
            Some(b'n') => self.expect_literal("null", Value::Null),
            Some(b't') => self.expect_literal("true", Value::Bool(true)),
            Some(b'f') => self.expect_literal("false", Value::Bool(false)),
            Some(b'"') => Ok(Value::String(self.parse_string()?)),
            Some(b'[') => self.parse_array(depth),
            Some(b'{') => self.parse_object(depth),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(self.error("unexpected character")),
        }
    }

    fn check_depth(&self, depth: usize) -> Result<(), Error> {
        if depth >= self.max_depth {
            Err(self.error("maximum nesting depth exceeded"))
        } else {
            Ok(())
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, Error> {
        self.check_depth(depth)?;
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.parse_value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.error("expected ',' or ']' in array")),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Value, Error> {
        self.check_depth(depth)?;
        self.pos += 1; // '{'
        let mut pairs: Vec<(String, Value)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(pairs));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.error("expected string key in object"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.error("expected ':' in object"));
            }
            self.pos += 1;
            self.skip_ws();
            let value = self.parse_value(depth + 1)?;
            pairs.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(pairs));
                }
                _ => return Err(self.error("expected ',' or '}' in object")),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, Error> {
        // Caller guarantees current byte is '"'.
        self.pos += 1;
        let mut out = String::new();
        loop {
            let b = match self.peek() {
                None => return Err(self.error("unterminated string")),
                Some(b) => b,
            };
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    self.parse_escape(&mut out)?;
                }
                0x00..=0x1F => {
                    return Err(self.error("unescaped control character in string"));
                }
                _ if b < 0x80 => {
                    out.push(b as char);
                    self.pos += 1;
                }
                _ => {
                    // Multi-byte UTF-8: copy the whole char. Input is a
                    // valid &str, so slicing on the char boundary is safe.
                    let rest = &self.input[self.pos..];
                    let ch = match rest.chars().next() {
                        Some(c) => c,
                        None => return Err(self.error("unterminated string")),
                    };
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn parse_escape(&mut self, out: &mut String) -> Result<(), Error> {
        let b = match self.peek() {
            None => return Err(self.error("unterminated escape sequence")),
            Some(b) => b,
        };
        self.pos += 1;
        match b {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\u{0008}'),
            b'f' => out.push('\u{000C}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                let first = self.parse_hex4()?;
                if (0xD800..=0xDBFF).contains(&first) {
                    // High surrogate: a low surrogate must follow as \uXXXX.
                    if self.peek() == Some(b'\\') && self.bytes.get(self.pos + 1) == Some(&b'u') {
                        let save = self.pos;
                        self.pos += 2;
                        let second = self.parse_hex4()?;
                        if (0xDC00..=0xDFFF).contains(&second) {
                            let code = 0x10000
                                + (((first - 0xD800) as u32) << 10)
                                + (second - 0xDC00) as u32;
                            match char::from_u32(code) {
                                Some(ch) => out.push(ch),
                                None => return Err(self.error("invalid surrogate pair")),
                            }
                        } else {
                            let _ = save;
                            return Err(self.error("high surrogate not followed by low surrogate"));
                        }
                    } else {
                        return Err(self.error("lone high surrogate in string escape"));
                    }
                } else if (0xDC00..=0xDFFF).contains(&first) {
                    return Err(self.error("lone low surrogate in string escape"));
                } else {
                    match char::from_u32(first as u32) {
                        Some(ch) => out.push(ch),
                        None => return Err(self.error("invalid unicode escape")),
                    }
                }
            }
            _ => return Err(self.error_at(self.pos - 1, "invalid escape sequence")),
        }
        Ok(())
    }

    fn parse_hex4(&mut self) -> Result<u16, Error> {
        if self.pos + 4 > self.bytes.len() {
            return Err(self.error("incomplete \\u escape"));
        }
        let mut value: u32 = 0;
        for i in 0..4 {
            let b = self.bytes[self.pos + i];
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u32,
                b'a'..=b'f' => (b - b'a' + 10) as u32,
                b'A'..=b'F' => (b - b'A' + 10) as u32,
                _ => return Err(self.error_at(self.pos + i, "invalid hex digit in \\u escape")),
            };
            value = value * 16 + digit;
        }
        self.pos += 4;
        Ok(value as u16)
    }

    fn parse_number(&mut self) -> Result<Value, Error> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        // Integer part: 0 | [1-9][0-9]*
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.error("leading zeros are not allowed in numbers"));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.error("invalid number")),
        }
        // Fraction part
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.error("invalid number: digit required after decimal point"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        // Exponent part
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.error("invalid number: digit required in exponent"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        Ok(Value::Number(self.input[start..self.pos].to_string()))
    }
}

// --- Tests -------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_primitives() {
        assert_eq!(parse("null").unwrap(), Value::Null);
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
        assert_eq!(parse("\"hi\"").unwrap(), Value::String("hi".into()));
        assert_eq!(parse("  42  ").unwrap().as_i64(), Some(42));
    }

    #[test]
    fn parses_object_and_get() {
        let v = parse(r#"{"name":"Pawan","age":25,"admin":false}"#).unwrap();
        assert_eq!(v.get("name").unwrap().as_str(), Some("Pawan"));
        assert_eq!(v.get("age").unwrap().as_i64(), Some(25));
        assert_eq!(v.get("admin").unwrap().as_bool(), Some(false));
        assert_eq!(v.get("missing"), None);
        assert_eq!(Value::Null.get("x"), None);
    }

    #[test]
    fn object_order_preserved() {
        let v = parse(r#"{"b":1,"a":2,"c":3}"#).unwrap();
        assert_eq!(v.to_string(), r#"{"b":1,"a":2,"c":3}"#);
        let keys: Vec<&str> = v.as_object().unwrap().iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["b", "a", "c"]);
    }

    #[test]
    fn parses_nested_array() {
        let v = parse("[1,[2,3],{\"x\":[true,null]}]").unwrap();
        assert_eq!(v.get_index(1).unwrap().get_index(1).unwrap().as_i64(), Some(3));
        assert!(v.get_index(2).unwrap().get("x").unwrap().get_index(1).unwrap().is_null());
    }

    #[test]
    fn empty_containers() {
        assert_eq!(parse("[]").unwrap(), Value::Array(vec![]));
        assert_eq!(parse("{}").unwrap(), Value::Object(vec![]));
        assert_eq!(parse(" [ ] ").unwrap().to_string(), "[]");
        assert_eq!(parse("{ }").unwrap().to_pretty(2), "{}");
    }

    #[test]
    fn round_trip_compact() {
        let src = r#"{"a":[1,2.5,"x",true,null],"b":{"c":"d"}}"#;
        let v = parse(src).unwrap();
        assert_eq!(v.to_string(), src);
        assert_eq!(parse(&v.to_string()).unwrap(), v);
    }

    #[test]
    fn string_escapes_decode() {
        let v = parse(r#""a\"b\\c\/d\b\f\n\r\t""#).unwrap();
        assert_eq!(v.as_str(), Some("a\"b\\c/d\u{0008}\u{000C}\n\r\t"));
    }

    #[test]
    fn string_escapes_encode() {
        let v = Value::String("a\"b\\c\nd\te\u{0001}f".into());
        assert_eq!(v.to_string(), r#""a\"b\\c\nd\te\u0001f""#);
        // And it parses back to the same value.
        assert_eq!(parse(&v.to_string()).unwrap(), v);
    }

    #[test]
    fn unicode_escape_bmp() {
        assert_eq!(parse(r#""A""#).unwrap().as_str(), Some("A"));
        assert_eq!(parse(r#""é""#).unwrap().as_str(), Some("é"));
        assert_eq!(parse(r#""\u0041\u00e9""#).unwrap().as_str(), Some("Aé"));
    }

    #[test]
    fn surrogate_pair_decodes() {
        // U+1F600 grinning face
        let v = parse(r#""😀""#).unwrap();
        assert_eq!(v.as_str(), Some("\u{1F600}"));
        let v2 = parse(r#""\uD83D\uDE00""#).unwrap();
        assert_eq!(v2.as_str(), Some("\u{1F600}"));
    }

    #[test]
    fn lone_surrogates_are_errors() {
        assert!(parse(r#""\uD83D""#).is_err());
        assert!(parse(r#""\uDE00""#).is_err());
        assert!(parse(r#""\uD83Dx""#).is_err());
        assert!(parse(r#""\uD83D\u0041""#).is_err());
    }

    #[test]
    fn raw_unicode_string() {
        let v = parse("\"héllo 😀\"").unwrap();
        assert_eq!(v.as_str(), Some("héllo 😀"));
        assert_eq!(v.to_string(), "\"héllo 😀\"");
    }

    #[test]
    fn number_preservation() {
        for src in ["0", "-0", "1.0", "1e2", "1E+2", "-12.34e-5", "12345678901234567890"] {
            let v = parse(src).unwrap();
            assert_eq!(v.as_number_str(), Some(src), "src={}", src);
            assert_eq!(v.to_string(), src);
        }
    }

    #[test]
    fn number_accessors() {
        assert_eq!(parse("-0").unwrap().as_i64(), Some(0));
        assert_eq!(parse("1e3").unwrap().as_i64(), Some(1000));
        assert_eq!(parse("1.5").unwrap().as_i64(), None);
        assert_eq!(parse("2.5").unwrap().as_f64(), Some(2.5));
        assert_eq!(parse("\"2.5\"").unwrap().as_f64(), None);
    }

    #[test]
    fn invalid_numbers() {
        for src in ["01", "-01", "1.", ".5", "-", "1e", "1e+", "+1", "--1", "0x10"] {
            assert!(parse(src).is_err(), "should reject {:?}", src);
        }
    }

    #[test]
    fn invalid_inputs() {
        for src in [
            "", " ", "{", "[", "[1,]", "{\"a\":}", "{\"a\" 1}", "{a:1}", "'single'",
            "tru", "nul", "truex", "[1 2]", "\"unterminated", "\"bad\\xescape\"",
            "\"bad\\u12\"", "\"bad\\uZZZZ\"",
        ] {
            assert!(parse(src).is_err(), "should reject {:?}", src);
        }
    }

    #[test]
    fn trailing_content_is_error() {
        assert!(parse("{} {}").is_err());
        assert!(parse("1 2").is_err());
        assert!(parse("true false").is_err());
        assert!(parse("[]x").is_err());
    }

    #[test]
    fn control_chars_in_string_are_errors() {
        assert!(parse("\"a\nb\"").is_err());
        assert!(parse("\"a\tb\"").is_err());
        assert!(parse("\"a\u{0001}b\"").is_err());
    }

    #[test]
    fn depth_limit_default() {
        let ok = "[".repeat(128) + &"]".repeat(128);
        assert!(parse(&ok).is_ok());
        let too_deep = "[".repeat(129) + &"]".repeat(129);
        let err = parse(&too_deep).unwrap_err();
        assert!(err.message.contains("depth"), "msg: {}", err.message);
        // Very deep input errors cleanly instead of overflowing the stack.
        let extreme = "[".repeat(100_000);
        assert!(parse(&extreme).is_err());
    }

    #[test]
    fn depth_limit_custom() {
        assert!(parse_with_max_depth("[[1]]", 2).is_ok());
        assert!(parse_with_max_depth("[[[1]]]", 2).is_err());
        assert!(parse_with_max_depth("1", 0).is_ok());
        assert!(parse_with_max_depth("[1]", 0).is_err());
    }

    #[test]
    fn error_position_line_column() {
        let err = parse("{\n  \"a\": tru\n}").unwrap_err();
        assert_eq!(err.line, 2);
        assert!(err.column >= 3, "column {}", err.column);
        assert!(err.position > 0);
        let msg = err.to_string();
        assert!(msg.contains("line 2"), "msg: {}", msg);
    }

    #[test]
    fn pretty_print_object() {
        let v = parse(r#"{"a":1,"b":[1,2]}"#).unwrap();
        let expected = "{\n  \"a\": 1,\n  \"b\": [\n    1,\n    2\n  ]\n}";
        assert_eq!(v.to_pretty(2), expected);
        // Pretty output re-parses to the same value.
        assert_eq!(parse(&v.to_pretty(2)).unwrap(), v);
    }

    #[test]
    fn pretty_print_indent_width() {
        let v = parse("[1]").unwrap();
        assert_eq!(v.to_pretty(4), "[\n    1\n]");
        assert_eq!(Value::Null.to_pretty(2), "null");
        assert_eq!(parse("[]").unwrap().to_pretty(2), "[]");
    }

    #[test]
    fn from_conversions() {
        assert_eq!(Value::from("x"), Value::String("x".into()));
        assert_eq!(Value::from(String::from("x")), Value::String("x".into()));
        assert_eq!(Value::from(42i64).as_i64(), Some(42));
        assert_eq!(Value::from(true), Value::Bool(true));
        assert_eq!(Value::from(2.5f64).as_f64(), Some(2.5));
        assert_eq!(Value::from(f64::NAN), Value::Null);
        assert_eq!(Value::from(vec![Value::from(1i64)]).to_string(), "[1]");
        let obj: Value = vec![("k", Value::from(1i64))].into();
        assert_eq!(obj.to_string(), r#"{"k":1}"#);
        let none: Value = Option::<i64>::None.into();
        assert_eq!(none, Value::Null);
    }

    #[test]
    fn object_builder() {
        let v = Value::object(vec![
            ("name".to_string(), Value::from("Pawan")),
            ("tags".to_string(), Value::array(vec![Value::from("rust"), Value::from("json")])),
        ]);
        assert_eq!(v.to_string(), r#"{"name":"Pawan","tags":["rust","json"]}"#);
    }

    #[test]
    fn whitespace_variants() {
        let v = parse("\t\r\n { \"a\" : [ 1 ,\t2 ] } \n").unwrap();
        assert_eq!(v.get("a").unwrap().get_index(1).unwrap().as_i64(), Some(2));
    }

    #[test]
    fn duplicate_keys_preserved_first_wins() {
        let v = parse(r#"{"a":1,"a":2}"#).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 2);
        assert_eq!(v.get("a").unwrap().as_i64(), Some(1));
        assert_eq!(v.to_string(), r#"{"a":1,"a":2}"#);
    }

    #[test]
    fn serializer_escapes_keys_and_control() {
        let v = Value::object(vec![("a\"b".to_string(), Value::String("\u{001F}".into()))]);
        assert_eq!(v.to_string(), r#"{"a\"b":"\u001f"}"#);
        assert_eq!(parse(&v.to_string()).unwrap(), v);
    }
}
