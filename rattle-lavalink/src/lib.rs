//! rattle-lavalink — Lavalink v4 client *protocol logic* for the Rattle
//! libraries monorepo (built for the Noor music bot).
//!
//! This crate is protocol logic only: node configuration, REST path and
//! header building, `loadtracks` response parsing, player-update payload
//! building, WebSocket message parsing and reconnect backoff. It does
//! **not** open any network connection. A real client additionally needs
//! an HTTP client (`rattle-http`), a WebSocket client (`rattle-websocket`)
//! and, for `secure = true` nodes, a TLS layer (`rattle-tls`).
//!
//! Written in a Rattle Rust-dialect compatible subset of Rust, `std` only,
//! zero external crates, standalone (no dependency on `rattle-json`), so it
//! compiles and tests with plain `rustc --edition 2021 --test src/lib.rs`.
//! It is **not** yet verified with the Rattle compiler.
//!
//! Password safety: the node password is masked in `Debug` output and in
//! [`redact_headers`]; never log raw headers. Examples use the placeholder
//! [`PLACEHOLDER_PASSWORD`] only — load the real password from a secret
//! store / environment at runtime.

use std::fmt;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Input was not valid JSON (message includes byte offset).
    InvalidJson(String),
    /// A required field was missing.
    MissingField(&'static str),
    /// A value failed validation: (field, reason).
    InvalidValue(&'static str, String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidJson(m) => write!(f, "invalid JSON: {}", m),
            Error::MissingField(k) => write!(f, "missing field: {}", k),
            Error::InvalidValue(field, why) => write!(f, "invalid {}: {}", field, why),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

// ---------------------------------------------------------------------------
// Minimal but real JSON value parser (standalone, recursive descent)
// ---------------------------------------------------------------------------

/// A parsed JSON value. Objects keep insertion order.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// Object field lookup.
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            JsonValue::Number(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        self.as_f64().map(|n| n as i64)
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self.as_f64() {
            Some(n) if n >= 0.0 => Some(n as u64),
            _ => None,
        }
    }
    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(a) => Some(a),
            _ => None,
        }
    }
    pub fn is_null(&self) -> bool {
        matches!(self, JsonValue::Null)
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

/// Maximum nesting depth, so hostile input cannot overflow the stack.
const MAX_JSON_DEPTH: usize = 128;

/// Parse a complete JSON document. Trailing non-whitespace is an error.
pub fn parse_json(input: &str) -> Result<JsonValue> {
    let mut p = Parser { bytes: input.as_bytes(), pos: 0 };
    p.skip_ws();
    let value = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(p.err("trailing characters after JSON value"));
    }
    Ok(value)
}

impl<'a> Parser<'a> {
    fn err(&self, msg: &str) -> Error {
        Error::InvalidJson(format!("{} at byte {}", msg, self.pos))
    }
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn expect(&mut self, b: u8) -> Result<()> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(&format!("expected '{}'", b as char)))
        }
    }
    fn parse_value(&mut self, depth: usize) -> Result<JsonValue> {
        if depth > MAX_JSON_DEPTH {
            return Err(self.err("nesting too deep"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(depth),
            Some(b'[') => self.parse_array(depth),
            Some(b'"') => Ok(JsonValue::String(self.parse_string()?)),
            Some(b't') => self.parse_lit("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_lit("false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_lit("null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            _ => Err(self.err("unexpected character")),
        }
    }
    fn parse_lit(&mut self, lit: &str, value: JsonValue) -> Result<JsonValue> {
        if self.bytes.len() - self.pos >= lit.len()
            && &self.bytes[self.pos..self.pos + lit.len()] == lit.as_bytes()
        {
            self.pos += lit.len();
            Ok(value)
        } else {
            Err(self.err("invalid literal"))
        }
    }
    fn parse_object(&mut self, depth: usize) -> Result<JsonValue> {
        self.expect(b'{')?;
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(pairs));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value(depth + 1)?;
            pairs.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(pairs));
                }
                _ => return Err(self.err("expected ',' or '}' in object")),
            }
        }
    }
    fn parse_array(&mut self, depth: usize) -> Result<JsonValue> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(self.err("expected ',' or ']' in array")),
            }
        }
    }
    fn parse_string(&mut self) -> Result<String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let b = self.peek().ok_or_else(|| self.err("unterminated string"))?;
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self.peek().ok_or_else(|| self.err("unterminated escape"))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let cp = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&cp) {
                                // High surrogate: expect a low surrogate pair.
                                if self.peek() == Some(b'\\')
                                    && self.bytes.get(self.pos + 1) == Some(&b'u')
                                {
                                    self.pos += 2;
                                    let lo = self.parse_hex4()?;
                                    if (0xDC00..0xE000).contains(&lo) {
                                        let c = 0x10000
                                            + ((cp - 0xD800) << 10)
                                            + (lo - 0xDC00);
                                        out.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                                    } else {
                                        out.push('\u{FFFD}');
                                    }
                                } else {
                                    out.push('\u{FFFD}');
                                }
                            } else {
                                out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                            }
                        }
                        _ => return Err(self.err("invalid escape")),
                    }
                }
                0x00..=0x1F => return Err(self.err("control character in string")),
                _ => {
                    // Copy one UTF-8 encoded char. Input is &str, so the
                    // bytes are valid UTF-8; decode by leading byte length.
                    let len = utf8_len(b);
                    let end = self.pos + len;
                    if end > self.bytes.len() {
                        return Err(self.err("truncated UTF-8 in string"));
                    }
                    match std::str::from_utf8(&self.bytes[self.pos..end]) {
                        Ok(s) => out.push_str(s),
                        Err(_) => return Err(self.err("invalid UTF-8 in string")),
                    }
                    self.pos = end;
                }
            }
        }
    }
    fn parse_hex4(&mut self) -> Result<u32> {
        if self.pos + 4 > self.bytes.len() {
            return Err(self.err("truncated \\u escape"));
        }
        let mut value: u32 = 0;
        for i in 0..4 {
            let b = self.bytes[self.pos + i];
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u32,
                b'a'..=b'f' => (b - b'a' + 10) as u32,
                b'A'..=b'F' => (b - b'A' + 10) as u32,
                _ => return Err(self.err("invalid hex in \\u escape")),
            };
            value = value * 16 + digit;
        }
        self.pos += 4;
        Ok(value)
    }
    fn parse_number(&mut self) -> Result<JsonValue> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        // Integer part: 0 | [1-9][0-9]*
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.err("invalid number")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("invalid fraction"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("invalid exponent"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("invalid number"))?;
        text.parse::<f64>()
            .map(JsonValue::Number)
            .map_err(|_| self.err("invalid number"))
    }
}

