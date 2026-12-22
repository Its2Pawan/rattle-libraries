//! rattle-websocket — RFC 6455 WebSocket framing + handshake.
//!
//! Plain Rust (std only, zero external crates), written in a
//! Rattle Rust-dialect compatible style. Logic is tested with rustc;
//! it is NOT yet verified with the Rattle compiler.
//!
//! SHA-1 is included only because RFC 6455 requires it for the
//! handshake accept key. SHA-1 is broken for security purposes —
//! never use it for signatures, passwords, or integrity protection.
//!
//! No TLS: `wss://` needs a TLS layer underneath this crate.
//! This crate handles frames/messages/handshake bytes only; the
//! caller owns the TCP (or TLS) socket.

use std::fmt;

/// Errors returned by decoding / validation helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// RSV1/RSV2/RSV3 bit set without a negotiated extension.
    ReservedBitsSet,
    /// Unknown opcode value.
    InvalidOpcode(u8),
    /// Control frame (Close/Ping/Pong) with FIN = 0.
    FragmentedControlFrame,
    /// Control frame payload longer than 125 bytes.
    ControlFrameTooLarge,
    /// Payload length not encoded in the minimal form (RFC 6455 §5.2).
    NonMinimalLength,
    /// Payload length exceeds what this implementation accepts.
    PayloadTooLarge,
    /// Close frame payload of exactly 1 byte, or invalid UTF-8 reason.
    InvalidClosePayload,
    /// Completed text message is not valid UTF-8.
    InvalidUtf8,
    /// Continuation frame with no fragmented message in progress.
    UnexpectedContinuation,
    /// New data frame while a fragmented message is in progress.
    ExpectedContinuation,
    /// Invalid Base64 input.
    InvalidBase64,
    /// Handshake response is not HTTP 101 or accept key mismatches.
    InvalidHandshake(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ReservedBitsSet => write!(f, "RSV bits set without negotiated extension"),
            Error::InvalidOpcode(op) => write!(f, "invalid opcode: {}", op),
            Error::FragmentedControlFrame => write!(f, "control frame must not be fragmented"),
            Error::ControlFrameTooLarge => write!(f, "control frame payload exceeds 125 bytes"),
            Error::NonMinimalLength => write!(f, "payload length not minimally encoded"),
            Error::PayloadTooLarge => write!(f, "payload too large"),
            Error::InvalidClosePayload => write!(f, "invalid close payload"),
            Error::InvalidUtf8 => write!(f, "text message is not valid UTF-8"),
            Error::UnexpectedContinuation => {
                write!(f, "continuation frame with no message in progress")
            }
            Error::ExpectedContinuation => {
                write!(f, "new data frame during fragmented message")
            }
            Error::InvalidBase64 => write!(f, "invalid base64"),
            Error::InvalidHandshake(msg) => write!(f, "invalid handshake: {}", msg),
        }
    }
}

impl std::error::Error for Error {}

// ---------------------------------------------------------------- SHA-1

/// SHA-1 (FIPS 180-1). **Handshake use only** — see crate docs.
pub mod sha1 {
    /// Compute the 20-byte SHA-1 digest of `data`.
    pub fn sha1(data: &[u8]) -> [u8; 20] {
        let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];

        // Padding: 0x80, zeros, then 64-bit big-endian bit length.
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut msg = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
        msg.extend_from_slice(data);
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());

        for chunk in msg.chunks_exact(64) {
            let mut w = [0u32; 80];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    chunk[i * 4],
                    chunk[i * 4 + 1],
                    chunk[i * 4 + 2],
                    chunk[i * 4 + 3],
                ]);
            }
            for i in 16..80 {
                w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
            }

            let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
            for (i, &wi) in w.iter().enumerate() {
                let (f, k) = match i {
                    0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                    20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                    40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                    _ => (b ^ c ^ d, 0xCA62C1D6),
                };
                let tmp = a
                    .rotate_left(5)
                    .wrapping_add(f)
                    .wrapping_add(e)
                    .wrapping_add(k)
                    .wrapping_add(wi);
                e = d;
                d = c;
                c = b.rotate_left(30);
                b = a;
                a = tmp;
            }
            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
        }

        let mut out = [0u8; 20];
        for (i, word) in h.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    /// Lowercase hex digest, handy for tests/logging.
    pub fn sha1_hex(data: &[u8]) -> String {
        let digest = sha1(data);
        let mut s = String::with_capacity(40);
        for byte in digest {
            s.push_str(&format!("{:02x}", byte));
        }
        s
    }
}

