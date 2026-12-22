# rattle-queue

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![License](https://img.shields.io/badge/license-MIT-blue)
![Status](https://img.shields.io/badge/status-research%20preview-yellow)

A dependency-free music queue core for
[Rattle](https://github.com/anthropics/rattle) (the Rust-like verified
language, currently a research preview), built as the playback-queue logic
for the Noor music bot. Pure logic only: no audio decoding, no network, no
Discord — the bot owns playback and calls `next()` / `skip()` /
`previous()` when a track ends or a user acts.

**Author:** Its2Pawan

## Status — read this first

> Logic tested with rustc (plain Rust, std only); not yet
> compiled/verified with the Rattle compiler.

The code is written in a plain-Rust subset (std only, **zero external
crates**) so it compiles and its test suite runs with `rustc` 1.75 today.
No claim is made that it has been compiled or verified by the Rattle
compiler — that step has not been done.

Some functions carry Rattle-style `requires:` / `ensures:` lines in their
doc comments. Those are documentation only: they are **not** proved by
rustc and have **not** been verified by the Rattle compiler.

## Features

- `Track`: title, author, `duration_ms` (`None` = live stream), URI,
  requester, and `Source` (YouTube / Spotify / SoundCloud / Bandcamp /
  Local / `Other(name)`)
- Queue operations: `add`, `add_next` (play next), `remove(index)`,
  `move_track(from, to)`, `clear`, `len` / `is_empty`, `peek` / `peek_at`
- Playback state: `current()`, `next()`, `skip()`, `previous()`, `stop()`
- Loop modes: `Off`, `Track` (repeat current; `skip` breaks out), `Queue`
  (finished track goes to the back; `skip` still re-queues)
- History with a configurable limit (default 50, oldest entries dropped,
  `0` keeps nothing); `previous()` walks history backwards and pushes the
  current track back to the front of the queue
- Deterministic seeded shuffle (own SplitMix64 PRNG + Fisher–Yates, no
  crates): same seed + same queue = same order, every run.
  `unshuffle()` restores the original order — tracks removed while shuffled
  stay removed, tracks added while shuffled are appended at the end
- Autoplay flag plus a separate related-track placeholder queue
  (`add_autoplay`): consumed only when the main queue runs out *and*
  autoplay is enabled. This library does not fetch related tracks itself;
  the caller supplies them
- Duration formatting: `m:ss`, `h:mm:ss`, and `LIVE` for streams
- Text progress bar: `[=====>--------------] 0:42 / 3:45 (18%)`, clamped at
  100%, live tracks render `[--------------------] 12:34 / LIVE`
- Queue page listing with page size, page clamping and total duration:
  `Queue — page 1/2 • 12 tracks • total 41:07`
- Now-playing text with progress bar

## API examples

```rust
use rattle_queue::{LoopMode, Queue, Source, Track};

let mut queue = Queue::new();
queue.add(Track::new("Song", "Artist", 225_000,
    "https://example.invalid/song", "Pawan", Source::YouTube));
queue.add_next(Track::live("Lo-fi Radio", "Chill Desk",
    "https://example.invalid/radio", "Pawan", Source::YouTube));

assert_eq!(queue.peek().unwrap().title, "Lo-fi Radio");
assert_eq!(queue.next().unwrap().duration_text(), "LIVE");

queue.set_loop_mode(LoopMode::Queue);
queue.shuffle(42);          // deterministic for this seed
queue.unshuffle();          // original order restored
println!("{}", queue.queue_page(1, 10));
println!("{}", queue.now_playing_text(42_000, 20));
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program.

## Build / test (plain rustc, no Cargo)

```sh
cd rattle-queue
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-queue-test
/tmp/rattle-queue-test

# Example:
rustc --edition 2021 --crate-type rlib --crate-name rattle_queue src/lib.rs -o /tmp/librattle_queue.rlib
rustc --edition 2021 examples/basic.rs --extern rattle_queue=/tmp/librattle_queue.rlib -o /tmp/rattle-queue-basic
/tmp/rattle-queue-basic
```

## Build (Rattle / Bazel)

`BUILD.bazel` declares the library with the Rattle rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-queue",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

This Bazel target has not been built with the Rattle toolchain yet (see
Status above).

## Notes / limitations

- `clear()` clears upcoming tracks only; current track, history and the
  autoplay queue are kept (`clear_history()` / `clear_autoplay()` exist).
- `len()` counts upcoming tracks only, not current/history/autoplay.
- Live tracks count as 0 in queue/total duration sums.
- Shuffle randomness is SplitMix64 with modulo reduction — fine for a music
  queue, not suitable for cryptography or gambling.
- Autoplay is a placeholder queue: no related-track fetching is included.

## License

MIT