fn utf8_len(leading: u8) -> usize {
    if leading < 0x80 {
        1
    } else if leading >> 5 == 0b110 {
        2
    } else if leading >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

/// Escape a string for inclusion inside a JSON string literal.
/// The returned text does *not* include the surrounding quotes.
pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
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

/// Percent-encode a query/path component (RFC 3986 unreserved set kept).
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Node configuration + headers (password masked everywhere)
// ---------------------------------------------------------------------------

/// Placeholder used in docs/examples. Never ship a real password in code.
pub const PLACEHOLDER_PASSWORD: &str = "YOUR_LAVALINK_PASSWORD";

/// Default `Client-Name` header value.
pub const DEFAULT_CLIENT_NAME: &str = "rattle-lavalink/0.2.0";

/// Lavalink node connection settings (no socket is opened by this crate).
#[derive(Clone, PartialEq, Eq)]
pub struct NodeConfig {
    pub host: String,
    pub port: u16,
    password: String,
    /// `true` => https/wss (needs a TLS layer), `false` => http/ws.
    pub secure: bool,
    /// Discord bot user id, sent as `User-Id` on the WebSocket handshake.
    pub user_id: Option<String>,
    pub client_name: String,
}

impl NodeConfig {
    pub fn new(host: &str, port: u16, password: &str, secure: bool) -> Self {
        NodeConfig {
            host: host.to_string(),
            port,
            password: password.to_string(),
            secure,
            user_id: None,
            client_name: DEFAULT_CLIENT_NAME.to_string(),
        }
    }
    pub fn with_user_id(mut self, user_id: &str) -> Self {
        self.user_id = Some(user_id.to_string());
        self
    }
    pub fn with_client_name(mut self, client_name: &str) -> Self {
        self.client_name = client_name.to_string();
        self
    }
    /// The real password. Callers must not log this.
    pub fn password(&self) -> &str {
        &self.password
    }
    /// True when the password is still the docs placeholder (or empty).
    pub fn is_placeholder_password(&self) -> bool {
        self.password.is_empty() || self.password == PLACEHOLDER_PASSWORD
    }
    pub fn validate(&self) -> Result<()> {
        if self.host.trim().is_empty() {
            return Err(Error::InvalidValue("host", "must not be empty".into()));
        }
        if self.host.contains('/') || self.host.contains(char::is_whitespace) {
            return Err(Error::InvalidValue(
                "host",
                "must be a bare host name, no scheme/path/spaces".into(),
            ));
        }
        if self.port == 0 {
            return Err(Error::InvalidValue("port", "must be 1..=65535".into()));
        }
        if self.password.is_empty() {
            return Err(Error::InvalidValue("password", "must not be empty".into()));
        }
        Ok(())
    }
    /// `http://host:port` or `https://host:port` (no trailing slash).
    pub fn http_base_url(&self) -> String {
        let scheme = if self.secure { "https" } else { "http" };
        format!("{}://{}:{}", scheme, self.host, self.port)
    }
    /// Full REST URL for a path from the `*_path` builders below.
    pub fn rest_url(&self, path: &str) -> String {
        format!("{}{}", self.http_base_url(), path)
    }
    /// `ws://host:port/v4/websocket` or the `wss://` equivalent.
    pub fn ws_url(&self) -> String {
        let scheme = if self.secure { "wss" } else { "ws" };
        format!("{}://{}:{}/v4/websocket", scheme, self.host, self.port)
    }
    /// Headers for REST and the WebSocket handshake:
    /// `Authorization`, `User-Id` (when set), `Client-Name`.
    /// Contains the real password — never log the result; use
    /// [`redact_headers`] for anything printable.
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut headers = vec![("Authorization".to_string(), self.password.clone())];
        if let Some(user_id) = &self.user_id {
            headers.push(("User-Id".to_string(), user_id.clone()));
        }
        headers.push(("Client-Name".to_string(), self.client_name.clone()));
        headers
    }
}

/// Custom Debug: password is always masked.
impl fmt::Debug for NodeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("password", &"***")
            .field("secure", &self.secure)
            .field("user_id", &self.user_id)
            .field("client_name", &self.client_name)
            .finish()
    }
}

/// Copy of `headers` with the `Authorization` value masked, safe to log.
pub fn redact_headers(headers: &[(String, String)]) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(k, v)| {
            if k.eq_ignore_ascii_case("authorization") {
                (k.clone(), "***".to_string())
            } else {
                (k.clone(), v.clone())
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// REST paths (Lavalink v4)
// ---------------------------------------------------------------------------

fn validate_id(field: &'static str, id: &str) -> Result<()> {
    if id.is_empty() {
        return Err(Error::InvalidValue(field, "must not be empty".into()));
    }
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(Error::InvalidValue(
            field,
            "only [A-Za-z0-9_-] allowed".into(),
        ));
    }
    Ok(())
}

/// `GET /v4/loadtracks?identifier=<url-encoded>`
/// Identifier may be a URL or a search prefix like `ytsearch:lofi beats`.
pub fn load_tracks_path(identifier: &str) -> Result<String> {
    if identifier.trim().is_empty() {
        return Err(Error::InvalidValue("identifier", "must not be empty".into()));
    }
    Ok(format!("/v4/loadtracks?identifier={}", url_encode(identifier)))
}

/// `/v4/sessions/{sessionId}/players/{guildId}`
/// GET = player state, PATCH = update player, DELETE = destroy player.
pub fn player_path(session_id: &str, guild_id: &str) -> Result<String> {
    validate_id("sessionId", session_id)?;
    validate_id("guildId", guild_id)?;
    Ok(format!("/v4/sessions/{}/players/{}", session_id, guild_id))
}

/// `GET /v4/info`
pub fn info_path() -> &'static str {
    "/v4/info"
}

/// `GET /v4/stats`
pub fn stats_path() -> &'static str {
    "/v4/stats"
}

/// `/v4/sessions/{sessionId}` — PATCH with [`resuming_payload`] to enable
/// session resuming.
pub fn session_path(session_id: &str) -> Result<String> {
    validate_id("sessionId", session_id)?;
    Ok(format!("/v4/sessions/{}", session_id))
}

/// `GET /v4/decodetrack?encodedTrack=<url-encoded>`
pub fn decode_track_path(encoded_track: &str) -> Result<String> {
    if encoded_track.is_empty() {
        return Err(Error::InvalidValue("encodedTrack", "must not be empty".into()));
    }
    Ok(format!(
        "/v4/decodetrack?encodedTrack={}",
        url_encode(encoded_track)
    ))
}

/// `POST /v4/decodetracks` with a JSON array body of encoded tracks.
pub fn decode_tracks_path() -> &'static str {
    "/v4/decodetracks"
}

/// Body for `POST /v4/decodetracks`: a JSON array of encoded track strings.
pub fn decode_tracks_body(encoded_tracks: &[&str]) -> String {
    let items: Vec<String> = encoded_tracks
        .iter()
        .map(|t| format!("\"{}\"", json_escape(t)))
        .collect();
    format!("[{}]", items.join(","))
}

