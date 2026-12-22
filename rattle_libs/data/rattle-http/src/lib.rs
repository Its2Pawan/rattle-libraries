//! rattle-http: a small HTTP/1.1 toolkit — pure bytes logic, no sockets.
//!
//! Request building, response parsing (Content-Length and chunked),
//! URL parsing, and percent/query codecs. Standard library only, zero
//! external crates, so it compiles and tests as plain Rust while staying
//! in the Rust-like dialect Rattle uses.
//!
//! This crate does no I/O: you send the bytes from
//! [`RequestBuilder::build`] over a TCP socket (Rattle's std has TCP
//! sockets) and feed the received bytes to [`Response::parse`].
//! There is no TLS here — pair it with a TLS layer for HTTPS.

use std::fmt;

/// Errors returned by builders and parsers in this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Method was empty or contained non-token characters.
    InvalidMethod(String),
    /// Request target was empty, did not start with `/` (or `*`), or
    /// contained spaces / control characters.
    InvalidPath(String),
    /// Host was empty or contained spaces / control characters.
    InvalidHost(String),
    /// Header name was empty or contained non-token characters.
    InvalidHeaderName(String),
    /// Header value contained CR, LF, NUL, or another control character
    /// (this is what stops CRLF header injection).
    InvalidHeaderValue(String),
    /// URL could not be parsed; the string says why.
    InvalidUrl(String),
    /// Response status line was malformed.
    InvalidStatusLine(String),
    /// A response header line had no colon or an invalid name.
    InvalidHeaderLine(String),
    /// Content-Length was not a number, or duplicate values disagreed.
    InvalidContentLength(String),
    /// A chunk size line or chunk framing was malformed.
    InvalidChunk(String),
    /// A `%` escape was not followed by two hex digits, or decoded
    /// bytes were not valid UTF-8 where a string was required.
    InvalidPercentEncoding(String),
    /// The byte slice ended before the full response arrived
    /// (headers, Content-Length body, chunk, or trailers truncated).
    /// Read more bytes from the socket and parse again.
    Incomplete,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidMethod(m) => write!(f, "invalid HTTP method: {m:?}"),
            Error::InvalidPath(p) => write!(f, "invalid request path: {p:?}"),
            Error::InvalidHost(h) => write!(f, "invalid host: {h:?}"),
            Error::InvalidHeaderName(n) => write!(f, "invalid header name: {n:?}"),
            Error::InvalidHeaderValue(v) => {
                write!(f, "invalid header value (CR/LF/control rejected): {v:?}")
            }
            Error::InvalidUrl(u) => write!(f, "invalid URL: {u}"),
            Error::InvalidStatusLine(s) => write!(f, "invalid status line: {s:?}"),
            Error::InvalidHeaderLine(s) => write!(f, "invalid header line: {s:?}"),
            Error::InvalidContentLength(s) => write!(f, "invalid Content-Length: {s:?}"),
            Error::InvalidChunk(s) => write!(f, "invalid chunked body: {s}"),
            Error::InvalidPercentEncoding(s) => write!(f, "invalid percent-encoding: {s:?}"),
            Error::Incomplete => write!(f, "incomplete response: more bytes needed"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

// ---------------------------------------------------------------------------
// Header validation
// ---------------------------------------------------------------------------

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^'
                | b'_' | b'`' | b'|' | b'~'
        )
}

/// Validate a header name (RFC 9110 token). Returns the name unchanged.
pub fn validate_header_name(name: &str) -> Result<&str> {
    if name.is_empty() || !name.bytes().all(is_token_char) {
        return Err(Error::InvalidHeaderName(name.to_string()));
    }
    Ok(name)
}

/// Validate a header value. CR, LF, NUL and other control characters
/// (except tab) are rejected, so a value can never inject extra headers
/// or a fake response. Leading/trailing whitespace is trimmed by callers.
pub fn validate_header_value(value: &str) -> Result<&str> {
    for c in value.chars() {
        if (c.is_control() && c != '\t') || c == '\u{7f}' {
            return Err(Error::InvalidHeaderValue(value.to_string()));
        }
    }
    Ok(value)
}

fn validate_method(method: &str) -> Result<()> {
    if method.is_empty() || !method.bytes().all(is_token_char) {
        return Err(Error::InvalidMethod(method.to_string()));
    }
    Ok(())
}

