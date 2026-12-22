//! rattle-logging — leveled logger core for Rattle.
//!
//! Plain Rust (std only, zero external crates), written in a
//! Rattle Rust-dialect compatible style. Logic is tested with rustc;
//! it is NOT yet verified with the Rattle compiler.
//!
//! Pure logic only: this crate never does IO. [`Logger::log`]
//! returns `Option<String>` (`None` when filtered out) and the
//! caller decides where the line goes (stdout, file, socket, ...).
//! Timestamps are supplied by the caller as epoch seconds + millis,
//! so the core needs no clock access and stays deterministic.

use std::collections::VecDeque;
use std::fmt;

// ---------------------------------------------------------------- Level

/// Log severity. Ordering: `Trace < Debug < Info < Warn < Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    /// All levels, lowest to highest.
    pub const ALL: [Level; 5] = [
        Level::Trace,
        Level::Debug,
        Level::Info,
        Level::Warn,
        Level::Error,
    ];

    /// Uppercase name, e.g. `"INFO"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Level::Trace => "TRACE",
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }

    /// Parse a level name, case-insensitive. Accepts `"warning"` as
    /// an alias for `Warn`. Returns `None` for anything else.
    pub fn parse(s: &str) -> Option<Level> {
        match s.trim().to_ascii_lowercase().as_str() {
            "trace" => Some(Level::Trace),
            "debug" => Some(Level::Debug),
            "info" => Some(Level::Info),
            "warn" | "warning" => Some(Level::Warn),
            "error" => Some(Level::Error),
            _ => None,
        }
    }

    /// ANSI SGR colour code for this level (without escape framing).
    pub fn ansi_code(&self) -> &'static str {
        match self {
            Level::Trace => "90",   // bright black / grey
            Level::Debug => "36",   // cyan
            Level::Info => "32",    // green
            Level::Warn => "33",    // yellow
            Level::Error => "31;1", // bold red
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ------------------------------------------------------- Civil date-time

/// A broken-down civil date-time (proleptic Gregorian calendar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilDateTime {
    pub year: i64,
    pub month: u32, // 1..=12
    pub day: u32,   // 1..=31
    pub hour: u32,  // 0..=23
    pub minute: u32,
    pub second: u32,
    pub millis: u32, // 0..=999
}

/// Is `year` a Gregorian leap year? (Divisible by 4, except century
/// years not divisible by 400: 2000 leap, 2100 not leap.)
pub fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Days in `month` of `year`; 0 for an out-of-range month.
pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Convert days since 1970-01-01 to (year, month, day).
/// Howard Hinnant's civil-from-days algorithm; exact for negative
/// day counts too (dates before the epoch).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // day of era, [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // day of year (Mar-based)
    let mp = (5 * doy + 2) / 153; // month index, Mar=0 .. Feb=11
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

impl CivilDateTime {
    /// Build from epoch seconds + milliseconds, shifted by a fixed
    /// UTC offset in minutes (e.g. `330` for IST, `-300` for EST).
    /// `millis` is normalised, so values >= 1000 carry into seconds
    /// (and negative epoch seconds still produce correct dates).
    pub fn from_epoch(epoch_secs: i64, millis: u32, offset_minutes: i32) -> CivilDateTime {
        let total_millis = epoch_secs as i128 * 1000 + millis as i128;
        let secs = total_millis.div_euclid(1000) as i64;
        let ms = total_millis.rem_euclid(1000) as u32;
        let local = secs + offset_minutes as i64 * 60;
        let days = local.div_euclid(86_400);
        let tod = local.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        CivilDateTime {
            year,
            month,
            day,
            hour: (tod / 3600) as u32,
            minute: ((tod % 3600) / 60) as u32,
            second: (tod % 60) as u32,
            millis: ms,
        }
    }

    /// `YYYY-MM-DD HH:MM:SS.mmm` (year zero-padded to 4 digits).
    pub fn format(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
            self.year, self.month, self.day, self.hour, self.minute, self.second, self.millis
        )
    }
}

