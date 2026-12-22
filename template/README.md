# Rattle package template

Copy-paste starter for a new `rattle-*` package in this repo. The example
package inside (`rattle-example/`) is a small **working** module (text
slugify) with inline tests, doc-comment contracts, a README skeleton and a
runnable example — so your copy compiles before you change a line.

> Status (honest): logic tested with rustc (plain Rust, std only); not yet
> compiled/verified with the Rattle compiler. The template does not change
> that for your package — keep the status line in your README truthful.

## Use it in 5 steps

1. **Copy** the folder and rename it:
   ```sh
   cp -r template/rattle-example rattle-[your-name]
   ```
2. **Rename inside**: `name = "rattle-example"` in `BUILD.bazel`, every
   `[bracketed]` placeholder in `README.md`, and `rattle_example` in
   `examples/basic.rs` (hyphens become underscores:
   `rattle-mything` -> `rattle_mything`). The header comment in
   `src/lib.rs` lists the same checklist — delete it when done.
3. **Replace the logic**: swap the slugify code in `src/lib.rs` for your
   real module. Keep std-only / zero external crates, keep a
   `requires:` / `ensures:` contract in each public function's doc
   comment, and write inline `#[cfg(test)]` tests as you go. No fake
   features: if it is in the README, it works.
4. **Prove it runs** (plain rustc, no Cargo):
   ```sh
   cd rattle-[your-name]
   rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-[your-name]-test
   /tmp/rattle-[your-name]-test
   rustc --edition 2021 --crate-type rlib --crate-name rattle_[your_name] src/lib.rs -o /tmp/librattle_[your_name].rlib
   rustc --edition 2021 examples/basic.rs --extern rattle_[your_name]=/tmp/librattle_[your_name].rlib -o /tmp/rattle-[your-name]-basic
   /tmp/rattle-[your-name]-basic
   ```
5. **Register it**: add your package wherever the repo index/registry
   lists packages, fill the README's Features / Limits with only what
   actually works, and keep the honest Status line until the Rattle
   compiler has really compiled/proved it.

## What's inside

```
template/
  README.md                  <- this file
  rattle-example/
    BUILD.bazel              <- rattle_library target (rename `name`)
    README.md                <- package README skeleton, [placeholders]
    src/lib.rs               <- working slugify example + contracts + tests
    examples/basic.rs        <- runnable example, exact rustc commands on top
```

Style follows `rattle-queue` (the reference package): same `BUILD.bazel`
shape, same README sections (Status / Features / Usage / Build / Limits),
same rustc-only test flow.