fn validate_path(path: &str) -> Result<()> {
    if path.is_empty()
        || !(path.starts_with('/') || path == "*")
        || path.chars().any(|c| c.is_control() || c == ' ')
    {
        return Err(Error::InvalidPath(path.to_string()));
    }
    Ok(())
}

fn validate_host(host: &str) -> Result<()> {
    if host.is_empty()
        || host
            .chars()
            .any(|c| c.is_control() || c == ' ' || c == '/' || c == '?' || c == '#' || c == '@')
    {
        return Err(Error::InvalidHost(host.to_string()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Headers container (ordered, multi-value, case-insensitive lookup)
// ---------------------------------------------------------------------------

/// An ordered list of header name/value pairs. Names keep their original
/// case; lookup is case-insensitive and multi-value aware.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    entries: Vec<(String, String)>,
}

impl Headers {
    pub fn new() -> Self {
        Headers { entries: Vec::new() }
    }

    /// Append a header after validating name and value.
    pub fn push(&mut self, name: &str, value: &str) -> Result<()> {
        validate_header_name(name)?;
        validate_header_value(value)?;
        self.entries
            .push((name.to_string(), value.trim().to_string()));
        Ok(())
    }

    /// First value for `name` (case-insensitive), if any.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// All values for `name` (case-insensitive), in wire order.
    pub fn get_all(&self, name: &str) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
            .collect()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Request builder
// ---------------------------------------------------------------------------

/// Builds one HTTP/1.1 request as wire bytes.
///
/// Validation happens eagerly in [`RequestBuilder::new`] and
/// [`RequestBuilder::header`], so [`RequestBuilder::build`] cannot fail.
/// `Host` is emitted first, `Content-Length` is computed from the body,
/// and `Connection: close` is added unless you set your own
/// `Connection` header. User-supplied `Host`/`Content-Length` headers
/// are ignored in favour of the correct automatic values.
#[derive(Debug, Clone)]
pub struct RequestBuilder {
    method: String,
    host: String,
    path: String,
    headers: Headers,
    body: Vec<u8>,
    body_set: bool,
}

impl RequestBuilder {
    /// `path` is the request target, e.g. `/search?q=rust&page=2`
    /// (already percent-encoded; use [`RequestBuilder::query_pair`] to
    /// append encoded pairs). `host` may include a port: `example.com:8080`.
    pub fn new(method: &str, host: &str, path: &str) -> Result<Self> {
        validate_method(method)?;
        validate_host(host)?;
        validate_path(path)?;
        Ok(RequestBuilder {
            method: method.to_string(),
            host: host.to_string(),
            path: path.to_string(),
            headers: Headers::new(),
            body: Vec::new(),
            body_set: false,
        })
    }

    pub fn get(host: &str, path: &str) -> Result<Self> {
        Self::new("GET", host, path)
    }

    pub fn post(host: &str, path: &str) -> Result<Self> {
        Self::new("POST", host, path)
    }

    /// Add a header. Fails on an invalid name or a value containing
    /// CR/LF/control characters (CRLF injection).
    pub fn header(mut self, name: &str, value: &str) -> Result<Self> {
        self.headers.push(name, value)?;
        Ok(self)
    }

    /// Append a percent-encoded `key=value` pair to the query string.
    pub fn query_pair(mut self, key: &str, value: &str) -> Self {
        let sep = if self.path.contains('?') { '&' } else { '?' };
        self.path.push(sep);
        self.path.push_str(&percent_encode(key));
        self.path.push('=');
        self.path.push_str(&percent_encode(value));
        self
    }

    /// Set the request body. `Content-Length` is computed in `build()`.
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self.body_set = true;
        self
    }

    /// Convenience: set a text body plus its `Content-Type`.
    pub fn text_body(self, content_type: &str, body: &str) -> Result<Self> {
        Ok(self
            .header("Content-Type", content_type)?
            .body(body.as_bytes().to_vec()))
    }

    /// Serialize to wire bytes with CRLF line endings:
    /// request line, `Host`, your headers, automatic `Content-Length`
    /// (when a body was set), `Connection: close` (unless overridden),
    /// blank line, then the raw body.
    pub fn build(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(
            format!("{} {} HTTP/1.1\r\n", self.method, self.path).as_bytes(),
        );
        out.extend_from_slice(format!("Host: {}\r\n", self.host).as_bytes());
        let mut has_connection = false;
        for (name, value) in self.headers.iter() {
            if name.eq_ignore_ascii_case("host")
                || name.eq_ignore_ascii_case("content-length")
            {
                continue; // automatic values win
            }
            if name.eq_ignore_ascii_case("connection") {
                has_connection = true;
            }
            out.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        if self.body_set {
            out.extend_from_slice(
                format!("Content-Length: {}\r\n", self.body.len()).as_bytes(),
            );
        }
        if !has_connection {
            out.extend_from_slice(b"Connection: close\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(&self.body);
        out
    }
}

// ---------------------------------------------------------------------------
// Response parser
// ---------------------------------------------------------------------------

/// A parsed HTTP response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// e.g. `HTTP/1.1`
    pub version: String,
    /// e.g. `200`
    pub status: u16,
    /// e.g. `OK` (may be empty)
    pub reason: String,
    pub headers: Headers,
    /// Decoded body: chunked transfer-encoding is already de-chunked,
    /// and Content-Length bodies are exactly that many bytes.
    pub body: Vec<u8>,
}

impl Response {
    /// Parse a complete response from received bytes.
    ///
    /// * `Transfer-Encoding: chunked` bodies are decoded; chunk
    ///   extensions are ignored and trailers are skipped.
    /// * `Content-Length` bodies must be fully present, otherwise
    ///   [`Error::Incomplete`]; extra bytes after the body (the next
    ///   pipelined response) are ignored.
    /// * `1xx`, `204`, and `304` responses have no body by definition.
    /// * With neither header, the body is everything after the header
    ///   block (read-until-close semantics).
    pub fn parse(bytes: &[u8]) -> Result<Response> {
        let (head, rest) = split_head(bytes)?;
        let head_text = String::from_utf8_lossy(&head);
        let mut lines = head_text.split("\r\n");
        // split_head normalized lone-LF heads to CRLF already.
        let status_line = lines.next().unwrap_or("");
        let (version, status, reason) = parse_status_line(status_line)?;

        let mut headers = Headers::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if line.starts_with(' ') || line.starts_with('\t') {
                // Obsolete line folding: append to previous value.
                if let Some(last) = headers.entries.last_mut() {
                    last.1.push(' ');
                    last.1.push_str(line.trim());
                    continue;
                }
                return Err(Error::InvalidHeaderLine(line.to_string()));
            }
            let colon = line
                .find(':')
                .ok_or_else(|| Error::InvalidHeaderLine(line.to_string()))?;
            let name = &line[..colon];
            let value = line[colon + 1..].trim();
            validate_header_name(name)
                .map_err(|_| Error::InvalidHeaderLine(line.to_string()))?;
            validate_header_value(value)
                .map_err(|_| Error::InvalidHeaderLine(line.to_string()))?;
            headers.entries.push((name.to_string(), value.to_string()));
        }

        let no_body = (100..200).contains(&status) || status == 204 || status == 304;
        let body = if no_body {
            Vec::new()
        } else if is_chunked(&headers) {
            decode_chunked(rest)?
        } else if let Some(len) = content_length(&headers)? {
            if rest.len() < len {
                return Err(Error::Incomplete);
            }
            rest[..len].to_vec()
        } else {
            rest.to_vec()
        };

        Ok(Response {
            version,
            status,
            reason,
            headers,
            body,
        })
    }

    /// Body as UTF-8 text, lossy on invalid sequences.
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn is_redirect(&self) -> bool {
        matches!(self.status, 301 | 302 | 303 | 307 | 308)
    }
}

/// Free-function alias for [`Response::parse`].
pub fn parse_response(bytes: &[u8]) -> Result<Response> {
    Response::parse(bytes)
}

/// Split at the blank line ending the header block. Accepts CRLF (the
/// standard) and, tolerantly, lone LF. Returns head normalized to CRLF
/// line endings plus the untouched body bytes.
fn split_head(bytes: &[u8]) -> Result<(Vec<u8>, &[u8])> {
    if let Some(pos) = find_subslice(bytes, b"\r\n\r\n") {
        return Ok((bytes[..pos].to_vec(), &bytes[pos + 4..]));
    }
    if let Some(pos) = find_subslice(bytes, b"\n\n") {
        let head: Vec<u8> = bytes[..pos]
            .iter()
            .flat_map(|&b| {
                if b == b'\n' {
                    vec![b'\r', b'\n']
                } else if b == b'\r' {
                    Vec::new()
                } else {
                    vec![b]
                }
            })
            .collect();
        return Ok((head, &bytes[pos + 2..]));
    }
    Err(Error::Incomplete)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_status_line(line: &str) -> Result<(String, u16, String)> {
    let mut parts = line.splitn(3, ' ');
    let version = parts.next().unwrap_or("");
    let code = parts.next().unwrap_or("");
    let reason = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/") || version.len() < 8 {
        return Err(Error::InvalidStatusLine(line.to_string()));
    }
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::InvalidStatusLine(line.to_string()));
    }
    let status: u16 = code
        .parse()
        .map_err(|_| Error::InvalidStatusLine(line.to_string()))?;
    Ok((version.to_string(), status, reason.trim().to_string()))
}

fn is_chunked(headers: &Headers) -> bool {
    headers
        .get_all("transfer-encoding")
        .iter()
        .any(|v| {
            v.split(',')
                .any(|token| token.trim().eq_ignore_ascii_case("chunked"))
        })
}

fn content_length(headers: &Headers) -> Result<Option<usize>> {
    let values = headers.get_all("content-length");
    if values.is_empty() {
        return Ok(None);
    }
    let mut result: Option<usize> = None;
    for value in values {
        // A single header may itself be a comma list: "5, 5".
        for part in value.split(',') {
            let parsed: usize = part
                .trim()
                .parse()
                .map_err(|_| Error::InvalidContentLength(value.to_string()))?;
            match result {
                Some(existing) if existing != parsed => {
                    return Err(Error::InvalidContentLength(value.to_string()));
                }
                _ => result = Some(parsed),
            }
        }
    }
    Ok(result)
}

/// Decode a chunked body. Chunk extensions (`;name=value`) are ignored,
/// trailers after the final `0` chunk are skipped, and any truncation
/// is [`Error::Incomplete`] rather than a partial body.
fn decode_chunked(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut pos = 0usize;
    loop {
        let line_end = find_subslice(&bytes[pos..], b"\r\n")
            .map(|i| pos + i)
            .ok_or(Error::Incomplete)?;
        let size_line = String::from_utf8_lossy(&bytes[pos..line_end]).into_owned();
        let size_text = size_line.split(';').next().unwrap_or("").trim();
        if size_text.is_empty() || !size_text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidChunk(format!("bad chunk size {size_line:?}")));
        }
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| Error::InvalidChunk(format!("bad chunk size {size_line:?}")))?;
        pos = line_end + 2;

        if size == 0 {
            // Trailers: header lines until an empty line.
            loop {
                let end = find_subslice(&bytes[pos..], b"\r\n")
                    .map(|i| pos + i)
                    .ok_or(Error::Incomplete)?;
                if end == pos {
                    return Ok(body);
                }
                pos = end + 2;
            }
        }

        if bytes.len() < pos + size + 2 {
            return Err(Error::Incomplete);
        }
        body.extend_from_slice(&bytes[pos..pos + size]);
        if &bytes[pos + size..pos + size + 2] != b"\r\n" {
            return Err(Error::InvalidChunk("chunk not followed by CRLF".to_string()));
        }
        pos += size + 2;
    }
}

