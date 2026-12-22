# rattle-cache

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![License](https://img.shields.io/badge/license-MIT-blue)
![Status](https://img.shields.io/badge/status-research%20preview-yellow)

A dependency-free generic LRU cache with optional per-entry TTL for
[Rattle](https://github.com/anthropics/rattle) (the Rust-like verified
language, currently a research preview). Pure logic only: no clock reads,
no threads, no I/O — the caller supplies the current time, so behaviour is
fully deterministic and easy to test.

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

- `LruCache<K, V>` with a fixed capacity; keys need only `PartialEq`
  (no `Hash` requirement), values are unrestricted
- `get` / `get_mut` promote the entry to most-recently-used;
  `peek` / `contains_key` look without promoting
- `put` (never expires) and `put_with_ttl` (expires after a TTL);
  updating a live key replaces value + TTL, promotes it, returns the old
  value, and evicts nothing
- Caller-supplied time: every time-aware call takes `now_ms: u64`
  (milliseconds, any epoch). The library never reads a clock
- TTL boundary: put at `t` with TTL `d` is live while `now < t + d` and
  expired at `now == t + d`; TTL `0` expires immediately
- Expired entries miss and are removed on the spot; `put` into a full
  cache prunes expired entries before evicting a live LRU entry
- `remove`, `clear`, `len` / `is_empty`, `capacity`, `prune_expired`,
  and `keys_lru_to_mru` for inspecting eviction order
- `Stats`: hits, misses, evictions, expirations, plus `lookups()` and
  `hit_ratio()`; `reset_stats()` zeroes the counters
- Capacity `0` is handled: stores nothing, every lookup misses
- `Vec`-based storage in LRU→MRU order — simple and deterministic,
  O(n) lookup (see Notes)

## API examples

```rust
use rattle_cache::LruCache;

let mut cache: LruCache<&str, i32> = LruCache::new(2);
cache.put("alpha", 1, 1_000);
cache.put_with_ttl("beta", 2, 500, 1_000); // expires at t=1500

assert_eq!(cache.get(&"alpha", 1_100), Some(&1)); // promotes alpha
cache.put("gamma", 3, 1_200);                     // evicts beta (LRU)
assert_eq!(cache.peek(&"beta", 1_200), None);     // peek: no promotion

let stats = cache.stats();
assert_eq!((stats.hits, stats.evictions), (1, 1));
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program.

## Semantics worth knowing

- Hit/miss counters are touched only by `get` / `get_mut`; `peek` and
  `contains_key` never change them (but they do remove and count an
  expired entry they notice).
- Expiry is lazy: `len()` counts entries that have expired but have not
  been noticed yet. Call `prune_expired(now_ms)` to sweep them.
- `clear()` drops all entries but preserves counters; cleared entries
  count as neither evictions nor expirations.
- `put` into a capacity-0 cache drops the value and counts no eviction.
- Deadlines use saturating addition, so `now_ms + ttl_ms` clamps at
  `u64::MAX` instead of overflowing.

## Build / test (plain rustc, no Cargo)

```sh
cd rattle-cache
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-cache-test
/tmp/rattle-cache-test

# Example:
rustc --edition 2021 --crate-type rlib --crate-name rattle_cache src/lib.rs -o /tmp/librattle_cache.rlib
rustc --edition 2021 examples/basic.rs --extern rattle_cache=/tmp/librattle_cache.rlib -o /tmp/rattle-cache-basic
/tmp/rattle-cache-basic
```

## Build (Rattle / Bazel)

`BUILD.bazel` declares the library with the Rattle rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-cache",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

This Bazel target has not been built with the Rattle toolchain yet (see
Status above).

## Notes / limitations

- Lookups are O(n) (linear scan of a `Vec`). Fine for small/medium
  caches and keeps ordering trivially deterministic; for a huge hot
  cache, use a hash-indexed implementation instead.
- Not thread-safe by itself — wrap in a `Mutex`/`RwLock` if shared.
  (std-only, so that wrapper is the caller's choice.)
- No background expiry thread: expired entries are removed lazily, when
  an operation notices them or `prune_expired` is called. This is what
  makes the caller-supplied-time design deterministic.
- Times are plain `u64` milliseconds; mixing epochs or going backwards
  in time is the caller's responsibility (a backwards clock simply makes
  entries live longer).

## License

MIT