/// Convenience: epoch seconds + millis + fixed offset -> timestamp text.
pub fn format_timestamp(epoch_secs: i64, millis: u32, offset_minutes: i32) -> String {
    CivilDateTime::from_epoch(epoch_secs, millis, offset_minutes).format()
}

// ------------------------------------------------------------ Log record

/// One structured log record. Fields are ordered key=value pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    pub level: Level,
    pub epoch_secs: i64,
    pub millis: u32,
    pub offset_minutes: i32,
    pub target: String,
    pub message: String,
    pub fields: Vec<(String, String)>,
}

impl LogRecord {
    pub fn new(
        level: Level,
        epoch_secs: i64,
        millis: u32,
        target: impl Into<String>,
        message: impl Into<String>,
    ) -> LogRecord {
        LogRecord {
            level,
            epoch_secs,
            millis,
            offset_minutes: 0,
            target: target.into(),
            message: message.into(),
            fields: Vec::new(),
        }
    }

    /// Builder: set the fixed UTC offset (minutes) for the timestamp.
    pub fn with_offset(mut self, offset_minutes: i32) -> LogRecord {
        self.offset_minutes = offset_minutes;
        self
    }

    /// Builder: append one structured key=value field.
    pub fn field(mut self, key: impl Into<String>, value: impl Into<String>) -> LogRecord {
        self.fields.push((key.into(), value.into()));
        self
    }

    pub fn timestamp(&self) -> String {
        format_timestamp(self.epoch_secs, self.millis, self.offset_minutes)
    }

    /// Plain line: `2024-02-29 12:00:00.000 INFO  target: message k=v`.
    /// Level is padded to 5 chars. With `colors`, only the level
    /// token is wrapped in its ANSI colour; everything else is plain.
    pub fn format_plain(&self, colors: bool) -> String {
        let level = format!("{:<5}", self.level.as_str());
        let level = if colors {
            format!("\x1b[{}m{}\x1b[0m", self.level.ansi_code(), level)
        } else {
            level
        };
        let mut out = format!(
            "{} {} {}: {}",
            self.timestamp(),
            level,
            self.target,
            self.message
        );
        for (k, v) in &self.fields {
            out.push(' ');
            out.push_str(k);
            out.push('=');
            out.push_str(&plain_field_value(v));
        }
        out
    }

    /// Structured JSON object on one line, e.g.
    /// `{"ts":"...","level":"INFO","target":"app","msg":"hi","k":"v"}`.
    /// Field keys colliding with reserved keys (`ts`, `level`,
    /// `target`, `msg`) are emitted with a `field.` prefix so no
    /// duplicate JSON keys are produced.
    pub fn format_json(&self) -> String {
        let mut out = String::from("{");
        out.push_str(&format!("\"ts\":\"{}\"", escape_json(&self.timestamp())));
        out.push_str(&format!(",\"level\":\"{}\"", self.level.as_str()));
        out.push_str(&format!(",\"target\":\"{}\"", escape_json(&self.target)));
        out.push_str(&format!(",\"msg\":\"{}\"", escape_json(&self.message)));
        for (k, v) in &self.fields {
            let key = if matches!(k.as_str(), "ts" | "level" | "target" | "msg") {
                format!("field.{}", k)
            } else {
                k.clone()
            };
            out.push_str(&format!(",\"{}\":\"{}\"", escape_json(&key), escape_json(v)));
        }
        out.push('}');
        out
    }
}

/// Escape a string for inclusion inside JSON double quotes.
pub fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Plain-format field value: bare when safe, otherwise double-quoted
/// with `"` / `\` / newline / tab escaped, so one record stays one line.
fn plain_field_value(v: &str) -> String {
    let needs_quote = v.is_empty()
        || v.chars()
            .any(|c| c.is_whitespace() || matches!(c, '=' | '"' | '\\'));
    if !needs_quote {
        return v.to_string();
    }
    let mut out = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---------------------------------------------------------------- Logger

/// Output format chosen by a [`Logger`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Plain,
    Json,
}