// ---------------------------------------------------------------------------
// Percent-encoding and query strings
// ---------------------------------------------------------------------------

fn is_unreserved(b: u8) -> bool {
    // RFC 3986 unreserved: ALPHA / DIGIT / "-" / "." / "_" / "~"
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

/// Percent-encode a string: unreserved characters pass through, every
/// other UTF-8 byte becomes `%XX` (uppercase hex). Space becomes `%20`
/// here; see [`build_query`] for the `+` form convention.
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if is_unreserved(b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Percent-decode to raw bytes. `+` is a literal plus here (it only
/// means space inside query strings). A `%` not followed by two hex
/// digits is an error.
pub fn percent_decode(input: &str) -> Result<Vec<u8>> {
    decode_component(input, false)
}

/// Percent-decode to a UTF-8 string.
pub fn percent_decode_str(input: &str) -> Result<String> {
    let bytes = percent_decode(input)?;
    String::from_utf8(bytes)
        .map_err(|_| Error::InvalidPercentEncoding(input.to_string()))
}

fn decode_component(input: &str, plus_as_space: bool) -> Result<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                if i + 2 >= bytes.len() {
                    return Err(Error::InvalidPercentEncoding(input.to_string()));
                }
                let hi = hex_value(bytes[i + 1])
                    .ok_or_else(|| Error::InvalidPercentEncoding(input.to_string()))?;
                let lo = hex_value(bytes[i + 2])
                    .ok_or_else(|| Error::InvalidPercentEncoding(input.to_string()))?;
                out.push(hi * 16 + lo);
                i += 3;
            }
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    Ok(out)
}

/// Parse a query string (`a=1&b=two+words&flag`) into decoded pairs.
/// `+` decodes to a space; a key without `=` gets an empty value;
/// empty segments are skipped.
pub fn parse_query(query: &str) -> Result<Vec<(String, String)>> {
    let mut pairs = Vec::new();
    for segment in query.split('&') {
        if segment.is_empty() {
            continue;
        }
        let (key, value) = match segment.split_once('=') {
            Some((k, v)) => (k, v),
            None => (segment, ""),
        };
        let key = String::from_utf8(decode_component(key, true)?)
            .map_err(|_| Error::InvalidPercentEncoding(segment.to_string()))?;
        let value = String::from_utf8(decode_component(value, true)?)
            .map_err(|_| Error::InvalidPercentEncoding(segment.to_string()))?;
        pairs.push((key, value));
    }
    Ok(pairs)
}

/// Build a query string from pairs, form-style: space becomes `+`,
/// everything outside the unreserved set is percent-encoded.
pub fn build_query(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                percent_encode(k).replace("%20", "+"),
                percent_encode(v).replace("%20", "+")
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

// ---------------------------------------------------------------------------
// URL parser
// ---------------------------------------------------------------------------

/// A parsed `http://` or `https://` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    /// `http` or `https` (lowercased)
    pub scheme: String,
    /// Hostname or IP literal. IPv6 hosts keep their brackets: `[::1]`.
    pub host: String,
    /// Explicit port, or the scheme default (80 / 443).
    pub port: u16,
    /// True when the URL spelled the port out.
    pub explicit_port: bool,
    /// Path, always starting with `/` (defaults to `/`).
    pub path: String,
    /// Raw query string without `?`, if present.
    pub query: Option<String>,
    /// Fragment without `#`, if present. Never sent to a server.
    pub fragment: Option<String>,
}

impl Url {
    pub fn parse(input: &str) -> Result<Url> {
        let invalid = |why: &str| Error::InvalidUrl(format!("{why}: {input:?}"));

        let (scheme_raw, rest) = input
            .split_once("://")
            .ok_or_else(|| invalid("missing scheme://"))?;
        let scheme = scheme_raw.to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "http" => 80,
            "https" => 443,
            _ => return Err(invalid("only http and https schemes are supported")),
        };
        if rest.is_empty() || rest.chars().any(|c| c.is_control() || c == ' ') {
            return Err(invalid("empty or whitespace in URL"));
        }

        // Split authority from path/query/fragment.
        let authority_end = rest
            .find(|c| c == '/' || c == '?' || c == '#')
            .unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        let tail = &rest[authority_end..];
        if authority.is_empty() {
            return Err(invalid("missing host"));
        }
        if authority.contains('@') {
            return Err(invalid("userinfo (user@host) is not supported"));
        }

        let (host, port, explicit_port) = parse_authority(authority, default_port)
            .ok_or_else(|| invalid("bad host or port"))?;

        // Fragment first, then query, then path.
        let (before_fragment, fragment) = match tail.split_once('#') {
            Some((before, frag)) => (before, Some(frag.to_string())),
            None => (tail, None),
        };
        let (path_raw, query) = match before_fragment.split_once('?') {
            Some((p, q)) => (p, Some(q.to_string())),
            None => (before_fragment, None),
        };
        let path = if path_raw.is_empty() {
            "/".to_string()
        } else {
            path_raw.to_string()
        };

        Ok(Url {
            scheme,
            host,
            port,
            explicit_port,
            path,
            query,
            fragment,
        })
    }

    pub fn is_https(&self) -> bool {
        self.scheme == "https"
    }

    /// Value for the `Host` header: port included only when explicit
    /// and non-default.
    pub fn host_header(&self) -> String {
        let default = if self.is_https() { 443 } else { 80 };
        if self.explicit_port && self.port != default {
            format!("{}:{}", self.host, self.port)
        } else {
            self.host.clone()
        }
    }

    /// Request target for the request line: path plus `?query`.
    pub fn request_target(&self) -> String {
        match &self.query {
            Some(q) if !q.is_empty() => format!("{}?{}", self.path, q),
            _ => self.path.clone(),
        }
    }

    /// Decoded query pairs (empty when there is no query).
    pub fn query_pairs(&self) -> Result<Vec<(String, String)>> {
        match &self.query {
            Some(q) => parse_query(q),
            None => Ok(Vec::new()),
        }
    }
}

