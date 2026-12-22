# Writing a Rattle Package — The Complete Guide

![Version](https://img.shields.io/badge/version-0.3.0-blue)
![Libraries](https://img.shields.io/badge/libraries-15-informational)
![Tests](https://img.shields.io/badge/tests-362%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-green)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

*For developers who want to build their own package for the
[Rattle language](https://github.com/anthropics/rattle) and publish it so
other people can install it. Written against rattle-libraries v0.3.0
(15 libraries, 362 tests passing with `rustc`), by Its2Pawan.*

> **Read this first — honest status.** Rattle is a research preview: not
> maintained, not security audited, with known holes. Nothing in this
> project has been compiled or verified with the Rattle compiler yet,
> because building that compiler takes roughly 4–6 hours on 12 cores with
> 32 GiB RAM, which our current machine does not have. Package logic here
> is written in a plain-Rust subset (std only, zero external crates) and
> tested with `rustc`. Do not promise users more than that.

> **Unofficial, not affiliated with Anthropic.** This guide and the
> rattle-libraries project are community work by Its2Pawan, not affiliated
> with, endorsed by, or supported by Anthropic. TLS (`rattle-tls`) is
> design-only, and the libraries are rustc-tested, not Rattle-compiler
> verified.

**Companion files:**

- [`template/`](../template/README.md) — copy-paste starter package
  (`rattle-example`, with working code and passing tests)
- [`PUBLISHING.md`](PUBLISHING.md) — pre-publish checklist, checksum
  method, and the RattleHub registry index entry format
- [`INSTALL.md`](INSTALL.md) — how users install packages today

---

## What is a Rattle package, and who is this guide for?

[Rattle](https://github.com/anthropics/rattle) is a Rust-like,
dependently-typed, verified systems language. Programs look like Rust, but
functions can carry contracts (`requires` / `ensures`), and those contracts
are proved in AnTT, a proof assistant in the style of Agda. In a full Rattle
crate, code lives in `.rt` files with `specs/` and `proofs/` folders of
`.antt` files beside it.

A **Rattle package** in this project (`rattle-libraries`, v0.3.0) is one
small, self-contained library for that language: one folder, one
`src/lib.rs`, one `BUILD.bazel`, one `README.md`, and one runnable example.
The fifteen packages in v0.3.0 are `rattle-json`, `rattle-http`,
`rattle-websocket`, `rattle-discord`, `rattle-tls`, `rattle-lavalink`,
`rattle-queue`, `rattle-config`, `rattle-logging`, `rattle-sha256`,
`rattle-uuid`, `rattle-cache`, `rattle-retry`, `rattle-redis`, and
`rattle-discord-commands` — the pieces a Discord
bot needs that Rattle's standard library does not provide yet (it has
TCP/UDP sockets, threads, and files, but no JSON, HTTP, WebSocket, or TLS).

Each package is written in a plain-Rust subset: **std only, zero external
crates**. That is deliberate. The same source that is meant for Rattle's
Rust dialect also compiles and runs its unit tests with plain `rustc`
today — 362 tests across the fifteen packages.

This guide is for:

- **Contributors** adding a sixteenth package (or fixing one of the fifteen) who
  want the folder shape, naming, and checks to match the existing ones.
- **Rust programmers** curious about Rattle who want to see how a library
  is structured before they touch proofs.
- **Bot authors** (for example, the Noor music bot that `rattle-queue` and
  `rattle-lavalink` were built for) who want to understand what they are
  depending on.

It assumes you can read basic Rust. It does not assume you know Bazel,
AnTT, or proof assistants — where those appear, they are explained at the
level you need for Part 1.

## Honest status — read this first

> **Rattle is a research preview.** It is not maintained as a production
> language, not security audited, and has known holes. Do not build
> production systems on it, and do not expect stability.
>
> **Nothing in this project has been compiled or verified with the Rattle
> compiler.** Building that compiler takes roughly 12 cores, 32 GiB of
> RAM, and 4–6 hours, which our current VM cannot do. So compiler
> verification is not possible for us right now, and this guide does not
> claim otherwise.
>
> **What is verified is the logic, with `rustc`.** Every package compiles
> with plain `rustc --edition 2021 --test src/lib.rs` (std only) and its
> unit tests pass. That proves the code behaves as its tests describe
> under Rust semantics. It does **not** prove the contracts, and it does
> not prove the Rattle compiler would accept the code.
>
> Contract lines in doc comments (`requires:` / `ensures:`) are
> **documentation only** at this stage — a precise statement of intent
> that a future Rattle/AnTT proof would have to discharge. They are not
> checked by `rustc`.
>
> One package, `rattle-tls`, is **design only**: an interface, a
> placeholder that always errors, and a design document for an FFI
> backend. There is no TLS implementation, and no hand-written
> cryptography anywhere in the project.

If you came here expecting a verified, production-ready ecosystem, please
reset that expectation now. What you get is real, tested protocol and
logic code, written so it *can* move to Rattle when a compiler is
available — nothing more, and the READMEs say so on every package.

## Folder structure

Every package has exactly this shape (using `rattle-queue` as the model):

```text
rattle-queue/
├── BUILD.bazel        # Bazel target: how Rattle would build this library
├── README.md          # What it does, honest status, API, build/test commands
├── examples/
│   └── basic.rs       # One runnable program using the public API
└── src/
    └── lib.rs         # The whole library, including its unit tests
```

### `src/lib.rs` — the library itself

One file, on purpose. It starts with a crate-level doc comment (`//!`)
that states, in order: what the library is, that it is plain Rust / std
only / zero external crates, the honest status line ("logic tested with
rustc; not yet compiled/verified with the Rattle compiler"), what is
deliberately out of scope, and the contracts note. Copy that header shape
from `rattle-queue` and change the nouns.

Below the header: the public types and functions, each with doc comments,
and at the bottom a `#[cfg(test)]` module with the unit tests. Tests live
in the same file so `rustc --test src/lib.rs` runs everything with no
Cargo project and no dependencies. Every behaviour the README claims
should have a test here; if it is not tested, the README must not claim
it.

Keeping the library to one file also keeps the future Rattle port simple:
one crate, one source file to convert to `.rt` plus `specs/`/`proofs/`
when proofs are written.

### `BUILD.bazel` — the Rattle/Bazel target

This declares the library to Bazel using Rattle's rule:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-queue",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

- `name` matches the folder name exactly.
- `srcs` lists the source file(s). For these packages it is just
  `src/lib.rs`.
- `deps` is `["@rattle//library/std"]` — `Vec`, `Box`, and friends come
  with `std`. Add another package here only if the code truly depends on
  it; prefer no inter-package dependencies so each package stays usable
  alone.
- `visibility = ["//visibility:public"]` lets other Bazel modules depend
  on it, e.g. `@rattle_libraries//rattle-queue:rattle-queue`.

Honest note, repeated in each README: this target has **not** been built
with the Rattle toolchain yet. It exists so the package can drop into a
Rattle monorepo when a compiler is available.

### `README.md` — the contract with the reader

The README is where honesty lives. Following `rattle-queue`, it contains:

1. Title, badges (language, dependencies, license, status), and a short
   paragraph: what it does and what it deliberately does not do.
2. **Status — read this first**: the rustc-tested / not-Rattle-verified
   statement, before any feature list.
3. Features, as a concrete list (not marketing).
4. API examples — real code against the real public API.
5. Build/test commands for plain `rustc`, and the Bazel target.
6. Notes / limitations — edge cases, what counts as what, anything a
   caller could get wrong.
7. License (MIT for this project).

If a feature is a placeholder, the README says so in the features list,
not in a footnote. `rattle-tls` is the model: "Design only" is in the
first line a reader sees.

### `examples/basic.rs` — one runnable program

A small `main()` that uses the public API the way a real caller would,
with the exact `rustc` commands to build and run it in a comment at the
top. It should print something a human can eyeball for correctness. It is
not a test (tests live in `lib.rs`), and it must not contain secrets —
use `YOUR_BOT_TOKEN`-style placeholders and `example.invalid` URLs.

## Naming

- Folder and Bazel target name: **`rattle-<name>`** — the `rattle-`
  prefix, then a short noun describing the one thing the package does:
  `rattle-json`, `rattle-queue`, `rattle-logging`.
- **Lowercase only, hyphens between words.** No underscores, no camelCase,
  no version numbers in the name. `rattle-discord-commands` is fine;
  `Rattle_DiscordCommands` is not.
- The Rust crate name is the same with underscores, because Rust
  identifiers cannot contain hyphens: folder `rattle-queue` →
  `use rattle_queue::{...}` and `--crate-name rattle_queue`.
- Pick a name that says what it is, not what it hopes to become. If the
  package is design-only or partial, the name stays honest and the
  README/status carries the caveat — do not hide a placeholder behind a
  grand name.
- One package, one job. If you need "and" to describe it, it is probably
  two packages.

## Creating a new package, step by step

Say you are adding `rattle-uuid`-style functionality as a new package
called `rattle-example`. (Use your real name in place of `example`.)

**1. Create the folders.**

```sh
cd rattle-libraries
mkdir -p rattle-example/src rattle-example/examples
```

**2. Write `src/lib.rs`, tests included.** Start from the header shape of
an existing package, then the smallest useful API, then tests for every
claim. Std only; no external crates; no hand-written cryptography.

**3. Run the tests with plain rustc.** No Cargo needed:

```sh
rustc --edition 2021 --test rattle-example/src/lib.rs -o /tmp/rattle-example-test
/tmp/rattle-example-test
```

All tests must pass before you write a single README claim.

**4. Write `examples/basic.rs`** and check it actually runs:

```sh
rustc --edition 2021 --crate-type rlib --crate-name rattle_example \
  rattle-example/src/lib.rs -o /tmp/librattle_example.rlib
rustc --edition 2021 rattle-example/examples/basic.rs \
  --extern rattle_example=/tmp/librattle_example.rlib -o /tmp/rattle-example-basic
/tmp/rattle-example-basic
```

**5. Add `BUILD.bazel`** by copying an existing one and changing the name:

```python
load("@rattle//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "rattle-example",
    srcs = ["src/lib.rs"],
    deps = ["@rattle//library/std"],
    visibility = ["//visibility:public"],
)
```

**6. Write `README.md`** following the structure above — status box
first, features second, and only claims your tests back up. Include the
exact test/example commands from steps 3–4 with your package's name.

**7. Run the whole suite** so you know you broke nothing else:

```sh
./run-tests.sh
```

This compiles each of the fifteen v0.3.0 libraries with `rustc --test` and
reports pass/fail counts. If you are adding a package to the project
proper, it also needs to be added to that script's library list, the root
README table, and `CHANGELOG.md` under "Unreleased" — and the pip-bundled
copy under `rattle_libs/data/<library>/` must be kept in sync. Those
project-level steps are covered by `CONTRIBUTING.md`; the point here is:
a package is not done when its own tests pass, it is done when the whole
suite still passes and the docs match reality.

**8. Say what you did not do.** If it is not Rattle-verified (it is not),
the README says so. If part of it is a placeholder, the README says so.
No fake claims, ever — that is the project's first ground rule.

## Rust dialect rules for Rattle

Rattle looks like Rust, but it is not Rust. The rules below come from the
project's Rattle skill notes (`~/workspace/custom-skills/rattle/SKILL.md`),
which summarise Rattle's own guide. Writing to these rules now — even
while testing with `rustc` — is what makes a later port to real Rattle
(contracts in `.rt`, specs/proofs in AnTT) feasible instead of a rewrite.

### Contracts: `requires` / `ensures`

In real Rattle, a function signature can carry clauses:

```rattle
#[total]
pub fn find(items: &[u32], key: u32) -> Option<usize>
    ensures hit { (i : ℕ) → result ≡ Some i → item_at items.now i ≡ Some key }
    ensures miss { result ≡ None → (i : ℕ) → item_at items.now i ≢ Some key }
{ /* body */ }
```

- `requires` is what the **caller** must guarantee before the call.
- `ensures` is what the **function** guarantees afterwards, about
  `result` and about mutated state (`x.old` / `x.new` for `&mut x`,
  `x.now` for `&x`).
- A caller never sees the body — only the contract. So a contract must
  cover each case of the result and the new state. A contract can be too
  weak and still "prove"; the discipline is to break the body on purpose
  and check the build refuses it.
- Never get a pass by weakening a contract, strengthening a `requires`,
  or adding `proved = False`, `unproved`, or `axioms` unless explicitly
  asked. If a claim cannot be proved, say which goal is open and why.

In **this project's packages today**, the same intent is written as doc
comments, because `rustc` cannot check Rattle clauses:

```rust
/// Append a track to the end of the upcoming queue.
///
/// ensures: `len()` grows by exactly 1; `peek()` is unchanged unless the
/// queue was empty.
pub fn add(&mut self, track: Track) {
    self.upcoming.push(track);
}
```

Write these lines as if a proof will one day have to discharge them:
precise, falsifiable, covering the empty/error cases — not "works
correctly". And remember the header note: they are documentation, not
proofs, until a Rattle compiler says otherwise.

### `#[unconfined]` — when proofs stop

Some operations cannot live inside the verified world: printing to stdout
is the classic example. In Rattle, `println!` needs `#[unconfined]`, and
an unconfined function can promise nothing — `main` marked unconfined has
no contract worth the name. The pattern is:

- Keep the logic in ordinary (confined) functions with contracts.
- Put `#[unconfined]` only on the thin shell that does I/O, and have it
  call the contracted functions.
- Never spread `#[unconfined]` inward to make a proof problem go away.
  Each unconfined function is a hole in the guarantee; keep holes small,
  named, and at the boundary.

That is exactly why these packages are pure logic: `rattle-queue` does
not print, play audio, or talk to Discord. The bot (unconfined shell)
owns I/O and calls `next()` / `skip()` / `previous()`.

### FFI = axiom

Foreign code (C, or a Rust crate reached through a shim) is outside the
proof. In Rattle, an FFI declaration becomes an **axiom**: the prover
trusts its stated contract without checking the implementation, so the
foreign code joins the trusted base and proofs about callers say nothing
about the backend.

Consequences for package design:

- Use FFI only where you must — the standing example is TLS, which must
  come from a vetted library (rustls preferred, OpenSSL alternative)
  through a thin C-ABI shim, never hand-written crypto.
- Keep the FFI surface tiny (`connect`, `read`, `write`, `shutdown`,
  `peer_certificate_info` in the `rattle-tls` plan) and state exactly
  what is being trusted in each axiom's contract, e.g. "returns plaintext
  only after a verified handshake for `server_name`".
- Keep security-critical checks (certificate verification) inside the
  vetted backend.
- Document the trust boundary in the README. A reader must be able to
  see where proof ends and trust begins.

### Habits from Rust that fail in Rattle

- **Scope/drop:** a struct, enum, type parameter, closure parameter, or
  `dyn` cannot simply go out of scope unless it is `Drop` or `Copy`.
  Write `#[derive(Drop)]`, `T: Drop`, `impl Fn(u8) + Drop`,
  `Box<dyn S + Drop>` as needed.
- **Arithmetic and indexing are goals:** `+`, `[i]`, `as`, and float
  operators generate proof obligations (overflow, bounds, casts);
  nothing checks them at run time. Prefer checked patterns, bounds you
  can state in `requires`, and indices over raw pointers.
- **Iterator chains are hard to prove.** So are closures capturing
  `&mut`, `dyn`, `Cell`, and match guards. Prefer explicit `for` loops
  (easiest: over a slice/`Vec`, where the invariant talks about what is
  left), generics over `dyn`, `&mut` over interior mutability, and plain
  match arms.
- **Every loop needs an invariant first** in real Rattle (in
  `proofs/Invariants.antt`), and a `while`/`loop` in total code also
  needs a termination measure. When writing package logic now, ask
  yourself what the invariant would be — if you cannot state it, the
  loop is probably too clever.
- **Raw pointers need proofs by hand** and are much more work. Use
  indices, `split_at_mut`, or the library's collections instead.
- **Impls cannot add clauses.** Put contracts on the trait, over a
  `ghost` member.
- **Targets:** without `#![targets("x86_64-linux")]` at the top of a
  `.rt` file, every goal must also hold for a 32-bit `usize`. State your
  target.
- **Clause names bind variables:** in a contract pattern, `Some LIMIT`
  matches anything; write `result ≡ Some types.LIMIT` for a constant.

None of this is enforced by `rustc` today. It is a writing discipline
that keeps the door to verification open.

## Walkthrough: a small package, modelled on `rattle-queue`

`rattle-queue` is a good model because it is pure logic with a clear
boundary: a music queue core (loop modes, seeded shuffle/unshuffle,
history, autoplay placeholder, duration/progress formatting) that a bot
drives, with no audio, network, or Discord code inside. 29 tests, std
only. Here is its shape in miniature — the same shape your package
should have, with the code kept deliberately small.

**The header** (`src/lib.rs`, first lines) states identity, constraints,
status, boundary, and the contracts note before any code:

```rust
//! rattle-queue — a dependency-free music queue core (built for Noor).
//!
//! Written in plain Rust (std only, zero external crates) so the logic can be
//! compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! This is pure logic only: no audio decoding, no network, no Discord.
//! A bot (e.g. Noor) owns playback and calls [`Queue::next`] /
//! [`Queue::skip`] / [`Queue::previous`] when a track ends or a user acts.
//!
//! # Contracts note
//! Some functions carry Rattle-style `requires:` / `ensures:` lines in their
//! doc comments. These are documentation only — they are **not** proved by
//! rustc and have **not** been verified by the Rattle compiler.
```

**A public type** is plain data with a constructor that makes invalid
states hard to build — note `duration_ms: None` means "live stream",
stated in the doc comment rather than encoded as a magic `0`:

```rust
/// One track in the queue.
///
/// `duration_ms` is `None` for live streams / unknown duration; such tracks
/// format as `LIVE` (see [`format_duration_ms`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub author: String,
    pub duration_ms: Option<u64>,
    pub uri: String,
    pub requester: String,
    pub source: Source,
}
```

**A method** carries its contract in the doc comment, precise enough to
test (and, one day, to prove):

```rust
/// Insert a track so it plays next (front of the upcoming queue).
///
/// ensures: `peek()` is the inserted track; `len()` grows by exactly 1.
pub fn add_next(&mut self, track: Track) {
    self.upcoming.insert(0, track);
}
```

**The example** (`examples/basic.rs`) shows a caller using only the
public API — this is also the unconfined shell pattern in miniature:
all the `println!` lives here, none in the library:

```rust
use rattle_queue::{LoopMode, Queue, Source, Track};

fn main() {
    let mut queue = Queue::new();
    queue.add(Track::new(
        "Midnight Drive", "Neon Coast", 225_000,
        "https://example.invalid/midnight-drive", "Pawan", Source::YouTube,
    ));
    queue.add_next(Track::live(
        "Lo-fi Radio", "Chill Desk",
        "https://example.invalid/radio", "Pawan", Source::YouTube,
    ));

    let now = queue.next().expect("queue is not empty");
    println!("Now playing: {}", now);          // LIVE track
    queue.set_loop_mode(LoopMode::Queue);
    queue.shuffle(42);                          // deterministic for this seed
    queue.unshuffle();                          // original order restored
    println!("{}", queue.queue_page(1, 10));
}
```

**Checking it** is the two commands from the README — tests, then the
example:

```sh
cd rattle-queue
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-queue-test
/tmp/rattle-queue-test        # 29 tests, all passing at v0.3.0

rustc --edition 2021 --crate-type rlib --crate-name rattle_queue \
  src/lib.rs -o /tmp/librattle_queue.rlib
rustc --edition 2021 examples/basic.rs \
  --extern rattle_queue=/tmp/librattle_queue.rlib -o /tmp/rattle-queue-basic
/tmp/rattle-queue-basic
```

That is the whole pattern: honest header, plain types, contracted
methods, tests for every claim, I/O only in the example/caller, a
`BUILD.bazel` ready for a Rattle toolchain that we cannot run yet, and a
README that says exactly that. Follow it, and your package will fit
beside the existing fifteen.

---

*Part 1 ends here. Suggested next parts: (2) using packages from a bot —
install routes and Bazel wiring; (3) from doc-comment contracts to real
Rattle clauses, specs, and AnTT proofs, once a compiler is available.*

---

## 1. Writing tests

### 1.1 Where tests live: inline `#[cfg(test)]`

Every library in this repo keeps its tests **inside the same file** as the
code, in a `#[cfg(test)] mod tests` block at the bottom of
`<lib>/src/lib.rs`. There is no separate `tests/` folder and no Cargo
project: each library is one self-contained file (std only, zero external
crates), so `rustc --test` can compile and run it directly.

The shape, taken from `rattle-queue/src/lib.rs`:

```rust
// ... library code above ...

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str) -> Track {
        Track::new(
            title,
            "Artist",
            180_000,
            &format!("https://example.invalid/{}", title),
            "Pawan",
            Source::YouTube,
        )
    }

    #[test]
    fn add_peek_len() {
        let mut q = Queue::new();
        assert!(q.is_empty());
        assert_eq!(q.peek(), None);
        q.add(track("A"));
        q.add(track("B"));
        assert_eq!(q.len(), 2);
        assert_eq!(q.peek().unwrap().title, "A");
        assert_eq!(q.peek_at(2), None);
    }
}
```

Rules that follow from this layout:

- `use super::*;` gives tests access to private items too, so you can
  test internal helpers directly instead of widening the public API just
  for tests.
- Small builder helpers (`track(...)`, `queue_of(...)`) live inside the
  test module. Keep them there; do not ship test fixtures in the library
  code.
- Test names say what is being proven: `remove_middle_and_out_of_range`,
  `loop_track_repeats_until_skip`, `shuffle_same_seed_same_order`. A
  failing test name should already tell the reader what broke.
- One behaviour per test. If a test needs the word "and" twice, split it.

### 1.2 What to test: happy path, edge cases, error cases

For every public function, write tests in three groups.

**Happy path** — the normal, expected use works:

- `add` then `peek` returns the first track; `next` plays through the
  queue in order.
- A JSON object parses and serializes back to the same text.
- A valid `.env` line produces the expected key/value pair.

**Edge cases** — boundaries and empty/degenerate inputs:

- Empty queue: `peek()` is `None`, `remove(0)` is `None`,
  `move_track(0, 0)` on an empty queue returns `false`.
- Same-index move is an ok no-op; out-of-range move returns `false` and
  leaves the queue unchanged (assert the unchanged state, not just the
  return value).
- Removing the last element, then removing again.
- Loop modes at the boundary: loop-track repeats until `skip` breaks it;
  loop-queue requeues the finished track.
- Parser limits: nesting deeper than the depth limit is a clean error,
  not a stack overflow; `1.` , `01`, and bare `-` are rejected numbers.
- Length boundaries in protocol code: WebSocket payload lengths around
  125 / 126 / 127, where the frame encoding changes shape.

**Error cases** — invalid input fails cleanly and says why:

- Malformed JSON returns an error carrying byte position and
  line/column — test the position, not only `is_err()`.
- A header value containing CRLF is rejected (injection guard), not
  silently written into the request.
- A missing required config key is an error naming the key; a typed
  getter on a non-numeric value errors instead of returning a default.
- `NotImplementedTls` fails **every** operation with
  `Error::NotImplemented` — the placeholder's error behaviour is itself
  tested, so it can never quietly start "working".

A useful check before you call a library done: break the code on purpose
(change a `<` to `<=`, drop a guard) and confirm at least one test fails.
A test suite that cannot fail proves nothing.

### 1.3 Deterministic tests: seeded randomness, caller-supplied time

Tests must give the same result on every run, on every machine. Two
sources of flakiness are banned by design in this repo:

**Randomness takes a seed.** `rattle-queue` shuffles with a tiny
SplitMix64 PRNG instead of any OS randomness, and the caller passes the
seed:

```rust
#[test]
fn shuffle_same_seed_same_order() {
    let mut q1 = queue_of(&["A", "B", "C", "D", "E"]);
    let mut q2 = queue_of(&["A", "B", "C", "D", "E"]);
    q1.shuffle(42);
    q2.shuffle(42);
    assert_eq!(titles(&q1), titles(&q2));
}
```

Same seed + same starting order = same shuffled order, forever. If your
library needs randomness (shuffle, jitter, sampling, ID generation),
accept a seed or an injected generator — never read OS entropy inside
logic you want to test. (Note: a seeded PRNG like this is for
reproducibility, **not** for security. Never use it for tokens, keys, or
anything an attacker must not predict.)

**Time is supplied by the caller.** Logic that depends on "now" —
timestamps, expiry, rate-limit windows, reconnect backoff — should take
the current time (or a duration) as a parameter instead of reading the
system clock internally. Then a test passes a fixed timestamp and asserts
the exact formatted output or the exact wait decision, with no sleeping
and no dependence on when the test runs. The thin outer layer that
actually reads the clock stays untested-by-unit-test and as small as
possible; everything decision-shaped stays pure and testable.

The same principle covers the rest: no network, no filesystem, no
environment variables, no real tokens inside unit tests. Protocol logic
(build the request bytes, parse the response bytes) is tested against
fixed byte strings; the socket that would carry those bytes is somebody
else's layer. If a test needs the network to pass, it is not a unit test
for this repo — redesign until the logic is separable.

---

## 2. Running tests

### 2.1 One library

From the repository root:

```bash
rustc --edition 2021 --test <lib>/src/lib.rs -o /tmp/test && /tmp/test
```

For example:

```bash
rustc --edition 2021 --test rattle-json/src/lib.rs -o /tmp/test && /tmp/test
```

No Cargo, no dependencies to fetch: if it does not compile with this one
command, the library has broken the repo's core rule (std only, single
file). To run a single test by name, pass a filter to the test binary:
`/tmp/test shuffle_same_seed`.

### 2.2 All libraries

```bash
./run-tests.sh
```

The script compiles each library with `rustc --test`, runs it, parses the
`test result:` line, and prints a summary (`Passed: N`, `Failed: N`). It
exits non-zero if any library fails to compile or any test fails, so it
is safe to use as a CI gate. At v0.3.0 it reports **362 passed, 0
failed** across the 15 libraries.

Read the script's own header before quoting its results:

> This verifies the logic with rustc. It does NOT verify anything with
> the Rattle compiler, which is not available in this environment.

A green `run-tests.sh` means "the logic is real and tested as plain
Rust". It never means "verified by Rattle". Keep that sentence attached
to the number wherever you publish it.

### 2.3 Adding a new library to `run-tests.sh`

The script keeps the library list in one variable near the top:

```bash
LIBS="rattle-json rattle-http rattle-websocket rattle-discord rattle-tls rattle-lavalink rattle-queue rattle-config rattle-logging"
```

To add your library:

1. Create the folder with the standard shape: `<lib>/src/lib.rs`
   (with its inline `#[cfg(test)]` tests), `<lib>/README.md`,
   `<lib>/BUILD.bazel`, and `<lib>/examples/basic.rs` where an example
   makes sense.
2. First prove it standalone:
   `rustc --edition 2021 --test <lib>/src/lib.rs -o /tmp/test && /tmp/test`
   must pass with zero warnings you have not explained.
3. Append your folder name to the `LIBS="..."` string in
   `run-tests.sh` (space-separated, folder name exactly as on disk).
   That is the only edit the script needs — the loop derives the source
   path (`$lib/src/lib.rs`) and the temp binary name (`/tmp/${lib}-test-bin`)
   from the folder name.
4. Run `./run-tests.sh` and confirm your library appears in the output
   and the total passed count increased by exactly your test count.
5. Update the library table and total in the root `README.md` in the
   same change, so the published number never drifts from the script.

Do not add a library to `LIBS` before its standalone command passes, and
do not remove a failing library from `LIBS` to make the summary green —
fix it or label it honestly (next section).

---

## 3. Honest status rules

These rules are not decoration. Rattle is a research preview, this repo
is unofficial, and readers will build on what you claim. Claim exactly
what you have proven — no more.

### 3.1 Label what is not verified

Every README, release note, and announcement separates three states:

| State | Wording to use |
|---|---|
| Logic tested with rustc | "Logic tested with rustc (plain Rust, std only); N tests passing." |
| Compiled/verified with the Rattle compiler | Only say this after a real Rattle/Bazel build passes. Until then: "**Not yet compiled or verified with the Rattle compiler.**" |
| Designed but not implemented | "**Design only — not implemented.**" at the top, not in a footnote. |

At v0.3.0, 14 of the 15 libraries are in state 1, none in state 2, and
`rattle-tls` is state 3. Badges must match: a yellow "Rattle compiler:
not yet verified" badge is honest; a green "verified" badge would be a
lie. If you are not sure which state something is in, it is in the lower
one.

### 3.2 Never present a fake or placeholder feature as working

- A placeholder must fail loudly. `NotImplementedTls` returns
  `Error::NotImplemented` from every operation, deliberately, so nothing
  built on it can accidentally pretend a plaintext (or nonexistent)
  connection is secure. Copy that pattern: stubs error, they do not
  return plausible-looking success.
- No demo data, sample prices, fake progress percentages, or
  "coming soon" buttons presented as features. If a feature does not
  exist, the README says it does not exist.
- Test counts, versions, and statuses in docs must be the real current
  numbers, updated in the same commit that changes them.
- If a build, deploy, or publish step has not been checked live, say
  "pushed, not yet live-checked" — never "done" or "100% fixed".

### 3.3 Do not write your own cryptography

TLS is design-only in this repo for one reason: **writing cryptography
from scratch would be irresponsible.** A hand-rolled TLS stack that
"works" in tests can still be silently broken against real attackers —
bad randomness, missing certificate checks, timing leaks — and the
failure mode is users believing a connection is secure when it is not.

So the rule for every package here:

- No home-grown encryption, signing, key exchange, or certificate
  verification. Ever. Not even "temporarily".
- The planned route is FFI to a vetted implementation (rustls shims
  preferred, OpenSSL alternative — see `rattle-tls/DESIGN.md`), with
  certificate verification on by default.
- Small non-security hashes are the narrow exception, and they must be
  labelled as such: `rattle-websocket` includes its own SHA-1 + Base64
  **only** because the RFC 6455 handshake accept-key is defined that way.
  It is a protocol checksum, not security crypto, and the README says
  so. If your hash protects anything, it is security crypto — stop and
  use a vetted library through FFI instead.
- Remember that FFI calls become axioms in Rattle: proofs stop at that
  boundary. Say so wherever you describe the design; do not imply the
  verified core covers the foreign code.

### 3.4 Secrets never get committed

- Tokens, passwords, API keys, and private keys never enter the repo —
  not in code, not in tests, not in examples, not in commit history.
  History counts: a secret committed and later deleted is still leaked
  and must be rotated.
- Examples and docs use an obvious placeholder:

```rust
let token = "YOUR_BOT_TOKEN"; // replace locally; never commit a real token
```

- Real values come from the environment or a config file that is
  git-ignored. `rattle-config` exists for exactly this: parse `.env`,
  typed getters, and secret masking so logs print `pl****ue` instead of
  the value. Use masking anywhere a secret could reach a log line, an
  error message, or a `Debug` print.
- Test fixtures use fake values that are visibly fake
  (`placeholder-token-value`, `https://example.invalid/...`). If a test
  needs a realistic-looking secret, it is designed wrong.
- If a real secret ever lands in chat, an issue, or a commit: revoke and
  rotate it first, clean up second. Do not reuse it "because it was only
  visible briefly".

---

## 4. README template

Copy this into `<lib>/README.md` and replace every `<...>` placeholder.
Delete sections that genuinely do not apply, but never delete the Status
section — that is the one that keeps the package honest.

````markdown
# <lib-name>

![Language](https://img.shields.io/badge/language-Rust%20%2F%20Rattle-orange)
![Dependencies](https://img.shields.io/badge/dependencies-none-brightgreen)
![Tests](https://img.shields.io/badge/tests-<N>%20passing%20(rustc)-blue)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![Version](https://img.shields.io/badge/version-<x.y.z>-blue)
![License](https://img.shields.io/badge/license-MIT-green)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

<One or two sentences: what this library does, and which gap in Rattle's
standard library it fills.>

**Author:** Its2Pawan · Part of the
[rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
monorepo (unofficial — not affiliated with the Rattle project).

## Status — read this first

> Logic tested with rustc (plain Rust, std only, zero external crates);
> <N> tests passing. **Not yet compiled or verified with the Rattle
> compiler.** <If design-only, say so here in bold, first line.>

## Install

Rattle has no official package registry yet, and this library is not
published on npm or PyPI. Install from GitHub:

**npx (needs Node 18+)**

```bash
npx -y github:Its2Pawan/rattle-libraries install --lib <lib-name>
```

**pip (needs Python 3.9+)**

```bash
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install --lib <lib-name>
```

**Bazel / git (native Rattle route, not yet compiler-verified)**

Add the repo as a Bazel module dependency (`git_override`, or
`local_path_override` for a local checkout) and depend on
`@rattle_libraries//<lib-name>:<lib-name>`. See
[docs/INSTALL.md](../docs/INSTALL.md).

## Usage

```rust
use <crate_name>::{<main types/functions>};

// <smallest real example that shows the main job of the library>
let token = "YOUR_BOT_TOKEN"; // placeholder — load real secrets from env/config, never commit them
```

See [`examples/basic.rs`](examples/basic.rs) for a runnable program.

## Features

- <feature, stated only if implemented and tested>
- <feature>

## Build & test (plain rustc, no Cargo)

```bash
rustc --edition 2021 --test <lib-name>/src/lib.rs -o /tmp/test && /tmp/test
# or, from the repo root, everything at once:
./run-tests.sh
```

## Limits

- <what this library deliberately does not do>
- <known edge cases / unsupported inputs>
- Not verified with the Rattle compiler yet (see Status).
- Rattle is a research preview; do not use this in production.

## License

MIT
````

Notes on filling it in:

- `<N>` is the real test count from running the command, not a target.
  Update it whenever tests are added or removed.
- The install commands above are the repo's real v0.3.0 routes
  (`npx -y github:Its2Pawan/rattle-libraries ...` and
  `pip install git+https://github.com/Its2Pawan/rattle-libraries`).
  Do not invent a registry name, an npm/PyPI package name, or a
  `rattle install` command — none of those exist.
- Keep the "unofficial" line. This repo is not part of the Rattle
  project, and the README must not imply otherwise.
- Usage examples must compile as written (against the rlib, like
  `examples/basic.rs`) and must use `YOUR_BOT_TOKEN`-style placeholders
  for anything secret.

---

## 5. FAQ

### When and how will Rattle-compiler verification happen?

When a machine big enough to build the compiler is available. Building
the Rattle compiler takes roughly **4–6 hours on 12 cores with 32 GiB
RAM**, which the current environment does not have — that, and nothing
else, is the blocker. The libraries are prepared for that day: each
folder already ships a `BUILD.bazel` declaring a `rattle_library` target
depending on `@rattle//library/std`, so each crate can drop into a Rattle
Bazel workspace.

When the compiler is available, verification means, per library:

1. Build with the Rattle/Bazel toolchain and fix whatever the dialect
   rejects (the code is written in Rattle's Rust dialect, but "written
   for" is not "accepted by" until the build says so).
2. Run the test suite under that toolchain, not only under `rustc`.
3. Write the contracts and proofs (`specs/`, `proofs/`, loop invariants)
   for the parts that claim verification — memory safety alone is not
   functional correctness, and IO code will be `#[unconfined]`.
4. Only then update the badges and status lines, library by library,
   with the exact compiler version and date that passed.

Until step 4 happens for a library, its status stays "not yet verified",
however green the rustc tests are. There is no promised date; anyone
quoting one is guessing.

### Why is TLS design-only? Why not just implement it?

Because a wrong TLS implementation is worse than none: it looks secure
while being breakable, and every bot built on it inherits the lie.
Cryptography needs vetted implementations, audited randomness, correct
certificate verification, and years of adversarial review — none of which
a from-scratch implementation in a research-preview language has.

So `rattle-tls` ships the interface (`TlsConfig`, the `TlsStream` trait,
hostname/SNI validation, an always-erroring `NotImplementedTls`
placeholder) plus `DESIGN.md`: the plan to bind a vetted backend through
FFI (rustls shims preferred, OpenSSL alternative), certificate
verification on by default, and the warning that FFI calls become axioms
in Rattle, so proofs stop at that boundary. Discord's `https://` REST API
and `wss://` gateway stay impossible until that backend exists — that is
stated plainly rather than papered over with fake TLS.

### What does Rattle's standard library have, and what is missing?

Based on the audit in [docs/STD-AUDIT.md](STD-AUDIT.md) (reading the
library source; itself not compiler-verified):

**Present in std:**

- `net` — TCP and UDP sockets (`TcpStream`, `TcpListener`, `UdpSocket`),
  IP/socket address types, and a DNS resolver submodule. Sockets are
  usable only from unconfined functions.
- `fs` — files and directories (`File`, `OpenOptions`, `read`, `copy`,
  `rename`, metadata, permissions, …).
- `thread` — spawning, scoped threads, `sleep`, `park`, thread-locals.
- `time` — `Instant`, `SystemTime`, `Duration` (clock reads are syscalls:
  unconfined or IO-clause only).
- `env` — reading arguments and environment variables (read-only;
  nothing sets an environment variable), current dir/exe, temp/home dir.
- Plus the usual core: collections (`HashMap`, `BTreeMap`, `VecDeque`,
  …), `sync` (mutexes, channels in the Rust dialect), `io`, `path`,
  `fmt`, and so on.

**Not in std:**

- **TLS / cryptography** — no TLS, no crypto primitives for security use.
- **HTTP** — no client or server; that is what `rattle-http` provides as
  protocol logic (request building, response parsing) over std TCP.
- **WebSocket** — no frames or handshake; `rattle-websocket` provides
  the RFC 6455 logic.
- **JSON** — not in std; `rattle-json` fills it.
- **Starting processes** — a `process` module exists, but there is no
  `Command`; std cannot spawn a child process.
- **Package manager** — no registry, no `rattle install`; dependencies
  are wired through Bazel modules.

That gap list is exactly why this repo exists: the protocol logic
(JSON → HTTP/WebSocket → Discord/Lavalink) is written and rustc-tested,
std supplies the TCP transport, and TLS remains the one missing piece
that must come from a vetted FFI backend.

### Is this an official Rattle package registry?

No. **This repository and any registry/index built on it are unofficial.**
Rattle (Anthropic's Rust-like verified language, a research preview) has
no official package registry yet, and this project is not affiliated
with or endorsed by the Rattle project. The npx/pip installers are
convenience routes that copy library folders out of this GitHub repo —
they are not npm or PyPI publications, and there is no `rattle install`
command behind them.

Treat everything here accordingly: useful, tested-as-plain-Rust protocol
logic for a research-preview language, with verification still to come.
Do not use it in production, and check the Status section of each
library before depending on it.

---

## Installing the reference libraries

```bash
# npx route (Node.js 18+; installs straight from GitHub, not npm)
npx -y github:Its2Pawan/rattle-libraries install

# pip route (Python 3.9+; installs straight from GitHub, not PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install
```

There is **no apt, npm, or PyPI package** for Rattle Libraries, and no
`rattle install` command — Rattle has no official package registry yet.
On Debian/Ubuntu, `apt` is only for the prerequisites, for example:

```bash
sudo apt update
sudo apt install -y git python3 python3-pip rustc nodejs
node --version   # must be 18+ for the npx route; distro versions can be older
python3 --version  # must be 3.9+ for the pip route
```

## The 15 reference libraries

| Library | Purpose | Tests (rustc) |
|---|---|---|
| `rattle-json` | JSON parser + serializer | 28 |
| `rattle-http` | HTTP/1.1 request builder + response parser | 33 |
| `rattle-websocket` | RFC 6455 WebSocket frames + handshake | 33 |
| `rattle-discord` | Discord gateway/REST protocol logic | 23 |
| `rattle-tls` | TLS interface + FFI design (**design-only, no implementation**) | 9 |
| `rattle-lavalink` | Lavalink v4 client protocol logic | 28 |
| `rattle-queue` | Music queue: loop, shuffle, history, autoplay | 29 |
| `rattle-config` | `.env` parser + typed config getters | 31 |
| `rattle-logging` | Leveled logger, plain/JSON formats | 30 |
| `rattle-sha256` | SHA-256 one-shot + streaming (integrity only) | 12 |
| `rattle-uuid` | UUID v4 generation, parse, validate | 15 |
| `rattle-cache` | LRU cache with per-entry TTL + stats | 18 |
| `rattle-retry` | Retry policy, backoff, jitter, deadline | 24 |
| `rattle-redis` | Redis RESP2 encoder + response parser | 26 |
| `rattle-discord-commands` | Discord slash-command payload builders | 23 |
| **Total** | **15 libraries** | **362** |

All 362 tests pass with plain `rustc --test` (std only, zero external
crates). That is **rustc-tested, not Rattle-compiler verified**: nothing
here has been compiled or verified with the Rattle compiler yet, and
`rattle-tls` is design-only.

## Keywords

Rattle language libraries, Discord bot libraries for Rattle, JSON parser,
HTTP/1.1 client logic, WebSocket RFC 6455, Lavalink v4 client, music queue,
Redis RESP2 protocol, SHA-256 checksum, UUID v4, LRU cache with TTL, retry
with exponential backoff, `.env` config parser, structured logging, and
Bazel `rattle_library` targets — written in Rattle's Rust dialect, std only.

## FAQ — more questions

### How do I install a Rattle package today?

There is no official registry or `rattle install` command. For this
repo, use `npx -y github:Its2Pawan/rattle-libraries install` (Node.js 18+)
or `pip install git+https://github.com/Its2Pawan/rattle-libraries` then
`rattle-libs install` (Python 3.9+), or depend on it through Bazel with
`git_override` — see [INSTALL.md](INSTALL.md).

### Is there an apt, npm, or PyPI package I should publish to?

No apt, npm, or PyPI package exists for Rattle Libraries; the installers
pull from GitHub. On Debian/Ubuntu, `apt` is only for prerequisites
(Node.js, Python, git, rustc). For discoverability, packages are listed
in the unofficial RattleHub index — see [PUBLISHING.md](PUBLISHING.md).

### What keywords should a Rattle package README use?

Name the real topic in plain words — for example "JSON parser",
"WebSocket RFC 6455", "Discord bot", "Lavalink client", or "Redis
RESP2" — plus "Rattle language" and the honest status. Do not stuff
keywords or claim Rattle-compiler verification you have not run.

## Links — more from Its2Pawan

- RattleHub (unofficial Rattle package index): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- Its2Pawan HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- GitHub: [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

> **Unofficial disclaimer:** Rattle Libraries is a community project by
> Its2Pawan. It is not affiliated with, endorsed by, or supported by
> Anthropic, and it is not an official Rattle package registry.