/// Pure-logic logger: filtering + formatting, no IO.
///
/// Filtering order: level must be >= `min_level`; a target matching
/// any deny prefix is dropped (deny wins); if the allow list is
/// non-empty the target must match one allow prefix.
#[derive(Debug, Clone)]
pub struct Logger {
    pub min_level: Level,
    pub colors: bool,
    pub format: Format,
    pub allow_prefixes: Vec<String>,
    pub deny_prefixes: Vec<String>,
    /// Fixed UTC offset (minutes) applied when the logger builds a
    /// record itself via [`Logger::log_msg`].
    pub offset_minutes: i32,
}

impl Default for Logger {
    fn default() -> Self {
        Logger::new(Level::Info)
    }
}

impl Logger {
    pub fn new(min_level: Level) -> Logger {
        Logger {
            min_level,
            colors: false,
            format: Format::Plain,
            allow_prefixes: Vec::new(),
            deny_prefixes: Vec::new(),
            offset_minutes: 0,
        }
    }

    pub fn with_colors(mut self, colors: bool) -> Logger {
        self.colors = colors;
        self
    }

    pub fn with_format(mut self, format: Format) -> Logger {
        self.format = format;
        self
    }

    pub fn with_offset(mut self, offset_minutes: i32) -> Logger {
        self.offset_minutes = offset_minutes;
        self
    }

    pub fn allow_target(mut self, prefix: impl Into<String>) -> Logger {
        self.allow_prefixes.push(prefix.into());
        self
    }

    pub fn deny_target(mut self, prefix: impl Into<String>) -> Logger {
        self.deny_prefixes.push(prefix.into());
        self
    }

    /// Would a record at `level` from `target` pass the filters?
    pub fn enabled(&self, level: Level, target: &str) -> bool {
        if level < self.min_level {
            return false;
        }
        if self.deny_prefixes.iter().any(|p| target.starts_with(p.as_str())) {
            return false;
        }
        if !self.allow_prefixes.is_empty()
            && !self.allow_prefixes.iter().any(|p| target.starts_with(p.as_str()))
        {
            return false;
        }
        true
    }

    /// Format `record` if it passes the filters, else `None`.
    /// The caller owns IO. (JSON output never contains ANSI colours.)
    pub fn log(&self, record: &LogRecord) -> Option<String> {
        if !self.enabled(record.level, &record.target) {
            return None;
        }
        Some(match self.format {
            Format::Plain => record.format_plain(self.colors),
            Format::Json => record.format_json(),
        })
    }

    /// Convenience: build a record (with this logger's offset) and log it.
    pub fn log_msg(
        &self,
        level: Level,
        target: &str,
        message: &str,
        epoch_secs: i64,
        millis: u32,
        fields: &[(&str, &str)],
    ) -> Option<String> {
        let mut record =
            LogRecord::new(level, epoch_secs, millis, target, message).with_offset(self.offset_minutes);
        for (k, v) in fields {
            record = record.field(*k, *v);
        }
        self.log(&record)
    }
}

// ------------------------------------------------------------ Ring buffer

/// In-memory sink keeping only the last `capacity` records.
/// Pushing past capacity evicts the oldest record. Capacity 0
/// drops everything (a valid "disabled" sink).
#[derive(Debug, Clone)]
pub struct RingBuffer {
    capacity: usize,
    records: VecDeque<LogRecord>,
}

