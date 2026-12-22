//! rattle-discord — Discord protocol logic for the Rattle libraries monorepo.
//!
//! This crate is *protocol logic only*: gateway payload builders/parsers,
//! REST request text building, rate-limit tracking, snowflake helpers and
//! message/embed JSON builders. It does **not** connect to Discord by
//! itself. A real connection additionally needs an HTTP client
//! (`rattle-http`), a WebSocket client (`rattle-websocket`) and a TLS layer,
//! none of which exist in the Rattle standard library yet.
//!
//! Written in a Rattle Rust-dialect compatible subset of Rust, `std` only,
//! zero external crates, so it compiles and tests with plain
//! `rustc --edition 2021 --test src/lib.rs`. It is **not** yet verified
//! with the Rattle compiler.
//!
//! Never hardcode or log a bot token. Examples use the placeholder
//! `"YOUR_BOT_TOKEN"` only.

use std::fmt;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Input was not a JSON object / envelope shape we can parse.
    InvalidJson(String),
    /// A required field was missing.
    MissingField(&'static str),
    /// A Discord size limit was exceeded: (field, limit, actual).
    LimitExceeded(&'static str, usize, usize),
    /// Empty message (no content and no embeds).
    EmptyMessage,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidJson(m) => write!(f, "invalid JSON: {}", m),
            Error::MissingField(k) => write!(f, "missing field: {}", k),
            Error::LimitExceeded(field, limit, actual) => {
                write!(f, "{} exceeds limit {} (got {})", field, limit, actual)
            }
            Error::EmptyMessage => write!(f, "message has no content and no embeds"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

// ---------------------------------------------------------------------------
// Minimal JSON: escaper + string-aware field extraction (standalone)
// ---------------------------------------------------------------------------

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
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    i
}

/// Scan a JSON string starting at `bytes[start] == '"'`.
/// Returns (unescaped value, index just past the closing quote).
fn scan_string(bytes: &[u8], start: usize) -> Result<(String, usize)> {
    if start >= bytes.len() || bytes[start] != b'"' {
        return Err(Error::InvalidJson("expected string".to_string()));
    }
    let mut i = start + 1;
    let mut out = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Ok((out, i + 1)),
            b'\\' => {
                if i + 1 >= bytes.len() {
                    break;
                }
                match bytes[i + 1] {
                    b'"' => { out.push('"'); i += 2; }
                    b'\\' => { out.push('\\'); i += 2; }
                    b'/' => { out.push('/'); i += 2; }
                    b'n' => { out.push('\n'); i += 2; }
                    b'r' => { out.push('\r'); i += 2; }
                    b't' => { out.push('\t'); i += 2; }
                    b'b' => { out.push('\u{08}'); i += 2; }
                    b'f' => { out.push('\u{0c}'); i += 2; }
                    b'u' => {
                        if i + 5 >= bytes.len() {
                            return Err(Error::InvalidJson("bad \\u escape".to_string()));
                        }
                        let hex = std::str::from_utf8(&bytes[i + 2..i + 6])
                            .map_err(|_| Error::InvalidJson("bad \\u escape".to_string()))?;
                        let mut code = u32::from_str_radix(hex, 16)
                            .map_err(|_| Error::InvalidJson("bad \\u escape".to_string()))?;
                        i += 6;
                        // Surrogate pair.
                        if (0xD800..0xDC00).contains(&code)
                            && i + 5 < bytes.len()
                            && bytes[i] == b'\\'
                            && bytes[i + 1] == b'u'
                        {
                            if let Ok(hex2) = std::str::from_utf8(&bytes[i + 2..i + 6]) {
                                if let Ok(low) = u32::from_str_radix(hex2, 16) {
                                    if (0xDC00..0xE000).contains(&low) {
                                        code = 0x10000
                                            + ((code - 0xD800) << 10)
                                            + (low - 0xDC00);
                                        i += 6;
                                    }
                                }
                            }
                        }
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    }
                    _ => return Err(Error::InvalidJson("bad escape".to_string())),
                }
            }
            _ => {
                // Copy one UTF-8 char.
                let s = std::str::from_utf8(&bytes[i..])
                    .map_err(|_| Error::InvalidJson("invalid utf-8".to_string()))?;
                let ch = s.chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    Err(Error::InvalidJson("unterminated string".to_string()))
}

/// Scan any JSON value starting at `start` (after whitespace).
/// Returns index just past the value. Brace/bracket matching is
/// string-aware, so braces inside strings do not affect depth.
fn scan_value(bytes: &[u8], start: usize) -> Result<usize> {
    let i = skip_ws(bytes, start);
    if i >= bytes.len() {
        return Err(Error::InvalidJson("unexpected end".to_string()));
    }
    match bytes[i] {
        b'"' => Ok(scan_string(bytes, i)?.1),
        b'{' | b'[' => {
            let open = bytes[i];
            let close = if open == b'{' { b'}' } else { b']' };
            let mut depth: i64 = 0;
            let mut j = i;
            while j < bytes.len() {
                match bytes[j] {
                    b'"' => {
                        j = scan_string(bytes, j)?.1;
                        continue;
                    }
                    b if b == open => depth += 1,
                    b if b == close => {
                        depth -= 1;
                        if depth == 0 {
                            return Ok(j + 1);
                        }
                    }
                    // Mismatched nested container types are tolerated here:
                    // Discord payloads are well-formed; depth for the outer
                    // type plus string awareness is what raw slicing needs.
                    // To stay correct for mixed nesting we also track the
                    // other container via a generic stack below.
                    _ => {}
                }
                j += 1;
            }
            Err(Error::InvalidJson("unbalanced brackets".to_string()))
        }
        _ => {
            // number / true / false / null: read until a delimiter.
            let mut j = i;
            while j < bytes.len()
                && !matches!(bytes[j], b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r')
            {
                j += 1;
            }
            if j == i {
                return Err(Error::InvalidJson("empty value".to_string()));
            }
            Ok(j)
        }
    }
}

/// Strict value scanner using an explicit container stack (handles mixed
/// `{[{}]}` nesting correctly). Used for raw `d` extraction.
fn scan_value_strict(bytes: &[u8], start: usize) -> Result<usize> {
    let i = skip_ws(bytes, start);
    if i >= bytes.len() {
        return Err(Error::InvalidJson("unexpected end".to_string()));
    }
    if bytes[i] != b'{' && bytes[i] != b'[' {
        return scan_value(bytes, i);
    }
    let mut stack: Vec<u8> = Vec::new();
    let mut j = i;
    while j < bytes.len() {
        match bytes[j] {
            b'"' => {
                j = scan_string(bytes, j)?.1;
                continue;
            }
            b'{' => stack.push(b'}'),
            b'[' => stack.push(b']'),
            b'}' | b']' => {
                match stack.pop() {
                    Some(expected) if expected == bytes[j] => {
                        if stack.is_empty() {
                            return Ok(j + 1);
                        }
                    }
                    _ => return Err(Error::InvalidJson("mismatched brackets".to_string())),
                }
            }
            _ => {}
        }
        j += 1;
    }
    Err(Error::InvalidJson("unbalanced brackets".to_string()))
}

/// Parse the top-level object into (key, raw-value-slice) pairs.
fn top_level_fields(json: &str) -> Result<Vec<(String, String)>> {
    let bytes = json.as_bytes();
    let mut i = skip_ws(bytes, 0);
    if i >= bytes.len() || bytes[i] != b'{' {
        return Err(Error::InvalidJson("expected object".to_string()));
    }
    i += 1;
    let mut fields = Vec::new();
    loop {
        i = skip_ws(bytes, i);
        if i < bytes.len() && bytes[i] == b'}' {
            return Ok(fields);
        }
        let (key, next) = scan_string(bytes, i)?;
        i = skip_ws(bytes, next);
        if i >= bytes.len() || bytes[i] != b':' {
            return Err(Error::InvalidJson("expected ':'".to_string()));
        }
        i = skip_ws(bytes, i + 1);
        let value_start = i;
        let value_end = scan_value_strict(bytes, i)?;
        fields.push((key, json[value_start..value_end].to_string()));
        i = skip_ws(bytes, value_end);
        if i < bytes.len() && bytes[i] == b',' {
            i += 1;
            continue;
        }
        if i < bytes.len() && bytes[i] == b'}' {
            return Ok(fields);
        }
        return Err(Error::InvalidJson("expected ',' or '}'".to_string()));
    }
}

/// Raw JSON slice of a top-level field, e.g. `extract_raw_field(json, "d")`.
pub fn extract_raw_field(json: &str, key: &str) -> Option<String> {
    top_level_fields(json)
        .ok()?
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
}

/// Unescaped string value of a top-level field, if it is a JSON string.
pub fn extract_string_field(json: &str, key: &str) -> Option<String> {
    let raw = extract_raw_field(json, key)?;
    let bytes = raw.as_bytes();
    if bytes.first() == Some(&b'"') {
        scan_string(bytes, 0).ok().map(|(s, _)| s)
    } else {
        None
    }
}

/// Unsigned integer value of a top-level field, if numeric.
pub fn extract_u64_field(json: &str, key: &str) -> Option<u64> {
    extract_raw_field(json, key)?.trim().parse::<u64>().ok()
}

/// Floating point value of a top-level field, if numeric.
pub fn extract_f64_field(json: &str, key: &str) -> Option<f64> {
    extract_raw_field(json, key)?.trim().parse::<f64>().ok()
}

// ---------------------------------------------------------------------------
// Gateway opcodes
// ---------------------------------------------------------------------------

pub mod opcode {
    pub const DISPATCH: u64 = 0;
    pub const HEARTBEAT: u64 = 1;
    pub const IDENTIFY: u64 = 2;
    pub const PRESENCE_UPDATE: u64 = 3;
    pub const VOICE_STATE_UPDATE: u64 = 4;
    pub const RESUME: u64 = 6;
    pub const RECONNECT: u64 = 7;
    pub const REQUEST_GUILD_MEMBERS: u64 = 8;
    pub const INVALID_SESSION: u64 = 9;
    pub const HELLO: u64 = 10;
    pub const HEARTBEAT_ACK: u64 = 11;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatewayOpcode {
    Dispatch,
    Heartbeat,
    Identify,
    PresenceUpdate,
    VoiceStateUpdate,
    Resume,
    Reconnect,
    RequestGuildMembers,
    InvalidSession,
    Hello,
    HeartbeatAck,
    Unknown(u64),
}

impl GatewayOpcode {
    pub fn as_u64(self) -> u64 {
        match self {
            GatewayOpcode::Dispatch => opcode::DISPATCH,
            GatewayOpcode::Heartbeat => opcode::HEARTBEAT,
            GatewayOpcode::Identify => opcode::IDENTIFY,
            GatewayOpcode::PresenceUpdate => opcode::PRESENCE_UPDATE,
            GatewayOpcode::VoiceStateUpdate => opcode::VOICE_STATE_UPDATE,
            GatewayOpcode::Resume => opcode::RESUME,
            GatewayOpcode::Reconnect => opcode::RECONNECT,
            GatewayOpcode::RequestGuildMembers => opcode::REQUEST_GUILD_MEMBERS,
            GatewayOpcode::InvalidSession => opcode::INVALID_SESSION,
            GatewayOpcode::Hello => opcode::HELLO,
            GatewayOpcode::HeartbeatAck => opcode::HEARTBEAT_ACK,
            GatewayOpcode::Unknown(n) => n,
        }
    }

    pub fn from_u64(n: u64) -> GatewayOpcode {
        match n {
            opcode::DISPATCH => GatewayOpcode::Dispatch,
            opcode::HEARTBEAT => GatewayOpcode::Heartbeat,
            opcode::IDENTIFY => GatewayOpcode::Identify,
            opcode::PRESENCE_UPDATE => GatewayOpcode::PresenceUpdate,
            opcode::VOICE_STATE_UPDATE => GatewayOpcode::VoiceStateUpdate,
            opcode::RESUME => GatewayOpcode::Resume,
            opcode::RECONNECT => GatewayOpcode::Reconnect,
            opcode::REQUEST_GUILD_MEMBERS => GatewayOpcode::RequestGuildMembers,
            opcode::INVALID_SESSION => GatewayOpcode::InvalidSession,
            opcode::HELLO => GatewayOpcode::Hello,
            opcode::HEARTBEAT_ACK => GatewayOpcode::HeartbeatAck,
            other => GatewayOpcode::Unknown(other),
        }
    }
}

// ---------------------------------------------------------------------------
// Intents
// ---------------------------------------------------------------------------

/// Gateway intents bitflags.
///
/// Privileged intents — `GUILD_MEMBERS`, `GUILD_PRESENCES` and
/// `MESSAGE_CONTENT` — must also be enabled for the application in the
/// Discord Developer Portal, otherwise Identify is rejected / the data
/// is withheld. Request only the intents the bot actually needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Intents(pub u64);

impl Intents {
    pub const GUILDS: Intents = Intents(1 << 0);
    pub const GUILD_MEMBERS: Intents = Intents(1 << 1); // privileged
    pub const GUILD_MODERATION: Intents = Intents(1 << 2);
    pub const GUILD_EXPRESSIONS: Intents = Intents(1 << 3);
    pub const GUILD_INTEGRATIONS: Intents = Intents(1 << 4);
    pub const GUILD_WEBHOOKS: Intents = Intents(1 << 5);
    pub const GUILD_INVITES: Intents = Intents(1 << 6);
    pub const GUILD_VOICE_STATES: Intents = Intents(1 << 7);
    pub const GUILD_PRESENCES: Intents = Intents(1 << 8); // privileged
    pub const GUILD_MESSAGES: Intents = Intents(1 << 9);
    pub const GUILD_MESSAGE_REACTIONS: Intents = Intents(1 << 10);
    pub const GUILD_MESSAGE_TYPING: Intents = Intents(1 << 11);
    pub const DIRECT_MESSAGES: Intents = Intents(1 << 12);
    pub const DIRECT_MESSAGE_REACTIONS: Intents = Intents(1 << 13);
    pub const DIRECT_MESSAGE_TYPING: Intents = Intents(1 << 14);
    pub const MESSAGE_CONTENT: Intents = Intents(1 << 15); // privileged
    pub const GUILD_SCHEDULED_EVENTS: Intents = Intents(1 << 16);
    pub const AUTO_MODERATION_CONFIGURATION: Intents = Intents(1 << 20);
    pub const AUTO_MODERATION_EXECUTION: Intents = Intents(1 << 21);

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn combine(self, other: Intents) -> Intents {
        Intents(self.0 | other.0)
    }

    pub const fn contains(self, other: Intents) -> bool {
        self.0 & other.0 == other.0
    }

    /// True if any privileged intent is set (Developer Portal opt-in needed).
    pub const fn has_privileged(self) -> bool {
        self.contains(Intents::GUILD_MEMBERS)
            || self.contains(Intents::GUILD_PRESENCES)
            || self.contains(Intents::MESSAGE_CONTENT)
    }
}

/// Combine a slice of intents into one bitflag value.
pub fn combine_intents(list: &[Intents]) -> Intents {
    let mut acc = Intents(0);
    for item in list {
        acc = acc.combine(*item);
    }
    acc
}

// ---------------------------------------------------------------------------
// Gateway payload builders (JSON string output)
// ---------------------------------------------------------------------------

/// Identify payload (op 2). `token` is inserted as given — pass the real
/// token only at runtime from a secret store; never hardcode or log it.
pub fn identify(token: &str, intents: Intents) -> String {
    format!(
        "{{\"op\":2,\"d\":{{\"token\":\"{}\",\"intents\":{},\"properties\":{{\"os\":\"rattle\",\"browser\":\"rattle-discord\",\"device\":\"rattle-discord\"}}}}}}",
        json_escape(token),
        intents.bits()
    )
}

/// Heartbeat payload (op 1). `seq` is the last sequence number received,
/// or `None` before the first dispatch (sent as JSON `null`).
pub fn heartbeat(seq: Option<u64>) -> String {
    match seq {
        Some(s) => format!("{{\"op\":1,\"d\":{}}}", s),
        None => "{\"op\":1,\"d\":null}".to_string(),
    }
}

/// Resume payload (op 6).
pub fn resume(token: &str, session_id: &str, seq: u64) -> String {
    format!(
        "{{\"op\":6,\"d\":{{\"token\":\"{}\",\"session_id\":\"{}\",\"seq\":{}}}}}",
        json_escape(token),
        json_escape(session_id),
        seq
    )
}

/// Presence update payload (op 3). `status` is one of
/// "online" / "dnd" / "idle" / "invisible" / "offline".
/// `activity_name`, when present, becomes a "Playing" (type 0) activity.
pub fn presence_update(status: &str, activity_name: Option<&str>) -> String {
    let activities = match activity_name {
        Some(name) => format!(
            "[{{\"name\":\"{}\",\"type\":0}}]",
            json_escape(name)
        ),
        None => "[]".to_string(),
    };
    format!(
        "{{\"op\":3,\"d\":{{\"since\":null,\"activities\":{},\"status\":\"{}\",\"afk\":false}}}}",
        activities,
        json_escape(status)
    )
}

// ---------------------------------------------------------------------------
// Gateway envelope parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub op: u64,
    /// Event name for Dispatch (op 0), e.g. "READY"; otherwise `None`.
    pub t: Option<String>,
    /// Sequence number for Dispatch; otherwise `None`.
    pub s: Option<u64>,
    /// Raw JSON slice of the `d` field ("null" when absent/null).
    pub d_raw: String,
}

impl Envelope {
    pub fn opcode(&self) -> GatewayOpcode {
        GatewayOpcode::from_u64(self.op)
    }
}

/// Parse a gateway envelope `{"op":..,"t":..,"s":..,"d":..}`.
/// The `d` value is returned as a raw JSON slice extracted with
/// brace matching that is aware of strings and escapes.
pub fn parse_envelope(json: &str) -> Result<Envelope> {
    let fields = top_level_fields(json)?;
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    let op_raw = get("op").ok_or(Error::MissingField("op"))?;
    let op: u64 = op_raw
        .trim()
        .parse()
        .map_err(|_| Error::InvalidJson("op is not a number".to_string()))?;
    let t = get("t").and_then(|raw| {
        let b = raw.as_bytes();
        if b.first() == Some(&b'"') {
            scan_string(b, 0).ok().map(|(s, _)| s)
        } else {
            None
        }
    });
    let s = get("s").and_then(|raw| raw.trim().parse::<u64>().ok());
    let d_raw = get("d").unwrap_or_else(|| "null".to_string());
    Ok(Envelope { op, t, s, d_raw })
}

/// `heartbeat_interval` (ms) from a Hello (op 10) envelope.
pub fn hello_heartbeat_interval(envelope: &Envelope) -> Result<u64> {
    extract_u64_field(&envelope.d_raw, "heartbeat_interval")
        .ok_or(Error::MissingField("heartbeat_interval"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyInfo {
    pub session_id: String,
    pub resume_gateway_url: String,
}

/// `session_id` + `resume_gateway_url` from a READY dispatch envelope.
/// Store both (never the token) to be able to Resume later.
pub fn ready_info(envelope: &Envelope) -> Result<ReadyInfo> {
    let session_id = extract_string_field(&envelope.d_raw, "session_id")
        .ok_or(Error::MissingField("session_id"))?;
    let resume_gateway_url = extract_string_field(&envelope.d_raw, "resume_gateway_url")
        .ok_or(Error::MissingField("resume_gateway_url"))?;
    Ok(ReadyInfo {
        session_id,
        resume_gateway_url,
    })
}

// ---------------------------------------------------------------------------
// REST request builder (HTTP/1.1 request text; transport is rattle-http+TLS)
// ---------------------------------------------------------------------------

pub const API_BASE_PATH: &str = "/api/v10";
pub const USER_AGENT: &str = "DiscordBot (https://github.com/Its2Pawan, 0.1.0)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestRequest {
    pub method: String,
    pub path: String,
}

impl RestRequest {
    pub fn new(method: &str, path: &str) -> RestRequest {
        RestRequest {
            method: method.to_string(),
            path: path.to_string(),
        }
    }

    /// Build the raw HTTP/1.1 request text. The token goes into the
    /// Authorization header only — do not log the returned string.
    pub fn build(&self, token: &str, body: Option<&str>) -> String {
        let body = body.unwrap_or("");
        format!(
            "{} {} HTTP/1.1\r\nHost: discord.com\r\nAuthorization: Bot {}\r\nUser-Agent: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            self.method,
            self.path,
            token,
            USER_AGENT,
            body.len(),
            body
        )
    }
}

/// POST /channels/{channel_id}/messages
pub fn send_message(channel_id: &str) -> RestRequest {
    RestRequest::new(
        "POST",
        &format!("{}/channels/{}/messages", API_BASE_PATH, channel_id),
    )
}

/// POST /applications/{app_id}/commands (global slash command)
pub fn create_slash_command(app_id: &str) -> RestRequest {
    RestRequest::new(
        "POST",
        &format!("{}/applications/{}/commands", API_BASE_PATH, app_id),
    )
}

/// POST /interactions/{interaction_id}/{interaction_token}/callback
/// The interaction token is part of the path; do not log the built request.
pub fn interaction_response(interaction_id: &str, interaction_token: &str) -> RestRequest {
    RestRequest::new(
        "POST",
        &format!(
            "{}/interactions/{}/{}/callback",
            API_BASE_PATH, interaction_id, interaction_token
        ),
    )
}

// ---------------------------------------------------------------------------
// Rate-limit tracker
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RateBucket {
    pub limit: u64,
    pub remaining: u64,
    pub reset_after_secs: f64,
}

impl RateBucket {
    pub fn new(limit: u64, remaining: u64, reset_after_secs: f64) -> RateBucket {
        RateBucket {
            limit,
            remaining,
            reset_after_secs,
        }
    }

    /// Update from raw response header text (one `Name: value` per line).
    /// Header names are matched case-insensitively:
    /// `x-ratelimit-limit`, `x-ratelimit-remaining`,
    /// `x-ratelimit-reset-after`.
    pub fn update_from_headers(&mut self, headers: &str) {
        for line in headers.lines() {
            if let Some((name, value)) = line.split_once(':') {
                self.update_header(name.trim(), value.trim());
            }
        }
    }

    pub fn update_header(&mut self, name: &str, value: &str) {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "x-ratelimit-limit" => {
                if let Ok(v) = value.parse::<u64>() {
                    self.limit = v;
                }
            }
            "x-ratelimit-remaining" => {
                if let Ok(v) = value.parse::<u64>() {
                    self.remaining = v;
                }
            }
            "x-ratelimit-reset-after" => {
                if let Ok(v) = value.parse::<f64>() {
                    self.reset_after_secs = v;
                }
            }
            _ => {}
        }
    }

    /// True when the bucket is exhausted and the caller should wait
    /// `reset_after_secs` before the next request on this route.
    pub fn should_wait(&self) -> bool {
        self.limit > 0 && self.remaining == 0 && self.reset_after_secs > 0.0
    }
}

/// Parse `retry_after` (seconds, may be fractional) from a 429 body:
/// `{"message":"You are being rate limited.","retry_after":1.25,"global":false}`
pub fn retry_after_from_429(body: &str) -> Option<f64> {
    extract_f64_field(body, "retry_after")
}

// ---------------------------------------------------------------------------
// Snowflakes
// ---------------------------------------------------------------------------

/// Discord epoch: 2015-01-01T00:00:00.000Z in Unix milliseconds.
pub const DISCORD_EPOCH_MS: u64 = 1420070400000;

/// A snowflake is 17–20 ASCII digits that parse as `u64`.
pub fn is_valid_snowflake(id: &str) -> bool {
    (17..=20).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && id.parse::<u64>().is_ok()
}

/// Creation timestamp (Unix ms) embedded in a snowflake id:
/// `(id >> 22) + DISCORD_EPOCH_MS`. Returns `None` for invalid ids.
pub fn snowflake_timestamp_ms(id: &str) -> Option<u64> {
    if !is_valid_snowflake(id) {
        return None;
    }
    let value: u64 = id.parse().ok()?;
    Some((value >> 22) + DISCORD_EPOCH_MS)
}

// ---------------------------------------------------------------------------
// Message / embed builders
// ---------------------------------------------------------------------------

pub const MAX_CONTENT_LEN: usize = 2000;
pub const MAX_EMBED_TITLE_LEN: usize = 256;
pub const MAX_EMBED_DESCRIPTION_LEN: usize = 4096;
pub const MAX_EMBEDS_PER_MESSAGE: usize = 10;

#[derive(Debug, Clone, Default)]
pub struct EmbedBuilder {
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<u32>,
    pub fields: Vec<(String, String, bool)>, // (name, value, inline)
    pub footer: Option<String>,
}

impl EmbedBuilder {
    pub fn new() -> EmbedBuilder {
        EmbedBuilder::default()
    }
    pub fn title(mut self, title: &str) -> EmbedBuilder {
        self.title = Some(title.to_string());
        self
    }
    pub fn description(mut self, description: &str) -> EmbedBuilder {
        self.description = Some(description.to_string());
        self
    }
    pub fn color(mut self, color: u32) -> EmbedBuilder {
        self.color = Some(color);
        self
    }
    pub fn field(mut self, name: &str, value: &str, inline: bool) -> EmbedBuilder {
        self.fields
            .push((name.to_string(), value.to_string(), inline));
        self
    }
    pub fn footer(mut self, footer: &str) -> EmbedBuilder {
        self.footer = Some(footer.to_string());
        self
    }

    pub fn to_json(&self) -> Result<String> {
        if let Some(t) = &self.title {
            if t.chars().count() > MAX_EMBED_TITLE_LEN {
                return Err(Error::LimitExceeded(
                    "embed title",
                    MAX_EMBED_TITLE_LEN,
                    t.chars().count(),
                ));
            }
        }
        if let Some(d) = &self.description {
            if d.chars().count() > MAX_EMBED_DESCRIPTION_LEN {
                return Err(Error::LimitExceeded(
                    "embed description",
                    MAX_EMBED_DESCRIPTION_LEN,
                    d.chars().count(),
                ));
            }
        }
        let mut parts: Vec<String> = Vec::new();
        if let Some(t) = &self.title {
            parts.push(format!("\"title\":\"{}\"", json_escape(t)));
        }
        if let Some(d) = &self.description {
            parts.push(format!("\"description\":\"{}\"", json_escape(d)));
        }
        if let Some(c) = self.color {
            parts.push(format!("\"color\":{}", c));
        }
        if !self.fields.is_empty() {
            let fields: Vec<String> = self
                .fields
                .iter()
                .map(|(n, v, inline)| {
                    format!(
                        "{{\"name\":\"{}\",\"value\":\"{}\",\"inline\":{}}}",
                        json_escape(n),
                        json_escape(v),
                        inline
                    )
                })
                .collect();
            parts.push(format!("\"fields\":[{}]", fields.join(",")));
        }
        if let Some(f) = &self.footer {
            parts.push(format!(
                "\"footer\":{{\"text\":\"{}\"}}",
                json_escape(f)
            ));
        }
        Ok(format!("{{{}}}", parts.join(",")))
    }
}

#[derive(Debug, Clone, Default)]
pub struct MessageBuilder {
    pub content: Option<String>,
    pub embeds: Vec<EmbedBuilder>,
}

impl MessageBuilder {
    pub fn new() -> MessageBuilder {
        MessageBuilder::default()
    }
    pub fn content(mut self, content: &str) -> MessageBuilder {
        self.content = Some(content.to_string());
        self
    }
    pub fn embed(mut self, embed: EmbedBuilder) -> MessageBuilder {
        self.embeds.push(embed);
        self
    }

    pub fn to_json(&self) -> Result<String> {
        if self.content.is_none() && self.embeds.is_empty() {
            return Err(Error::EmptyMessage);
        }
        if self.embeds.len() > MAX_EMBEDS_PER_MESSAGE {
            return Err(Error::LimitExceeded(
                "embeds",
                MAX_EMBEDS_PER_MESSAGE,
                self.embeds.len(),
            ));
        }
        let mut parts: Vec<String> = Vec::new();
        if let Some(c) = &self.content {
            if c.chars().count() > MAX_CONTENT_LEN {
                return Err(Error::LimitExceeded(
                    "content",
                    MAX_CONTENT_LEN,
                    c.chars().count(),
                ));
            }
            parts.push(format!("\"content\":\"{}\"", json_escape(c)));
        }
        if !self.embeds.is_empty() {
            let mut embed_json: Vec<String> = Vec::new();
            for e in &self.embeds {
                embed_json.push(e.to_json()?);
            }
            parts.push(format!("\"embeds\":[{}]", embed_json.join(",")));
        }
        Ok(format!("{{{}}}", parts.join(",")))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opcode_values() {
        assert_eq!(GatewayOpcode::Dispatch.as_u64(), 0);
        assert_eq!(GatewayOpcode::Hello.as_u64(), 10);
        assert_eq!(GatewayOpcode::HeartbeatAck.as_u64(), 11);
        assert_eq!(GatewayOpcode::from_u64(2), GatewayOpcode::Identify);
        assert_eq!(GatewayOpcode::from_u64(99), GatewayOpcode::Unknown(99));
    }

    #[test]
    fn intents_combine_and_privileged() {
        let i = combine_intents(&[
            Intents::GUILDS,
            Intents::GUILD_MESSAGES,
            Intents::MESSAGE_CONTENT,
        ]);
        assert_eq!(i.bits(), (1 << 0) | (1 << 9) | (1 << 15));
        assert!(i.contains(Intents::GUILD_MESSAGES));
        assert!(i.has_privileged());
        assert!(!Intents::GUILDS.has_privileged());
        assert_eq!(Intents::DIRECT_MESSAGES.bits(), 1 << 12);
        assert_eq!(Intents::GUILD_VOICE_STATES.bits(), 1 << 7);
        assert_eq!(Intents::GUILD_MEMBERS.bits(), 1 << 1);
    }

    #[test]
    fn identify_payload_structure() {
        let intents = Intents::GUILDS.combine(Intents::GUILD_MESSAGES);
        let payload = identify("YOUR_BOT_TOKEN", intents);
        assert!(payload.starts_with("{\"op\":2,\"d\":{"));
        assert!(payload.contains("\"token\":\"YOUR_BOT_TOKEN\""));
        assert!(payload.contains(&format!("\"intents\":{}", (1 << 0) | (1 << 9))));
        // And it round-trips through our own envelope parser.
        let env = parse_envelope(&payload).unwrap();
        assert_eq!(env.op, 2);
        assert_eq!(
            extract_string_field(&env.d_raw, "token").as_deref(),
            Some("YOUR_BOT_TOKEN")
        );
    }

    #[test]
    fn heartbeat_null_and_seq() {
        assert_eq!(heartbeat(None), "{\"op\":1,\"d\":null}");
        assert_eq!(heartbeat(Some(42)), "{\"op\":1,\"d\":42}");
    }

    #[test]
    fn resume_payload() {
        let p = resume("YOUR_BOT_TOKEN", "session-abc", 7);
        assert!(p.contains("\"op\":6"));
        assert!(p.contains("\"session_id\":\"session-abc\""));
        assert!(p.contains("\"seq\":7"));
    }

    #[test]
    fn presence_update_with_and_without_activity() {
        let with = presence_update("online", Some("Rattle"));
        assert!(with.contains("\"op\":3"));
        assert!(with.contains("\"status\":\"online\""));
        assert!(with.contains("\"name\":\"Rattle\""));
        let without = presence_update("dnd", None);
        assert!(without.contains("\"activities\":[]"));
        assert!(without.contains("\"status\":\"dnd\""));
    }

    #[test]
    fn envelope_hello() {
        let env = parse_envelope("{\"op\":10,\"d\":{\"heartbeat_interval\":41250}}").unwrap();
        assert_eq!(env.op, 10);
        assert_eq!(env.opcode(), GatewayOpcode::Hello);
        assert_eq!(env.t, None);
        assert_eq!(hello_heartbeat_interval(&env).unwrap(), 41250);
    }

    #[test]
    fn envelope_ready_dispatch() {
        let json = "{\"op\":0,\"t\":\"READY\",\"s\":1,\"d\":{\"session_id\":\"sess123\",\"resume_gateway_url\":\"wss://gateway-us-east1-b.discord.gg\",\"user\":{\"id\":\"123456789012345678\"}}}";
        let env = parse_envelope(json).unwrap();
        assert_eq!(env.t.as_deref(), Some("READY"));
        assert_eq!(env.s, Some(1));
        let ready = ready_info(&env).unwrap();
        assert_eq!(ready.session_id, "sess123");
        assert_eq!(
            ready.resume_gateway_url,
            "wss://gateway-us-east1-b.discord.gg"
        );
    }

    #[test]
    fn envelope_heartbeat_ack() {
        let env = parse_envelope("{\"op\":11,\"d\":null}").unwrap();
        assert_eq!(env.opcode(), GatewayOpcode::HeartbeatAck);
        assert_eq!(env.d_raw, "null");
        assert_eq!(env.s, None);
    }

    #[test]
    fn envelope_braces_inside_strings() {
        // Braces/brackets and escaped quotes inside strings must not
        // confuse raw `d` extraction.
        let json = r#"{"op":0,"t":"MESSAGE_CREATE","s":9,"d":{"content":"hi } ] { [ \"bye\" }","nested":{"a":[1,{"b":"}"}]}}}"#;
        let env = parse_envelope(json).unwrap();
        assert_eq!(env.s, Some(9));
        assert_eq!(
            extract_string_field(&env.d_raw, "content").as_deref(),
            Some("hi } ] { [ \"bye\" }")
        );
        assert!(env.d_raw.ends_with("}}"));
    }

    #[test]
    fn envelope_missing_op_errors() {
        assert!(parse_envelope("{\"d\":{}}").is_err());
        assert!(parse_envelope("not json").is_err());
        assert!(parse_envelope("{\"op\":10,\"d\":{").is_err());
    }

    #[test]
    fn json_escape_basics() {
        assert_eq!(json_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
        assert_eq!(json_escape("\u{01}"), "\\u0001");
        assert_eq!(json_escape("plain"), "plain");
    }

    #[test]
    fn rest_send_message_headers() {
        let body = "{\"content\":\"hello\"}";
        let req = send_message("123456789012345678").build("YOUR_BOT_TOKEN", Some(body));
        assert!(req.starts_with(
            "POST /api/v10/channels/123456789012345678/messages HTTP/1.1\r\n"
        ));
        assert!(req.contains("Host: discord.com\r\n"));
        assert!(req.contains("Authorization: Bot YOUR_BOT_TOKEN\r\n"));
        assert!(req.contains(
            "User-Agent: DiscordBot (https://github.com/Its2Pawan, 0.1.0)\r\n"
        ));
        assert!(req.contains("Content-Type: application/json\r\n"));
        assert!(req.contains(&format!("Content-Length: {}\r\n", body.len())));
        assert!(req.ends_with(body));
    }

    #[test]
    fn rest_slash_command_and_interaction_paths() {
        assert_eq!(
            create_slash_command("111").path,
            "/api/v10/applications/111/commands"
        );
        assert_eq!(
            interaction_response("222", "interaction-token-placeholder").path,
            "/api/v10/interactions/222/interaction-token-placeholder/callback"
        );
        let empty = send_message("1").build("YOUR_BOT_TOKEN", None);
        assert!(empty.contains("Content-Length: 0\r\n"));
    }

    #[test]
    fn rate_bucket_update_from_headers() {
        let mut bucket = RateBucket::default();
        bucket.update_from_headers(
            "X-RateLimit-Limit: 5\r\nx-ratelimit-remaining: 0\r\nX-RateLimit-Reset-After: 2.5\r\nContent-Type: application/json",
        );
        assert_eq!(bucket.limit, 5);
        assert_eq!(bucket.remaining, 0);
        assert_eq!(bucket.reset_after_secs, 2.5);
        assert!(bucket.should_wait());
    }

    #[test]
    fn rate_bucket_not_waiting_when_remaining() {
        let bucket = RateBucket::new(5, 3, 2.5);
        assert!(!bucket.should_wait());
        assert!(!RateBucket::default().should_wait());
    }

    #[test]
    fn retry_after_429_parse() {
        let body = "{\"message\":\"You are being rate limited.\",\"retry_after\":1.25,\"global\":false}";
        assert_eq!(retry_after_from_429(body), Some(1.25));
        assert_eq!(retry_after_from_429("{}"), None);
        assert_eq!(retry_after_from_429("{\"retry_after\":3}"), Some(3.0));
    }

    #[test]
    fn snowflake_valid_and_invalid() {
        assert!(is_valid_snowflake("123456789012345678")); // 18 digits
        assert!(is_valid_snowflake("12345678901234567")); // 17
        assert!(!is_valid_snowflake("123")); // too short
        assert!(!is_valid_snowflake("123456789012345678901")); // too long
        assert!(!is_valid_snowflake("12345678901234567a")); // non-digit
        assert!(!is_valid_snowflake(""));
        assert!(!is_valid_snowflake(" 123456789012345678"));
    }

    #[test]
    fn snowflake_timestamp() {
        // id = (ms_since_epoch << 22); pick 1000 ms after Discord epoch.
        let id = (1000u64 << 22).to_string();
        // Pad check: that id may be < 17 digits, so use a realistic offset.
        let offset_ms: u64 = 300_000_000_000; // ~9.5 years after epoch
        let realistic = (offset_ms << 22).to_string();
        assert!(is_valid_snowflake(&realistic), "id={}", realistic);
        assert_eq!(
            snowflake_timestamp_ms(&realistic),
            Some(DISCORD_EPOCH_MS + offset_ms)
        );
        let _ = id;
        assert_eq!(snowflake_timestamp_ms("nope"), None);
    }

    #[test]
    fn embed_json_and_escaping() {
        let embed = EmbedBuilder::new()
            .title("He said \"hi\"")
            .description("line1\nline2")
            .color(0x5865F2)
            .field("Name", "Value", true)
            .footer("footer text");
        let json = embed.to_json().unwrap();
        assert!(json.contains("\"title\":\"He said \\\"hi\\\"\""));
        assert!(json.contains("\"description\":\"line1\\nline2\""));
        assert!(json.contains(&format!("\"color\":{}", 0x5865F2u32)));
        assert!(json.contains("\"inline\":true"));
        assert!(json.contains("\"footer\":{\"text\":\"footer text\"}"));
        // Round-trip title through extractor.
        assert_eq!(
            extract_string_field(&json, "title").as_deref(),
            Some("He said \"hi\"")
        );
    }

    #[test]
    fn embed_limit_errors() {
        let long_title = "x".repeat(257);
        assert!(matches!(
            EmbedBuilder::new().title(&long_title).to_json(),
            Err(Error::LimitExceeded("embed title", 256, 257))
        ));
        let long_desc = "y".repeat(4097);
        assert!(matches!(
            EmbedBuilder::new().description(&long_desc).to_json(),
            Err(Error::LimitExceeded("embed description", 4096, 4097))
        ));
        // Exactly at the limit is fine.
        assert!(EmbedBuilder::new()
            .title(&"x".repeat(256))
            .to_json()
            .is_ok());
    }

    #[test]
    fn message_builder_json_and_limits() {
        let msg = MessageBuilder::new()
            .content("hello \"world\"")
            .embed(EmbedBuilder::new().title("T"));
        let json = msg.to_json().unwrap();
        assert!(json.contains("\"content\":\"hello \\\"world\\\"\""));
        assert!(json.contains("\"embeds\":[{\"title\":\"T\"}]"));

        let too_long = "z".repeat(2001);
        assert!(matches!(
            MessageBuilder::new().content(&too_long).to_json(),
            Err(Error::LimitExceeded("content", 2000, 2001))
        ));
        assert!(matches!(
            MessageBuilder::new().to_json(),
            Err(Error::EmptyMessage)
        ));
    }

    #[test]
    fn extract_fields_nested_not_confused() {
        // Top-level extraction must not pick up nested keys first.
        let json = "{\"d\":{\"session_id\":\"inner\"},\"op\":0}";
        assert_eq!(extract_u64_field(json, "op"), Some(0));
        assert_eq!(extract_string_field(json, "session_id"), None);
        assert_eq!(
            extract_raw_field(json, "d").as_deref(),
            Some("{\"session_id\":\"inner\"}")
        );
    }
}
