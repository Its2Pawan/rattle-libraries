//! rattle-config: a `.env` / config parser core — pure string logic.
//!
//! Parses `KEY=VALUE` text (quotes, comments, `export` prefix,
//! `${VAR}` expansion from earlier variables), offers typed getters
//! (string / int with range check / bool / comma list / duration),
//! required-key validation, and secret masking for logs.
//!
//! Standard library only, zero external crates, so it compiles and
//! tests as plain Rust while staying in the Rust-like dialect Rattle
//! uses. The core does no I/O: [`Config::parse`] takes a `&str`.
//! [`load_file`] is a separate, optional convenience that reads a file
//! and hands its contents to the same pure parser — delete or ignore
//! it and the core is unchanged.
//!
//! Honest limits: multi-line values are **not** supported and are a
//! clear parse error (no fake support). No TOML/YAML/JSON, no
//! environment-variable lookup from the OS, no file watching.

use std::fmt;

/// Errors returned by parsing and by the typed getters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A line could not be parsed. `line` is 1-based.
    Parse { line: usize, message: String },
    /// `${NAME}` referenced a variable not defined earlier in the
    /// same text (only when [`UndefinedVar::Error`] is selected).
    UndefinedVariable { line: usize, name: String },
    /// [`Config::require`] found these keys missing (all of them,
    /// in the order requested).
    MissingKeys(Vec<String>),
    /// A value was present but not a valid integer.
    InvalidInt { key: String, value: String },
    /// A value parsed as an integer but fell outside `[min, max]`.
    IntOutOfRange {
        key: String,
        value: i64,
        min: i64,
        max: i64,
    },
    /// A value was present but not a recognised boolean.
    InvalidBool { key: String, value: String },
    /// A value was present but not a recognised duration.
    InvalidDuration { key: String, value: String },
    /// [`load_file`] could not read the file.
    Io(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse { line, message } => {
                write!(f, "config parse error at line {line}: {message}")
            }
            Error::UndefinedVariable { line, name } => write!(
                f,
                "config parse error at line {line}: undefined variable ${{{name}}}"
            ),
            Error::MissingKeys(keys) => {
                write!(f, "missing required config keys: {}", keys.join(", "))
            }
            Error::InvalidInt { key, value } => {
                write!(f, "config key {key:?} is not a valid integer: {value:?}")
            }
            Error::IntOutOfRange {
                key,
                value,
                min,
                max,
            } => write!(
                f,
                "config key {key:?} value {value} is out of range [{min}, {max}]"
            ),
            Error::InvalidBool { key, value } => {
                write!(f, "config key {key:?} is not a valid boolean: {value:?}")
            }
            Error::InvalidDuration { key, value } => {
                write!(f, "config key {key:?} is not a valid duration: {value:?}")
            }
            Error::Io(m) => write!(f, "config file read error: {m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// What `${VAR}` expansion does when `VAR` was not defined earlier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndefinedVar {
    /// Fail the parse with [`Error::UndefinedVariable`] (default).
    Error,
    /// Expand to the empty string.
    Empty,
}

/// Parser options. `Config::parse` uses the defaults:
/// expansion on, undefined variables are an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseOptions {
    /// Expand `${VAR}` in unquoted and double-quoted values.
    /// Single-quoted values are always literal.
    pub expand: bool,
    pub undefined: UndefinedVar,
}

impl Default for ParseOptions {
    fn default() -> Self {
        ParseOptions {
            expand: true,
            undefined: UndefinedVar::Error,
        }
    }
}

/// A non-fatal parse warning (currently: duplicate keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// 1-based line where the warning occurred.
    pub line: usize,
    pub key: String,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Secret masking
// ---------------------------------------------------------------------------

/// Mask a secret value for logs: first 2 chars + `****` + last 2 chars.
/// Values of 8 chars or fewer are masked completely (`****`), because
/// showing 4 of a short value would reveal most of it. Char-based, so
/// multi-byte UTF-8 is never split.
pub fn mask_secret(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let head: String = chars[..2].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{head}****{tail}")
}

