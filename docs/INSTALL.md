# Installing Rattle Libraries

![Version](https://img.shields.io/badge/version-0.3.0-blue)
![Libraries](https://img.shields.io/badge/libraries-15-informational)
![Tests](https://img.shields.io/badge/tests-362%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-green)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

Libraries for the [Rattle language](https://github.com/anthropics/rattle)
(Anthropic's Rust-like, dependently-typed, verified systems language — a
research preview): `rattle-json`, `rattle-http`, `rattle-websocket`,
`rattle-discord`, `rattle-tls` (design only, no TLS implementation),
`rattle-lavalink`, `rattle-queue`, `rattle-config`, `rattle-logging`,
`rattle-sha256`, `rattle-uuid`, `rattle-cache`, `rattle-retry`,
`rattle-redis`, and `rattle-discord-commands` — 15 libraries in total,
with 362 tests passing under `rustc`.

By **Its2Pawan** — https://github.com/Its2Pawan · License: MIT

> **Unofficial, not affiliated with Anthropic.** Rattle Libraries is a
> community project by Its2Pawan; it is not affiliated with, endorsed by,
> or supported by Anthropic, and there is no official Rattle registry.

## Honest status — read this first

- **There is no package registry for Rattle.** Rattle is a Bazel
  monorepo; there is no crates.io-style registry to publish to. Every
  install route below therefore pulls from GitHub or from a local
  checkout, not from a registry.
- **Nothing here has been compiled or verified with the Rattle
  compiler.** Each library's logic is real and tested with plain
  `rustc --test` (std only, zero external crates; run `./run-tests.sh`
  in a checkout to see it). Building the Rattle compiler itself is
  heavy (roughly 4–6 hours on 12 cores with 32 GiB RAM, per the main
  README), so the Bazel route below is prepared from Rattle's own
  guide and example, but is **unverified** end to end.
- **`rattle-tls` is design-only.** It is an interface plus a design
  document for an FFI backend; every operation returns
  `Error::NotImplemented`. There is no TLS implementation, so no real
  `https://` / `wss://` connection (and therefore no live Discord
  connection) is possible yet.

There are three ways to get the libraries:

1. **npx** — copy the library folders into your project (Node.js).
2. **pip** — same installer, via Python.
3. **Bazel / git** — depend on this repository directly from your own
   Bazel module, the way Rattle itself is consumed.

Routes 1 and 2 vendor the source into your project; route 3 keeps it
as an external Bazel dependency. All three give you the same folders:
`rattle-json/`, `rattle-http/`, `rattle-websocket/`, `rattle-discord/`,
`rattle-tls/`, `rattle-lavalink/`, `rattle-queue/`, `rattle-config/`,
`rattle-logging/`, `rattle-sha256/`, `rattle-uuid/`, `rattle-cache/`,
`rattle-retry/`, `rattle-redis/`, `rattle-discord-commands/`, each with `src/lib.rs`, a `BUILD.bazel`, a README, and
(except TLS) an `examples/basic.rs`.

## Route 1: npx (Node.js)

Requires Node.js 18 or newer. The package is installed from GitHub:

```bash
# Install all 15 libraries into ./rattle-libraries/
npx -y github:Its2Pawan/rattle-libraries install

# Install into a specific project directory
npx -y github:Its2Pawan/rattle-libraries install ./my-bot

# Install only some libraries
npx -y github:Its2Pawan/rattle-libraries install ./my-bot --lib rattle-json rattle-discord

# Overwrite an existing rattle-libraries folder
npx -y github:Its2Pawan/rattle-libraries install ./my-bot --force
```

Other commands:

```bash
npx -y github:Its2Pawan/rattle-libraries list   # list libraries + test counts
npx -y github:Its2Pawan/rattle-libraries test   # run run-tests.sh (needs bash + rustc)
```

## Route 2: pip (Python)

Requires Python 3.9 or newer. The package is installed from GitHub:

```bash
pip install git+https://github.com/Its2Pawan/rattle-libraries.git
```

That provides a `rattle-libs` command with the same interface as the
npx route:

```bash
# Install all 15 libraries into ./rattle-libraries/
rattle-libs install

# Install into a specific project directory, subset, overwrite
rattle-libs install ./my-bot --lib rattle-json rattle-discord
rattle-libs install ./my-bot --force

rattle-libs list
```

After either installer route, your project contains a
`rattle-libraries/` folder with one subfolder per library. From there
you can test the logic with plain Rust today:

```bash
cd rattle-libraries
./run-tests.sh
```

…or wire the folders into a Bazel workspace as described next
(vendored variant at the end of the Bazel section).

## Route 3: Bazel / git

This is the native route: Rattle crates are Bazel targets
(`rattle_library` / `rattle_binary` rules), and Rattle's own guide
shows how to use it from your own Bazel module (see `tests/outside` in
the Rattle repository). This repository ships a root `MODULE.bazel`
declaring the module name `rattle_libraries`, so your module can
depend on it with a `git_override` or a `local_path_override`.

> **Unverified:** the snippets below follow Rattle's guide and its
> `tests/outside` example, and the exact target names in this
> repository, but no Bazel build with the Rattle compiler has been run
> against them yet. Expect proof work and possible fixes on first use.

### Prerequisites

- Bazel (Rattle's `tests/outside` example pins Bazel 9.3.1 in its
  `.bazelversion`).
- A Rattle checkout / the Rattle compiler toolchain. Rattle declares
  `module(name = "rattle")` with no version and is not in any
  registry, so your root module must point the `rattle` dependency at
  a real checkout itself. In the Rattle repository the Bazel module
  lives in the `rattle/` subdirectory, not the repository root, so a
  `local_path_override` should point at that subdirectory. (Whether a
  `git_override` with a subdirectory/`strip_prefix` works for Rattle
  is **unverified**; the local-path form is the one Rattle's own
  example uses.)
- Overrides are only honored in the **root** module, so both overrides
  below belong in your project's `MODULE.bazel`, even though
  `rattle_libraries` also declares its dependency on `rattle`.

### Option A: git_override (pin a commit)

In your project's `MODULE.bazel`:

```python
module(
    name = "my_bot",
    version = "0.1.0",
)

# Rattle itself: no registry, point at your checkout of the rattle/
# subdirectory of the Rattle repository.
bazel_dep(name = "rattle")
local_path_override(
    module_name = "rattle",
    path = "../rattle/rattle",  # adjust to your checkout layout
)

# Rattle Libraries, pinned to an exact commit.
bazel_dep(name = "rattle_libraries", version = "0.3.0")
git_override(
    module_name = "rattle_libraries",
    remote = "https://github.com/Its2Pawan/rattle-libraries.git",
    commit = "<full-commit-sha>",  # pin a commit that contains MODULE.bazel
)
```

Pin a full commit SHA, not a branch, so your build is reproducible.
Note: the pinned commit must be one that contains the root
`MODULE.bazel` in this repository; earlier commits predate it and
cannot be used as a Bazel module.

### Option B: local_path_override (local checkout)

Clone this repository next to your project and point at it:

```bash
git clone https://github.com/Its2Pawan/rattle-libraries.git
```

```python
module(
    name = "my_bot",
    version = "0.1.0",
)

bazel_dep(name = "rattle")
local_path_override(
    module_name = "rattle",
    path = "../rattle/rattle",  # adjust to your checkout layout
)

bazel_dep(name = "rattle_libraries", version = "0.3.0")
local_path_override(
    module_name = "rattle_libraries",
    path = "../rattle-libraries",
)
```

### Depending on the libraries

Each library is a public `rattle_library` target. Add the ones you
need to your binary's `deps` in your `BUILD.bazel`:

```python
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "program",
    deps = [
        "@rattle//library/std",
        "@rattle_libraries//rattle-json:rattle-json",
        "@rattle_libraries//rattle-http:rattle-http",
        "@rattle_libraries//rattle-websocket:rattle-websocket",
        "@rattle_libraries//rattle-discord:rattle-discord",
        # Design only: interface + FFI backend plan, no TLS implementation.
        "@rattle_libraries//rattle-tls:rattle-tls",
        "@rattle_libraries//rattle-lavalink:rattle-lavalink",
        "@rattle_libraries//rattle-queue:rattle-queue",
        "@rattle_libraries//rattle-config:rattle-config",
        "@rattle_libraries//rattle-logging:rattle-logging",
    ],
)
```

Per Rattle's guide, a crate's root is `src/main.rt` (binary) or
`src/lib.rt` (library), and code without contracts can live in `.rs`
files (the Rust dialect) — these libraries are `.rs` files. In plain
Rust the crates are imported with underscores (`use rattle_json::…;`,
`use rattle_http::…;`, `use rattle_websocket::…;`,
`use rattle_discord::…;` — see each library's `examples/basic.rs`);
whether Rattle maps the hyphenated target names to those crate names
the same way is **unverified**.

Building a Rattle crate also verifies it, including its `#[test]`
functions, and the build fails unless every proof checks (apart from
modules a `BUILD.bazel` lists as unproved). These libraries ship no
`specs/` or `proofs/` folders yet, so expect proof work, and note
that IO code will need `#[unconfined]`. Rattle's guide also documents
`proved = False` in a rule to skip proofs while iterating, with the
caveat that a verified crate cannot depend on an unproved one and
such builds carry no guarantees.

### Known blockers in the current BUILD files

Checked against the full anthropics/rattle source (guide, examples,
std layout — see `docs/STD-AUDIT.md`):

- Every library loads `rattle_library` from `@rattle//bazel:rules.bzl`,
  matching the guide. (Earlier wrong load paths were fixed in v0.1.0.)
- Every library passes `srcs = ["src/lib.rs"]` and `visibility`;
  whether `rattle_library` accepts those attributes (the guide's
  example passes only `name` and `deps`) is **unverified** — the
  Rattle compiler cannot be built in this environment.
- Hyphenated target names (`rattle-json`) vs the guide's single-word
  examples: generated module naming is **unverified**.
- No `specs/`/`proofs/` folders or contracts yet: zero functional
  verification. IO code will need `#[unconfined]` (std sockets are
  unconfined-only, including drop).

### Vendored variant (installer + Bazel)

If you used the npx/pip route, the library folders are already inside
your project. You still need the `rattle` module override above, but
no `rattle_libraries` dependency; reference the vendored targets
directly, e.g.:

```python
deps = [
    "@rattle//library/std",
    "//rattle-libraries/rattle-json:rattle-json",
    "//rattle-libraries/rattle-discord:rattle-discord",
]
```

## Which route should I pick?

- Just want the source in your project to read, test with `rustc`, or
  vendor into a workspace: **npx** or **pip**, whichever toolchain you
  already have.
- Building a Rattle program with Bazel and want a pinned, reproducible
  dependency: **Bazel / git** with `git_override`.
- Hacking on the libraries themselves: **Bazel / git** with
  `local_path_override`, or clone and run `./run-tests.sh`.

## Prerequisites with apt (Debian/Ubuntu)

There is no apt package for Rattle Libraries, and the npx/pip routes
install from GitHub, not from npm or PyPI. `apt` is only for prerequisites:

```bash
sudo apt update
sudo apt install -y git python3 python3-pip rustc nodejs
node --version     # 18+ needed for the npx route; distro versions can be older
python3 --version  # 3.9+ needed for the pip route
```

Quick reference for both installer routes:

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

## The 15 libraries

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

## FAQ

### How do I install Rattle Libraries with npx or pip?

Run `npx -y github:Its2Pawan/rattle-libraries install` with Node.js 18+,
or `pip install git+https://github.com/Its2Pawan/rattle-libraries` and
then `rattle-libs install` with Python 3.9+. Both copy the library
folders into `./rattle-libraries/`.

### Is there an apt, npm, or PyPI package for Rattle Libraries?

No. There is no apt, npm, or PyPI package and no `rattle install`
command, because Rattle has no official package registry yet. On
Debian/Ubuntu, use `apt` only for prerequisites such as Node.js, Python,
git, and rustc.

### Are the installed libraries verified with the Rattle compiler?

No — they are rustc-tested (362 tests, std only), not Rattle-compiler
verified. The Bazel route is prepared from Rattle's guide but unverified
end to end.

### Can I connect to Discord after installing?

Not yet. `rattle-tls` is design-only, so there is no working TLS for
Discord's `https://` REST API or `wss://` gateway until the FFI backend
in the design document is built.

## Links — more from Its2Pawan

- RattleHub (unofficial Rattle package index): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- Its2Pawan HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- GitHub: [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

> **Unofficial disclaimer:** Rattle Libraries is a community project by
> Its2Pawan. It is not affiliated with, endorsed by, or supported by
> Anthropic, and it is not an official Rattle package registry.

## License

MIT. Author: Its2Pawan.