/// Body for `PATCH /v4/sessions/{sessionId}`: enable resuming for
/// `timeout_secs` seconds after a disconnect.
pub fn resuming_payload(timeout_secs: u64) -> String {
    format!("{{\"resuming\":true,\"timeout\":{}}}", timeout_secs)
}

// ---------------------------------------------------------------------------
// loadtracks response parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadType {
    Track,
    Playlist,
    Search,
    Empty,
    Error,
    Unknown(String),
}

impl LoadType {
    pub fn from_str(s: &str) -> LoadType {
        match s {
            "track" => LoadType::Track,
            "playlist" => LoadType::Playlist,
            "search" => LoadType::Search,
            "empty" => LoadType::Empty,
            "error" => LoadType::Error,
            other => LoadType::Unknown(other.to_string()),
        }
    }
}

/// `info` object of a track.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackInfo {
    pub identifier: String,
    pub is_seekable: bool,
    pub author: String,
    /// Track length in milliseconds.
    pub length: i64,
    pub is_stream: bool,
    /// Current position in milliseconds.
    pub position: i64,
    pub title: String,
    pub uri: Option<String>,
    pub artwork_url: Option<String>,
    pub isrc: Option<String>,
    pub source_name: String,
}

/// One track: base64 `encoded` string plus its `info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub encoded: String,
    pub info: TrackInfo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistInfo {
    pub name: String,
    /// Index of the selected track, `-1` when none.
    pub selected_track: i64,
}

/// Error object (`loadType: "error"`, also track exceptions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    pub message: Option<String>,
    /// `common`, `suspicious` or `fault`.
    pub severity: String,
    pub cause: String,
}

/// Parsed `GET /v4/loadtracks` response. Exactly one of `track`,
/// `playlist`+`tracks`, `tracks` (search) or `error` is populated,
/// depending on `load_type`; `empty` populates none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadTracksResponse {
    pub load_type: LoadType,
    pub track: Option<Track>,
    pub playlist: Option<PlaylistInfo>,
    pub tracks: Vec<Track>,
    pub error: Option<LoadError>,
}

fn opt_string(value: &JsonValue, key: &str) -> Option<String> {
    value.get(key).and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn parse_track_info(value: &JsonValue) -> TrackInfo {
    TrackInfo {
        identifier: opt_string(value, "identifier").unwrap_or_default(),
        is_seekable: value.get("isSeekable").and_then(|v| v.as_bool()).unwrap_or(false),
        author: opt_string(value, "author").unwrap_or_default(),
        length: value.get("length").and_then(|v| v.as_i64()).unwrap_or(0),
        is_stream: value.get("isStream").and_then(|v| v.as_bool()).unwrap_or(false),
        position: value.get("position").and_then(|v| v.as_i64()).unwrap_or(0),
        title: opt_string(value, "title").unwrap_or_default(),
        uri: opt_string(value, "uri"),
        artwork_url: opt_string(value, "artworkUrl"),
        isrc: opt_string(value, "isrc"),
        source_name: opt_string(value, "sourceName").unwrap_or_default(),
    }
}

fn parse_track(value: &JsonValue) -> Result<Track> {
    let encoded = value
        .get("encoded")
        .and_then(|v| v.as_str())
        .ok_or(Error::MissingField("encoded"))?
        .to_string();
    let info = value.get("info").map(parse_track_info).unwrap_or_default();
    Ok(Track { encoded, info })
}

fn parse_load_error(value: &JsonValue) -> LoadError {
    LoadError {
        message: opt_string(value, "message"),
        severity: opt_string(value, "severity").unwrap_or_default(),
        cause: opt_string(value, "cause").unwrap_or_default(),
    }
}

/// Parse a Lavalink v4 `loadtracks` JSON response body.
pub fn parse_load_tracks(json: &str) -> Result<LoadTracksResponse> {
    let root = parse_json(json)?;
    let load_type_raw = root
        .get("loadType")
        .and_then(|v| v.as_str())
        .ok_or(Error::MissingField("loadType"))?;
    let load_type = LoadType::from_str(load_type_raw);
    let data = root.get("data").cloned().unwrap_or(JsonValue::Null);
    let mut response = LoadTracksResponse {
        load_type: load_type.clone(),
        track: None,
        playlist: None,
        tracks: Vec::new(),
        error: None,
    };
    match load_type {
        LoadType::Track => {
            response.track = Some(parse_track(&data)?);
        }
        LoadType::Playlist => {
            let info = data.get("info").cloned().unwrap_or(JsonValue::Null);
            response.playlist = Some(PlaylistInfo {
                name: opt_string(&info, "name").unwrap_or_default(),
                selected_track: info
                    .get("selectedTrack")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(-1),
            });
            if let Some(tracks) = data.get("tracks").and_then(|v| v.as_array()) {
                for t in tracks {
                    response.tracks.push(parse_track(t)?);
                }
            }
        }
        LoadType::Search => {
            if let Some(tracks) = data.as_array() {
                for t in tracks {
                    response.tracks.push(parse_track(t)?);
                }
            }
        }
        LoadType::Error => {
            response.error = Some(parse_load_error(&data));
        }
        LoadType::Empty | LoadType::Unknown(_) => {}
    }
    Ok(response)
}

// ---------------------------------------------------------------------------
// Player update payload builder (PATCH .../players/{guildId})
// ---------------------------------------------------------------------------

/// Discord voice state forwarded to Lavalink. `token` is masked in Debug.
#[derive(Clone, PartialEq, Eq)]
pub struct VoiceState {
    pub token: String,
    pub endpoint: String,
    pub session_id: String,
}

impl VoiceState {
    pub fn new(token: &str, endpoint: &str, session_id: &str) -> Self {
        VoiceState {
            token: token.to_string(),
            endpoint: endpoint.to_string(),
            session_id: session_id.to_string(),
        }
    }
    fn to_json(&self) -> String {
        format!(
            "{{\"token\":\"{}\",\"endpoint\":\"{}\",\"sessionId\":\"{}\"}}",
            json_escape(&self.token),
            json_escape(&self.endpoint),
            json_escape(&self.session_id)
        )
    }
}

impl fmt::Debug for VoiceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoiceState")
            .field("token", &"***")
            .field("endpoint", &self.endpoint)
            .field("session_id", &self.session_id)
            .finish()
    }
}

/// Lavalink volume range.
pub const MIN_VOLUME: i64 = 0;
pub const MAX_VOLUME: i64 = 1000;

/// Clamp a volume into Lavalink's `0..=1000` range.
pub fn clamp_volume(volume: i64) -> i64 {
    volume.clamp(MIN_VOLUME, MAX_VOLUME)
}

