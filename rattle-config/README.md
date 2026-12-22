# .env Config Parser for the Rattle Language — rattle-config

![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![Format](https://img.shields.io/badge/format-.env-blue)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-31%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

**rattle-config is a `.env` configuration parser for the Rattle language — `KEY=VALUE` parsing with quotes, comments and `${VAR}` expansion, typed getters with defaults, required-key validation and secret masking for logs, std-only with zero external crates.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle). The core is pure string logic (`Config::parse` takes a `&str`, no I/O); an optional `load_file` convenience reads a file into the same parser.

> **Unofficial, not affiliated with Anthropic.** Logic tested with `rustc` (plain Rust, std only, 31 tests); **not yet compiled or verified with the Rattle compiler.** All values here are placeholders — never commit real secrets. Masking is a log-safety heuristic, not encryption.

## Install rattle-config

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-config

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-config

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-config
```

## Features

- **`.env` parser** — whitespace trimming, blank lines, `#` comments, optional `export ` prefix, CRLF and BOM tolerance
- **Quotes** — `'single'` fully literal; `"double"` supports `\n \t \r \\ \" \$` escapes plus expansion
- **Duplicates** — last value wins, first position kept, warning recorded in `config.warnings()`
- **Clear errors** with 1-based line numbers; multi-line values fail explicitly instead of mis-parsing
- **`${VAR}` expansion** from earlier lines; undefined variables error by default or expand empty with `UndefinedVar::Empty`
- **Typed getters** — `get_string`, `get_int` / `get_int_in_range`, `get_bool` (`true/false`, `1/0`, `yes/no`, `on/off`), `get_list`, `get_duration_ms` (`500ms`, `30s`, `1m30s`); invalid present values are typed errors, never silently defaulted
- **Required keys** — `config.require(&["HOST", "PORT"])` reports all missing keys at once
- **Secret masking** — `mask_secret`, `is_secret_key` (no false positive on `MONKEY`), masked `Debug` and `to_redacted_string()` so configs are safe to log

## Usage — parse .env config with typed getters

```rust
use rattle_config::Config;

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
println!("{config:?}"); // token masked in Debug output
```

Undefined variables expanding to empty: `Config::parse_with_options(text, ParseOptions { expand: true, undefined: UndefinedVar::Empty })`. See [`examples/basic.rs`](examples/basic.rs) (placeholder values only).

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-config-test && /tmp/rattle-config-test
```

`BUILD.bazel` declares a `rattle_library` target named `rattle-config` depending only on `@rattle//library/std`.

## Limits

No multi-line values, no TOML/YAML/JSON; expansion reads only earlier variables in the same text (no OS env, no `${VAR:-fallback}`); durations are whole units, no negatives.

## FAQ — .env configuration in Rattle

**How do I load a `.env` file / bot token config in Rattle?** Parse the text with `Config::parse` (or `load_file(path)`), check `require(&["DISCORD_TOKEN"])`, and read values with typed getters — keep the real token out of source control.

**How does `${VAR}` expansion work?** Unquoted and double-quoted values expand variables defined on earlier lines; undefined variables error unless you choose `UndefinedVar::Empty`. Single-quoted values never expand.

**Can I safely log my config?** Yes — `Debug` and `to_redacted_string()` mask secret-looking keys (TOKEN/PASSWORD/SECRET/KEY), and `mask_secret` is available standalone. Masking is not encryption, so still keep secrets out of logs where possible.

**Is rattle-config verified by the Rattle compiler?** No — `rustc`-tested logic (31 tests, std only). Unofficial, not affiliated with Anthropic.

## Keywords

`rattle-config`, .env parser Rattle language, dotenv Rust std only, config parser typed getters, environment variables, secret masking, Discord bot token config, Rattle libraries, Its2Pawan, RattleHub

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic.
