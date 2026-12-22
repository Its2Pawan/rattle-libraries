# rattle-json

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![License](https://img.shields.io/badge/license-MIT-blue)
![Status](https://img.shields.io/badge/status-research%20preview-yellow)

A small, dependency-free JSON parser and serializer for
[Rattle](https://github.com/anthropics/rattle) (the Rust-like verified
language, currently a research preview), whose standard library does not
yet include JSON.

**Author:** Its2Pawan

## Status — read this first

> Logic tested with rustc (plain Rust, std only); not yet
> compiled/verified with the Rattle compiler.

The code is written in a plain-Rust subset (std only, **zero external
crates**) so it compiles and its test suite runs with `rustc` 1.75 today.
No claim is made that it has been compiled or verified by the Rattle
compiler — that step has not been done.

## Features

- Full JSON value model: `Null`, `Bool`, `Number`, `String`, `Array`,
  `Object`
- Objects preserve key order (stored as ordered pairs, not a hash map)
- Numbers preserve their original text (`1.0`, `1e2`, `-0` round-trip
  exactly), with `as_f64()` / `as_i64()` accessors
- String escapes: `\"` `\\` `\/` `\b` `\f` `\n` `\r` `\t` `\uXXXX`,
  including surrogate-pair decoding; lone surrogates are an error
- Strict number validation (leading zeros, bare `-`, `1.`, `1e` are
  rejected)
- Nesting depth limit (default 128, configurable) — deep input is a clean
  error, not a stack overflow
- Errors carry byte position plus 1-based line/column and a message
- Trailing content and unescaped control characters in strings are errors
- Compact serializer (`to_string()` / `to_compact()`) and pretty printer
  (`to_pretty(indent)`); control characters serialize as `\u00XX`
- Convenience `From` conversions (`&str`, `String`, `i64`, `f64`, `bool`,
  `Vec<Value>`, `Vec<(&str, Value)>`, `Option<T>`, …) and
  `Value::object` / `Value::array` builders

## API examples

```rust
use rattle_json::{parse, Value};

let value = parse(r#"{"name":"Pawan","age":25,"tags":["rust","json"]}"#).unwrap();

assert_eq!(value.get("name").unwrap().as_str(), Some("Pawan"));
assert_eq!(value.get("age").unwrap().as_i64(), Some(25));

println!("{}", value.to_string());   // compact
println!("{}", value.to_pretty(2));  // pretty, 2-space indent

// Building a value:
let built = Value::object(vec![
    ("library".to_string(), Value::from("rattle-json")),
    ("version".to_string(), Value::from(1i64)),
]);
assert_eq!(built.to_string(), r#"{"library":"rattle-json","version":1}"#);

// Errors include position:
let err = parse("{not json}").unwrap_err();
println!("{}", err); // e.g. "expected string key in object at line 1, column 2 (byte 1)"

// Custom depth limit:
let v = rattle_json::parse_with_max_depth("[[1]]", 2).unwrap();
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program.

## Build / test (plain rustc, no Cargo)

```sh
cd rattle-json
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-json-test
/tmp/rattle-json-test

# Example:
rustc --edition 2021 --crate-type rlib --crate-name rattle_json src/lib.rs -o /tmp/librattle_json.rlib
rustc --edition 2021 examples/basic.rs --extern rattle_json=/tmp/librattle_json.rlib -o /tmp/rattle-json-basic
/tmp/rattle-json-basic
```

## Build (Rattle / Bazel)

`BUILD.bazel` declares the library with the Rattle rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-json",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

This Bazel target has not been built with the Rattle toolchain yet (see
Status above).

## Notes / limitations

- Duplicate object keys are preserved; `get()` returns the first match.
- `as_i64()` returns `Some` only for integral values that fit in `i64`.
- Non-finite `f64` values (`NaN`, infinities) convert to `Value::Null`,
  since JSON has no representation for them.
- Error columns are counted in bytes from the start of the line.

## License

MIT