/// Builder for the player-update JSON body. Only fields that were set are
/// emitted, so partial updates (e.g. pause only) work as Lavalink expects.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerUpdate {
    /// `Some(Some(encoded))` play, `Some(None)` stop, `None` leave as-is.
    track_encoded: Option<Option<String>>,
    volume: Option<i64>,
    paused: Option<bool>,
    position: Option<i64>,
    end_time: Option<i64>,
    /// Raw JSON object text for `filters` (validated at build time).
    filters_json: Option<String>,
    voice: Option<VoiceState>,
}

impl PlayerUpdate {
    pub fn new() -> Self {
        PlayerUpdate::default()
    }
    /// Play an encoded track.
    pub fn play(mut self, encoded_track: &str) -> Self {
        self.track_encoded = Some(Some(encoded_track.to_string()));
        self
    }
    /// Stop playback (`"track":{"encoded":null}`).
    pub fn stop(mut self) -> Self {
        self.track_encoded = Some(None);
        self
    }
    /// Set volume; validated to `0..=1000` in [`PlayerUpdate::to_json`].
    /// Use [`PlayerUpdate::volume_clamped`] to clamp instead of erroring.
    pub fn volume(mut self, volume: i64) -> Self {
        self.volume = Some(volume);
        self
    }
    pub fn volume_clamped(mut self, volume: i64) -> Self {
        self.volume = Some(clamp_volume(volume));
        self
    }
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = Some(paused);
        self
    }
    /// Seek position in milliseconds (>= 0).
    pub fn position(mut self, position_ms: i64) -> Self {
        self.position = Some(position_ms);
        self
    }
    /// End time in milliseconds; must be after `position` when both set.
    pub fn end_time(mut self, end_time_ms: i64) -> Self {
        self.end_time = Some(end_time_ms);
        self
    }
    /// Placeholder empty filters object (`"filters":{}`), which clears
    /// any previously set filters.
    pub fn clear_filters(mut self) -> Self {
        self.filters_json = Some("{}".to_string());
        self
    }
    /// Raw filters JSON object, e.g. `{"volume":0.5}`. Validated as a
    /// JSON object in [`PlayerUpdate::to_json`].
    pub fn filters_raw(mut self, filters_json: &str) -> Self {
        self.filters_json = Some(filters_json.to_string());
        self
    }
    pub fn voice(mut self, voice: VoiceState) -> Self {
        self.voice = Some(voice);
        self
    }

    /// Serialize to the JSON request body.
    pub fn to_json(&self) -> Result<String> {
        if let Some(volume) = self.volume {
            if !(MIN_VOLUME..=MAX_VOLUME).contains(&volume) {
                return Err(Error::InvalidValue(
                    "volume",
                    format!("must be {}..={}, got {}", MIN_VOLUME, MAX_VOLUME, volume),
                ));
            }
        }
        if let Some(position) = self.position {
            if position < 0 {
                return Err(Error::InvalidValue("position", "must be >= 0".into()));
            }
        }
        if let Some(end_time) = self.end_time {
            if end_time < 0 {
                return Err(Error::InvalidValue("endTime", "must be >= 0".into()));
            }
            if let Some(position) = self.position {
                if end_time <= position {
                    return Err(Error::InvalidValue(
                        "endTime",
                        "must be after position".into(),
                    ));
                }
            }
        }
        if let Some(filters) = &self.filters_json {
            match parse_json(filters)? {
                JsonValue::Object(_) => {}
                _ => {
                    return Err(Error::InvalidValue(
                        "filters",
                        "must be a JSON object".into(),
                    ))
                }
            }
        }
        let mut fields: Vec<String> = Vec::new();
        if let Some(track) = &self.track_encoded {
            match track {
                Some(encoded) => fields.push(format!(
                    "\"track\":{{\"encoded\":\"{}\"}}",
                    json_escape(encoded)
                )),
                None => fields.push("\"track\":{\"encoded\":null}".to_string()),
            }
        }
        if let Some(volume) = self.volume {
            fields.push(format!("\"volume\":{}", volume));
        }
        if let Some(paused) = self.paused {
            fields.push(format!("\"paused\":{}", paused));
        }
        if let Some(position) = self.position {
            fields.push(format!("\"position\":{}", position));
        }
        if let Some(end_time) = self.end_time {
            fields.push(format!("\"endTime\":{}", end_time));
        }
        if let Some(filters) = &self.filters_json {
            fields.push(format!("\"filters\":{}", filters));
        }
        if let Some(voice) = &self.voice {
            fields.push(format!("\"voice\":{}", voice.to_json()));
        }
        Ok(format!("{{{}}}", fields.join(",")))
    }
}

/// Convenience: play payload with volume.
pub fn play_payload(encoded_track: &str, volume: i64) -> Result<String> {
    PlayerUpdate::new().play(encoded_track).volume(volume).to_json()
}

/// Convenience: pause/resume payload.
pub fn pause_payload(paused: bool) -> String {
    // Infallible: no validated fields are set.
    PlayerUpdate::new().paused(paused).to_json().unwrap_or_else(|_| "{}".into())
}

/// Convenience: stop payload.
pub fn stop_payload() -> String {
    PlayerUpdate::new().stop().to_json().unwrap_or_else(|_| "{}".into())
}

// ---------------------------------------------------------------------------
// WebSocket message parsing (op: ready / playerUpdate / event / stats)
// ---------------------------------------------------------------------------

/// Player state inside a `playerUpdate` message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerState {
    /// Server timestamp (ms) when the state was captured.
    pub time: i64,
    /// Playback position in milliseconds.
    pub position: i64,
    pub connected: bool,
    /// Voice connection ping in ms (`-1` when not connected).
    pub ping: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MemoryStats {
    pub free: i64,
    pub used: i64,
    pub allocated: i64,
    pub reservable: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CpuStats {
    pub cores: i64,
    pub system_load: f64,
    pub lavalink_load: f64,
}

/// `stats` message payload.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stats {
    pub players: i64,
    pub playing_players: i64,
    pub uptime: i64,
    pub memory: MemoryStats,
    pub cpu: CpuStats,
}

/// Track/voice events (`op: "event"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackEvent {
    TrackStart { guild_id: String, track: Option<Track> },
    /// `reason`: finished, loadFailed, stopped, replaced or cleanup.
    TrackEnd { guild_id: String, track: Option<Track>, reason: String },
    TrackException { guild_id: String, track: Option<Track>, exception: LoadError },
    TrackStuck { guild_id: String, track: Option<Track>, threshold_ms: i64 },
    WebSocketClosed { guild_id: String, code: i64, reason: String, by_remote: bool },
    Unknown { guild_id: String, event_type: String },
}

