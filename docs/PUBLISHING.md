# Publishing a Rattle Package

![Version](https://img.shields.io/badge/version-0.3.0-blue)
![Libraries](https://img.shields.io/badge/libraries-15-informational)
![Tests](https://img.shields.io/badge/tests-362%20passing%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-green)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

How to publish a library for the [Rattle language](https://github.com/anthropics/rattle)
(Anthropic's Rust-like, dependently-typed, verified systems language — a
research preview) so other people can find and install it.

> **Honest status first.** Rattle has no official package registry.
> **RattleHub** ([github.com/Its2Pawan/rattle-registry](https://github.com/Its2Pawan/rattle-registry))
> is an **unofficial, community-run index** — a single `index.json` plus a
> small CLI. It is **not affiliated with, endorsed by, or operated by
> Anthropic**, and it can disappear or change at any time. Publishing here
> means: your code lives in a public GitHub repo, and one JSON entry in the
> registry index points at it. Nothing is uploaded to Anthropic, npm, or
> PyPI by this process.

The fifteen libraries in this repo (`rattle-json`, `rattle-http`,
`rattle-websocket`, `rattle-discord`, `rattle-tls`, `rattle-lavalink`,
`rattle-queue`, `rattle-config`, `rattle-logging`, `rattle-sha256`,
`rattle-uuid`, `rattle-cache`, `rattle-retry`, `rattle-redis`, and
`rattle-discord-commands`, at v0.3.0, 362 rustc tests in total) are the
reference examples. They are rustc-tested, not Rattle-compiler verified,
and `rattle-tls` is design-only. Copy their layout: `src/lib.rs`, `examples/basic.rs`,
`README.md`, `BUILD.bazel`.

---

## 1. Pre-publish checklist

Do not open the registry PR until every box is true:

- [ ] **Tests pass.** Every test in the package passes locally, and the
      count you will put in the index entry is the real count from that
      run — not a target, not last version's number.
- [ ] **README complete.** What it does, a working usage example, install
      commands, and its limits. A reader should not need to open the
      source to know whether it fits their problem.
- [ ] **Honest status label.** Pick the label that is actually true (see
      §4): `tested`, `design-only`, or `experimental`. If it has never
      been compiled with the Rattle compiler, say so in the README — as
      this repo does (logic tested with `rustc --test`, Rattle-compiler
      build not yet verified). Never label a design sketch `tested`.
- [ ] **Secret scan.** No API keys, tokens, passwords, `.env` files, or
      private URLs anywhere in the package folder — including examples
      and test fixtures. Grep before you ship, e.g.
      `grep -RInE '(api[_-]?key|token|password|secret)\s*[:=]' .`
      and read every hit. Anything that ever shipped must be treated as
      leaked: rotate it, don't just delete the line.
- [ ] **Version bumped** following semver (§2), everywhere the version
      appears (index entry, README badge, `package.json`/`pyproject.toml`
      if your repo has them).
- [ ] **CHANGELOG entry** added: version, date, and what changed
      (Added / Changed / Fixed / Removed). Breaking changes called out
      explicitly, with the migration step.
- [ ] **License file present** and the `license` field in the index entry
      matches it (SPDX id, e.g. `MIT`).
- [ ] **Checksum computed** over the final folder contents (§3) — after
      the last edit, not before.

## 2. Versioning (semver)

Versions are `MAJOR.MINOR.PATCH`, e.g. `0.2.0`:

| Bump | When |
|---|---|
| PATCH (`0.2.0` → `0.2.1`) | Bug fixes only; no API change |
| MINOR (`0.2.0` → `0.3.0`) | New backwards-compatible features |
| MAJOR (`0.2.0` → `1.0.0`) | Breaking API changes (once ≥ 1.0.0) |

**The 0.x rule matters:** while the major version is `0`, the API is
explicitly unstable. In `0.x`, a **breaking change bumps MINOR**
(`0.2.0` → `0.3.0`) and new features/fixes bump PATCH or MINOR. Anyone
depending on a `0.x` package must pin an exact version and expect to
adjust code on minor bumps. Only move to `1.0.0` when you are willing to
keep the public API stable and reserve breaking changes for major bumps.

Practical rules:

- Never re-publish the same version with different contents. If the
  checksum for `0.2.0` changes, it is a new version — bump it.
- The version in the index entry, the repo tag (if you tag), and the
  CHANGELOG heading must all agree.
- Pre-releases (`0.3.0-beta.1`) are allowed but must be labelled
  `experimental` in the index.

## 3. The sha256 checksum

The `sha256` field is a deterministic hash of the package folder, so an
installer can verify it fetched exactly what the index describes. The
method (identical to `scripts/hash-package.js` in the registry repo):

1. Walk the package folder recursively; collect every regular file.
   Skip directories named `.git`, `node_modules`, `__pycache__` (any
   depth). Symlinks and special files are ignored.
2. For each file, compute the sha256 of its **raw bytes**.
3. Build one line per file: `<relative/path>\0<file-sha256-hex>\n`,
   where the path is relative to the package folder and uses forward
   slashes (POSIX style), and `\0` is a literal NUL byte.
4. Sort the lines by relative path (plain string sort).
5. The package checksum is the sha256 of the concatenated lines,
   UTF-8 encoded, as lowercase hex.

Same tree + same contents ⇒ same hash, regardless of filesystem order,
mtimes, or permissions. Renaming a file changes the hash (the path is
part of each line), which is intentional.

Python snippet (stdlib only, Python 3.9+). Save as `hash_package.py`:

```python
import hashlib, os, sys

root = sys.argv[1]
lines = []
for dirpath, dirnames, filenames in os.walk(root):
    dirnames[:] = [d for d in dirnames
                   if d not in {".git", "node_modules", "__pycache__"}]
    for name in filenames:
        full = os.path.join(dirpath, name)
        if os.path.islink(full) or not os.path.isfile(full):
            continue
        rel = os.path.relpath(full, root).replace(os.sep, "/")
        file_hash = hashlib.sha256(open(full, "rb").read()).hexdigest()
        lines.append((rel, f"{rel}\0{file_hash}\n"))
lines.sort(key=lambda x: x[0])
print(hashlib.sha256("".join(l for _, l in lines).encode()).hexdigest())
```

Run it on the package folder:

```bash
python3 hash_package.py ./rattle-json
# 4a40ab8f6d4ebbbace55efd86dcd4226fbb32cde3a53552053a00056860eead1
```

(Or use the registry's own tool:
`node scripts/hash-package.js <folder>` — same method, same output.
The example above was the hash of `rattle-json` as published at v0.2.0,
matching the registry `index.json` entry at that time. Recompute it for
the current folder contents before publishing — do not copy it blindly.)

Recompute after **any** file change in the folder, and update the index
entry in the same PR as the version bump.

## 4. Index entry format

One object per package in the `packages` array of
`rattle-registry/index.json`. Example (the `rattle-json` entry as
published at v0.2.0; bump the version and checksum for a new release):

```json
{
  "name": "rattle-json",
  "version": "0.2.0",
  "description": "Full JSON parser + serializer",
  "author": "Its2Pawan",
  "repo": "https://github.com/Its2Pawan/rattle-libraries",
  "path": "rattle-json",
  "keywords": ["json", "parser", "serializer"],
  "tests": 28,
  "status": "tested",
  "license": "MIT",
  "sha256": "4a40ab8f6d4ebbbace55efd86dcd4226fbb32cde3a53552053a00056860eead1",
  "install": {
    "npx": "npx -y github:Its2Pawan/rattle-registry install rattle-json",
    "pip": "pip install git+https://github.com/Its2Pawan/rattle-libraries",
    "bazel": "@rattle_libraries//rattle-json:rattle-json"
  }
}
```

Field rules:

| Field | Meaning |
|---|---|
| `name` | Lowercase, hyphenated, unique in the index (`rattle-*` prefix recommended) |
| `version` | Semver string, no leading `v` (§2) |
| `description` | One short line; what it does, no marketing claims |
| `author` | Your GitHub username |
| `repo` | Public HTTPS GitHub URL of the repo containing the code |
| `path` | Folder inside that repo holding the package (`"."` if repo root) |
| `keywords` | 2–6 lowercase search terms |
| `tests` | Real passing test count for this version (integer) |
| `status` | `tested` · `design-only` · `experimental` — the honest one |
| `license` | SPDX id matching the repo's LICENSE file |
| `sha256` | Package checksum per §3, 64 lowercase hex chars |
| `install.npx` | Command that installs via the registry CLI |
| `install.pip` | pip route, or `null` if you don't offer one |
| `install.bazel` | Bazel target label, or `null` if you don't offer one |

Status labels, honestly:

- **`tested`** — real implementation, tests pass. (Still state in your
  README whether it was verified with the Rattle compiler itself or only
  with `rustc`; this repo's libraries are the latter.)
- **`design-only`** — interface/design, operations not implemented
  (e.g. `rattle-tls`: every operation returns `Error::NotImplemented`).
- **`experimental`** — works partially, API expected to change, or
  pre-release version.

## 5. Publish steps

1. **Put the code in a public repo.** Either your own repo
   (`github.com/<you>/<package>`) or a PR adding a folder to
   [Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
   following the existing layout (`src/lib.rs`, `examples/`, `README.md`,
   `BUILD.bazel`). Finish the §1 checklist first.
2. **Compute the checksum** (§3) over the final folder.
3. **Open a PR to
   [Its2Pawan/rattle-registry](https://github.com/Its2Pawan/rattle-registry)**
   adding (or updating) your entry in `index.json`, in the §4 format.
   Keep the PR to that one entry; don't reformat the rest of the file.
4. **Review checks** (what a maintainer verifies before merging):
   - Entry is valid JSON and every required field is present and sane
     (semver version, 64-hex checksum, SPDX license).
   - `repo` + `path` actually exist and are public.
   - Recomputed checksum of that folder **matches** `sha256`.
   - `tests` count and `status` label match reality — a `tested` entry
     whose tests don't pass, or a design sketch labelled `tested`, gets
     sent back.
   - No secrets in the package folder; license file present.
   - Name doesn't collide with or impersonate an existing package.
5. **After merge**, your package is installable through the registry CLI
   and searchable in the index. There is no further "release" step —
   and no Anthropic involvement at any point.

Updating later = same flow: bump version (§2), CHANGELOG entry, new
checksum, PR updating your existing entry.

## 6. Verify the install yourself

Publishing is not done until the commands in your own index entry work
from a clean directory. Run them exactly as a user would:

```bash
mkdir /tmp/verify && cd /tmp/verify

# npx route (registry CLI)
npx -y github:Its2Pawan/rattle-registry install rattle-json

# pip route (if you offer one) — use a throwaway venv
python3 -m venv .venv && . .venv/bin/activate
pip install git+https://github.com/Its2Pawan/rattle-libraries
```

Check that: the command exits 0, the expected files actually landed,
the installed folder's checksum (§3) equals the `sha256` in the index,
and — if you offer a Bazel target — that the label at least resolves
against a Rattle checkout. If any route fails, fix it and update the
entry; do not leave a broken install command in the index. If a route
is genuinely unavailable, set it to `null` instead of guessing a
command.

---

## Install commands to put in your README

Give users commands that actually work today, and say plainly that there
is no apt, npm, or PyPI package and no official registry:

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

## FAQ

### How do I publish a package for the Rattle language?

Put the code in a public GitHub repo with `src/lib.rs`, a README with
honest status and working install commands, a `BUILD.bazel`, and passing
tests, then open a pull request adding one entry to the unofficial
RattleHub registry index with the real test count and checksum.

### Is RattleHub the official Rattle package registry?

No. RattleHub is an unofficial, community-run index by Its2Pawan, not
affiliated with, endorsed by, or operated by Anthropic. Rattle has no
official package registry yet.

### Should I publish to apt, npm, or PyPI?

There is no apt, npm, or PyPI package for Rattle Libraries; the npx and
pip installers pull straight from GitHub. On Debian/Ubuntu, `apt` is
only for prerequisites. Do not invent a registry or package name that
does not exist.

### Can I label my package "verified" if rustc tests pass?

No. Passing `rustc --test` means rustc-tested, not Rattle-compiler
verified. Use the honest status labels in this guide, and label
design-only work such as `rattle-tls` as design-only.

## Links — more from Its2Pawan

- RattleHub (unofficial Rattle package index): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- Its2Pawan HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- GitHub: [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

> **Unofficial disclaimer:** Rattle Libraries is a community project by
> Its2Pawan. It is not affiliated with, endorsed by, or supported by
> Anthropic, and it is not an official Rattle package registry.

---

*RattleHub is an unofficial community registry maintained by Its2Pawan.
It is not affiliated with Anthropic. Rattle itself is an Anthropic
research preview; its APIs and tooling may change without notice.*
