# WebSocket RFC 6455 Framing and Handshake for the Rattle Language — rattle-websocket

![RFC 6455](https://img.shields.io/badge/RFC-6455-blue)
![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-33%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

**rattle-websocket is an RFC 6455 WebSocket frame codec and handshake library for the Rattle language — client masking, fragmentation, ping/pong/close, and the `Sec-WebSocket-Accept` key, std-only with zero external crates.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle), whose std has TCP/UDP sockets but no WebSocket yet. The caller owns the socket.

> **Unofficial, not affiliated with Anthropic.** Logic tested with `rustc` (plain Rust, std only, 33 tests); **not yet compiled or verified with the Rattle compiler.** No TLS: `ws://` works over plain TCP, `wss://` needs a TLS layer underneath (rattle-tls is design-only). Bundled SHA-1 exists **only** for the RFC 6455 handshake — never use it for security.

## Install rattle-websocket

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-websocket

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-websocket

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-websocket
```

## Features

- Client + server handshake: `build_client_handshake`, `validate_server_response` (checks 101 + accept), `accept_key`, `client_key_from_bytes`
- Frame encode/decode: client frames always masked, server frames unmasked; 125/126/127 payload lengths with minimal-encoding enforcement
- `MessageAssembler` reassembles fragmented messages and surfaces control frames (ping/pong/close)
- Close payload build/parse; protocol rules enforced on decode (RSV bits, unknown opcodes, control-frame FIN + ≤125 bytes, UTF-8 text, incomplete input → `Ok(None)`)
- Own SHA-1 + Base64 modules (handshake only, not security crypto), tested against official vectors

## Usage — WebSocket handshake and frames

```rust
use rattle_websocket::{
    accept_key, build_client_handshake, validate_server_response,
    encode_client_frame, encode_server_frame, decode_frame,
    Frame, MessageAssembler, AssemblerEvent,
    build_close_payload, parse_close_payload,
};

let key = rattle_websocket::client_key_from_bytes([0; 16]); // use 16 random bytes
let request = build_client_handshake("example.com", "/chat", &key);
// send `request` over TCP, read the response, then:
validate_server_response(&response_text, &key)?;

assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="); // RFC 6455 example

let wire = encode_client_frame(&Frame::text("Hello"), [0x37, 0xfa, 0x21, 0x3d]);
let reply = encode_server_frame(&Frame::text("Hello"));

match decode_frame(&incoming)? {
    None => { /* incomplete: read more bytes, retry */ }
    Some((frame, consumed)) => { /* handle frame, keep bytes after `consumed` */ }
}

let mut assembler = MessageAssembler::new();
match assembler.push(frame)? {
    Some(AssemblerEvent::Message { opcode, payload }) => { /* complete message */ }
    Some(AssemblerEvent::Control(frame)) => { /* Ping -> Pong, Close -> echo */ }
    None => { /* fragment stored */ }
}

let payload = build_close_payload(1000, "bye")?;
let (code, reason) = parse_close_payload(&payload)?.unwrap();
```

See [`examples/basic.rs`](examples/basic.rs).

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-ws-test && /tmp/rattle-ws-test
```

`BUILD.bazel` declares a `rattle_library` target named `rattle-websocket` depending only on `@rattle//library/std`.

## FAQ — WebSocket in the Rattle language

**How do I open a WebSocket connection in Rattle?** Use `build_client_handshake` + `validate_server_response` for the upgrade, then `encode_client_frame` / `decode_frame` over your own TCP socket. For `wss://` (like Discord's gateway) you also need TLS, which is not implemented yet.

**Why does it bundle SHA-1 — is that secure?** SHA-1 is required by RFC 6455 for the accept key only. It is broken for security; never use it for signatures, passwords or tokens.

**How are fragmented messages and ping/pong handled?** Feed decoded frames to `MessageAssembler::push`; it returns complete messages and surfaces control frames so you can reply Pong or echo Close.

**Is rattle-websocket verified by the Rattle compiler?** No — `rustc`-tested logic (33 tests, official RFC/FIPS vectors). Unofficial, not affiliated with Anthropic.

## Keywords

`rattle-websocket`, WebSocket Rattle language, RFC 6455 frame codec Rust, Sec-WebSocket-Accept, WebSocket client handshake, Discord gateway websocket, Rattle libraries, Its2Pawan, RattleHub

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic.
