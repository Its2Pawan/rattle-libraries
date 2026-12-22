# Rattle std / guide / skills audit (Worker 1/5)

Date: 2026-12-22. Source: local checkout `rattle-language/repo` (commit 3237c14 as given by coordinator).
Method: plain text reading only. No script was executed, and **nothing here is verified with the
Rattle compiler** — no Bazel build, no `bazel run …​.dev`, no proof check was run for this audit.

## 1. Skills in the repo

| Skill folder | Files seen | Script/executable? | Frontmatter |
|---|---|---|---|
| `skills/rattle/` | `SKILL.md`, `references/errors.md`, `references/large.md`, `references/lemmas.md` | None in the listing — text only | `name: rattle`, description "Write, prove and speed up Rattle programs (.rt files, with specs/ and proofs/ in AnTT)…", `license: Apache-2.0` |
| `skills/antt/` | `SKILL.md` only | None — text only | `name: antt`, description "Write, check and fix definitions and proofs in AnTT, a cubical type theory with Agda-like syntax…", `license: Apache-2.0` |

Both frontmatters are well-formed (name matches folder, description present).
**Install status: NOT installed.** Copying these files into `~/workspace/custom-skills/rattle/`
and `~/workspace/custom-skills/antt/` was blocked by a system execution-risk check on the repo
content, which forbids copying/moving its files into tool/config locations without the user's
explicit go-ahead. The folders do not exist yet in `custom-skills/`. This needs Pawan's approval,
then it is a plain copy of 5 Markdown files (rattle: SKILL.md + 3 references; antt: SKILL.md).

### What the skills teach (summary)

- **rattle skill:** read `rattle/docs/GUIDE.md` once; loop = write spec+code+contracts, put the
  default tactic in `proofs/Lib.antt`, iterate with `bazel run //PACKAGE:NAME.dev`
  (`-- --only PREFIX`), done only when `bazel build` exits 0 (`.dev` gives no verdict).
  Never weaken a contract / strengthen `requires` / add `proved = False`, `unproved` or `axioms`
  to get a pass unless asked. Whole-crate shape: `BUILD.bazel` with
  `load("@rattle//bazel:rules.bzl", "rattle_library")` and
  `rattle_library(name = "sift", deps = ["@rattle//library/std"])`; `src/lib.rt` starting with
  `#![targets("x86_64-linux")]` (without it, goals must also hold for 32-bit `usize`);
  `specs/Lib.antt` with `abbrev pub`; `proofs/Invariants.antt` + `proofs/Lib.antt` with the
  two-line `ThisTarget` header and `pub ruleset default_tactic = (auto, …)`.
  AnTT files import nothing by themselves — paste the full import block into every file.
  Clause view of values: ints→`ℕ`/`ℤ`, `Vec<T>`/`[T;N]`→`List T`, `&T`→`x.now`,
  `&mut T`→`x.old`/`x.new`, `Box<T>`→`T`, `bool` is not a proposition (`b ≡ true`).
  Rust habits that fail in plain Rattle: types linear unless `Drop`/`Copy`
  (`#[derive(Drop)]`, `T: Drop`, `Box<dyn S + Drop>`); `+`, `[i]`, `as`, float ops are proof
  goals with no runtime check; iterator chains, `&mut`-capturing closures, `dyn`, `Cell`,
  match guards are hard to prove; raw pointers need hand proofs; impls cannot add clauses
  (put them on the trait over a `ghost` member); `println!` needs `#[unconfined]`.
  Copy-from table: IO claims → `rattle/tests/programs/cat`; parsers → `rattle/examples/exprc`;
  threads/locks → `tests/programs/counter`, `forks`; existing Rust → `tests/dialect/README.md`.
- **antt skill:** AnTT is a proof checker (dependent types, Agda-like, cubical); proofs are
  terms, tactics (`omega`, `grind`, `grind_qf`, `rw`, `simp`, `cc`, `search`) are terms, not
  scripts. Project = `antt-project.json` + `src/Lib.antt`; a file is a module only if its parent
  names it (`pub mod Foo`). Definitions are shut unless `unfolding`/`abbrev`. Two kinds of `ℕ`
  (native `Prim.Native.Nat` preferred; unary `std.Nat`). No tactic does induction — list
  recursive calls. In a Rattle crate there is no project file; `bazel run //PACKAGE:NAME.dev`
  stands in for `antt check --allow-holes`.

## 2. Guide key rules (`rattle/docs/GUIDE.md`)

