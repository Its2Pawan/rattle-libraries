# rattle-config

![Rust](https://img.shields.io/badge/language-Rust--dialect-orange)
![Deps](https://img.shields.io/badge/dependencies-none-brightgreen)
![Config](https://img.shields.io/badge/format-.env-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

A `.env` / config parser core for [Rattle](https://github.com/anthropics/rattle)
programs: `KEY=VALUE` parsing with quotes, comments and `${VAR}`
expansion, typed getters, required-key validation, and secret
masking for logs — as **pure string logic**. The core does no I/O:
`Config::parse` takes a `&str`. A separate optional `load_file`
convenience reads a file and hands it to the same parser.

**Author:** Its2Pawan

## Status

Logic tested with rustc (plain Rust, std only); not yet
compiled/verified with the Rattle compiler.

The code uses only the standard library and zero external crates,
and the test suite (31 tests) passes under
`rustc 1.75 --edition 2021`. Rattle is a research preview and its
compiler was not available in the build environment, so no claim of
Rattle verification is made. All values in this README and the
example are placeholders — never commit real secrets.

## Features

- **`.env` parser** — `KEY=VALUE`, whitespace trimming, blank lines,
  `#` comments (full-line and trailing ` #comment`), optional
  `export ` prefix, CRLF and BOM tolerance.
- **Quotes** — `'single'` is fully literal (no escapes, no
  expansion); `"double"` supports `\n`, `\t`, `\r`, `\\`, `\"`, `\$`
  escapes plus expansion. Text after a quoted value other than a
  comment is an error.
- **Duplicates** — last value wins, first position kept, and a
  warning (line + key) is recorded in `config.warnings()`.
- **Clear errors** — invalid lines and keys report their 1-based
  line number. **Multi-line values are not supported** and fail
  with an explicit "multi-line values are not supported" error
  instead of silently mis-parsing.
- **Variable expansion** — `${VAR}` in unquoted and double-quoted
  values expands from variables defined on *earlier* lines.
  Undefined variables are an error by default, or expand to empty
  with `UndefinedVar::Empty`; expansion can be switched off, and
  `\$` is a literal dollar sign.
- **Typed getters** — `get_string`, `get_int` /
  `get_int_in_range` (inclusive range check), `get_bool`
  (`true/false`, `1/0`, `yes/no`, `on/off`), `get_list`
  (comma-separated, trimmed), `get_duration_ms` (`500ms`, `30s`,
  `5m`, `1h`, `2d`, compounds like `1m30s`, bare number =
  milliseconds). Missing keys return your default; a present but
  invalid value is a typed error, never silently defaulted.
- **Required keys** — `config.require(&["HOST", "PORT"])` reports
  *all* missing keys at once.
- **Secret masking** — `mask_secret(value)` gives
  first-2 + `****` + last-2 (values of 8 chars or fewer are fully
  masked), `is_secret_key(key)` detects TOKEN / PASSWORD / SECRET /
  KEY-style names without false positives like `MONKEY`, and both
  `Debug` for `Config` and `to_redacted_string()` mask secret
  values so configs are safe to log.

## Usage

```rust
use rattle_config::Config;

fn main() {
    let text = "\
export HOST=example.com
PORT=8080
URL=https://${HOST}:${PORT}/api
DEBUG=yes
TIMEOUT=30s
API_TOKEN=placeholder-token-value
";
    let config = Config::parse(text).unwrap();
    config.require(&["HOST", "PORT"]).unwrap();

    assert_eq!(config.get_string("HOST", "localhost"), "example.com");
    assert_eq!(config.get_int_in_range("PORT", 80, 1, 65535).unwrap(), 8080);
    assert!(config.get_bool("DEBUG", false).unwrap());
    assert_eq!(config.get_duration_ms("TIMEOUT", 5_000).unwrap(), 30_000);

    // Log-safe: the token is masked in Debug output.
    println!("{config:?}");
}
```

Undefined variables expanding to empty instead of erroring:

```rust
use rattle_config::{Config, ParseOptions, UndefinedVar};

let opts = ParseOptions { expand: true, undefined: UndefinedVar::Empty };
let config = Config::parse_with_options("GREETING=hello ${NAME}\n", opts).unwrap();
assert_eq!(config.get("GREETING"), Some("hello "));
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable example
(placeholder values only).

## API summary

| Item | Purpose |
| --- | --- |
| `Config::parse(&str)` | Parse `.env` text, default options |
| `Config::parse_with_options(&str, ParseOptions)` | Expansion on/off, undefined = error/empty |
| `load_file(path)` | Optional file-I/O wrapper around the pure parser |
| `config.get(key)` / `contains` / `keys` / `len` | Raw access, first-definition order |
| `config.warnings()` | Duplicate-key warnings with line numbers |
| `config.require(&[keys])` | All missing required keys in one error |
| `get_string` / `get_int` / `get_int_in_range` | String and ranged integer getters |
| `get_bool` / `get_list` / `get_duration_ms` | Bool, comma-list and duration getters |
| `mask_secret(value)` / `is_secret_key(key)` | Log-safe secret handling |
| `config.to_redacted_string()` | `KEY=value` lines with secrets masked |
| `parse_bool_value` / `parse_duration_ms` | Standalone value parsers |

## Building and testing

With plain Rust (how this library was verified):

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-config-test
/tmp/rattle-config-test
```

With Bazel in a Rattle workspace, `BUILD.bazel` declares:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-config",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

## Limits

- No multi-line values (clear parse error), no TOML/YAML/JSON.
- Expansion reads only variables defined earlier in the same text —
  no OS environment lookup, no `$VAR` without braces, no defaults
  syntax like `${VAR:-fallback}`.
- Durations are whole units only (`1500ms`, not `1.5s`); no
  negative durations.
- `load_file` is a plain convenience function, not a Cargo feature
  (this library ships without a `Cargo.toml`, like its siblings);
  the parser core itself never touches the filesystem.
- Masking is a log-safety heuristic, not encryption: keep real
  secrets out of logs and source control entirely.