/// One parsed Lavalink WebSocket message.
#[derive(Debug, Clone, PartialEq)]
pub enum WsMessage {
    /// Sent on connect; keep `session_id` for REST calls and resuming.
    Ready { resumed: bool, session_id: String },
    PlayerUpdate { guild_id: String, state: PlayerState },
    Event(TrackEvent),
    Stats(Stats),
    Unknown { op: String },
}

fn parse_stats(root: &JsonValue) -> Stats {
    let memory = root.get("memory").cloned().unwrap_or(JsonValue::Null);
    let cpu = root.get("cpu").cloned().unwrap_or(JsonValue::Null);
    Stats {
        players: root.get("players").and_then(|v| v.as_i64()).unwrap_or(0),
        playing_players: root.get("playingPlayers").and_then(|v| v.as_i64()).unwrap_or(0),
        uptime: root.get("uptime").and_then(|v| v.as_i64()).unwrap_or(0),
        memory: MemoryStats {
            free: memory.get("free").and_then(|v| v.as_i64()).unwrap_or(0),
            used: memory.get("used").and_then(|v| v.as_i64()).unwrap_or(0),
            allocated: memory.get("allocated").and_then(|v| v.as_i64()).unwrap_or(0),
            reservable: memory.get("reservable").and_then(|v| v.as_i64()).unwrap_or(0),
        },
        cpu: CpuStats {
            cores: cpu.get("cores").and_then(|v| v.as_i64()).unwrap_or(0),
            system_load: cpu.get("systemLoad").and_then(|v| v.as_f64()).unwrap_or(0.0),
            lavalink_load: cpu.get("lavalinkLoad").and_then(|v| v.as_f64()).unwrap_or(0.0),
        },
    }
}

fn parse_event(root: &JsonValue) -> Result<TrackEvent> {
    let guild_id = opt_string(root, "guildId").unwrap_or_default();
    let event_type = root
        .get("type")
        .and_then(|v| v.as_str())
        .ok_or(Error::MissingField("type"))?;
    let track = root.get("track").and_then(|t| parse_track(t).ok());
    Ok(match event_type {
        "TrackStartEvent" => TrackEvent::TrackStart { guild_id, track },
        "TrackEndEvent" => TrackEvent::TrackEnd {
            guild_id,
            track,
            reason: opt_string(root, "reason").unwrap_or_default(),
        },
        "TrackExceptionEvent" => TrackEvent::TrackException {
            guild_id,
            track,
            exception: root
                .get("exception")
                .map(parse_load_error)
                .unwrap_or(LoadError { message: None, severity: String::new(), cause: String::new() }),
        },
        "TrackStuckEvent" => TrackEvent::TrackStuck {
            guild_id,
            track,
            threshold_ms: root.get("thresholdMs").and_then(|v| v.as_i64()).unwrap_or(0),
        },
        "WebSocketClosedEvent" => TrackEvent::WebSocketClosed {
            guild_id,
            code: root.get("code").and_then(|v| v.as_i64()).unwrap_or(0),
            reason: opt_string(root, "reason").unwrap_or_default(),
            by_remote: root.get("byRemote").and_then(|v| v.as_bool()).unwrap_or(false),
        },
        other => TrackEvent::Unknown { guild_id, event_type: other.to_string() },
    })
}

/// Parse one Lavalink WebSocket text message.
pub fn parse_ws_message(json: &str) -> Result<WsMessage> {
    let root = parse_json(json)?;
    let op = root
        .get("op")
        .and_then(|v| v.as_str())
        .ok_or(Error::MissingField("op"))?;
    Ok(match op {
        "ready" => WsMessage::Ready {
            resumed: root.get("resumed").and_then(|v| v.as_bool()).unwrap_or(false),
            session_id: root
                .get("sessionId")
                .and_then(|v| v.as_str())
                .ok_or(Error::MissingField("sessionId"))?
                .to_string(),
        },
        "playerUpdate" => {
            let state = root.get("state").cloned().unwrap_or(JsonValue::Null);
            WsMessage::PlayerUpdate {
                guild_id: opt_string(&root, "guildId").unwrap_or_default(),
                state: PlayerState {
                    time: state.get("time").and_then(|v| v.as_i64()).unwrap_or(0),
                    position: state.get("position").and_then(|v| v.as_i64()).unwrap_or(0),
                    connected: state.get("connected").and_then(|v| v.as_bool()).unwrap_or(false),
                    ping: state.get("ping").and_then(|v| v.as_i64()).unwrap_or(-1),
                },
            }
        }
        "event" => WsMessage::Event(parse_event(&root)?),
        "stats" => WsMessage::Stats(parse_stats(&root)),
        other => WsMessage::Unknown { op: other.to_string() },
    })
}

// ---------------------------------------------------------------------------
// Reconnect backoff + resume timeout
// ---------------------------------------------------------------------------

/// Exponential reconnect backoff with cap and deterministic jitter.
///
/// Jitter comes from a seeded xorshift64 generator, so the same seed
/// always produces the same delay sequence (testable, no OS randomness).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectBackoff {
    base_ms: u64,
    max_ms: u64,
    attempt: u32,
    state: u64,
}

impl ReconnectBackoff {
    /// `base_ms` first delay, doubling each attempt up to `max_ms`,
    /// plus jitter in `[0, delay/4]`. `seed` must be non-zero for
    /// jitter variety (0 is replaced with a fixed constant).
    pub fn new(base_ms: u64, max_ms: u64, seed: u64) -> Self {
        ReconnectBackoff {
            base_ms: base_ms.max(1),
            max_ms: max_ms.max(base_ms.max(1)),
            attempt: 0,
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    /// Sensible defaults: 1s base, 30s cap.
    pub fn with_seed(seed: u64) -> Self {
        ReconnectBackoff::new(1_000, 30_000, seed)
    }

    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Call after a successful reconnect.
    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Delay before the next reconnect attempt, in milliseconds.
    /// Grows exponentially, never exceeds `max_ms + max_ms/4`.
    pub fn next_delay_ms(&mut self) -> u64 {
        let shift = self.attempt.min(32);
        let exponential = self
            .base_ms
            .checked_shl(shift)
            .unwrap_or(u64::MAX)
            .min(self.max_ms);
        let jitter_span = exponential / 4;
        let jitter = if jitter_span == 0 {
            0
        } else {
            self.next_rand() % (jitter_span + 1)
        };
        self.attempt = self.attempt.saturating_add(1);
        exponential + jitter
    }
}

/// True while a disconnected session can still be resumed: the elapsed
/// time since disconnect is within the configured resume `timeout_secs`
/// (the value sent via [`resuming_payload`]).
pub fn can_resume(disconnected_at_ms: i64, now_ms: i64, timeout_secs: u64) -> bool {
    if now_ms < disconnected_at_ms {
        return false;
    }
    let elapsed_ms = (now_ms - disconnected_at_ms) as u64;
    elapsed_ms <= timeout_secs.saturating_mul(1_000)
}

/// Milliseconds left to resume, `0` once the window has expired.
pub fn resume_remaining_ms(disconnected_at_ms: i64, now_ms: i64, timeout_secs: u64) -> u64 {
    if now_ms < disconnected_at_ms {
        return timeout_secs.saturating_mul(1_000);
    }
    let elapsed_ms = (now_ms - disconnected_at_ms) as u64;
    timeout_secs.saturating_mul(1_000).saturating_sub(elapsed_ms)
}

// ---------------------------------------------------------------------------
// Tests (inline, sample Lavalink v4 payloads, placeholder secrets only)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK_JSON: &str = r#"{
        "encoded": "QAAAtwIAJ0FyaWFuYSBHcmFuZGUgLSB3ZSBjYW4ndCBiZSBmcmllbmRz",
        "info": {
            "identifier": "dQw4w9WgXcQ",
            "isSeekable": true,
            "author": "Example Artist",
            "length": 212000,
            "isStream": false,
            "position": 0,
            "title": "Example Song \"Live\" \\ Session",
            "uri": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "artworkUrl": "https://i.ytimg.com/vi/dQw4w9WgXcQ/default.jpg",
            "isrc": "USRC12345678",
            "sourceName": "youtube"
        },
        "pluginInfo": {},
        "userData": {}
    }"#;