impl RingBuffer {
    pub fn new(capacity: usize) -> RingBuffer {
        RingBuffer {
            capacity,
            records: VecDeque::new(),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.capacity > 0 && self.records.len() >= self.capacity
    }

    /// Store a record, evicting the oldest when full.
    /// Returns the evicted record, if any.
    pub fn push(&mut self, record: LogRecord) -> Option<LogRecord> {
        if self.capacity == 0 {
            return Some(record);
        }
        let evicted = if self.records.len() >= self.capacity {
            self.records.pop_front()
        } else {
            None
        };
        self.records.push_back(record);
        evicted
    }

    /// Remove and return all buffered records, oldest first.
    pub fn drain(&mut self) -> Vec<LogRecord> {
        self.records.drain(..).collect()
    }

    pub fn clear(&mut self) {
        self.records.clear();
    }

    /// Snapshot of buffered records, oldest first.
    pub fn records(&self) -> Vec<&LogRecord> {
        self.records.iter().collect()
    }

    pub fn count_by_level(&self, level: Level) -> usize {
        self.records.iter().filter(|r| r.level == level).count()
    }

    /// Counts for every level, in [`Level::ALL`] order.
    pub fn counts(&self) -> [(Level, usize); 5] {
        Level::ALL.map(|level| (level, self.count_by_level(level)))
    }
}

// ----------------------------------------------------------------- Tests

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(level: Level, target: &str, msg: &str) -> LogRecord {
        LogRecord::new(level, 0, 0, target, msg)
    }

    #[test]
    fn level_ordering() {
        assert!(Level::Trace < Level::Debug);
        assert!(Level::Debug < Level::Info);
        assert!(Level::Info < Level::Warn);
        assert!(Level::Warn < Level::Error);
        assert_eq!(Level::ALL.len(), 5);
    }

    #[test]
    fn level_parse_case_insensitive_and_alias() {
        assert_eq!(Level::parse("trace"), Some(Level::Trace));
        assert_eq!(Level::parse("DEBUG"), Some(Level::Debug));
        assert_eq!(Level::parse(" Info "), Some(Level::Info));
        assert_eq!(Level::parse("warning"), Some(Level::Warn));
        assert_eq!(Level::parse("error"), Some(Level::Error));
    }

    #[test]
    fn level_parse_rejects_garbage() {
        assert_eq!(Level::parse(""), None);
        assert_eq!(Level::parse("fatal"), None);
        assert_eq!(Level::parse("info2"), None);
    }

    #[test]
    fn level_display_and_str_round_trip() {
        for level in Level::ALL {
            assert_eq!(Level::parse(level.as_str()), Some(level));
            assert_eq!(format!("{}", level), level.as_str());
        }
    }

    #[test]
    fn epoch_zero_is_1970() {
        assert_eq!(format_timestamp(0, 0, 0), "1970-01-01 00:00:00.000");
    }

    #[test]
    fn epoch_negative_one_second() {
        assert_eq!(format_timestamp(-1, 0, 0), "1969-12-31 23:59:59.000");
    }

    #[test]
    fn leap_day_2024() {
        // 2024-02-29 00:00:00 UTC
        assert_eq!(format_timestamp(1_709_164_800, 0, 0), "2024-02-29 00:00:00.000");
        // ...and the next day is Mar 1.
        assert_eq!(format_timestamp(1_709_251_200, 0, 0), "2024-03-01 00:00:00.000");
    }

    #[test]
    fn leap_century_rules() {
        assert!(is_leap_year(2000)); // divisible by 400
        assert!(!is_leap_year(2100)); // century, not by 400
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        // 2000-02-29 exists; 2100 goes Feb 28 -> Mar 1.
        assert_eq!(format_timestamp(951_782_400, 0, 0), "2000-02-29 00:00:00.000");
        assert_eq!(format_timestamp(4_107_542_400, 0, 0), "2100-03-01 00:00:00.000");
    }

    #[test]
    fn year_boundary() {
        assert_eq!(format_timestamp(1_735_689_599, 0, 0), "2024-12-31 23:59:59.000");
        assert_eq!(format_timestamp(1_735_689_600, 0, 0), "2025-01-01 00:00:00.000");
    }

    #[test]
    fn millis_and_carry() {
        assert_eq!(format_timestamp(0, 7, 0), "1970-01-01 00:00:00.007");
        assert_eq!(format_timestamp(0, 1_500, 0), "1970-01-01 00:00:01.500");
    }

