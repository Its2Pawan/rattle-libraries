# rattle-websocket

![RFC 6455](https://img.shields.io/badge/RFC-6455-blue)
![std only](https://img.shields.io/badge/dependencies-std%20only%2C%20zero%20crates-green)
![tests](https://img.shields.io/badge/tests-rustc%20verified-brightgreen)
![status](https://img.shields.io/badge/Rattle-not%20yet%20verified-orange)

WebSocket framing and handshake for [Rattle](https://github.com/anthropics/rattle)
(Rust-like verified language, research preview), whose standard library has
TCP/UDP sockets but no WebSocket, TLS, HTTP, or JSON yet.

**Author:** Its2Pawan

## Status

> Logic tested with rustc; not yet verified with Rattle compiler.
> SHA-1 only for RFC6455 handshake, not for security.
> No TLS (wss needs TLS layer).

Plain Rust (std only, **zero external crates**), written in a Rattle
Rust-dialect compatible style and compiled/tested with `rustc 1.75`.
No claim of Rattle verification is made until the Rattle compiler can
build it.

### About the bundled SHA-1

SHA-1 is included **only** because RFC 6455 requires
`base64(sha1(client_key + GUID))` for the `Sec-WebSocket-Accept`
handshake header. SHA-1 is broken for security purposes — never use
`sha1` from this crate for signatures, passwords, tokens, or integrity
protection.

### No TLS

This crate handles handshake bytes, frames, and message reassembly.
The caller owns the socket. `ws://` works over a plain TCP socket;
`wss://` additionally needs a TLS layer underneath, which this crate
does not provide.

## API

```rust
use rattle_websocket::{
    accept_key, build_client_handshake, validate_server_response,
    encode_client_frame, encode_server_frame, decode_frame,
    Frame, Opcode, MessageAssembler, AssemblerEvent,
    build_close_payload, parse_close_payload,
};

// --- Handshake (client) ---
let key = rattle_websocket::client_key_from_bytes([/* 16 random bytes */ 0; 16]);
let request = build_client_handshake("example.com", "/chat", &key);
// send `request` over TCP, read the response, then:
validate_server_response(&response_text, &key)?; // checks 101 + accept

// --- Handshake (server) ---
let accept = accept_key("dGhlIHNhbXBsZSBub25jZQ==");
assert_eq!(accept, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="); // RFC 6455 example

// --- Frames ---
let wire = encode_client_frame(&Frame::text("Hello"), [0x37, 0xfa, 0x21, 0x3d]);
let reply = encode_server_frame(&Frame::text("Hello")); // unmasked

match decode_frame(&incoming)? {
    None => { /* incomplete frame: read more bytes, retry */ }
    Some((frame, consumed)) => { /* handle frame, keep bytes after `consumed` */ }
}

// --- Fragmented messages + control frames ---
let mut assembler = MessageAssembler::new();
match assembler.push(frame)? {
    Some(AssemblerEvent::Message { opcode, payload }) => { /* complete message */ }
    Some(AssemblerEvent::Control(frame)) => { /* Ping -> reply Pong, Close -> echo */ }
    None => { /* fragment stored, waiting for continuation */ }
}

// --- Close ---
let payload = build_close_payload(1000, "bye")?;
let (code, reason) = parse_close_payload(&payload)?.unwrap();
```

### Modules

- `rattle_websocket::sha1` — `sha1(data) -> [u8; 20]`, `sha1_hex(data)`.
  Handshake use only (see above).
- `rattle_websocket::base64` — RFC 4648 `encode` / `decode` with strict
  padding validation (canonical trailing bits enforced).

### Protocol rules enforced on decode

- RSV1–RSV3 set → error (no extensions negotiated).
- Unknown opcode → error.
- Control frames (Close/Ping/Pong): FIN required, payload ≤ 125 bytes.
- Payload lengths 125 / 126 (16-bit) / 127 (64-bit), minimal encoding
  required, 64-bit length MSB must be 0.
- Masked payloads are unmasked; client encoding always masks, server
  encoding never does.
- 1-byte close payload → error; completed text messages must be UTF-8.
- Incomplete input → `Ok(None)`, never a partial frame.

## Example

See [`examples/basic.rs`](examples/basic.rs): handshake accept,
client request build, server response validation, masked frame
encode/decode, and message assembly.

## Tests

Official vectors included: SHA-1 (`"abc"`, `""`, FIPS long string,
1,000,000 × `"a"`), Base64 RFC 4648 (`""`, `"f"` → `Zg==`, `"fo"` →
`Zm8=`, `"foo"` → `Zm9v`, `"foobar"` → `Zm9vYmFy`), RFC 6455 masked
`"Hello"` frame bytes and handshake example, 126/127 length
round-trips, fragmentation, ping/pong/close, incomplete frames.

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-ws-test
/tmp/rattle-ws-test
```

## Bazel

```python
rattle_library(
    name = "rattle-websocket",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
)
```

## License

MIT — collected/built by Its2Pawan for the Rattle libraries monorepo.