- **Crate structure:** `src/` code+contracts (`.rt`; code without contracts may use `.rs`),
  `specs/` AnTT definitions contracts use, `proofs/` AnTT proofs, `lemmas/` proofs other crates
  import, `BUILD.bazel` with a `rattle_library` or `rattle_binary` rule. Crate name is defined
  in the Bazel file; root is `src/main.rt` or `src/lib.rt`. Add `const_eval = True` if the crate
  uses `thread_local!` or a const/static that calls into the library.
- **BUILD.bazel exact format (guide/skill):**
  ```python
  load("@rattle//bazel:rules.bzl", "rattle_library")
  rattle_library(name = "sift", deps = ["@rattle//library/std"])
  ```
  (Inside the repo itself the load is `load("//bazel:rules.bzl", …)` and deps are
  `["//library/std"]`.) `o3 = True` on a binary = optimized. Building also verifies, including
  `#[test]` functions; build fails unless every proof checks, apart from modules listed as
  `unproved`. `proved = False` skips proofs (and deps' proofs); a verified crate cannot depend
  on such a crate; no guarantees for unproved builds, even safety.
- **Rust dialect:** `#![dialect(Rust)]` **or a `.rs` file**. Overflows/OOB panic, floats may be
  NaN, every declared type can be dropped. Safety is proved, correctness is not (may panic,
  loop forever, print wrong answer). Dialect crates generally default to `#[unconfined]`.
  The two dialects can call each other.
- **Contracts:** `requires { P }` (caller must prove, no runtime check), `ensures { Q }`
  (holds if it returns; return value is `result`), `#[never_panics]`, `#[total]` (no panic +
  terminates if no thread starved; total code does no IO), `#[unconfined]` (may exit / any IO,
  e.g. `println!`). Crate defaults `#![total]` / `#![never_panics]`, `#[partial]` opts out.
  Clause scope: parameters, `result`, `specs`, `types`, prelude, `ghost { from .. use .. };`.
  `&` → `x.now`; `&mut` → `x.old`/`x.new`. Type invariants via `ghost` fields + `Model` impl.
  Contracts never rule out stack exhaustion.
- **Proofs:** compiler leaves goals; answers fill a generated `needs` record in `proofs/`;
  `pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic` for a default tactic;
  `prove! { … }` for a shared fact; loop invariants + measures in `proofs/Invariants.antt`.
  Axioms only via Bazel `axioms = [...]`, every dependent must list the same; a crate cannot
  declare its own axioms.
- **Language traps:** operators (`+ - * / % << >>`, indexing, `as`, float ops) create proof
  obligations in plain Rattle (no runtime checks); types are **linear by default** (must be
  consumed exactly once) unless `Drop` (affine) or `Copy`; panics abort (SIGILL, no unwinding,
  no destructors); monomorphization optional; `str`/`[T]`/`dyn Trait` are not types
  (`&[T]`, `Box<dyn Trait>` are two-word library structs); plain `Mutex` may deadlock,
  `Mutex<T, Leveled>` + levels rules it out; `lock()`/`join()` need no `unwrap()`.
- **Missing (guide, verbatim scope):** no `static mut`, `union`, `repr(packed)`, `asm!`,
  `include_bytes!`, procedural macros, build scripts, or package manager. Library lacks rarer
  methods and **cannot start a process**; `os::linux` has only some syscalls, no `mmap` /
  `io_uring`. Most of the library is proven safe but most lacks functional contracts.
  **Verified FFI does not exist:** a foreign call's contract is taken as an axiom; a program
  foreign code calls into needs `proved = False`. Proof generation is incomplete for some
  safe code; very large crates can exceed AnTT's step limit.

## 3. Examples seen (`rattle/examples/`: chunks, exprc, ray_tracer, rounding, zlib)

- **chunks:** `BUILD.bazel` = `rattle_library(name = "chunks", deps = ["//library/std"])`;
  folders `src/` (only `lib.rt`), `specs/`, `proofs/`, `tests/`, `README.md`.
  `src/lib.rt` has full contracts (`requires`/`ensures`/`panics_only_if`, `#[never_panics]`),
  uses `std::thread`.
- **rounding:** `rattle_library(name = "rounding")` — **no deps at all**; `src/lib.rt` starts
  `#![total]`, every fn has `ensures { specs.… }`; `specs/`, `proofs/`, `tests/` present.
- **exprc:** extra `rattle_logic` rule (`load("//bazel:proofs.bzl", "rattle_logic")`) plus
  `rattle_library(name = "exprc", logic = ":with_x86", deps = ["//library/std"])`;
  folders `src/ specs/ proofs/ cli/ logic/`.
- Pattern: single-word crate names, root `src/lib.rt`, specs+proofs always present in proved
  examples, and **none of these BUILD files use `srcs =` or `visibility =`**.

## 4. Standard library — what actually exists (`rattle/library/`)

Crates: `access`, `alloc`, `arena`, `bump`, `core`, `global`, `heap`, `os`, `std`,
`third_party/` (vendored). `std`'s BUILD: `rattle_library(name="std", const_eval=True,
large=True, needs_type_depth=9, sliced=True, unproved=[5 modules], deps=[access, alloc,
global, heap, os])`. A program must list `//library/std` (prelude/allocator) even if only a
dependency uses it. `std/src/lib.rt` is `#![total]` and re-exports `core` modules under the
same names (`array, cell, char, cmp, iter, marker, mem, num, ops, option, ptr, result, simd,
str, …`, int modules `u8…u128, usize, …`) plus `hash` (core hash + `RandomState`).

