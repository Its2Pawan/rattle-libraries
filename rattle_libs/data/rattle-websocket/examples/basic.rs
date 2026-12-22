//! Handshake accept + frame encode/decode demo.
//! Run: rustc --edition 2021 examples/basic.rs -o /tmp/ws-basic
//! (with the library available as an extern crate), or adapt the
//! `use` line to your build. For a quick standalone check, the
//! library tests in src/lib.rs cover the same paths.

use rattle_websocket::{
    accept_key, build_client_handshake, decode_frame, encode_client_frame,
    encode_server_frame, validate_server_response, Frame, MessageAssembler,
};

fn main() {
    // 1. Handshake: RFC 6455 example key.
    let client_key = "dGhlIHNhbXBsZSBub25jZQ==";
    println!("Sec-WebSocket-Accept: {}", accept_key(client_key));
    // -> s3pPLMBiTxaQ9kYGzzhZRbK+xOo=

    let request = build_client_handshake("example.com", "/chat", client_key);
    println!("--- client request ---\n{}", request);

    let response = "HTTP/1.1 101 Switching Protocols\r\n\
                    Upgrade: websocket\r\n\
                    Connection: Upgrade\r\n\
                    Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n";
    validate_server_response(response, client_key).expect("valid 101 response");
    println!("server response validated");

    // 2. Client frame (masked, as clients must).
    let frame = Frame::text("Hello");
    let wire = encode_client_frame(&frame, [0x37, 0xfa, 0x21, 0x3d]);
    println!("client wire bytes: {:02x?}", wire);

    // 3. Server decodes it; incomplete data returns Ok(None).
    assert_eq!(decode_frame(&wire[..3]).unwrap(), None);
    let (decoded, consumed) = decode_frame(&wire).unwrap().unwrap();
    assert_eq!(consumed, wire.len());
    println!(
        "decoded: fin={} opcode={:?} payload={:?}",
        decoded.fin,
        decoded.opcode,
        String::from_utf8_lossy(&decoded.payload)
    );

    // 4. Reassemble + reply as a server frame (unmasked).
    let mut assembler = MessageAssembler::new();
    let event = assembler.push(decoded).unwrap().unwrap();
    println!("assembler event: {:?}", event);

    let reply = encode_server_frame(&Frame::text("Hello back"));
    println!("server wire bytes: {:02x?}", reply);
}
