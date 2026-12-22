# Music Queue Library for the Rattle Language — rattle-queue

![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-29%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

**rattle-queue is a dependency-free music playback queue core for the Rattle language — loop modes, seeded deterministic shuffle/unshuffle, history, autoplay queue, and duration/progress formatting, std-only with zero external crates.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle). Built as the playback-queue logic for the Noor music bot: pure logic only, no audio decoding, network or Discord — your bot owns playback and calls `next()` / `skip()` / `previous()`.

> **Unofficial, not affiliated with Anthropic.** Logic tested with `rustc` (plain Rust, std only, 29 tests); **not yet compiled or verified with the Rattle compiler.** Any `requires:`/`ensures:` lines in doc comments are documentation only, not proved.

## Install rattle-queue

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-queue

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-queue

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-queue
```

## Features

- `Track`: title, author, `duration_ms` (`None` = live stream), URI, requester, `Source` (YouTube / Spotify / SoundCloud / Bandcamp / Local / `Other`)
- Queue ops: `add`, `add_next`, `remove`, `move_track`, `clear`, `len`/`is_empty`, `peek`/`peek_at`; playback: `current`, `next`, `skip`, `previous`, `stop`
- Loop modes `Off` / `Track` / `Queue` with correct skip behaviour
- History with configurable limit (default 50); `previous()` walks back and re-queues the current track at the front
- Deterministic seeded shuffle (SplitMix64 + Fisher–Yates): same seed + same queue = same order; `unshuffle()` restores original order
- Autoplay flag + related-track placeholder queue (`add_autoplay`) — caller supplies tracks, nothing is fetched
- Duration formatting (`m:ss`, `h:mm:ss`, `LIVE`), text progress bar, queue page listing, now-playing text

## Usage — music queue with loop and shuffle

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
queue.shuffle(42);    // deterministic for this seed
queue.unshuffle();    // original order restored
println!("{}", queue.queue_page(1, 10));
println!("{}", queue.now_playing_text(42_000, 20));
```

See [`examples/basic.rs`](examples/basic.rs). Notes: `clear()`/`len()` cover upcoming tracks only; live tracks count as 0 in duration sums; shuffle randomness is not for cryptography.

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-queue-test && /tmp/rattle-queue-test
```

`BUILD.bazel` declares a `rattle_library` target named `rattle-queue` depending only on `@rattle//library/std`.

## FAQ — music bot queue in Rattle

**How do I add a song queue to a Rattle music bot?** Install rattle-queue, `add()` tracks, and call `next()` when a track ends; pair it with rattle-lavalink for actual playback and rattle-discord for commands.

**How do loop and shuffle work?** `LoopMode::Track` repeats the current song (skip breaks out), `LoopMode::Queue` re-queues finished tracks; `shuffle(seed)` is deterministic and `unshuffle()` restores the original order.

**Does autoplay fetch related songs?** No — it is a placeholder queue. Your bot supplies related tracks via `add_autoplay`; they play only when the main queue empties and autoplay is on.

**Is rattle-queue verified by the Rattle compiler?** No — `rustc`-tested logic (29 tests, std only). Unofficial, not affiliated with Anthropic.

## Keywords

`rattle-queue`, music queue Rattle language, Discord music bot queue Rust, loop mode shuffle unshuffle, now playing progress bar, Lavalink queue, Noor music bot, Rattle libraries, Its2Pawan, RattleHub

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic.