    #[test]
    fn fixed_offset_ist_and_negative() {
        // UTC midnight + 5:30 = 05:30 same day.
        assert_eq!(format_timestamp(0, 0, 330), "1970-01-01 05:30:00.000");
        // UTC midnight - 5:00 = previous day 19:00.
        assert_eq!(format_timestamp(0, 0, -300), "1969-12-31 19:00:00.000");
        // Offset crossing a year boundary.
        assert_eq!(format_timestamp(1_735_689_600, 0, -60), "2024-12-31 23:00:00.000");
    }

    #[test]
    fn civil_fields() {
        let c = CivilDateTime::from_epoch(1_709_164_800 + 3_661, 42, 0);
        assert_eq!((c.year, c.month, c.day), (2024, 2, 29));
        assert_eq!((c.hour, c.minute, c.second, c.millis), (1, 1, 1, 42));
    }

    #[test]
    fn plain_format_basic() {
        let r = rec(Level::Info, "app::main", "started");
        assert_eq!(r.format_plain(false), "1970-01-01 00:00:00.000 INFO  app::main: started");
    }

    #[test]
    fn plain_format_fields_and_quoting() {
        let r = rec(Level::Warn, "net", "slow")
            .field("ms", "120")
            .field("path", "/a b")
            .field("empty", "");
        assert_eq!(
            r.format_plain(false),
            "1970-01-01 00:00:00.000 WARN  net: slow ms=120 path=\"/a b\" empty=\"\""
        );
    }

    #[test]
    fn plain_format_escapes_newline_in_field() {
        let r = rec(Level::Error, "x", "boom").field("err", "a\nb\"c");
        let line = r.format_plain(false);
        assert!(!line.contains('\n'));
        assert!(line.contains("err=\"a\\nb\\\"c\""));
    }

    #[test]
    fn plain_colors_only_level_token() {
        let r = rec(Level::Error, "x", "boom");
        let line = r.format_plain(true);
        assert!(line.contains("\x1b[31;1mERROR\x1b[0m"));
        assert!(!r.format_plain(false).contains('\x1b'));
        let info = rec(Level::Info, "x", "ok").format_plain(true);
        assert!(info.contains("\x1b[32mINFO \x1b[0m"));
    }

    #[test]
    fn json_format_basic() {
        let r = rec(Level::Info, "app", "hi").field("user", "pawan");
        assert_eq!(
            r.format_json(),
            "{\"ts\":\"1970-01-01 00:00:00.000\",\"level\":\"INFO\",\"target\":\"app\",\"msg\":\"hi\",\"user\":\"pawan\"}"
        );
    }

    #[test]
    fn json_escaping() {
        assert_eq!(escape_json("a\"b\\c\nd\te"), "a\\\"b\\\\c\\nd\\te");
        assert_eq!(escape_json("\u{01}"), "\\u0001");
        let r = rec(Level::Debug, "a\"b", "line1\nline2");
        let j = r.format_json();
        assert!(j.contains("\"target\":\"a\\\"b\""));
        assert!(j.contains("\"msg\":\"line1\\nline2\""));
        assert!(!j.contains('\n'));
    }

    #[test]
    fn json_reserved_field_keys_prefixed() {
        let r = rec(Level::Info, "app", "hi").field("level", "custom").field("msg", "x");
        let j = r.format_json();
        assert!(j.contains("\"field.level\":\"custom\""));
        assert!(j.contains("\"field.msg\":\"x\""));
    }

    #[test]
    fn logger_min_level_filter() {
        let log = Logger::new(Level::Warn);
        assert_eq!(log.log(&rec(Level::Info, "app", "hi")), None);
        assert_eq!(log.log(&rec(Level::Debug, "app", "hi")), None);
        assert!(log.log(&rec(Level::Warn, "app", "hi")).is_some());
        assert!(log.log(&rec(Level::Error, "app", "hi")).is_some());
        assert!(!log.enabled(Level::Trace, "app"));
    }

    #[test]
    fn logger_default_is_info_plain_no_colors() {
        let log = Logger::default();
        assert_eq!(log.min_level, Level::Info);
        let line = log.log(&rec(Level::Info, "app", "hi")).unwrap();
        assert!(!line.contains('\x1b'));
        assert_eq!(log.log(&rec(Level::Debug, "app", "hi")), None);
    }

