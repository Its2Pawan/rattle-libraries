# rattle-logging — Leveled Logger, JSON Logs & Ring Buffer for Rattle / Rust (std only)

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-std%20only%2C%20zero%20crates-green)
![Tests](https://img.shields.io/badge/tests-30%20passed%20(rustc)-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

> **Search description:** Dependency-free leveled logger core for the Rattle language and plain Rust: Trace–Error levels, plain + JSON log formats, ANSI colours, target allow/deny filters, fixed UTC offsets and a ring-buffer sink. Pure logic — caller supplies timestamps and owns all IO.

Leveled logger core for [Rattle](https://github.com/anthropics/rattle)
(Rust-like verified language, research preview), whose standard library
has no logging yet.

**Author:** Its2Pawan

## Status

> Logic tested with rustc; not yet verified with Rattle compiler.
> Pure logic only — this crate does no IO and reads no clock.

Plain Rust (std only, **zero external crates**), written in a Rattle
Rust-dialect compatible style and compiled/tested with `rustc 1.75`
(30 inline tests, all passing). No claim of Rattle verification is
made until the Rattle compiler can build it.

The caller supplies timestamps (epoch seconds + millis) and owns all
IO: `Logger::log` returns `Option<String>` — `None` when the record
is filtered out — and the caller prints/writes/sends the line.

## Install

```bash
# RattleHub (unofficial community registry CLI):
npx -y github:Its2Pawan/rattlehub install rattle-logging

# Or straight from the monorepo installer:
npx -y github:Its2Pawan/rattle-libraries install --lib rattle-logging
```

> Honest note: there is **no official `rattle install rattle-logging` command yet** —
> Rattle has no official package registry. RattleHub is an unofficial,
> community-run index by Its2Pawan, not affiliated with Anthropic.
> Bazel target: `@rattle_libraries//rattle-logging:rattle-logging` (see `BUILD.bazel`;
> not yet built with the Rattle toolchain).

## Features

- **Levels** — `Trace < Debug < Info < Warn < Error`, with ordering,
  `Level::parse` (case-insensitive, `warning` alias), min-level filter.
- **Timestamps** — epoch seconds + millis converted to civil
  date-time by hand (proleptic Gregorian, leap years correct:
  2000 leap, 2100 not), formatted `YYYY-MM-DD HH:MM:SS.mmm`, with a
  fixed UTC offset in minutes (e.g. `330` for IST). No timezone
  database / DST — fixed offsets only.
- **Structured records** — level, timestamp, target/module, message,
  ordered key=value fields.
- **Plain format** — `2024-02-29 17:30:00.123 INFO  app::main: started port=8080`;
  field values with spaces/`=`/quotes/newlines are quoted and escaped
  so one record stays one line.
- **JSON format** — one JSON object per line
  (`{"ts":...,"level":"INFO","target":...,"msg":...,<fields>}`) with
  proper string escaping; fields named `ts`/`level`/`target`/`msg`
  are emitted as `field.<name>` to avoid duplicate keys.
- **ANSI colours** — optional, per level (grey/cyan/green/yellow/
  bold red), applied to the level token only; never in JSON output.
- **Target filters** — allow/deny by target prefix; deny wins.
- **Ring buffer sink** — keeps the last N records, evicts oldest,
  `drain()`, `count_by_level()` / `counts()`. Capacity 0 drops all.

## API

```rust
use rattle_logging::{Format, Level, LogRecord, Logger, RingBuffer};

// Plain logger: Info+, colours on, IST (+05:30) timestamps.
let logger = Logger::new(Level::Info).with_colors(true).with_offset(330);
let epoch = 1_709_164_800 + 12 * 3600; // 2024-02-29 12:00:00 UTC
if let Some(line) = logger.log_msg(
    Level::Info, "app::main", "server started", epoch, 123,
    &[("port", "8080")],
) {
    println!("{}", line); // caller owns IO
}
// Below min level -> None:
assert_eq!(logger.log_msg(Level::Debug, "app::main", "noise", epoch, 0, &[]), None);

// Target filters + JSON output:
let json = Logger::new(Level::Trace)
    .with_format(Format::Json)
    .allow_target("app::")
    .deny_target("app::secret");
let record = LogRecord::new(Level::Warn, epoch, 0, "app::net", "slow")
    .field("ms", "1200");
println!("{}", json.log(&record).unwrap());

// Ring buffer sink (last 100 records):
let mut sink = RingBuffer::new(100);
sink.push(record);
println!("errors: {}", sink.count_by_level(Level::Error));
let drained = sink.drain(); // oldest first, buffer emptied
```

## Example

See [`examples/basic.rs`](examples/basic.rs): coloured plain logging
with IST offset, filtering, JSON output, and the ring buffer.
Verified by compiling it against the library with rustc and running it.

## Tests

30 inline tests: level ordering/parsing, date conversion at known
epochs (0, -1, leap day 2024-02-29, 2000-02-29, 2100 not leap,
year boundary), millis carry, fixed offsets crossing days/years,
plain/JSON formatting and escaping, colours, min-level and
allow/deny target filtering, ring buffer eviction/drain/counts.

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-logging-test
/tmp/rattle-logging-test
# test result: ok. 30 passed; 0 failed
```

## Bazel

```python
rattle_library(
    name = "rattle-logging",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
)
```

## License

MIT — collected/built by Its2Pawan for the Rattle libraries monorepo.

## Keywords

rattle, rust, logging, logger, structured logging, json logs, log levels, ring buffer, ansi colours, std only, zero dependencies, discord bot

## FAQ

**Q: Does rattle-logging write to files or read the clock?**
A: No. It is pure logic: the caller supplies epoch seconds + millis and owns all IO. `Logger::log` returns `Option<String>` (`None` when filtered out) and the caller prints/writes/sends the line.

**Q: Can I get JSON logs and IST timestamps?**
A: Yes. `Format::Json` emits one JSON object per line, and a fixed UTC offset in minutes (e.g. `330` for IST, +05:30) formats timestamps. There is no timezone database or DST — fixed offsets only.

**Q: Is it verified with the Rattle compiler?**
A: No. The logic is tested with `rustc 1.75` (30 inline tests passing, std only, zero crates); it has not yet been compiled/verified with the Rattle compiler.

**Q: How do I install it?**
A: Via the unofficial RattleHub registry CLI or the monorepo installer — see Install above. There is no official `rattle install` command yet.

## Links — Its2Pawan

- Author: **Its2Pawan** — GitHub: https://github.com/Its2Pawan
- HQ: https://its2pawan.github.io/its2pawan-hq/
- Portfolio: https://its2pawan.us.ci
- RattleHub (unofficial registry): https://github.com/Its2Pawan/rattlehub
- Rattle Libraries monorepo: https://github.com/Its2Pawan/rattle-libraries
- Rattle language (upstream, Anthropic): https://github.com/anthropics/rattle

> Unofficial community project by Its2Pawan — not affiliated with,
> endorsed by, or supported by Anthropic, Discord, or Redis.
> Logic tested with rustc; not yet verified with the Rattle compiler.