Public `std` modules declared in `lib.rt`: `alloc, any, backtrace, borrow, boxed, collections,
env, error, ffi, fmt, fs, io, lang, net, object, os, panic, path, pin, prelude, process, rc,
rt, signal, slice, slot, string, sync, task, thread, time, vec` (private: `guard, intrinsics,
macros, shared, targets, third_party`).

Modules asked about — all present, from directory listing + file headers:

- **`net`** (`net.rt`, itself `#![dialect(Rust)]`): "Internet addresses, TCP and UDP. Only an
  unconfined function can use a socket, or drop one." Exports `TcpListener, TcpStream,
  Incoming, UdpSocket, IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr{,V4,V6}, ToSocketAddrs,
  AddrParseError, Shutdown`, public `dns` submodule (resolver + messages). Subfolders:
  `dns/, socket/`. No TLS, no HTTP/WebSocket anywhere in std.
- **`fs`** (`fs.rt`): `File, OpenOptions, Metadata, FileType, Permissions, DirEntry, ReadDir,
  read_dir, read, copy, rename, remove_file, create_dir{,_all}, remove_dir{,_all}, metadata,
  canonicalize, exists, hard_link, read_link, symlink_metadata, set_permissions, FileTimes`,
  plus public `logged` submodule for claimed IO. Header warns: nothing claimed after opening
  special files like `/proc/self/mem`.
- **`thread`** (`thread.rt`): `Builder, Thread, ThreadId, current, park, park_timeout,
  available_parallelism, scope/Scope/ScopedJoinHandle, sleep/try_sleep, yield_now, join`
  (two-closure), `local_key::{LocalKey, AccessError}`, `thread_local!` re-export. Joinable
  threads from total calls carry lock levels; only partial code joins others.
- **`time`** (`time.rt`): `Instant, SystemTime, SystemTimeError, UNIX_EPOCH`, `Duration` and
  `TryFromFloatSecsError` re-exported from `core::time`. Clock reads are syscalls: unconfined
  or `io` clauses only.
- **`env`** (`env.rt`): `args/try_args/args_os, var_os, vars/vars_os, temp_dir, home_dir,
  current_dir/current_exe/set_current_dir, join_paths/split_paths`, `consts` hardcoded
  `ARCH="x86_64", OS="linux", FAMILY="unix"`. **Nothing sets an environment variable**
  (std README); args/env are read-only memory, no syscall to read.
- **`io`** (`io/` folder, no single `io.rt`): `filling, input, messages, pipe, session,
  shared_stream, streams, terminal, text, vectored` (+`vectored/`). `Read/Write/BufRead/Seek`
  methods carry ghost members saying nothing by default; `stdout` has no IO contract —
  claimants use `io::write{,_all}` or `StdoutSession`.
- **`collections`** (`collections.rt`): `HashMap, HashSet, BTreeMap, BTreeSet, BinaryHeap,
  VecDeque, LinkedList`, public submodules `binary_heap, btree_map, btree_set, halves, hash_map,
  hash_set, linked_list, set_operations, vec_deque`; `HashKey/HashQuery`, `OrdKey/OrdQuery`
  for borrowed-key lookups. HashMap default hasher `FoldState` has a **fixed seed** —
  `RandomState` for adversarial keys (making one is IO).
- Also real and relevant: **`sync`** (Mutex/RwLock/Condvar/Barrier/Once/OnceLock/LazyLock/
  KeyedMutex, `arc/`, `promise`; `sync::mpsc` only in the Rust dialect), **`signal`**
  (7 signals, `new` fails after a thread starts), **`os::linux`** (thin syscall wrappers,
  generated by `std/generate-linux.sh`), **`slot`** (`Slot`/`Slots`), **`process`** exists as a
  module but there is **no `Command`** — std cannot start a process.

Caveats from std README (not guesses): some modules are `unproved` (a program reaching one
gets no verdict and needs `proved = False`); many rarer methods have no contracts; socket
tests are tagged `needs_loopback`; DNS reads `/etc/hosts` then `/etc/resolv.conf`.

## 5. Existing 5 libraries vs the guide — alignment issues (list only, no fixes made)

All five (`rattle-json`, `rattle-http`, `rattle-websocket`, `rattle-tls`, `rattle-discord`)
share the same shape: `BUILD.bazel` + `README.md` + `src/lib.rs` (+ `examples/basic.rs`,
except tls which has `DESIGN.md` instead). Issues for the coordinator:

1. **Dialect is only implicit.** Every `src/lib.rs` relies on the `.rs` extension for the Rust
   dialect; none carries an explicit `#![dialect(Rust)]` header (that attribute belongs in
   `.rt` files). If any file is renamed to `.rt` for v0.2.0 proving work without adding the
   header, it becomes plain Rattle and will not check: declared types are linear (no
   `#[derive(Drop)]` anywhere), arithmetic/indexing/`as` become proof goals, iterator chains
   (e.g. json `pairs.iter().find(…)`) and match guards (discord `c if (c as u32) < 0x20`) are
   hard/unprovable, `format!`/`Display` impls may print (unconfined questions).
