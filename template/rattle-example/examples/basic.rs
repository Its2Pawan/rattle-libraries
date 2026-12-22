// Runnable example. With plain rustc (no Cargo), from this package folder
// (template/rattle-example/):
//   rustc --edition 2021 --crate-type rlib --crate-name rattle_example src/lib.rs -o /tmp/librattle_example.rlib
//   rustc --edition 2021 examples/basic.rs --extern rattle_example=/tmp/librattle_example.rlib -o /tmp/rattle-example-basic
//   /tmp/rattle-example-basic
//
// TEMPLATE: after renaming the package, replace `rattle_example` above and
// below with your crate name (hyphens become underscores).

use rattle_example::{is_valid_slug, slugify, slugify_or};

fn main() {
    for title in [
        "Hello, World!",
        "Rattle Libraries v0.2 — What's New?",
        "  Multiple   Spaces & Symbols!! ",
        "!!!",
    ] {
        let slug = slugify_or(title, "untitled-post");
        println!("{title:?} -> {slug:?} (valid: {})", is_valid_slug(&slug));
    }

    assert_eq!(slugify("Hello, World!"), "hello-world");
    println!("OK: slugify works.");
}