// ---------------------------------------------------------------- Base64

/// Base64 (RFC 4648, standard alphabet, with padding).
pub mod base64 {
    use super::Error;

    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    /// Encode bytes to a padded Base64 string.
    pub fn encode(data: &[u8]) -> String {
        let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
        for chunk in data.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = *chunk.get(1).unwrap_or(&0) as u32;
            let b2 = *chunk.get(2).unwrap_or(&0) as u32;
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(ALPHABET[(n >> 18) as usize & 63] as char);
            out.push(ALPHABET[(n >> 12) as usize & 63] as char);
            if chunk.len() > 1 {
                out.push(ALPHABET[(n >> 6) as usize & 63] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(ALPHABET[n as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    fn value(byte: u8) -> Result<u32, Error> {
        match byte {
            b'A'..=b'Z' => Ok((byte - b'A') as u32),
            b'a'..=b'z' => Ok((byte - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((byte - b'0' + 52) as u32),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(Error::InvalidBase64),
        }
    }

    /// Decode a padded Base64 string. Strict: length must be a multiple
    /// of 4, padding only as a correct final `=`/`==`, no whitespace.
    pub fn decode(input: &str) -> Result<Vec<u8>, Error> {
        let bytes = input.as_bytes();
        if bytes.is_empty() {
            return Ok(Vec::new());
        }
        if bytes.len() % 4 != 0 {
            return Err(Error::InvalidBase64);
        }
        let padding = if bytes[bytes.len() - 1] == b'=' {
            if bytes[bytes.len() - 2] == b'=' {
                2
            } else {
                1
            }
        } else {
            0
        };
        // Any '=' before the final padding run is invalid.
        for &b in &bytes[..bytes.len() - padding] {
            if b == b'=' {
                return Err(Error::InvalidBase64);
            }
        }
        // Non-zero trailing bits in the last data char are non-canonical:
        // reject so e.g. "Zh==" (should be "Zg==" for "f") fails.
        if padding == 2 && value(bytes[bytes.len() - 3])? & 0x0F != 0 {
            return Err(Error::InvalidBase64);
        }
        if padding == 1 && value(bytes[bytes.len() - 2])? & 0x03 != 0 {
            return Err(Error::InvalidBase64);
        }

        let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
        for (idx, chunk) in bytes.chunks_exact(4).enumerate() {
            let is_last = (idx + 1) * 4 == bytes.len();
            let pad_here = if is_last { padding } else { 0 };
            let v0 = value(chunk[0])?;
            let v1 = value(chunk[1])?;
            let v2 = if pad_here == 2 { 0 } else { value(chunk[2])? };
            let v3 = if pad_here >= 1 { 0 } else { value(chunk[3])? };
            let n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
            out.push((n >> 16) as u8);
            if pad_here < 2 {
                out.push((n >> 8) as u8);
            }
            if pad_here < 1 {
                out.push(n as u8);
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- Frames

/// RFC 6455 opcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    Continuation,
    Text,
    Binary,
    Close,
    Ping,
    Pong,
}

impl Opcode {
    pub fn to_u8(self) -> u8 {
        match self {
            Opcode::Continuation => 0x0,
            Opcode::Text => 0x1,
            Opcode::Binary => 0x2,
            Opcode::Close => 0x8,
            Opcode::Ping => 0x9,
            Opcode::Pong => 0xA,
        }
    }

    pub fn from_u8(value: u8) -> Result<Opcode, Error> {
        match value {
            0x0 => Ok(Opcode::Continuation),
            0x1 => Ok(Opcode::Text),
            0x2 => Ok(Opcode::Binary),
            0x8 => Ok(Opcode::Close),
            0x9 => Ok(Opcode::Ping),
            0xA => Ok(Opcode::Pong),
            other => Err(Error::InvalidOpcode(other)),
        }
    }

    pub fn is_control(self) -> bool {
        matches!(self, Opcode::Close | Opcode::Ping | Opcode::Pong)
    }
}

/// One WebSocket frame (payload already unmasked when decoded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub fin: bool,
    pub opcode: Opcode,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn new(opcode: Opcode, payload: Vec<u8>) -> Frame {
        Frame { fin: true, opcode, payload }
    }
    pub fn text(text: &str) -> Frame {
        Frame::new(Opcode::Text, text.as_bytes().to_vec())
    }
    pub fn binary(payload: Vec<u8>) -> Frame {
        Frame::new(Opcode::Binary, payload)
    }
    pub fn ping(payload: Vec<u8>) -> Frame {
        Frame::new(Opcode::Ping, payload)
    }
    pub fn pong(payload: Vec<u8>) -> Frame {
        Frame::new(Opcode::Pong, payload)
    }
    pub fn close(code: u16, reason: &str) -> Result<Frame, Error> {
        Ok(Frame::new(Opcode::Close, build_close_payload(code, reason)?))
    }
}

fn encode_frame(frame: &Frame, mask_key: Option<[u8; 4]>) -> Vec<u8> {
    let len = frame.payload.len();
    let mut out = Vec::with_capacity(len + 14);
    out.push(if frame.fin { 0x80 } else { 0x00 } | frame.opcode.to_u8());
    let mask_bit: u8 = if mask_key.is_some() { 0x80 } else { 0x00 };
    if len <= 125 {
        out.push(mask_bit | len as u8);
    } else if len <= 0xFFFF {
        out.push(mask_bit | 126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(mask_bit | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    match mask_key {
        Some(key) => {
            out.extend_from_slice(&key);
            for (i, byte) in frame.payload.iter().enumerate() {
                out.push(byte ^ key[i % 4]);
            }
        }
        None => out.extend_from_slice(&frame.payload),
    }
    out
}

/// Encode a client→server frame. Masking is mandatory for clients
/// (RFC 6455 §5.3); `mask_key` must be unpredictable per frame —
/// the caller supplies randomness (this crate has no RNG).
pub fn encode_client_frame(frame: &Frame, mask_key: [u8; 4]) -> Vec<u8> {
    encode_frame(frame, Some(mask_key))
}

/// Encode a server→client frame (never masked).
pub fn encode_server_frame(frame: &Frame) -> Vec<u8> {
    encode_frame(frame, None)
}

/// Decode one frame from the front of `data`.
///
/// Returns `Ok(None)` when `data` holds an incomplete frame (read more
/// bytes and retry), `Ok(Some((frame, consumed)))` on success — any
/// bytes after `consumed` belong to the next frame — and `Err(..)` on
/// a protocol violation (RSV bits, bad opcode, fragmented/oversized
/// control frame, non-minimal length, 1-byte close payload).
pub fn decode_frame(data: &[u8]) -> Result<Option<(Frame, usize)>, Error> {
    if data.len() < 2 {
        return Ok(None);
    }
    let b0 = data[0];
    let b1 = data[1];
    let fin = b0 & 0x80 != 0;
    if b0 & 0x70 != 0 {
        return Err(Error::ReservedBitsSet);
    }
    let opcode = Opcode::from_u8(b0 & 0x0F)?;
    let masked = b1 & 0x80 != 0;
    let len_code = b1 & 0x7F;

    let mut offset = 2usize;
    let payload_len: u64 = match len_code {
        126 => {
            if data.len() < offset + 2 {
                return Ok(None);
            }
            let v = u16::from_be_bytes([data[offset], data[offset + 1]]) as u64;
            offset += 2;
            if v < 126 {
                return Err(Error::NonMinimalLength);
            }
            v
        }
        127 => {
            if data.len() < offset + 8 {
                return Ok(None);
            }
            let mut buf = [0u8; 8];
            buf.copy_from_slice(&data[offset..offset + 8]);
            let v = u64::from_be_bytes(buf);
            offset += 8;
            if v & (1u64 << 63) != 0 {
                // RFC 6455: most significant bit must be 0.
                return Err(Error::PayloadTooLarge);
            }
            if v < 65536 {
                return Err(Error::NonMinimalLength);
            }
            v
        }
        v => v as u64,
    };

    if opcode.is_control() {
        if !fin {
            return Err(Error::FragmentedControlFrame);
        }
        if payload_len > 125 {
            return Err(Error::ControlFrameTooLarge);
        }
    }
    if payload_len > usize::MAX as u64 {
        return Err(Error::PayloadTooLarge);
    }
    let payload_len = payload_len as usize;

    let mask_key = if masked {
        if data.len() < offset + 4 {
            return Ok(None);
        }
        let key = [data[offset], data[offset + 1], data[offset + 2], data[offset + 3]];
        offset += 4;
        Some(key)
    } else {
        None
    };

    if data.len() < offset + payload_len {
        return Ok(None);
    }
    let mut payload = data[offset..offset + payload_len].to_vec();
    if let Some(key) = mask_key {
        for (i, byte) in payload.iter_mut().enumerate() {
            *byte ^= key[i % 4];
        }
    }
    if opcode == Opcode::Close && payload.len() == 1 {
        return Err(Error::InvalidClosePayload);
    }
    Ok(Some((Frame { fin, opcode, payload }, offset + payload_len)))
}

// ---------------------------------------------------------------- Messages

/// Event produced by [`MessageAssembler::push`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssemblerEvent {
    /// A complete (possibly reassembled) text/binary message.
    Message { opcode: Opcode, payload: Vec<u8> },
    /// A control frame, delivered immediately even mid-fragmentation.
    /// Caller should reply to Ping with Pong carrying the same payload.
    Control(Frame),
}

/// Reassembles fragmented messages (RFC 6455 §5.4). Control frames may
/// arrive between fragments and are passed through as events.
#[derive(Debug, Default)]
pub struct MessageAssembler {
    in_progress: Option<(Opcode, Vec<u8>)>,
}

impl MessageAssembler {
    pub fn new() -> MessageAssembler {
        MessageAssembler { in_progress: None }
    }

    /// Feed one decoded frame. Returns an event when a message
    /// completes or a control frame arrives, `Ok(None)` while a
    /// fragmented message is still incomplete.
    pub fn push(&mut self, frame: Frame) -> Result<Option<AssemblerEvent>, Error> {
        if frame.opcode.is_control() {
            return Ok(Some(AssemblerEvent::Control(frame)));
        }
        match frame.opcode {
            Opcode::Text | Opcode::Binary => {
                if self.in_progress.is_some() {
                    return Err(Error::ExpectedContinuation);
                }
                if frame.fin {
                    Self::complete(frame.opcode, frame.payload)
                } else {
                    self.in_progress = Some((frame.opcode, frame.payload));
                    Ok(None)
                }
            }
            Opcode::Continuation => {
                let (opcode, mut payload) =
                    self.in_progress.take().ok_or(Error::UnexpectedContinuation)?;
                payload.extend_from_slice(&frame.payload);
                if frame.fin {
                    Self::complete(opcode, payload)
                } else {
                    self.in_progress = Some((opcode, payload));
                    Ok(None)
                }
            }
            // Control opcodes handled above.
            _ => unreachable!(),
        }
    }

    fn complete(opcode: Opcode, payload: Vec<u8>) -> Result<Option<AssemblerEvent>, Error> {
        if opcode == Opcode::Text && std::str::from_utf8(&payload).is_err() {
            return Err(Error::InvalidUtf8);
        }
        Ok(Some(AssemblerEvent::Message { opcode, payload }))
    }
}

// ---------------------------------------------------------------- Close

/// Build a close frame payload: 2-byte big-endian status code + UTF-8
/// reason. Total must fit a control frame (≤125 bytes).
pub fn build_close_payload(code: u16, reason: &str) -> Result<Vec<u8>, Error> {
    if 2 + reason.len() > 125 {
        return Err(Error::ControlFrameTooLarge);
    }
    let mut payload = Vec::with_capacity(2 + reason.len());
    payload.extend_from_slice(&code.to_be_bytes());
    payload.extend_from_slice(reason.as_bytes());
    Ok(payload)
}

/// Parse a close payload. Empty payload → `Ok(None)` (no status code,
/// RFC 6455 code 1005 semantics). 1-byte payload or non-UTF-8 reason
/// is an error.
pub fn parse_close_payload(payload: &[u8]) -> Result<Option<(u16, String)>, Error> {
    if payload.is_empty() {
        return Ok(None);
    }
    if payload.len() == 1 {
        return Err(Error::InvalidClosePayload);
    }
    let code = u16::from_be_bytes([payload[0], payload[1]]);
    let reason =
        String::from_utf8(payload[2..].to_vec()).map_err(|_| Error::InvalidClosePayload)?;
    Ok(Some((code, reason)))
}

// ---------------------------------------------------------------- Handshake

/// RFC 6455 magic GUID concatenated with the client key.
pub const WEBSOCKET_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Compute `Sec-WebSocket-Accept` for a client's `Sec-WebSocket-Key`:
/// `base64(sha1(key + GUID))`. (SHA-1 here is a protocol constant
/// check, not a security mechanism.)
pub fn accept_key(client_key: &str) -> String {
    let mut input = String::with_capacity(client_key.len() + WEBSOCKET_GUID.len());
    input.push_str(client_key.trim());
    input.push_str(WEBSOCKET_GUID);
    base64::encode(&sha1::sha1(input.as_bytes()))
}

/// Build a client key from 16 random bytes (caller supplies randomness).
pub fn client_key_from_bytes(bytes: [u8; 16]) -> String {
    base64::encode(&bytes)
}

/// Build the client's HTTP Upgrade request. `path` e.g. `/chat`,
/// `host` e.g. `example.com` or `example.com:8080`, `key` from
/// [`client_key_from_bytes`].
pub fn build_client_handshake(host: &str, path: &str, key: &str) -> String {
    format!(
        "GET {} HTTP/1.1\r\n\
         Host: {}\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Key: {}\r\n\
         Sec-WebSocket-Version: 13\r\n\
         \r\n",
        path, host, key
    )
}

/// Build the server's `101 Switching Protocols` response for a client key.
pub fn build_server_handshake(client_key: &str) -> String {
    format!(
        "HTTP/1.1 101 Switching Protocols\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n\
         \r\n",
        accept_key(client_key)
    )
}

/// Validate a server handshake response against the key we sent:
/// status must be 101 and `Sec-WebSocket-Accept` must match
/// [`accept_key`]. Header names are matched case-insensitively.
pub fn validate_server_response(response: &str, client_key: &str) -> Result<(), Error> {
    let mut lines = response.lines();
    let status_line = lines.next().unwrap_or("");
    let mut parts = status_line.split_whitespace();
    let _version = parts.next().unwrap_or("");
    let status = parts.next().unwrap_or("");
    if status != "101" {
        return Err(Error::InvalidHandshake(format!(
            "expected HTTP 101, got status line: {}",
            status_line
        )));
    }
    let expected = accept_key(client_key);
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("sec-websocket-accept") {
                if value.trim() == expected {
                    return Ok(());
                }
                return Err(Error::InvalidHandshake(
                    "Sec-WebSocket-Accept mismatch".to_string(),
                ));
            }
        }
    }
    Err(Error::InvalidHandshake(
        "missing Sec-WebSocket-Accept header".to_string(),
    ))
}

// ---------------------------------------------------------------- Tests

#[cfg(test)]
mod tests {
    use super::*;

    // ---- SHA-1 official vectors ----
    #[test]
    fn sha1_abc() {
        assert_eq!(
            sha1::sha1_hex(b"abc"),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
    }

    #[test]
    fn sha1_empty() {
        assert_eq!(
            sha1::sha1_hex(b""),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
    }

    #[test]
    fn sha1_long_string() {
        // FIPS 180-1 example: 56-char string (crosses padding boundary).
        assert_eq!(
            sha1::sha1_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    #[test]
    fn sha1_million_a() {
        let data = vec![b'a'; 1_000_000];
        assert_eq!(
            sha1::sha1_hex(&data),
            "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
        );
    }

    // ---- Base64 RFC 4648 vectors ----
    #[test]
    fn base64_rfc4648_encode() {
        assert_eq!(base64::encode(b""), "");
        assert_eq!(base64::encode(b"f"), "Zg==");
        assert_eq!(base64::encode(b"fo"), "Zm8=");
        assert_eq!(base64::encode(b"foo"), "Zm9v");
        assert_eq!(base64::encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64::encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64::encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn base64_rfc4648_decode() {
        assert_eq!(base64::decode("").unwrap(), b"");
        assert_eq!(base64::decode("Zg==").unwrap(), b"f");
        assert_eq!(base64::decode("Zm8=").unwrap(), b"fo");
        assert_eq!(base64::decode("Zm9v").unwrap(), b"foo");
        assert_eq!(base64::decode("Zm9vYmFy").unwrap(), b"foobar");
    }

    #[test]
    fn base64_round_trip_all_bytes() {
        let data: Vec<u8> = (0u16..=255).map(|v| v as u8).collect();
        let encoded = base64::encode(&data);
        assert_eq!(base64::decode(&encoded).unwrap(), data);
    }

    #[test]
    fn base64_invalid_padding() {
        assert!(base64::decode("Zg=").is_err()); // length not multiple of 4
        assert!(base64::decode("Z===").is_err()); // '=' in data area
        assert!(base64::decode("Zg=a").is_err()); // '=' mid-string
        assert!(base64::decode("====").is_err());
        assert!(base64::decode("Zh==").is_err()); // non-canonical trailing bits
        assert!(base64::decode("Zm9=").is_err()); // non-canonical trailing bits
        assert!(base64::decode("Zm9v!bcd").is_err()); // illegal char
        assert!(base64::decode("Zm9v YmFy").is_err()); // whitespace rejected
    }

    // ---- Handshake ----
    #[test]
    fn handshake_rfc6455_example() {
        assert_eq!(
            accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn client_handshake_request_shape() {
        let key = client_key_from_bytes([1u8; 16]);
        let req = build_client_handshake("example.com", "/chat", &key);
        assert!(req.starts_with("GET /chat HTTP/1.1\r\n"));
        assert!(req.contains("Host: example.com\r\n"));
        assert!(req.contains("Upgrade: websocket\r\n"));
        assert!(req.contains("Connection: Upgrade\r\n"));
        assert!(req.contains(&format!("Sec-WebSocket-Key: {}\r\n", key)));
        assert!(req.contains("Sec-WebSocket-Version: 13\r\n"));
        assert!(req.ends_with("\r\n\r\n"));
        // Key decodes back to the 16 source bytes.
        assert_eq!(base64::decode(&key).unwrap(), vec![1u8; 16]);
    }

    #[test]
    fn server_response_validation_ok() {
        let key = "dGhlIHNhbXBsZSBub25jZQ==";
        let resp = build_server_handshake(key);
        assert!(validate_server_response(&resp, key).is_ok());
        // Case-insensitive header name.
        let lower = resp.replace("Sec-WebSocket-Accept", "sec-websocket-accept");
        assert!(validate_server_response(&lower, key).is_ok());
    }

    #[test]
    fn server_response_validation_rejects() {
        let key = "dGhlIHNhbXBsZSBub25jZQ==";
        assert!(validate_server_response("HTTP/1.1 200 OK\r\n\r\n", key).is_err());
        let bad_accept = "HTTP/1.1 101 Switching Protocols\r\n\
                          Upgrade: websocket\r\n\
                          Sec-WebSocket-Accept: AAAAAAAAAAAAAAAAAAAAAAAAAAA=\r\n\r\n";
        assert!(validate_server_response(bad_accept, key).is_err());
        let missing = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n";
        assert!(validate_server_response(missing, key).is_err());
    }

    // ---- Frames: RFC 6455 examples ----
    #[test]
    fn masked_hello_rfc6455_decode() {
        // RFC 6455 §5.7: masked single-frame text "Hello".
        let bytes = [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
        let (frame, consumed) = decode_frame(&bytes).unwrap().unwrap();
        assert!(frame.fin);
        assert_eq!(frame.opcode, Opcode::Text);
        assert_eq!(frame.payload, b"Hello");
        assert_eq!(consumed, bytes.len());
    }

    #[test]
    fn unmasked_server_hello_exact_bytes() {
        // RFC 6455 §5.7: unmasked single-frame text "Hello".
        let bytes = encode_server_frame(&Frame::text("Hello"));
        assert_eq!(bytes, vec![0x81, 0x05, b'H', b'e', b'l', b'l', b'o']);
    }

    #[test]
    fn client_masking_round_trip() {
        let frame = Frame::text("Hello");
        let bytes = encode_client_frame(&frame, [0x37, 0xfa, 0x21, 0x3d]);
        assert_eq!(
            bytes,
            vec![0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]
        );
        let (decoded, _) = decode_frame(&bytes).unwrap().unwrap();
        assert_eq!(decoded, frame);
    }

    #[test]
    fn incomplete_frame_is_none() {
        assert_eq!(decode_frame(&[]).unwrap(), None);
        assert_eq!(decode_frame(&[0x81]).unwrap(), None);
        assert_eq!(decode_frame(&[0x81, 0x05, b'H', b'e']).unwrap(), None);
        // Masked but mask key incomplete.
        assert_eq!(decode_frame(&[0x81, 0x85, 0x37]).unwrap(), None);
        // 126 length header incomplete.
        assert_eq!(decode_frame(&[0x82, 0x7e, 0x01]).unwrap(), None);
        // 127 length header incomplete.
        assert_eq!(decode_frame(&[0x82, 0x7f, 0, 0, 0]).unwrap(), None);
    }

    #[test]
    fn two_frames_in_one_buffer() {
        let mut buf = encode_server_frame(&Frame::text("one"));
        let first_len = buf.len();
        buf.extend_from_slice(&encode_server_frame(&Frame::text("two")));
        let (f1, consumed) = decode_frame(&buf).unwrap().unwrap();
        assert_eq!(f1.payload, b"one");
        assert_eq!(consumed, first_len);
        let (f2, _) = decode_frame(&buf[consumed..]).unwrap().unwrap();
        assert_eq!(f2.payload, b"two");
    }

    #[test]
    fn length_126_round_trip() {
        let payload = vec![0xABu8; 300];
        let frame = Frame::binary(payload);
        let bytes = encode_server_frame(&frame);
        assert_eq!(bytes[1], 126);
        assert_eq!(&bytes[2..4], &[0x01, 0x2c]); // 300 big-endian
        let (decoded, consumed) = decode_frame(&bytes).unwrap().unwrap();
        assert_eq!(decoded, frame);
        assert_eq!(consumed, bytes.len());
        // Boundary: exactly 126 and exactly 65535.
        for size in [126usize, 65535] {
            let f = Frame::binary(vec![7u8; size]);
            let b = encode_client_frame(&f, [9, 8, 7, 6]);
            assert_eq!(decode_frame(&b).unwrap().unwrap().0, f);
        }
    }

    #[test]
    fn length_127_round_trip() {
        let payload: Vec<u8> = (0..70000u32).map(|i| (i % 251) as u8).collect();
        let frame = Frame::binary(payload);
        let bytes = encode_server_frame(&frame);
        assert_eq!(bytes[1], 127);
        assert_eq!(&bytes[2..10], &70000u64.to_be_bytes());
        let (decoded, consumed) = decode_frame(&bytes).unwrap().unwrap();
        assert_eq!(decoded, frame);
        assert_eq!(consumed, bytes.len());
    }

    #[test]
    fn length_125_boundary() {
        let frame = Frame::binary(vec![1u8; 125]);
        let bytes = encode_server_frame(&frame);
        assert_eq!(bytes[1], 125);
        assert_eq!(decode_frame(&bytes).unwrap().unwrap().0, frame);
    }

    #[test]
    fn rsv_bits_rejected() {
        assert_eq!(
            decode_frame(&[0xC1, 0x00]),
            Err(Error::ReservedBitsSet) // RSV1
        );
        assert_eq!(decode_frame(&[0xA1, 0x00]), Err(Error::ReservedBitsSet)); // RSV2
        assert_eq!(decode_frame(&[0x91, 0x00]), Err(Error::ReservedBitsSet)); // RSV3
    }

    #[test]
    fn invalid_opcode_rejected() {
        assert_eq!(decode_frame(&[0x83, 0x00]), Err(Error::InvalidOpcode(3)));
        assert_eq!(decode_frame(&[0x8B, 0x00]), Err(Error::InvalidOpcode(11)));
    }

    #[test]
    fn control_frame_rules() {
        // Fragmented ping (FIN=0) is illegal.
        assert_eq!(
            decode_frame(&[0x09, 0x00]),
            Err(Error::FragmentedControlFrame)
        );
        // Ping with 126-byte payload is illegal.
        let mut bytes = vec![0x89, 126, 0x00, 0x7e];
        bytes.extend_from_slice(&[0u8; 126]);
        assert_eq!(decode_frame(&bytes), Err(Error::ControlFrameTooLarge));
        // Ping with exactly 125 bytes is fine.
        let ping = Frame::ping(vec![3u8; 125]);
        let encoded = encode_server_frame(&ping);
        assert_eq!(decode_frame(&encoded).unwrap().unwrap().0, ping);
    }

    #[test]
    fn non_minimal_length_rejected() {
        // 126 form used for a 5-byte payload.
        let mut bytes = vec![0x81, 126, 0x00, 0x05];
        bytes.extend_from_slice(b"Hello");
        assert_eq!(decode_frame(&bytes), Err(Error::NonMinimalLength));
        // 127 form used for a 300-byte payload.
        let mut bytes = vec![0x82, 127];
        bytes.extend_from_slice(&300u64.to_be_bytes());
        bytes.extend_from_slice(&[0u8; 300]);
        assert_eq!(decode_frame(&bytes), Err(Error::NonMinimalLength));
    }

    #[test]
    fn ping_pong_round_trip() {
        for frame in [Frame::ping(b"abc".to_vec()), Frame::pong(b"abc".to_vec())] {
            let bytes = encode_client_frame(&frame, [1, 2, 3, 4]);
            let (decoded, _) = decode_frame(&bytes).unwrap().unwrap();
            assert_eq!(decoded, frame);
            assert!(decoded.opcode.is_control());
        }
    }

    // ---- Fragmentation / assembler ----
    #[test]
    fn fragmentation_assembly() {
        // RFC 6455 §5.7 fragmented "Hello": Hel + lo.
        let mut asm = MessageAssembler::new();
        let first = Frame { fin: false, opcode: Opcode::Text, payload: b"Hel".to_vec() };
        assert_eq!(asm.push(first).unwrap(), None);
        let second = Frame { fin: true, opcode: Opcode::Continuation, payload: b"lo".to_vec() };
        assert_eq!(
            asm.push(second).unwrap(),
            Some(AssemblerEvent::Message { opcode: Opcode::Text, payload: b"Hello".to_vec() })
        );
    }

    #[test]
    fn control_frame_between_fragments() {
        let mut asm = MessageAssembler::new();
        let first = Frame { fin: false, opcode: Opcode::Binary, payload: vec![1, 2] };
        assert_eq!(asm.push(first).unwrap(), None);
        // Ping arrives mid-message: delivered immediately.
        let ping = Frame::ping(b"hi".to_vec());
        assert_eq!(
            asm.push(ping.clone()).unwrap(),
            Some(AssemblerEvent::Control(ping))
        );
        let last = Frame { fin: true, opcode: Opcode::Continuation, payload: vec![3] };
        assert_eq!(
            asm.push(last).unwrap(),
            Some(AssemblerEvent::Message { opcode: Opcode::Binary, payload: vec![1, 2, 3] })
        );
    }

    #[test]
    fn assembler_errors() {
        let mut asm = MessageAssembler::new();
        let stray = Frame { fin: true, opcode: Opcode::Continuation, payload: vec![] };
        assert_eq!(asm.push(stray), Err(Error::UnexpectedContinuation));

        let mut asm = MessageAssembler::new();
        let first = Frame { fin: false, opcode: Opcode::Text, payload: b"a".to_vec() };
        assert_eq!(asm.push(first).unwrap(), None);
        assert_eq!(asm.push(Frame::text("b")), Err(Error::ExpectedContinuation));
    }

    #[test]
    fn assembler_rejects_invalid_utf8_text() {
        let mut asm = MessageAssembler::new();
        let bad = Frame::new(Opcode::Text, vec![0xFF, 0xFE]);
        assert_eq!(asm.push(bad), Err(Error::InvalidUtf8));
        // Same bytes as binary are fine.
        let ok = Frame::binary(vec![0xFF, 0xFE]);
        assert!(matches!(
            asm.push(ok).unwrap(),
            Some(AssemblerEvent::Message { opcode: Opcode::Binary, .. })
        ));
    }

    #[test]
    fn unfragmented_message_event() {
        let mut asm = MessageAssembler::new();
        assert_eq!(
            asm.push(Frame::text("hi")).unwrap(),
            Some(AssemblerEvent::Message { opcode: Opcode::Text, payload: b"hi".to_vec() })
        );
    }

    // ---- Close ----
    #[test]
    fn close_payload_round_trip() {
        let payload = build_close_payload(1000, "bye").unwrap();
        assert_eq!(payload, vec![0x03, 0xE8, b'b', b'y', b'e']);
        assert_eq!(
            parse_close_payload(&payload).unwrap(),
            Some((1000, "bye".to_string()))
        );
        assert_eq!(parse_close_payload(&[]).unwrap(), None);
        assert_eq!(
            parse_close_payload(&build_close_payload(1001, "").unwrap()).unwrap(),
            Some((1001, String::new()))
        );
    }

    #[test]
    fn close_payload_invalid() {
        assert_eq!(parse_close_payload(&[0x03]), Err(Error::InvalidClosePayload));
        assert_eq!(
            parse_close_payload(&[0x03, 0xE8, 0xFF]),
            Err(Error::InvalidClosePayload)
        );
        // Reason too long for a control frame.
        assert_eq!(
            build_close_payload(1000, &"x".repeat(124)),
            Err(Error::ControlFrameTooLarge)
        );
        // 1-byte close payload rejected at frame decode too.
        assert_eq!(
            decode_frame(&[0x88, 0x01, 0x03]),
            Err(Error::InvalidClosePayload)
        );
    }

    #[test]
    fn close_frame_round_trip() {
        let frame = Frame::close(1000, "going away").unwrap();
        let bytes = encode_client_frame(&frame, [5, 6, 7, 8]);
        let (decoded, _) = decode_frame(&bytes).unwrap().unwrap();
        assert_eq!(decoded.opcode, Opcode::Close);
        assert_eq!(
            parse_close_payload(&decoded.payload).unwrap(),
            Some((1000, "going away".to_string()))
        );
    }
}
