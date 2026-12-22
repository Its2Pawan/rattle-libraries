# rattle-http

![Rust](https://img.shields.io/badge/language-Rust--dialect-orange)
![Deps](https://img.shields.io/badge/dependencies-none-brightgreen)
![HTTP](https://img.shields.io/badge/HTTP-1.1-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

A small HTTP/1.1 toolkit for [Rattle](https://github.com/anthropics/rattle)
programs: request building, response parsing, URL parsing, and
percent/query codecs as **pure bytes logic** — no sockets, no I/O.
Rattle's standard library has TCP sockets but no HTTP; this library
fills that gap. You send the bytes from `RequestBuilder::build()` over
your socket and feed the received bytes to `Response::parse()`.

**Author:** Its2Pawan

## Status

Logic tested with rustc (plain Rust, std only); not yet compiled/verified
with the Rattle compiler. No TLS — pair with a TLS layer for HTTPS.

The code uses only the standard library and zero external crates, and
the test suite (33 tests) passes under `rustc 1.75 --edition 2021`.
Rattle is a research preview and its compiler was not available in the
build environment, so no claim of Rattle verification is made.

## Features

- **Request builder** — method, path + query, headers, body;
  `build()` returns exact CRLF wire bytes with automatic `Host`,
  `Content-Length`, and `Connection: close` (overridable).
- **Response parser** — status code + reason, case-insensitive
  multi-value headers, `Content-Length` bodies, chunked
  transfer-encoding decoding (chunk extensions ignored, trailers
  skipped), `204`/`304`/`1xx` no-body handling, and a clear
  `Error::Incomplete` when bytes are truncated.
- **URL parser** — scheme, host (including `[IPv6]` literals), port
  with `80`/`443` defaults, path, query pairs, fragment; invalid URLs
  are rejected with a reason.
- **Percent-encoding** — RFC 3986 unreserved set passes through,
  everything else becomes `%XX`; decoding rejects bad escapes.
- **Query strings** — `a=1&b=two+words` parsing and building.
- **Injection safety** — header names must be RFC tokens and header
  values containing CR/LF/control characters are rejected, so values
  can never smuggle extra headers.

## Usage

```rust
use rattle_http::{RequestBuilder, Response, Url};

fn main() {
    let url = Url::parse("http://example.com:8080/api/items?limit=10").unwrap();

    let request: Vec<u8> = RequestBuilder::get(&url.host_header(), &url.request_target())
        .unwrap()
        .header("Accept", "application/json")
        .unwrap()
        .build();
    // Write `request` to your TCP socket, then read the reply bytes.

    let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 17\r\n\r\n{\"hello\":\"world\"}";
    let response = Response::parse(raw).unwrap();
    assert_eq!(response.status, 200);
    println!("{}", response.body_text());
}
```

POST with a JSON body:

```rust
let request = rattle_http::RequestBuilder::post("api.example.com", "/submit")
    .unwrap()
    .text_body("application/json", "{\"a\":1}")
    .unwrap()
    .build();
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable example.

## API summary

| Item | Purpose |
| --- | --- |
| `RequestBuilder::new/get/post` | Start a request (validates method/host/path) |
| `.header(name, value)` | Add a header; rejects CRLF injection |
| `.query_pair(key, value)` | Append a percent-encoded query pair |
| `.body(bytes)` / `.text_body(type, text)` | Set body; `Content-Length` is automatic |
| `.build() -> Vec<u8>` | Serialize to wire bytes |
| `Response::parse(&[u8])` | Parse a full response (`Error::Incomplete` if truncated) |
| `response.headers.get(name)` / `get_all(name)` | Case-insensitive header lookup |
| `Url::parse(&str)` | Parse an `http://` / `https://` URL |
| `percent_encode` / `percent_decode_str` | RFC 3986 percent codec |
| `parse_query` / `build_query` | Query-string codec (`+` means space) |
| `validate_header_name` / `validate_header_value` | Standalone header validation |

## Building and testing

With plain Rust (how this library was verified):

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-http-test
/tmp/rattle-http-test
```

With Bazel in a Rattle workspace, `BUILD.bazel` declares:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-http",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

## Limits

- No sockets and no TLS in this library — transport is your code's job.
- One request/response per parse; extra bytes after a
  `Content-Length` body are ignored (pipelining leftover).
- URL userinfo (`user@host`) and non-HTTP(S) schemes are rejected.
- Redirects are reported (`response.is_redirect()`, `Location`
  header), not followed automatically.
