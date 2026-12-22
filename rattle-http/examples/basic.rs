//! Build a request, then parse a sample response (no sockets involved).
//!
//! Run with plain rustc:
//!   rustc --edition 2021 --crate-type rlib --crate-name rattle_http src/lib.rs -o /tmp/librattle_http.rlib
//!   rustc --edition 2021 examples/basic.rs --extern rattle_http=/tmp/librattle_http.rlib -o /tmp/rattle-http-basic
//!   /tmp/rattle-http-basic

use rattle_http::{RequestBuilder, Response, Url};

fn main() {
    let url = Url::parse("http://example.com:8080/api/items?limit=10").unwrap();
    println!("host={} port={} target={}", url.host, url.port, url.request_target());

    let request = RequestBuilder::get(&url.host_header(), &url.request_target())
        .unwrap()
        .header("Accept", "application/json")
        .unwrap()
        .build();
    println!("--- request bytes ---");
    print!("{}", String::from_utf8_lossy(&request));

    // In real use these bytes come from a TCP socket read.
    let raw = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 17\r\n\r\n{\"hello\":\"world\"}";
    let response = Response::parse(raw).unwrap();
    println!("--- response ---");
    println!("{} {} {}", response.version, response.status, response.reason);
    println!(
        "Content-Type: {}",
        response.headers.get("content-type").unwrap_or("-")
    );
    println!("body: {}", response.body_text());
}