    #[test]
    fn node_urls_insecure_and_secure() {
        let node = NodeConfig::new("localhost", 2333, PLACEHOLDER_PASSWORD, false);
        assert_eq!(node.http_base_url(), "http://localhost:2333");
        assert_eq!(node.ws_url(), "ws://localhost:2333/v4/websocket");
        assert_eq!(node.rest_url(info_path()), "http://localhost:2333/v4/info");
        let secure = NodeConfig::new("lava.example.com", 443, PLACEHOLDER_PASSWORD, true);
        assert_eq!(secure.http_base_url(), "https://lava.example.com:443");
        assert_eq!(secure.ws_url(), "wss://lava.example.com:443/v4/websocket");
    }

    #[test]
    fn node_validation_and_placeholder() {
        assert!(NodeConfig::new("localhost", 2333, PLACEHOLDER_PASSWORD, false).validate().is_ok());
        assert!(NodeConfig::new("", 2333, "x", false).validate().is_err());
        assert!(NodeConfig::new("http://bad host", 2333, "x", false).validate().is_err());
        assert!(NodeConfig::new("localhost", 0, "x", false).validate().is_err());
        assert!(NodeConfig::new("localhost", 2333, "", false).validate().is_err());
        assert!(NodeConfig::new("localhost", 2333, PLACEHOLDER_PASSWORD, false)
            .is_placeholder_password());
        assert!(!NodeConfig::new("localhost", 2333, "some-runtime-secret", false)
            .is_placeholder_password());
    }

    #[test]
    fn password_masked_in_debug_and_redacted_headers() {
        let node = NodeConfig::new("localhost", 2333, "super-secret-value", false)
            .with_user_id("123456789012345678");
        let debug = format!("{:?}", node);
        assert!(!debug.contains("super-secret-value"), "debug leaked: {}", debug);
        assert!(debug.contains("***"));
        let headers = node.headers();
        assert_eq!(headers[0], ("Authorization".into(), "super-secret-value".into()));
        assert_eq!(headers[1], ("User-Id".into(), "123456789012345678".into()));
        assert_eq!(headers[2].0, "Client-Name");
        let redacted = redact_headers(&headers);
        assert_eq!(redacted[0].1, "***");
        assert_eq!(redacted[1].1, "123456789012345678");
    }

    #[test]
    fn headers_without_user_id() {
        let node = NodeConfig::new("localhost", 2333, PLACEHOLDER_PASSWORD, false)
            .with_client_name("Noor/1.0");
        let headers = node.headers();
        assert_eq!(headers.len(), 2);
        assert_eq!(headers[1], ("Client-Name".into(), "Noor/1.0".into()));
    }

    #[test]
    fn load_tracks_path_url_encodes_identifier() {
        assert_eq!(
            load_tracks_path("ytsearch:lofi beats & chill").unwrap(),
            "/v4/loadtracks?identifier=ytsearch%3Alofi%20beats%20%26%20chill"
        );
        assert_eq!(
            load_tracks_path("https://www.youtube.com/watch?v=abc&list=xyz").unwrap(),
            "/v4/loadtracks?identifier=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3Dabc%26list%3Dxyz"
        );
        assert!(load_tracks_path("   ").is_err());
    }