fn parse_authority(authority: &str, default_port: u16) -> Option<(String, u16, bool)> {
    let (host, port_text) = if let Some(stripped) = authority.strip_prefix('[') {
        // IPv6 literal: [::1] or [::1]:8080
        let close = stripped.find(']')?;
        let host = format!("[{}]", &stripped[..close]);
        let after = &stripped[close + 1..];
        if after.is_empty() {
            (host, None)
        } else {
            (host, Some(after.strip_prefix(':')?))
        }
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (authority.to_string(), None),
        }
    };

    if host.is_empty()
        || host
            .chars()
            .any(|c| c.is_control() || matches!(c, ' ' | '/' | '?' | '#' | '@'))
    {
        return None;
    }

    match port_text {
        None => Some((host, default_port, false)),
        Some(text) => {
            if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let port: u32 = text.parse().ok()?;
            if port == 0 || port > 65535 {
                return None;
            }
            Some((host, port as u16, true))
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // ---- Request builder ----

    #[test]
    fn get_request_exact_bytes() {
        let bytes = RequestBuilder::get("example.com", "/index.html")
            .unwrap()
            .header("Accept", "text/html")
            .unwrap()
            .build();
        assert_eq!(
            bytes,
            b"GET /index.html HTTP/1.1\r\nHost: example.com\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
                .to_vec()
        );
    }

    #[test]
    fn post_request_content_length_auto() {
        let bytes = RequestBuilder::post("api.example.com:8080", "/submit")
            .unwrap()
            .text_body("application/json", "{\"a\":1}")
            .unwrap()
            .build();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("POST /submit HTTP/1.1\r\nHost: api.example.com:8080\r\n"));
        assert!(text.contains("Content-Type: application/json\r\n"));
        assert!(text.contains("Content-Length: 7\r\n"));
        assert!(text.ends_with("\r\n\r\n{\"a\":1}"));
    }

    #[test]
    fn user_connection_header_overrides_default() {
        let bytes = RequestBuilder::get("example.com", "/")
            .unwrap()
            .header("Connection", "keep-alive")
            .unwrap()
            .build();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("Connection: keep-alive\r\n"));
        assert!(!text.contains("Connection: close"));
    }

    #[test]
    fn user_host_and_content_length_are_replaced() {
        let bytes = RequestBuilder::post("real.example.com", "/x")
            .unwrap()
            .header("Host", "evil.example.com")
            .unwrap()
            .header("Content-Length", "9999")
            .unwrap()
            .body(b"hi".to_vec())
            .build();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("Host: real.example.com\r\n"));
        assert!(!text.contains("evil.example.com"));
        assert!(text.contains("Content-Length: 2\r\n"));
        assert!(!text.contains("9999"));
    }

    #[test]
    fn query_pair_appends_encoded() {
        let bytes = RequestBuilder::get("example.com", "/search")
            .unwrap()
            .query_pair("q", "rust lang")
            .query_pair("page", "2")
            .build();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("GET /search?q=rust%20lang&page=2 HTTP/1.1\r\n"));
    }

    #[test]
    fn crlf_injection_in_header_value_rejected() {
        let result = RequestBuilder::get("example.com", "/")
            .unwrap()
            .header("X-Test", "ok\r\nInjected: yes");
        assert!(matches!(result, Err(Error::InvalidHeaderValue(_))));
        let result = RequestBuilder::get("example.com", "/")
            .unwrap()
            .header("X-Test", "ok\nInjected: yes");
        assert!(matches!(result, Err(Error::InvalidHeaderValue(_))));
    }

    #[test]
    fn invalid_header_name_rejected() {
        assert!(validate_header_name("Bad Name").is_err());
        assert!(validate_header_name("Bad:Name").is_err());
        assert!(validate_header_name("").is_err());
        assert!(validate_header_name("X-Custom_Header.1").is_ok());
    }

    #[test]
    fn invalid_method_and_path_rejected() {
        assert!(RequestBuilder::new("GE T", "example.com", "/").is_err());
        assert!(RequestBuilder::new("GET", "example.com", "no-slash").is_err());
        assert!(RequestBuilder::new("GET", "example.com", "/a b").is_err());
        assert!(RequestBuilder::new("GET", "", "/").is_err());
    }

    // ---- Response parser ----

    #[test]
    fn parse_200_json_content_length() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 17\r\n\r\n{\"hello\":\"world\"}";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(res.reason, "OK");
        assert_eq!(res.version, "HTTP/1.1");
        assert_eq!(res.headers.get("content-type"), Some("application/json"));
        assert_eq!(res.body_text(), "{\"hello\":\"world\"}");
        assert!(res.is_success());
    }

    #[test]
    fn parse_chunked_with_extensions_and_trailers() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5;ext=1\r\nhello\r\n6\r\n world\r\n0\r\nX-Trailer: done\r\n\r\n";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.body_text(), "hello world");
    }

    #[test]
    fn parse_404() {
        let raw = b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\n\r\nnot found";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.status, 404);
        assert_eq!(res.reason, "Not Found");
        assert!(!res.is_success());
        assert_eq!(res.body_text(), "not found");
    }

    #[test]
    fn parse_redirect_with_location() {
        let raw = b"HTTP/1.1 301 Moved Permanently\r\nLocation: https://example.com/new\r\nContent-Length: 0\r\n\r\n";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.status, 301);
        assert!(res.is_redirect());
        assert_eq!(
            res.headers.get("Location"),
            Some("https://example.com/new")
        );
        assert!(res.body.is_empty());
    }

    #[test]
    fn headers_case_insensitive_and_multi_value() {
        let raw = b"HTTP/1.1 200 OK\r\nSet-Cookie: a=1\r\nset-cookie: b=2\r\nX-Custom: Yes\r\nContent-Length: 0\r\n\r\n";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.headers.get("SET-COOKIE"), Some("a=1"));
        assert_eq!(res.headers.get_all("Set-Cookie"), vec!["a=1", "b=2"]);
        assert_eq!(res.headers.get("x-custom"), Some("Yes"));
        assert_eq!(res.headers.get("missing"), None);
    }

    #[test]
    fn incomplete_content_length_body_errors() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort";
        assert_eq!(Response::parse(raw), Err(Error::Incomplete));
    }

    #[test]
    fn incomplete_headers_error() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n";
        assert_eq!(Response::parse(raw), Err(Error::Incomplete));
    }

    #[test]
    fn incomplete_chunked_body_errors() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhel";
        assert_eq!(Response::parse(raw), Err(Error::Incomplete));
        // Missing final 0 chunk / trailer terminator.
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n";
        assert_eq!(Response::parse(raw), Err(Error::Incomplete));
    }

    #[test]
    fn invalid_chunk_size_errors() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\nhello\r\n0\r\n\r\n";
        assert!(matches!(
            Response::parse(raw),
            Err(Error::InvalidChunk(_))
        ));
    }

    #[test]
    fn no_body_status_204_and_304() {
        let raw = b"HTTP/1.1 204 No Content\r\nContent-Length: 5\r\n\r\nhello";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.status, 204);
        assert!(res.body.is_empty());

        let raw = b"HTTP/1.1 304 Not Modified\r\nETag: \"abc\"\r\n\r\n";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.status, 304);
        assert!(res.body.is_empty());
        assert_eq!(res.headers.get("etag"), Some("\"abc\""));
    }

    #[test]
    fn body_without_length_is_rest_of_bytes() {
        let raw = b"HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\nclose-delimited body";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.body_text(), "close-delimited body");
    }

    #[test]
    fn extra_bytes_after_content_length_ignored() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhiHTTP/1.1 200 OK\r\n\r\n";
        let res = Response::parse(raw).unwrap();
        assert_eq!(res.body_text(), "hi");
    }

    #[test]
    fn bad_status_line_and_header_line_rejected() {
        assert!(matches!(
            Response::parse(b"HELLO\r\n\r\n"),
            Err(Error::InvalidStatusLine(_))
        ));
        assert!(matches!(
            Response::parse(b"HTTP/1.1 two-hundred OK\r\n\r\n"),
            Err(Error::InvalidStatusLine(_))
        ));
        assert!(matches!(
            Response::parse(b"HTTP/1.1 200 OK\r\nNoColonHere\r\n\r\n"),
            Err(Error::InvalidHeaderLine(_))
        ));
    }

    #[test]
    fn conflicting_content_length_rejected() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Length: 3\r\n\r\nhi!";
        assert!(matches!(
            Response::parse(raw),
            Err(Error::InvalidContentLength(_))
        ));
    }

    // ---- URL parser ----

    #[test]
    fn url_http_default_port() {
        let url = Url::parse("http://example.com/path/page").unwrap();
        assert_eq!(url.scheme, "http");
        assert_eq!(url.host, "example.com");
        assert_eq!(url.port, 80);
        assert!(!url.explicit_port);
        assert_eq!(url.path, "/path/page");
        assert_eq!(url.host_header(), "example.com");
        assert_eq!(url.request_target(), "/path/page");
    }

    #[test]
    fn url_https_explicit_port_query_fragment() {
        let url =
            Url::parse("https://example.com:8443/search?q=rust&page=2#results").unwrap();
        assert_eq!(url.port, 8443);
        assert!(url.explicit_port);
        assert!(url.is_https());
        assert_eq!(url.host_header(), "example.com:8443");
        assert_eq!(url.request_target(), "/search?q=rust&page=2");
        assert_eq!(url.fragment.as_deref(), Some("results"));
        assert_eq!(
            url.query_pairs().unwrap(),
            vec![
                ("q".to_string(), "rust".to_string()),
                ("page".to_string(), "2".to_string())
            ]
        );
    }

    #[test]
    fn url_https_default_port_and_empty_path() {
        let url = Url::parse("https://example.com").unwrap();
        assert_eq!(url.port, 443);
        assert_eq!(url.path, "/");
        assert_eq!(url.query, None);
    }

    #[test]
    fn url_ipv6_host() {
        let url = Url::parse("http://[::1]:8080/health").unwrap();
        assert_eq!(url.host, "[::1]");
        assert_eq!(url.port, 8080);
        assert_eq!(url.host_header(), "[::1]:8080");
    }

    #[test]
    fn invalid_urls_rejected() {
        assert!(Url::parse("example.com/no-scheme").is_err());
        assert!(Url::parse("ftp://example.com/file").is_err());
        assert!(Url::parse("http:///no-host").is_err());
        assert!(Url::parse("http://example.com:99999/").is_err());
        assert!(Url::parse("http://example.com:0/").is_err());
        assert!(Url::parse("http://example.com:abc/").is_err());
        assert!(Url::parse("http://user@example.com/").is_err());
        assert!(Url::parse("http://exa mple.com/").is_err());
    }

    // ---- Percent / query codecs ----

    #[test]
    fn percent_encode_unreserved_passthrough() {
        assert_eq!(percent_encode("abcXYZ019-_.~"), "abcXYZ019-_.~");
        assert_eq!(percent_encode("a b/c?d=e&f"), "a%20b%2Fc%3Fd%3De%26f");
        assert_eq!(percent_encode("é"), "%C3%A9");
    }

    #[test]
    fn percent_decode_roundtrip_and_plus() {
        assert_eq!(percent_decode_str("a%20b%2Fc").unwrap(), "a b/c");
        assert_eq!(percent_decode_str("%c3%a9").unwrap(), "é");
        // Plus is literal outside query strings.
        assert_eq!(percent_decode_str("a+b").unwrap(), "a+b");
        assert_eq!(
            percent_decode_str(&percent_encode("héllo wörld/42")).unwrap(),
            "héllo wörld/42"
        );
    }

    #[test]
    fn percent_decode_invalid_rejected() {
        assert!(percent_decode("%zz").is_err());
        assert!(percent_decode("%1").is_err());
        assert!(percent_decode("100%").is_err());
    }

    #[test]
    fn query_parse_plus_and_flag() {
        assert_eq!(
            parse_query("a=1&b=two+words&flag").unwrap(),
            vec![
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "two words".to_string()),
                ("flag".to_string(), "".to_string())
            ]
        );
        assert_eq!(parse_query("").unwrap(), Vec::<(String, String)>::new());
    }

    #[test]
    fn query_build_and_roundtrip() {
        let built = build_query(&[("a", "1"), ("b", "two words"), ("c", "x&y")]);
        assert_eq!(built, "a=1&b=two+words&c=x%26y");
        assert_eq!(
            parse_query(&built).unwrap(),
            vec![
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "two words".to_string()),
                ("c".to_string(), "x&y".to_string())
            ]
        );
    }

    #[test]
    fn url_to_request_end_to_end() {
        let url = Url::parse("http://example.com:8080/api/items?limit=10").unwrap();
        let bytes = RequestBuilder::get(&url.host_header(), &url.request_target())
            .unwrap()
            .build();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with(
            "GET /api/items?limit=10 HTTP/1.1\r\nHost: example.com:8080\r\n"
        ));
    }
}
