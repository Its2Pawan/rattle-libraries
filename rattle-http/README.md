# HTTP/1.1 Client Toolkit for the Rattle Language — rattle-http

![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![HTTP](https://img.shields.io/badge/HTTP-1.1-blue)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-33%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

**rattle-http is an HTTP/1.1 request builder and response parser for the Rattle language — URL parsing, percent/query codecs, chunked transfer decoding and CRLF-injection guards as pure bytes logic with zero external crates.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle). Rattle's std has TCP sockets but no HTTP: you send the bytes from `RequestBuilder::build()` over your socket and feed received bytes to `Response::parse()`.

> **Unofficial, not affiliated with Anthropic.** Logic tested with `rustc` (plain Rust, std only, 33 tests); **not yet compiled or verified with the Rattle compiler.** No sockets and no TLS in this library — HTTPS needs a TLS layer (see rattle-tls, design-only).

## Install rattle-http

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-http

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-http

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-http
```

## Features

- **Request builder** — method, path + query, headers, body; `build()` returns exact CRLF wire bytes with automatic `Host`, `Content-Length`, `Connection: close` (overridable)
- **Response parser** — status + reason, case-insensitive multi-value headers, `Content-Length` bodies, chunked decoding (extensions ignored, trailers skipped), `204`/`304`/`1xx` no-body handling, clear `Error::Incomplete` on truncated bytes
- **URL parser** — scheme, host (including `[IPv6]` literals), port with `80`/`443` defaults, path, query pairs, fragment
- **Percent-encoding** (RFC 3986) and **query strings** (`a=1&b=two+words`) codecs
- **Injection safety** — header names must be RFC tokens; CR/LF/control characters in values are rejected

## Usage — build an HTTP request and parse the response

```rust
use rattle_http::{RequestBuilder, Response, Url};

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

// POST with a JSON body:
let post = RequestBuilder::post("api.example.com", "/submit")
    .unwrap()
    .text_body("application/json", "{\"a\":1}")
    .unwrap()
    .build();
```

See [`examples/basic.rs`](examples/basic.rs). API: `RequestBuilder::new/get/post`, `.header()`, `.query_pair()`, `.body()` / `.text_body()`, `.build()`; `Response::parse()`, `headers.get()/get_all()`; `Url::parse()`; `percent_encode` / `percent_decode_str`; `parse_query` / `build_query`; `validate_header_name` / `validate_header_value`.

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-http-test && /tmp/rattle-http-test
```

`BUILD.bazel` declares a `rattle_library` target named `rattle-http` depending only on `@rattle//library/std` (not yet built with the Rattle toolchain).

## Limits

One request/response per parse; URL userinfo and non-HTTP(S) schemes are rejected; redirects are reported (`response.is_redirect()`), not followed.

## FAQ — HTTP requests in the Rattle language

**How do I make an HTTP request in Rattle?** Build wire bytes with `RequestBuilder`, write them to a std TCP socket yourself, then parse the reply with `Response::parse`. This library is the protocol logic; transport is your code.

**Does rattle-http support HTTPS?** Not by itself — it has no TLS. Pair it with a TLS layer; rattle-tls is currently design-only, so real HTTPS is not possible yet.

**Does it handle chunked responses and header injection?** Yes: chunked transfer-encoding is decoded, and header values containing CR/LF are rejected so values cannot smuggle extra headers.

**Is rattle-http verified by the Rattle compiler?** No — logic is `rustc`-tested (33 tests, std only). Unofficial community library, not affiliated with Anthropic.

## Keywords

`rattle-http`, HTTP client Rattle language, HTTP/1.1 parser Rust std only, URL parser, percent encoding, chunked transfer encoding, REST API client, Rattle libraries, Its2Pawan, RattleHub

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic.
