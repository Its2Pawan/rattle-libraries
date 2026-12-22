// Runnable example. With plain rustc (no Cargo):
//   rustc --edition 2021 --crate-type rlib --crate-name rattle_redis src/lib.rs -o /tmp/librattle_redis.rlib
//   rustc --edition 2021 examples/basic.rs --extern rattle_redis=/tmp/librattle_redis.rlib -o /tmp/rattle-redis-basic
//   /tmp/rattle-redis-basic
//
// No server is contacted: this crate is RESP protocol logic only. The
// caller owns the socket; here we just show the bytes it would write and
// parse the reply bytes it would read back.

use rattle_redis::{auth, encode_command, get, parse, ping, set, Value};

fn show(label: &str, bytes: &[u8]) {
    // Display only: escape CRLF so one command prints on one line.
    // Never do this with AUTH bytes in real code — they contain the
    // password. That is why AUTH below is built but not shown.
    let text = String::from_utf8_lossy(bytes).replace("\r\n", "\\r\\n");
    println!("{}: {}", label, text);
}

fn main() {
    // Commands the caller would write to its own socket:
    show("PING", &ping());
    show("SET", &set("greeting", "hello"));
    show("GET", &get("greeting"));
    show("generic", &encode_command(&["INCRBY", "counter", "5"]));

    // AUTH: placeholder only. In real code load the password from a
    // secret store and never log/print the encoded bytes.
    let _auth_bytes = auth("placeholder-password");
    println!("AUTH: <built, not printed — bytes contain the password>");

    // Replies the caller would read back, possibly split across reads.
    // parse() returns Ok(None) until a full value has arrived.
    let mut buffer: Vec<u8> = Vec::new();
    for chunk in [&b"+OK\r\n$5\r\nhel"[..], b"lo\r\n$-1\r\n"] {
        buffer.extend_from_slice(chunk);
        loop {
            match parse(&buffer) {
                Ok(Some((value, consumed))) => {
                    match &value {
                        Value::SimpleString(s) => println!("reply: simple string {:?}", s),
                        Value::BulkString(Some(bytes)) => {
                            println!("reply: bulk {:?}", String::from_utf8_lossy(bytes))
                        }
                        Value::BulkString(None) => println!("reply: nil (key absent)"),
                        other => println!("reply: {:?}", other),
                    }
                    buffer.drain(..consumed);
                }
                Ok(None) => break, // incomplete: wait for more bytes
                Err(e) => {
                    println!("protocol error: {} (drop the connection)", e);
                    return;
                }
            }
        }
    }
    println!("leftover bytes: {}", buffer.len());
}
