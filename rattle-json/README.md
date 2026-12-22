# JSON Parser and Serializer for the Rattle Language — rattle-json

![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-28%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

**rattle-json is a dependency-free JSON parser and serializer for the Rattle language — order-preserved objects, exact number round-trip, `\uXXXX` escapes with surrogate pairs, and positioned parse errors, in std-only Rust-dialect code with zero external crates.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle) (Anthropic's Rust-like verified language, research preview), whose standard library does not yet include JSON.

> **Unofficial, not affiliated with Anthropic.** Logic tested with `rustc` (plain Rust, std only, 28 tests); **not yet compiled or verified with the Rattle compiler.**

## Install rattle-json

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-json

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-json

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-json
```

## Features

- Full JSON value model: `Null`, `Bool`, `Number`, `String`, `Array`, `Object`
- Objects preserve key order (ordered pairs, not a hash map); duplicate keys preserved, `get()` returns first match
- Numbers preserve original text (`1.0`, `1e2`, `-0` round-trip exactly), with `as_f64()` / `as_i64()` accessors
- String escapes `\"` `\\` `\/` `\b` `\f` `\n` `\r` `\t` `\uXXXX`, including surrogate-pair decoding; lone surrogates are an error
- Strict number validation (leading zeros, bare `-`, `1.`, `1e` rejected)
- Nesting depth limit (default 128, configurable) — deep input is a clean error, not a stack overflow
- Errors carry byte position plus 1-based line/column and a message
- Trailing content and unescaped control characters in strings are errors
- Compact serializer (`to_string()` / `to_compact()`) and pretty printer (`to_pretty(indent)`)
- Convenience `From` conversions (`&str`, `String`, `i64`, `f64`, `bool`, `Vec<Value>`, `Option<T>`, …) and `Value::object` / `Value::array` builders; non-finite `f64` converts to `Value::Null`

## Usage — parse and build JSON in Rattle / Rust

```rust
use rattle_json::{parse, Value};

let value = parse(r#"{"name":"Pawan","age":25,"tags":["rust","json"]}"#).unwrap();
assert_eq!(value.get("name").unwrap().as_str(), Some("Pawan"));
assert_eq!(value.get("age").unwrap().as_i64(), Some(25));
println!("{}", value.to_string());   // compact
println!("{}", value.to_pretty(2));  // pretty, 2-space indent

let built = Value::object(vec![
    ("library".to_string(), Value::from("rattle-json")),
    ("version".to_string(), Value::from(1i64)),
]);
assert_eq!(built.to_string(), r#"{"library":"rattle-json","version":1}"#);

let err = parse("{not json}").unwrap_err();
println!("{}", err); // positioned error with line/column
let v = rattle_json::parse_with_max_depth("[[1]]", 2).unwrap();
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program.

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-json-test && /tmp/rattle-json-test
```

In a Rattle Bazel workspace, `BUILD.bazel` declares a `rattle_library` target named `rattle-json` depending only on `@rattle//library/std` (not yet built with the Rattle toolchain).

## FAQ — JSON in the Rattle language

**How do I parse JSON in Rattle?** Rattle's std has no JSON yet; install rattle-json (`rattle install rattle-json`) and call `rattle_json::parse(text)`, then read fields with `.get("key")`, `.as_str()`, `.as_i64()`.

**Does rattle-json preserve object key order and number formatting?** Yes — objects keep insertion order and numbers keep their original text, so `1.0` and `1e2` round-trip exactly.

**Is rattle-json verified by the Rattle compiler?** No. Its logic is tested with plain `rustc` (28 tests, std only, zero crates); Rattle-compiler verification has not been done. This is an unofficial community library, not affiliated with Anthropic.

**What happens on deeply nested or invalid JSON?** You get a clean positioned error (byte, line, column) — the default depth limit is 128 and can be changed with `parse_with_max_depth`.

## Keywords

`rattle-json`, JSON parser Rattle language, JSON serializer Rust std only, parse JSON without serde, order-preserved JSON objects, Rattle libraries, Its2Pawan, RattleHub, verified programming, Discord bot JSON

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic.