    #[test]
    fn rest_paths() {
        assert_eq!(
            player_path("abc123session", "987654321098765432").unwrap(),
            "/v4/sessions/abc123session/players/987654321098765432"
        );
        assert!(player_path("", "123").is_err());
        assert!(player_path("sess", "guild/with/slash").is_err());
        assert_eq!(info_path(), "/v4/info");
        assert_eq!(stats_path(), "/v4/stats");
        assert_eq!(session_path("abc123session").unwrap(), "/v4/sessions/abc123session");
        assert_eq!(
            decode_track_path("QAAA+abc/def=").unwrap(),
            "/v4/decodetrack?encodedTrack=QAAA%2Babc%2Fdef%3D"
        );
        assert_eq!(decode_tracks_path(), "/v4/decodetracks");
        assert_eq!(decode_tracks_body(&["aaa", "b\"b"]), r#"["aaa","b\"b"]"#);
        assert_eq!(resuming_payload(60), r#"{"resuming":true,"timeout":60}"#);
    }

    #[test]
    fn json_parser_scalars_and_nesting() {
        let v = parse_json(r#"{"a":[1,-2.5e3,true,false,null,"x"],"b":{"c":"d"}}"#).unwrap();
        let a = v.get("a").unwrap().as_array().unwrap();
        assert_eq!(a[0].as_i64(), Some(1));
        assert_eq!(a[1].as_f64(), Some(-2500.0));
        assert_eq!(a[2].as_bool(), Some(true));
        assert_eq!(a[3].as_bool(), Some(false));
        assert!(a[4].is_null());
        assert_eq!(a[5].as_str(), Some("x"));
        assert_eq!(v.get("b").unwrap().get("c").unwrap().as_str(), Some("d"));
    }

    #[test]
    fn json_parser_string_escapes_and_unicode() {
        let v = parse_json(r#""line\nbreak \"quote\" \\ A\ud83d\ude00""#).unwrap();
        assert_eq!(v.as_str(), Some("line\nbreak \"quote\" \\ A\u{1F600}"));
    }

    #[test]
    fn json_parser_rejects_garbage() {
        assert!(parse_json("{").is_err());
        assert!(parse_json(r#"{"a":}"#).is_err());
        assert!(parse_json("[1,]").is_err());
        assert!(parse_json("01").is_err());
        assert!(parse_json("{} extra").is_err());
        assert!(parse_json("\"unterminated").is_err());
        assert!(parse_json(&"[".repeat(200)).is_err()); // depth cap, no stack overflow
    }

    #[test]
    fn parse_load_tracks_single_track() {
        let json = format!(r#"{{"loadType":"track","data":{}}}"#, TRACK_JSON);
        let res = parse_load_tracks(&json).unwrap();
        assert_eq!(res.load_type, LoadType::Track);
        let track = res.track.unwrap();
        assert!(track.encoded.starts_with("QAAAtwIA"));
        assert_eq!(track.info.identifier, "dQw4w9WgXcQ");
        assert_eq!(track.info.title, "Example Song \"Live\" \\ Session");
        assert_eq!(track.info.author, "Example Artist");
        assert_eq!(track.info.length, 212000);
        assert_eq!(track.info.source_name, "youtube");
        assert!(!track.info.is_stream);
        assert_eq!(track.info.position, 0);
        assert_eq!(track.info.isrc.as_deref(), Some("USRC12345678"));
        assert!(track.info.uri.unwrap().contains("youtube.com"));
    }

    #[test]
    fn parse_load_tracks_playlist() {
        let json = format!(
            r#"{{"loadType":"playlist","data":{{"info":{{"name":"Chill Mix","selectedTrack":1}},"tracks":[{0},{0}],"pluginInfo":{{}}}}}}"#,
            TRACK_JSON
        );
        let res = parse_load_tracks(&json).unwrap();
        assert_eq!(res.load_type, LoadType::Playlist);
        let playlist = res.playlist.unwrap();
        assert_eq!(playlist.name, "Chill Mix");
        assert_eq!(playlist.selected_track, 1);
        assert_eq!(res.tracks.len(), 2);
    }

    #[test]
    fn parse_load_tracks_search() {
        let json = format!(r#"{{"loadType":"search","data":[{0},{0},{0}]}}"#, TRACK_JSON);
        let res = parse_load_tracks(&json).unwrap();
        assert_eq!(res.load_type, LoadType::Search);
        assert_eq!(res.tracks.len(), 3);
        assert!(res.track.is_none());
    }

    #[test]
    fn parse_load_tracks_empty_and_error() {
        let empty = parse_load_tracks(r#"{"loadType":"empty","data":{}}"#).unwrap();
        assert_eq!(empty.load_type, LoadType::Empty);
        assert!(empty.tracks.is_empty() && empty.error.is_none());

        let err = parse_load_tracks(
            r#"{"loadType":"error","data":{"message":"Something broke","severity":"fault","cause":"java.lang.RuntimeException: boom"}}"#,
        )
        .unwrap();
        assert_eq!(err.load_type, LoadType::Error);
        let e = err.error.unwrap();
        assert_eq!(e.message.as_deref(), Some("Something broke"));
        assert_eq!(e.severity, "fault");
        assert!(e.cause.contains("RuntimeException"));
    }

    #[test]
    fn parse_load_tracks_missing_load_type_errors() {
        assert_eq!(
            parse_load_tracks(r#"{"data":{}}"#),
            Err(Error::MissingField("loadType"))
        );
        assert!(parse_load_tracks("not json").is_err());
    }

    #[test]
    fn player_update_full_payload() {
        let json = PlayerUpdate::new()
            .play("ENCODED_TRACK")
            .volume(80)
            .paused(false)
            .position(15000)
            .end_time(60000)
            .clear_filters()
            .voice(VoiceState::new("voice-token-placeholder", "endpoint.example:443", "voice-session"))
            .to_json()
            .unwrap();
        assert_eq!(
            json,
            r#"{"track":{"encoded":"ENCODED_TRACK"},"volume":80,"paused":false,"position":15000,"endTime":60000,"filters":{},"voice":{"token":"voice-token-placeholder","endpoint":"endpoint.example:443","sessionId":"voice-session"}}"#
        );
        // And it round-trips through our own parser.
        let parsed = parse_json(&json).unwrap();
        assert_eq!(parsed.get("volume").unwrap().as_i64(), Some(80));
        assert_eq!(
            parsed.get("voice").unwrap().get("sessionId").unwrap().as_str(),
            Some("voice-session")
        );
    }

    #[test]
    fn player_update_partial_and_convenience_payloads() {
        assert_eq!(pause_payload(true), r#"{"paused":true}"#);
        assert_eq!(pause_payload(false), r#"{"paused":false}"#);
        assert_eq!(stop_payload(), r#"{"track":{"encoded":null}}"#);
        assert_eq!(
            play_payload("ENC", 100).unwrap(),
            r#"{"track":{"encoded":"ENC"},"volume":100}"#
        );
        assert_eq!(PlayerUpdate::new().to_json().unwrap(), "{}");
    }

    #[test]
    fn player_update_validation() {
        assert!(PlayerUpdate::new().volume(1001).to_json().is_err());
        assert!(PlayerUpdate::new().volume(-1).to_json().is_err());
        assert!(PlayerUpdate::new().volume(0).to_json().is_ok());
        assert!(PlayerUpdate::new().volume(1000).to_json().is_ok());
        assert_eq!(clamp_volume(5000), 1000);
        assert_eq!(clamp_volume(-5), 0);
        assert_eq!(
            PlayerUpdate::new().volume_clamped(5000).to_json().unwrap(),
            r#"{"volume":1000}"#
        );
        assert!(PlayerUpdate::new().position(-1).to_json().is_err());
        assert!(PlayerUpdate::new().position(5000).end_time(5000).to_json().is_err());
        assert!(PlayerUpdate::new().filters_raw("[1,2]").to_json().is_err());
        assert!(PlayerUpdate::new().filters_raw("{bad").to_json().is_err());
        assert_eq!(
            PlayerUpdate::new().filters_raw(r#"{"volume":0.5}"#).to_json().unwrap(),
            r#"{"filters":{"volume":0.5}}"#
        );
    }

    #[test]
    fn voice_state_debug_masks_token() {
        let voice = VoiceState::new("voice-secret-token", "endpoint.example", "sess");
        let debug = format!("{:?}", voice);
        assert!(!debug.contains("voice-secret-token"));
        assert!(debug.contains("endpoint.example"));
    }

    #[test]
    fn ws_ready_message() {
        let msg = parse_ws_message(r#"{"op":"ready","resumed":true,"sessionId":"abc123session"}"#)
            .unwrap();
        assert_eq!(
            msg,
            WsMessage::Ready { resumed: true, session_id: "abc123session".into() }
        );
        assert!(parse_ws_message(r#"{"op":"ready","resumed":false}"#).is_err());
    }

    #[test]
    fn ws_player_update_message() {
        let msg = parse_ws_message(
            r#"{"op":"playerUpdate","guildId":"987654321098765432","state":{"time":1700000000000,"position":42000,"connected":true,"ping":23}}"#,
        )
        .unwrap();
        match msg {
            WsMessage::PlayerUpdate { guild_id, state } => {
                assert_eq!(guild_id, "987654321098765432");
                assert_eq!(state.position, 42000);
                assert!(state.connected);
                assert_eq!(state.ping, 23);
                assert_eq!(state.time, 1700000000000);
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn ws_track_start_and_end_events() {
        let start = format!(
            r#"{{"op":"event","type":"TrackStartEvent","guildId":"111","track":{}}}"#,
            TRACK_JSON
        );
        match parse_ws_message(&start).unwrap() {
            WsMessage::Event(TrackEvent::TrackStart { guild_id, track }) => {
                assert_eq!(guild_id, "111");
                assert_eq!(track.unwrap().info.identifier, "dQw4w9WgXcQ");
            }
            other => panic!("unexpected: {:?}", other),
        }
        let end = format!(
            r#"{{"op":"event","type":"TrackEndEvent","guildId":"111","track":{},"reason":"finished"}}"#,
            TRACK_JSON
        );
        match parse_ws_message(&end).unwrap() {
            WsMessage::Event(TrackEvent::TrackEnd { reason, .. }) => {
                assert_eq!(reason, "finished")
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn ws_track_exception_and_stuck_events() {
        let exc = format!(
            r#"{{"op":"event","type":"TrackExceptionEvent","guildId":"111","track":{},"exception":{{"message":"403 Forbidden","severity":"common","cause":"com.sedmelluq.discord.lavaplayer.tools.FriendlyException"}}}}"#,
            TRACK_JSON
        );
        match parse_ws_message(&exc).unwrap() {
            WsMessage::Event(TrackEvent::TrackException { exception, .. }) => {
                assert_eq!(exception.severity, "common");
                assert_eq!(exception.message.as_deref(), Some("403 Forbidden"));
            }
            other => panic!("unexpected: {:?}", other),
        }
        let stuck = format!(
            r#"{{"op":"event","type":"TrackStuckEvent","guildId":"111","track":{},"thresholdMs":10000}}"#,
            TRACK_JSON
        );
        match parse_ws_message(&stuck).unwrap() {
            WsMessage::Event(TrackEvent::TrackStuck { threshold_ms, .. }) => {
                assert_eq!(threshold_ms, 10000)
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn ws_stats_message() {
        let msg = parse_ws_message(
            r#"{"op":"stats","players":12,"playingPlayers":5,"uptime":86400000,"memory":{"free":1000,"used":2000,"allocated":3000,"reservable":4000},"cpu":{"cores":4,"systemLoad":0.25,"lavalinkLoad":0.1},"frameStats":{"sent":100,"nulled":2,"deficit":0}}"#,
        )
        .unwrap();
        match msg {
            WsMessage::Stats(stats) => {
                assert_eq!(stats.players, 12);
                assert_eq!(stats.playing_players, 5);
                assert_eq!(stats.uptime, 86400000);
                assert_eq!(stats.memory.used, 2000);
                assert_eq!(stats.memory.reservable, 4000);
                assert_eq!(stats.cpu.cores, 4);
                assert!((stats.cpu.system_load - 0.25).abs() < 1e-9);
                assert!((stats.cpu.lavalink_load - 0.1).abs() < 1e-9);
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn ws_unknown_op_and_event_and_closed() {
        assert_eq!(
            parse_ws_message(r#"{"op":"somethingNew","data":1}"#).unwrap(),
            WsMessage::Unknown { op: "somethingNew".into() }
        );
        match parse_ws_message(
            r#"{"op":"event","type":"WebSocketClosedEvent","guildId":"111","code":4014,"reason":"Disconnected","byRemote":true}"#,
        )
        .unwrap()
        {
            WsMessage::Event(TrackEvent::WebSocketClosed { code, by_remote, .. }) => {
                assert_eq!(code, 4014);
                assert!(by_remote);
            }
            other => panic!("unexpected: {:?}", other),
        }
        assert!(parse_ws_message(r#"{"noOp":true}"#).is_err());
    }

    #[test]
    fn backoff_grows_caps_and_is_deterministic() {
        let mut a = ReconnectBackoff::new(1000, 8000, 42);
        let mut b = ReconnectBackoff::new(1000, 8000, 42);
        let seq_a: Vec<u64> = (0..8).map(|_| a.next_delay_ms()).collect();
        let seq_b: Vec<u64> = (0..8).map(|_| b.next_delay_ms()).collect();
        assert_eq!(seq_a, seq_b, "same seed must give same sequence");
        // Base delays: 1000,2000,4000,8000,8000,... plus jitter <= delay/4.
        assert!((1000..=1250).contains(&seq_a[0]));
        assert!((2000..=2500).contains(&seq_a[1]));
        assert!((4000..=5000).contains(&seq_a[2]));
        for d in &seq_a[3..] {
            assert!((8000..=10000).contains(d), "capped delay {}", d);
        }
        assert_eq!(a.attempt(), 8);
        a.reset();
        assert_eq!(a.attempt(), 0);
        let first_again = a.next_delay_ms();
        assert!((1000..=1250).contains(&first_again));
    }

    #[test]
    fn backoff_different_seeds_differ() {
        let mut a = ReconnectBackoff::with_seed(1);
        let mut b = ReconnectBackoff::with_seed(999_999);
        let seq_a: Vec<u64> = (0..6).map(|_| a.next_delay_ms()).collect();
        let seq_b: Vec<u64> = (0..6).map(|_| b.next_delay_ms()).collect();
        assert_ne!(seq_a, seq_b);
    }

    #[test]
    fn resume_window_logic() {
        // Disconnected at t=10_000ms, 60s resume timeout.
        assert!(can_resume(10_000, 10_000, 60));
        assert!(can_resume(10_000, 69_999, 60));
        assert!(can_resume(10_000, 70_000, 60));
        assert!(!can_resume(10_000, 70_001, 60));
        assert!(!can_resume(10_000, 9_999, 60));
        assert_eq!(resume_remaining_ms(10_000, 40_000, 60), 30_000);
        assert_eq!(resume_remaining_ms(10_000, 999_999, 60), 0);
    }

    #[test]
    fn url_encode_and_json_escape() {
        assert_eq!(url_encode("a b+c/d?e=f&g"), "a%20b%2Bc%2Fd%3Fe%3Df%26g");
        assert_eq!(url_encode("Az09-_.~"), "Az09-_.~");
        assert_eq!(url_encode("हिंदी"), "%E0%A4%B9%E0%A4%BF%E0%A4%82%E0%A4%A6%E0%A5%80");
        assert_eq!(json_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    }
}