2. **No `specs/`, `proofs/`, or `lemmas/` folders, and no contracts at all.** That is legal for
   dialect code without contracts, but it means zero functional verification — headers already
   say "not yet verified with the Rattle compiler", which must stay until a real Bazel build
   passes. Any v0.2.0 claim of "verified" needs `.rt` + specs + proofs + default tactic.
3. **BUILD attributes not seen in guide/examples:** all five use `srcs = ["src/lib.rs"]` and
   `visibility = ["//visibility:public"]`. Guide/skill/examples show only `name`, `deps`
   (plus `const_eval`, `o3`, `axioms`, `unproved`, `large`, `sliced`, `logic` in repo files).
   Whether `rattle_library` accepts `srcs`/`visibility` is **unverified** — coordinator should
   check `bazel/rules.bzl` before assuming these BUILD files load.
4. **Hyphenated crate names** (`rattle-json` etc.) vs single-word example crates
   (`chunks`, `rounding`, `exprc`); crate name comes from the Bazel rule and feeds generated
   module names (`Rattle.<crate>.…`). Unverified that hyphens are accepted there.
5. **No inter-library deps:** `rattle-discord` duplicates JSON escaping/extraction instead of
   depending on `rattle-json`; http/websocket/discord declare only `@rattle//library/std`.
   Not a guide violation, but the dependency graph does not match the documented layering
   (discord README/header says it needs http + websocket + TLS).
6. **All five depend on std, including pure-logic crates.** Plausibly needed (`Vec`/`String`
   come with std per the skill), but `rounding` proves a no-deps crate is possible; worth a
   deliberate decision per crate rather than copy-paste. Conversely, a *program* using these
   must list std itself for the prelude/allocator — install docs should say so.
7. **No `#![targets("x86_64-linux")]`** anywhere: if contracts/proofs are added, `usize` goals
   must also hold at 32 bits — directly relevant to the parsers' length arithmetic.
8. **`const_eval` not set** — fine today (no `thread_local!`/library-calling statics seen in
   headers), but required the moment one appears.
9. **Header accuracy:** http's "Rattle's std has TCP sockets" is correct (`net::TcpStream/
   TcpListener`, unconfined only — worth adding that qualifier). Discord's "none of which exist
   in the Rattle standard library yet" is correct for TLS/HTTP/WebSocket but should not read as
   if TCP were missing. TLS header's FFI-axiom summary matches the guide (foreign contract =
   axiom; program called by foreign code needs `proved = False`); `rattle-tls` remains
   design-only with `Error::NotImplemented`, correctly labelled.
10. **`examples/basic.rs` files are not referenced by any BUILD rule** (no `rattle_binary`), so
    Bazel would not build/verify them; guide says builds verify `#[test]` functions and `.dev`
    skips tests (`NAME.tests.dev`) — current test story is plain `rustc`, per headers.
11. **Version:** `MODULE.bazel` still says `version = "0.1.0"`; v0.2.0 bump not done (coordinator).
    `bazel_dep(name = "rattle")` has no version/registry — root module must override; already
    documented in the file, keep that honesty.

## 6. Minions (honest note)

Five named sub-minions ran as **named roles with memory files**, not real third-level agents
(nesting limit + tight RAM): `StdAudit-SkillSana`, `StdAudit-GuideGita`, `StdAudit-ExampleEla`,
`StdAudit-StdMapMira`, `StdAudit-LibAlignVeer` — memories preserved at
`~/workspace/minions/<name>/MEMORY.md`, never to be deleted.