    #[test]
    fn logger_target_allow_prefix() {
        let log = Logger::new(Level::Trace).allow_target("app::");
        assert!(log.log(&rec(Level::Info, "app::main", "hi")).is_some());
        assert_eq!(log.log(&rec(Level::Info, "lib::net", "hi")), None);
    }

    #[test]
    fn logger_target_deny_wins_over_allow() {
        let log = Logger::new(Level::Trace)
            .allow_target("app::")
            .deny_target("app::secret");
        assert!(log.log(&rec(Level::Info, "app::main", "hi")).is_some());
        assert_eq!(log.log(&rec(Level::Info, "app::secret::keys", "hi")), None);
    }

    #[test]
    fn logger_json_format_no_colors() {
        let log = Logger::new(Level::Trace)
            .with_format(Format::Json)
            .with_colors(true); // colours must not leak into JSON
        let line = log.log(&rec(Level::Info, "app", "hi")).unwrap();
        assert!(line.starts_with('{'));
        assert!(!line.contains('\x1b'));
    }

    #[test]
    fn logger_log_msg_with_offset_and_fields() {
        let log = Logger::new(Level::Info).with_offset(330);
        let line = log
            .log_msg(Level::Info, "app", "boot", 0, 5, &[("v", "0.2.0")])
            .unwrap();
        assert_eq!(line, "1970-01-01 05:30:00.005 INFO  app: boot v=0.2.0");
        assert_eq!(log.log_msg(Level::Debug, "app", "x", 0, 0, &[]), None);
    }

    #[test]
    fn ring_buffer_evicts_oldest() {
        let mut buf = RingBuffer::new(3);
        for i in 0..5 {
            buf.push(rec(Level::Info, "app", &format!("m{}", i)));
        }
        assert_eq!(buf.len(), 3);
        assert!(buf.is_full());
        let msgs: Vec<&str> = buf.records().iter().map(|r| r.message.as_str()).collect();
        assert_eq!(msgs, vec!["m2", "m3", "m4"]);
    }

    #[test]
    fn ring_buffer_push_returns_evicted() {
        let mut buf = RingBuffer::new(1);
        assert_eq!(buf.push(rec(Level::Info, "a", "first")), None);
        let evicted = buf.push(rec(Level::Info, "a", "second")).unwrap();
        assert_eq!(evicted.message, "first");
    }

    #[test]
    fn ring_buffer_zero_capacity_drops() {
        let mut buf = RingBuffer::new(0);
        let dropped = buf.push(rec(Level::Error, "a", "gone")).unwrap();
        assert_eq!(dropped.message, "gone");
        assert!(buf.is_empty());
        assert!(!buf.is_full());
    }

    #[test]
    fn ring_buffer_drain_oldest_first_and_empties() {
        let mut buf = RingBuffer::new(10);
        buf.push(rec(Level::Info, "a", "one"));
        buf.push(rec(Level::Warn, "a", "two"));
        let drained = buf.drain();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].message, "one");
        assert_eq!(drained[1].message, "two");
        assert!(buf.is_empty());
        assert_eq!(buf.drain().len(), 0);
    }

    #[test]
    fn ring_buffer_count_by_level() {
        let mut buf = RingBuffer::new(10);
        buf.push(rec(Level::Info, "a", "1"));
        buf.push(rec(Level::Info, "a", "2"));
        buf.push(rec(Level::Error, "a", "3"));
        assert_eq!(buf.count_by_level(Level::Info), 2);
        assert_eq!(buf.count_by_level(Level::Error), 1);
        assert_eq!(buf.count_by_level(Level::Trace), 0);
        assert_eq!(
            buf.counts(),
            [
                (Level::Trace, 0),
                (Level::Debug, 0),
                (Level::Info, 2),
                (Level::Warn, 0),
                (Level::Error, 1),
            ]
        );
        buf.clear();
        assert!(buf.is_empty());
    }
}