/// Heuristic: does this key name look like it holds a secret?
/// The key is split on `_`, `-` and `.`; a segment matching (or ending
/// with) TOKEN / PASSWORD / PASSWD / SECRET / KEY / APIKEY / PRIVATE /
/// CREDENTIAL(S) / AUTH marks it secret. Segment matching avoids false
/// positives like `MONKEY` or `KEYBOARD_LAYOUT`.
pub fn is_secret_key(key: &str) -> bool {
    const MARKERS: [&str; 10] = [
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "SECRET",
        "KEY",
        "APIKEY",
        "PRIVATE",
        "CREDENTIAL",
        "CREDENTIALS",
        "AUTH",
    ];
    key.to_ascii_uppercase()
        .split(|c| c == '_' || c == '-' || c == '.')
        .any(|seg| {
            MARKERS
                .iter()
                .any(|m| seg == *m || (m.len() >= 5 && seg.ends_with(m)))
        })
}

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

/// A parsed config: ordered key/value pairs plus parse warnings.
/// Duplicate keys keep their first position; the last value wins.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    entries: Vec<(String, String)>,
    warnings: Vec<Warning>,
}

impl Config {
    /// Parse `.env`-style text with default options.
    pub fn parse(text: &str) -> Result<Config> {
        Self::parse_with_options(text, ParseOptions::default())
    }

    /// Parse `.env`-style text with explicit options.
    ///
    /// Grammar, one entry per line:
    /// - blank lines and lines starting with `#` are ignored;
    /// - optional `export ` prefix;
    /// - `KEY=VALUE`, whitespace around `=` is trimmed;
    /// - keys: `[A-Za-z_][A-Za-z0-9_.-]*`;
    /// - unquoted values: trailing ` #comment` is stripped;
    /// - `'single quoted'`: fully literal, no escapes, no expansion;
    /// - `"double quoted"`: escapes `\n \t \r \\ \" \$` and
    ///   `${VAR}` expansion; an unknown escape keeps both characters;
    /// - after a quoted value only whitespace / a `#` comment may follow;
    /// - `${VAR}` expands from variables defined on earlier lines
    ///   (`\$` is a literal `$` in unquoted and double-quoted values);
    /// - a repeated key overwrites (last wins) and adds a [`Warning`];
    /// - unterminated quotes are an error: multi-line values are
    ///   not supported.
    pub fn parse_with_options(text: &str, options: ParseOptions) -> Result<Config> {
        let mut config = Config {
            entries: Vec::new(),
            warnings: Vec::new(),
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = strip_export(line);
            let eq = match line.find('=') {
                Some(pos) => pos,
                None => {
                    return Err(Error::Parse {
                        line: line_no,
                        message: format!("expected KEY=VALUE, got {line:?}"),
                    })
                }
            };
            let key = line[..eq].trim();
            if !is_valid_key(key) {
                return Err(Error::Parse {
                    line: line_no,
                    message: format!("invalid key {key:?}"),
                });
            }
            let raw_value = line[eq + 1..].trim_start();
            let value = parse_value(raw_value, line_no, &config, options)?;
            config.set(key, value, line_no);
        }
        Ok(config)
    }

