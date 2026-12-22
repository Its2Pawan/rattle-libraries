# rattle-[your-name]

<!-- TEMPLATE README: replace every [bracketed] placeholder below,
     rename rattle-example / rattle_example everywhere, then delete
     this comment. Do not ship a README with brackets still in it. -->

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![License](https://img.shields.io/badge/license-MIT-blue)
![Status](https://img.shields.io/badge/status-research%20preview-yellow)

[One or two sentences: what this package does, for whom, and what it
deliberately does NOT do. Example shape: "A dependency-free [thing] core
for [Rattle](https://github.com/anthropics/rattle) (the Rust-like verified
language, currently a research preview). Pure logic only: no [network /
IO / Discord] — the caller owns that and calls `[main_fn]()` when …"]

**Author:** [YourName]

## Status — read this first

> Logic tested with rustc (plain Rust, std only); not yet
> compiled/verified with the Rattle compiler.

<!-- Keep the line above honest. Only change it when the Rattle compiler
     has actually compiled/proved this package, and say what was proved. -->

The code is written in a plain-Rust subset (std only, **zero external
crates**) so it compiles and its test suite runs with `rustc` today.
No claim is made that it has been compiled or verified by the Rattle
compiler — that step has not been done.

Some functions carry Rattle-style `requires:` / `ensures:` lines in their
doc comments. Those are documentation only: they are **not** proved by
rustc and have **not** been verified by the Rattle compiler.

## Features

- [Feature 1 — name the real function/type, e.g. `slugify(text)`]
- [Feature 2]
- [Feature 3 — delete this list's placeholders; list only what exists]

> The template ships one working example module (text slugify:
> `slugify`, `slugify_or`, `is_valid_slug`) so the copy compiles and its
> tests pass before you change anything. Replace it with your logic.

## Install

There is no crates.io / registry install yet. Copy this folder into your
project (see `../README.md`), or depend on it by path from Bazel:

```python
# In your BUILD.bazel deps:
#   "//rattle-[your-name]:rattle-[your-name]"
```

[If/when a registry entry exists, put the exact install command here —
do not invent one.]

## Usage

```rust
use rattle_example::{is_valid_slug, slugify, slugify_or};
// TEMPLATE: rattle_example -> rattle_[your_name] after renaming.

assert_eq!(slugify("Hello, World!"), "hello-world");
assert_eq!(slugify_or("!!!", "My Draft"), "my-draft");
assert!(is_valid_slug("hello-world"));
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program.

## Build / test (plain rustc, no Cargo)

```sh
cd rattle-[your-name]
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-[your-name]-test
/tmp/rattle-[your-name]-test

# Example:
rustc --edition 2021 --crate-type rlib --crate-name rattle_[your_name] src/lib.rs -o /tmp/librattle_[your_name].rlib
rustc --edition 2021 examples/basic.rs --extern rattle_[your_name]=/tmp/librattle_[your_name].rlib -o /tmp/rattle-[your-name]-basic
/tmp/rattle-[your-name]-basic
```

## Build (Rattle / Bazel)

`BUILD.bazel` declares the library with the Rattle rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-[your-name]",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

This Bazel target has not been built with the Rattle toolchain yet (see
Status above).

## Limits

- [Limit 1 — e.g. "Non-ASCII text is treated as a separator; no
  transliteration (`café` -> `caf`)."]
- [Limit 2 — what inputs are unsupported, what is not handled]
- Contracts in doc comments are not proved yet (see Status).
- [Anything a user might wrongly assume works — say plainly it doesn't.]

## License

MIT
