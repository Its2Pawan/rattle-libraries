# rattle-retry — Exponential Backoff, Jitter & Retry Policy for Rattle / Rust (std only)

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-std%20only%2C%20zero%20crates-green)
![Tests](https://img.shields.io/badge/tests-24%20passed%20(rustc)-brightgreen)
![Rattle](https://img.shields.io/badge/Rattle-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

> **Search description:** Dependency-free retry policy calculator for the Rattle language and plain Rust: exponential backoff with cap, deterministic seeded jitter, transient/permanent/rate-limited error classification, Retry-After support, deadline checks and worst-case wait estimates. It never sleeps — the caller owns timing.

A dependency-free retry policy calculator for
[Rattle](https://github.com/anthropics/rattle) (the Rust-like verified
language, currently a research preview): exponential backoff with a cap,
deterministic seeded jitter, error classification, an optional deadline,
and a worst-case waiting-time estimate.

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

## No sleeping in this library

This library **never sleeps**, spawns threads, reads a clock, or does I/O.
It is a pure policy calculator plus a decision function:

- `delay_for_attempt(n)` — how many ms to wait after failed attempt `n`
- `decide(attempt, elapsed_ms, kind)` / `should_retry(...)` — whether
  another attempt is allowed, and if so after what delay

The **caller sleeps** (`std::thread::sleep`, an async timer, a job
scheduler — whatever fits) and supplies `elapsed_ms` from its own clock.

## Install

```bash
# RattleHub (unofficial community registry CLI):
npx -y github:Its2Pawan/rattlehub install rattle-retry

# Or straight from the monorepo installer:
npx -y github:Its2Pawan/rattle-libraries install --lib rattle-retry
```

> Honest note: there is **no official `rattle install rattle-retry` command yet** —
> Rattle has no official package registry. RattleHub is an unofficial,
> community-run index by Its2Pawan, not affiliated with Anthropic.
> Bazel target: `@rattle_libraries//rattle-retry:rattle-retry` (see `BUILD.bazel`;
> not yet built with the Rattle toolchain).

## Features

- `RetryPolicy { max_attempts, base_delay_ms, max_delay_ms, multiplier,
  jitter_fraction, jitter_seed, deadline_ms }` — `max_attempts` counts
  total tries including the first (5 attempts = at most 4 retries)
- Exponential backoff: `base * multiplier^(attempt-1)`, rounded to the
  nearest ms, capped at `max_delay_ms`; attempt numbering is 1-based
  (attempt `0` clamps to `1`)
- Deterministic seeded jitter: with fraction `f`, the delay lands in
  `[(1-f) * delay, (1+f) * delay]` (still capped). Same seed + same
  attempt = same delay on every run and machine (SplitMix64 hashing, no
  crates, no hidden state). `f = 0` gives exact delays
- `ErrorKind` classification: `Transient`, `Permanent` (never retried),
  and `RateLimited { retry_after_ms }` — a server `Retry-After` overrides
  the computed backoff entirely, even above the cap, while the deadline
  and attempt budget still apply. `ErrorKind::from_http_status` maps
  429 → rate-limited, 408/5xx → transient, everything else → permanent
- Deadline: a retry is refused when `elapsed_ms + next_delay >
  deadline_ms` (landing exactly on the deadline is allowed)
- `RetryDecision::Retry { delay_ms, next_attempt }` /
  `Stop { reason }` with `StopReason::{MaxAttemptsReached,
  PermanentError, DeadlineExceeded}`; `should_retry` is the bool shortcut
- `total_delay_ms()` (actual deterministic sum) and
  `worst_case_total_delay_ms()` (every retry at the top of its jitter
  range, capped) for sizing deadlines — both exclude attempt execution
  time and `Retry-After` overrides
- `validate()` reports misconfiguration; calculations sanitize invalid
  values (multiplier < 1 or non-finite acts as 1.0, jitter clamped to
  `0.0..=1.0`) instead of panicking

## API examples

```rust
use rattle_retry::{ErrorKind, RetryDecision, RetryPolicy};

let policy = RetryPolicy::new(5, 100)      // 5 tries, 100 ms base, exact
    .with_max_delay_ms(2_000)
    .with_jitter(0.2, 42)                  // ±20%, deterministic seed
    .with_deadline_ms(10_000);

assert_eq!(policy.base_delay_for_attempt(1), 100);
assert_eq!(policy.base_delay_for_attempt(2), 200);
assert!((80..=120).contains(&policy.delay_for_attempt(1))); // jittered

match policy.decide(1, 0, ErrorKind::Transient) {
    RetryDecision::Retry { delay_ms, next_attempt } => {
        // The caller sleeps `delay_ms`, then runs attempt `next_attempt`.
        println!("sleep {} ms, then attempt {}", delay_ms, next_attempt);
    }
    RetryDecision::Stop { reason } => println!("giving up: {}", reason),
}

assert!(!policy.should_retry(1, 0, ErrorKind::Permanent));
assert_eq!(
    policy.delay_for_error(1, ErrorKind::rate_limited_after(60_000)),
    Some(60_000) // server Retry-After honored above the cap
);
println!("worst-case waiting: {} ms", policy.worst_case_total_delay_ms());
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program
(it prints the delays a caller would sleep; it does not actually wait).

## Build / test (plain rustc, no Cargo)

```sh
cd rattle-retry
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-retry-test
/tmp/rattle-retry-test

# Example:
rustc --edition 2021 --crate-type rlib --crate-name rattle_retry src/lib.rs -o /tmp/librattle_retry.rlib
rustc --edition 2021 examples/basic.rs --extern rattle_retry=/tmp/librattle_retry.rlib -o /tmp/rattle-retry-basic
/tmp/rattle-retry-basic
```

## Build (Rattle / Bazel)

`BUILD.bazel` declares the library with the Rattle rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-retry",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

This Bazel target has not been built with the Rattle toolchain yet (see
Status above).

## Notes / limitations

- Jitter is deterministic by design (reproducible tests, spread by seed),
  not a cryptographic random source. Give different clients/operations
  different seeds so they do not retry in lockstep.
- `Retry-After` is honored above `max_delay_ms` on purpose; only the
  deadline and attempt budget can refuse it.
- Worst-case/total delay estimates exclude how long attempts themselves
  take and any `Retry-After` overrides.
- The caller owns sleeping, timing, and actually re-running the
  operation; there is no `retry(|| ...)` executor helper.

## License

MIT

## Keywords

rattle, rust, retry, exponential backoff, jitter, retry-after, rate limit, deadline, resilience, http retry, std only, zero dependencies

## FAQ

**Q: Does rattle-retry sleep or re-run my operation?**
A: No. It never sleeps, spawns threads, reads a clock, or does I/O. `decide(...)` / `delay_for_attempt(n)` tell the caller whether to retry and after how many ms; the caller sleeps and re-runs. There is no `retry(|| ...)` executor helper.

**Q: Is the jitter random?**
A: It is deterministic seeded jitter (SplitMix64): same seed + same attempt = same delay on every run/machine, which makes tests reproducible. Give different clients/operations different seeds so they do not retry in lockstep. It is not a cryptographic random source.

**Q: How are HTTP errors classified?**
A: `ErrorKind::from_http_status` maps 429 → rate-limited (server `Retry-After` overrides backoff, even above the cap), 408/5xx → transient, everything else → permanent (never retried). Deadline and attempt budget still apply.

**Q: Is it verified with the Rattle compiler?**
A: No. Logic tested with rustc 1.75 (24 tests, std only); not yet compiled/verified with the Rattle compiler.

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