    fn set(&mut self, key: &str, value: String, line: usize) {
        if let Some(slot) = self.entries.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
            self.warnings.push(Warning {
                line,
                key: key.to_string(),
                message: format!(
                    "duplicate key {key:?}: last value wins, previous value overwritten"
                ),
            });
        } else {
            self.entries.push((key.to_string(), value));
        }
    }

    /// Raw value for `key`, if present.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Keys in first-definition order.
    pub fn keys(&self) -> Vec<&str> {
        self.entries.iter().map(|(k, _)| k.as_str()).collect()
    }

    /// Non-fatal warnings collected while parsing (duplicate keys).
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    /// Validate that every key in `required` is present. On failure
    /// the error lists **all** missing keys, not just the first.
    pub fn require(&self, required: &[&str]) -> Result<()> {
        let missing: Vec<String> = required
            .iter()
            .filter(|k| !self.contains(k))
            .map(|k| k.to_string())
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(Error::MissingKeys(missing))
        }
    }

    /// `KEY=value` lines with secret values masked — safe for logs.
    pub fn to_redacted_string(&self) -> String {
        self.entries
            .iter()
            .map(|(k, v)| {
                if is_secret_key(k) {
                    format!("{k}={}", mask_secret(v))
                } else {
                    format!("{k}={v}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    // -- Typed getters ---------------------------------------------------
    // Missing key -> the supplied default. Present but invalid -> a
    // typed error (the default never silently hides a bad value).

    pub fn get_string(&self, key: &str, default: &str) -> String {
        self.get(key).unwrap_or(default).to_string()
    }

    /// Integer with an inclusive range check.
    pub fn get_int_in_range(
        &self,
        key: &str,
        default: i64,
        min: i64,
        max: i64,
    ) -> Result<i64> {
        match self.get(key) {
            None => Ok(default),
            Some(raw) => {
                let value: i64 = raw.trim().parse().map_err(|_| Error::InvalidInt {
                    key: key.to_string(),
                    value: raw.to_string(),
                })?;
                if value < min || value > max {
                    return Err(Error::IntOutOfRange {
                        key: key.to_string(),
                        value,
                        min,
                        max,
                    });
                }
                Ok(value)
            }
        }
    }

    /// Integer without a caller range (full `i64` range).
    pub fn get_int(&self, key: &str, default: i64) -> Result<i64> {
        self.get_int_in_range(key, default, i64::MIN, i64::MAX)
    }

    /// Boolean: `true/false`, `1/0`, `yes/no`, `on/off`
    /// (case-insensitive). Anything else is [`Error::InvalidBool`].
    pub fn get_bool(&self, key: &str, default: bool) -> Result<bool> {
        match self.get(key) {
            None => Ok(default),
            Some(raw) => parse_bool_value(raw).ok_or_else(|| Error::InvalidBool {
                key: key.to_string(),
                value: raw.to_string(),
            }),
        }
    }

    /// Comma-separated list; items are trimmed and empty items dropped.
    pub fn get_list(&self, key: &str, default: &[&str]) -> Vec<String> {
        match self.get(key) {
            None => default.iter().map(|s| s.to_string()).collect(),
            Some(raw) => raw
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        }
    }

    /// Duration as milliseconds. Accepted: `500ms`, `30s`, `5m`,
    /// `1h`, `2d`, a bare number (milliseconds), and compounds like
    /// `1m30s`. Decimals are rejected — write `1500ms`, not `1.5s`.
    pub fn get_duration_ms(&self, key: &str, default_ms: u64) -> Result<u64> {
        match self.get(key) {
            None => Ok(default_ms),
            Some(raw) => {
                parse_duration_ms(raw).map_err(|_| Error::InvalidDuration {
                    key: key.to_string(),
                    value: raw.to_string(),
                })
            }
        }
    }
}

/// `Debug` masks secret values, so `{:?}` on a config is log-safe.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = f.debug_map();
        for (k, v) in &self.entries {
            if is_secret_key(k) {
                map.entry(k, &mask_secret(v));
            } else {
                map.entry(k, v);
            }
        }
        map.finish()
    }
}

/// Optional file-I/O convenience, kept separate from the pure core:
/// reads `path` and parses it with default options.
pub fn load_file(path: &str) -> Result<Config> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::Io(format!("{path}: {e}")))?;
    Config::parse(&text)
}

// ---------------------------------------------------------------------------
// Value parsing helpers
// ---------------------------------------------------------------------------

fn strip_export(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix("export") {
        if rest.starts_with(' ') || rest.starts_with('\t') {
            return rest.trim_start();
        }
    }
    line
}

fn is_valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
}

fn parse_value(
    raw: &str,
    line: usize,
    config: &Config,
    options: ParseOptions,
) -> Result<String> {
    if let Some(rest) = raw.strip_prefix('\'') {
        // Single-quoted: literal until the closing quote.
        let end = rest.find('\'').ok_or_else(|| Error::Parse {
            line,
            message: "unterminated single-quoted value \
                      (multi-line values are not supported)"
                .to_string(),
        })?;
        check_trailing(&rest[end + 1..], line)?;
        return Ok(rest[..end].to_string());
    }
    if let Some(rest) = raw.strip_prefix('"') {
        let (value, consumed) = parse_double_quoted(rest, line, config, options)?;
        check_trailing(&rest[consumed..], line)?;
        return expand(&value, line, config, options);
    }
    // Unquoted: strip a trailing " #comment", then trim.
    let mut end = raw.len();
    let bytes = raw.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'#'
            && i > 0
            && (bytes[i - 1] == b' ' || bytes[i - 1] == b'\t')
        {
            end = i;
            break;
        }
    }
    let value = raw[..end].trim();
    expand(value, line, config, options)
}

fn check_trailing(rest: &str, line: usize) -> Result<()> {
    let rest = rest.trim();
    if rest.is_empty() || rest.starts_with('#') {
        Ok(())
    } else {
        Err(Error::Parse {
            line,
            message: format!("unexpected text after quoted value: {rest:?}"),
        })
    }
}

/// Parse the body of a double-quoted value (opening quote already
/// stripped). Returns the value and bytes consumed including the
/// closing quote.
fn parse_double_quoted(
    rest: &str,
    line: usize,
    config: &Config,
    options: ParseOptions,
) -> Result<(String, usize)> {
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Ok((out, i + 1)),
            '\\' => match chars.next() {
                Some((_, 'n')) => out.push('\n'),
                Some((_, 't')) => out.push('\t'),
                Some((_, 'r')) => out.push('\r'),
                Some((_, '\\')) => out.push('\\'),
                Some((_, '"')) => out.push('"'),
                // \$ is a literal dollar: shield it from expansion
                // with a placeholder restored afterwards.
                Some((_, '$')) => out.push('\u{0}'),
                Some((_, other)) => {
                    out.push('\\');
                    out.push(other);
                }
                None => {
                    return Err(Error::Parse {
                        line,
                        message: "unterminated double-quoted value \
                                  (multi-line values are not supported)"
                            .to_string(),
                    })
                }
            },
            _ => out.push(c),
        }
    }
    let _ = (config, options);
    Err(Error::Parse {
        line,
        message: "unterminated double-quoted value \
                  (multi-line values are not supported)"
            .to_string(),
    })
}

/// Expand `${VAR}` from variables defined earlier. `\$` (already
/// turned into a NUL placeholder in double quotes, handled here for
/// unquoted values) becomes a literal `$`.
fn expand(
    value: &str,
    line: usize,
    config: &Config,
    options: ParseOptions,
) -> Result<String> {
    if !options.expand {
        return Ok(value.replace('\u{0}', "$").replace("\\$", "$"));
    }
    let mut out = String::new();
    let mut rest = value;
    loop {
        if let Some(stripped) = rest.strip_prefix("\\$") {
            out.push('$');
            rest = stripped;
            continue;
        }
        if let Some(stripped) = rest.strip_prefix('\u{0}') {
            out.push('$');
            rest = stripped;
            continue;
        }
        if let Some(after) = rest.strip_prefix("${") {
            let close = after.find('}').ok_or_else(|| Error::Parse {
                line,
                message: "unterminated ${...} variable reference".to_string(),
            })?;
            let name = &after[..close];
            if !is_valid_key(name) {
                return Err(Error::Parse {
                    line,
                    message: format!("invalid variable name in ${{{name}}}"),
                });
            }
            match config.get(name) {
                Some(v) => out.push_str(v),
                None => match options.undefined {
                    UndefinedVar::Error => {
                        return Err(Error::UndefinedVariable {
                            line,
                            name: name.to_string(),
                        })
                    }
                    UndefinedVar::Empty => {}
                },
            }
            rest = &after[close + 1..];
            continue;
        }
        match rest.chars().next() {
            Some(c) => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
            None => break,
        }
    }
    Ok(out)
}

/// Parse a boolean word; `None` if unrecognised.
pub fn parse_bool_value(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Parse a duration to milliseconds: `500ms`, `30s`, `5m`, `1h`,
/// `2d`, compounds like `1m30s`, or a bare number (milliseconds).
/// Decimals, negatives and unknown units are rejected.
pub fn parse_duration_ms(raw: &str) -> std::result::Result<u64, ()> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(());
    }
    if let Ok(n) = s.parse::<u64>() {
        return Ok(n);
    }
    let mut total: u64 = 0;
    let mut rest = s;
    while !rest.is_empty() {
        let digits: usize = rest
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .map(|c| c.len_utf8())
            .sum();
        if digits == 0 {
            return Err(());
        }
        let amount: u64 = rest[..digits].parse().map_err(|_| ())?;
        rest = &rest[digits..];
        let (unit_ms, unit_len) = if let Some(r) = rest.strip_prefix("ms") {
            let _ = r;
            (1u64, 2usize)
        } else if rest.starts_with('s') {
            (1_000, 1)
        } else if rest.starts_with('m') {
            (60_000, 1)
        } else if rest.starts_with('h') {
            (3_600_000, 1)
        } else if rest.starts_with('d') {
            (86_400_000, 1)
        } else {
            return Err(());
        };
        rest = &rest[unit_len..];
        total = total
            .checked_add(amount.checked_mul(unit_ms).ok_or(())?)
            .ok_or(())?;
    }
    Ok(total)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_pairs_and_trim() {
        let c = Config::parse("HOST = example.com\nPORT=8080\n").unwrap();
        assert_eq!(c.get("HOST"), Some("example.com"));
        assert_eq!(c.get("PORT"), Some("8080"));
        assert_eq!(c.len(), 2);
        assert_eq!(c.keys(), vec!["HOST", "PORT"]);
    }

    #[test]
    fn comments_and_blank_lines() {
        let c = Config::parse("# heading\n\n  # indented\nA=1 # trailing\nB=two#not-comment\n")
            .unwrap();
        assert_eq!(c.get("A"), Some("1"));
        assert_eq!(c.get("B"), Some("two#not-comment"));
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn export_prefix() {
        let c = Config::parse("export A=1\nexport\tB=2\nEXPORTED=3\n").unwrap();
        assert_eq!(c.get("A"), Some("1"));
        assert_eq!(c.get("B"), Some("2"));
        assert_eq!(c.get("EXPORTED"), Some("3"));
    }

    #[test]
    fn single_quotes_are_literal() {
        let c = Config::parse("A=world\nB='hello ${A} \\n'\n").unwrap();
        assert_eq!(c.get("B"), Some("hello ${A} \\n"));
    }

    #[test]
    fn double_quote_escapes() {
        let c = Config::parse("A=\"line1\\nline2\\ttab\\\\back \\\"q\\\"\"\n").unwrap();
        assert_eq!(c.get("A"), Some("line1\nline2\ttab\\back \"q\""));
    }

    #[test]
    fn quoted_trailing_comment_ok_garbage_rejected() {
        let c = Config::parse("A='x' # fine\nB=\"y\"  \n").unwrap();
        assert_eq!(c.get("A"), Some("x"));
        assert_eq!(c.get("B"), Some("y"));
        assert!(matches!(
            Config::parse("A='x' junk\n"),
            Err(Error::Parse { line: 1, .. })
        ));
    }

    #[test]
    fn empty_value_and_crlf_and_bom() {
        let c = Config::parse("\u{feff}A=\r\nB=2\r\n").unwrap();
        assert_eq!(c.get("A"), Some(""));
        assert_eq!(c.get("B"), Some("2"));
    }

    #[test]
    fn duplicate_last_wins_with_warning() {
        let c = Config::parse("A=1\nB=2\nA=3\n").unwrap();
        assert_eq!(c.get("A"), Some("3"));
        assert_eq!(c.keys(), vec!["A", "B"]); // first position kept
        assert_eq!(c.warnings().len(), 1);
        assert_eq!(c.warnings()[0].line, 3);
        assert_eq!(c.warnings()[0].key, "A");
    }

    #[test]
    fn invalid_line_reports_position() {
        let err = Config::parse("A=1\nJUST_A_KEY\n").unwrap_err();
        assert!(matches!(err, Error::Parse { line: 2, .. }));
        assert!(err.to_string().contains("line 2"));
    }

    #[test]
    fn invalid_keys_rejected() {
        assert!(Config::parse("=value\n").is_err());
        assert!(Config::parse("1BAD=value\n").is_err());
        assert!(Config::parse("BAD KEY=value\n").is_err());
        assert!(Config::parse("good.key-1=value\n").is_ok());
    }

    #[test]
    fn multiline_values_are_clear_error() {
        let err = Config::parse("A=\"never closed\nB=2\n").unwrap_err();
        match err {
            Error::Parse { line, message } => {
                assert_eq!(line, 1);
                assert!(message.contains("multi-line"), "{message}");
            }
            other => panic!("unexpected error: {other:?}"),
        }
        assert!(Config::parse("A='never closed\n").is_err());
    }

    #[test]
    fn expansion_from_earlier_vars() {
        let c = Config::parse("HOST=example.com\nURL=https://${HOST}/api\n").unwrap();
        assert_eq!(c.get("URL"), Some("https://example.com/api"));
    }

    #[test]
    fn expansion_in_double_quotes_not_single() {
        let c = Config::parse("A=x\nB=\"[${A}]\"\nC='[${A}]'\n").unwrap();
        assert_eq!(c.get("B"), Some("[x]"));
        assert_eq!(c.get("C"), Some("[${A}]"));
    }

    #[test]
    fn expansion_uses_value_at_that_point() {
        let c = Config::parse("A=one\nB=${A}\nA=two\nC=${A}\n").unwrap();
        assert_eq!(c.get("B"), Some("one"));
        assert_eq!(c.get("C"), Some("two"));
    }

    #[test]
    fn undefined_var_error_by_default() {
        let err = Config::parse("A=${MISSING}\n").unwrap_err();
        assert_eq!(
            err,
            Error::UndefinedVariable {
                line: 1,
                name: "MISSING".to_string()
            }
        );
        // Forward references are undefined too (earlier vars only).
        assert!(Config::parse("A=${B}\nB=1\n").is_err());
    }

    #[test]
    fn undefined_var_empty_option() {
        let opts = ParseOptions {
            expand: true,
            undefined: UndefinedVar::Empty,
        };
        let c = Config::parse_with_options("A=[${MISSING}]\n", opts).unwrap();
        assert_eq!(c.get("A"), Some("[]"));
    }

    #[test]
    fn expansion_can_be_disabled_and_dollar_escaped() {
        let opts = ParseOptions {
            expand: false,
            undefined: UndefinedVar::Error,
        };
        let c = Config::parse_with_options("A=${B}\n", opts).unwrap();
        assert_eq!(c.get("A"), Some("${B}"));
        let c = Config::parse("A=\\${B}\nC=\"\\${B}\"\n").unwrap();
        assert_eq!(c.get("A"), Some("${B}"));
        assert_eq!(c.get("C"), Some("${B}"));
    }

    #[test]
    fn malformed_expansion_rejected() {
        assert!(Config::parse("A=${BROKEN\n").is_err());
        assert!(Config::parse("A=${}\n").is_err());
        assert!(Config::parse("A=${BAD NAME}\n").is_err());
    }

    #[test]
    fn get_string_default() {
        let c = Config::parse("NAME=app\n").unwrap();
        assert_eq!(c.get_string("NAME", "fallback"), "app");
        assert_eq!(c.get_string("MISSING", "fallback"), "fallback");
    }

    #[test]
    fn get_int_and_range_check() {
        let c = Config::parse("PORT=8080\nNEG=-5\n").unwrap();
        assert_eq!(c.get_int("PORT", 80).unwrap(), 8080);
        assert_eq!(c.get_int("MISSING", 80).unwrap(), 80);
        assert_eq!(c.get_int("NEG", 0).unwrap(), -5);
        assert_eq!(c.get_int_in_range("PORT", 80, 1, 65535).unwrap(), 8080);
        assert_eq!(
            c.get_int_in_range("PORT", 80, 1, 1024).unwrap_err(),
            Error::IntOutOfRange {
                key: "PORT".to_string(),
                value: 8080,
                min: 1,
                max: 1024
            }
        );
    }

    #[test]
    fn get_int_invalid_is_typed_error_not_default() {
        let c = Config::parse("PORT=eighty\n").unwrap();
        assert!(matches!(
            c.get_int("PORT", 80),
            Err(Error::InvalidInt { .. })
        ));
    }

    #[test]
    fn get_bool_all_spellings() {
        for (raw, want) in [
            ("true", true),
            ("TRUE", true),
            ("1", true),
            ("yes", true),
            ("on", true),
            ("false", false),
            ("0", false),
            ("no", false),
            ("Off", false),
        ] {
            let c = Config::parse(&format!("FLAG={raw}\n")).unwrap();
            assert_eq!(c.get_bool("FLAG", !want).unwrap(), want, "{raw}");
        }
        let c = Config::parse("").unwrap();
        assert!(c.get_bool("MISSING", true).unwrap());
    }

    #[test]
    fn get_bool_invalid_is_typed_error() {
        let c = Config::parse("FLAG=maybe\n").unwrap();
        assert!(matches!(
            c.get_bool("FLAG", true),
            Err(Error::InvalidBool { .. })
        ));
    }

    #[test]
    fn get_list_trims_and_drops_empties() {
        let c = Config::parse("TAGS= alpha, beta ,,gamma \nEMPTY=\n").unwrap();
        assert_eq!(c.get_list("TAGS", &[]), vec!["alpha", "beta", "gamma"]);
        assert_eq!(c.get_list("EMPTY", &["x"]), Vec::<String>::new());
        assert_eq!(c.get_list("MISSING", &["a", "b"]), vec!["a", "b"]);
    }

    #[test]
    fn get_duration_ms_units() {
        let c =
            Config::parse("A=500ms\nB=30s\nC=5m\nD=1h\nE=2d\nF=250\nG=1m30s\n").unwrap();
        assert_eq!(c.get_duration_ms("A", 0).unwrap(), 500);
        assert_eq!(c.get_duration_ms("B", 0).unwrap(), 30_000);
        assert_eq!(c.get_duration_ms("C", 0).unwrap(), 300_000);
        assert_eq!(c.get_duration_ms("D", 0).unwrap(), 3_600_000);
        assert_eq!(c.get_duration_ms("E", 0).unwrap(), 172_800_000);
        assert_eq!(c.get_duration_ms("F", 0).unwrap(), 250);
        assert_eq!(c.get_duration_ms("G", 0).unwrap(), 90_000);
        assert_eq!(c.get_duration_ms("MISSING", 42).unwrap(), 42);
    }

    #[test]
    fn get_duration_ms_invalid_rejected() {
        for raw in ["1.5s", "-5s", "5x", "s", ""] {
            let c = Config::parse(&format!("T={raw}\n")).unwrap();
            assert!(
                matches!(c.get_duration_ms("T", 0), Err(Error::InvalidDuration { .. })),
                "{raw:?} should be rejected"
            );
        }
    }

    #[test]
    fn require_reports_all_missing() {
        let c = Config::parse("A=1\n").unwrap();
        assert!(c.require(&["A"]).is_ok());
        assert_eq!(
            c.require(&["A", "B", "C"]).unwrap_err(),
            Error::MissingKeys(vec!["B".to_string(), "C".to_string()])
        );
    }

    #[test]
    fn mask_secret_rules() {
        assert_eq!(mask_secret("placeholder-token-value"), "pl****ue");
        assert_eq!(mask_secret("123456789"), "12****89");
        assert_eq!(mask_secret("12345678"), "****");
        assert_eq!(mask_secret("short"), "****");
        assert_eq!(mask_secret(""), "****");
        // Multi-byte chars are never split.
        assert_eq!(mask_secret("äääääääää"), "ää****ää");
    }

    #[test]
    fn is_secret_key_detection() {
        for k in [
            "API_TOKEN",
            "DB_PASSWORD",
            "APP_SECRET",
            "API_KEY",
            "MYTOKEN",
            "client-secret",
            "PRIVATE_KEY",
        ] {
            assert!(is_secret_key(k), "{k}");
        }
        for k in ["HOST", "PORT", "MONKEY", "KEYBOARD_LAYOUT", "AUTHOR"] {
            assert!(!is_secret_key(k), "{k}");
        }
    }

    #[test]
    fn debug_and_redacted_output_mask_secrets() {
        let c = Config::parse("HOST=example.com\nAPI_TOKEN=placeholder-token-value\n")
            .unwrap();
        let dbg = format!("{c:?}");
        assert!(dbg.contains("example.com"), "{dbg}");
        assert!(dbg.contains("pl****ue"), "{dbg}");
        assert!(!dbg.contains("placeholder-token-value"), "{dbg}");
        let redacted = c.to_redacted_string();
        assert_eq!(
            redacted,
            "HOST=example.com\nAPI_TOKEN=pl****ue"
        );
    }

    #[test]
    fn load_file_missing_is_io_error() {
        assert!(matches!(
            load_file("/nonexistent/rattle-config-test.env"),
            Err(Error::Io(_))
        ));
    }
}
