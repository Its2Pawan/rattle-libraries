//! rattle-example — TEMPLATE package. Copy, rename, replace.
//!
//! HOW TO RENAME (do all of these, then delete this block):
//! 1. Rename the folder `rattle-example/` to `rattle-[your-name]/`.
//! 2. In `BUILD.bazel`, change `name = "rattle-example"` to your name.
//! 3. In `README.md`, replace every `[bracketed]` placeholder.
//! 4. In `examples/basic.rs`, change `rattle_example` to your crate name
//!    (hyphens become underscores: `rattle-mything` -> `rattle_mything`)
//!    and update the rustc commands at the top.
//! 5. Replace the slugify code below with your real logic, keep the
//!    `requires:` / `ensures:` doc-contract style, and keep tests inline.
//!
//! Written in plain Rust (std only, zero external crates) so the logic can
//! be compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! # Contracts note
//! Functions carry Rattle-style `requires:` / `ensures:` lines in their doc
//! comments. Those are documentation only — they are **not** proved by
//! rustc and have **not** been verified by the Rattle compiler. When you
//! port this package to real Rattle (`.rt` + `specs/` + `proofs/`), turn
//! each line into a real clause and prove it; never weaken a contract just
//! to get a pass.
//!
//! # Example
//! ```
//! // (illustrative; see examples/basic.rs for a runnable program)
//! // assert_eq!(rattle_example::slugify("Hello, World!"), "hello-world");
//! ```

/// Turn arbitrary text into a URL-safe slug.
///
/// ASCII letters are lowercased, ASCII digits are kept, and every run of
/// other characters (spaces, punctuation, non-ASCII) becomes a single
/// `-`. Leading and trailing `-` are trimmed.
///
/// requires: (none — any `&str` is accepted, including empty)
/// ensures: result contains only `[a-z0-9-]`
/// ensures: result has no leading/trailing `-` and no `--`
/// ensures: `is_valid_slug(&result)` is true, or result is empty
/// ensures: slugify(&result) == result (idempotent)
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_was_dash = true; // true at start trims leading dashes
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_was_dash = false;
        } else if !last_was_dash {
            out.push('-');
            last_was_dash = true;
        }
    }
    if out.ends_with('-') {
        out.pop();
    }
    out
}

/// Like [`slugify`], but never returns an empty string: if `input` slugs
/// to nothing, `fallback` is slugified instead, and if that is also
/// empty, `"untitled"` is returned.
///
/// requires: (none)
/// ensures: result is non-empty and `is_valid_slug(&result)` is true
pub fn slugify_or(input: &str, fallback: &str) -> String {
    let slug = slugify(input);
    if !slug.is_empty() {
        return slug;
    }
    let fallback_slug = slugify(fallback);
    if !fallback_slug.is_empty() {
        return fallback_slug;
    }
    "untitled".to_string()
}

/// Check whether `s` is already a valid slug (as produced by [`slugify`]).
///
/// requires: (none)
/// ensures: result is true iff `s` is non-empty, uses only `[a-z0-9-]`,
///          and has no leading/trailing `-` and no `--`
pub fn is_valid_slug(s: &str) -> bool {
    if s.is_empty() || s.starts_with('-') || s.ends_with('-') {
        return false;
    }
    let mut last_was_dash = false;
    for ch in s.chars() {
        if ch == '-' {
            if last_was_dash {
                return false;
            }
            last_was_dash = true;
        } else if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            last_was_dash = false;
        } else {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_words() {
        assert_eq!(slugify("Hello World"), "hello-world");
        assert_eq!(slugify("Rattle Libraries v0.2"), "rattle-libraries-v0-2");
    }

    #[test]
    fn punctuation_and_runs_collapse() {
        assert_eq!(slugify("  Hello,   World!!  "), "hello-world");
        assert_eq!(slugify("a--b__c  d"), "a-b-c-d");
        assert_eq!(slugify("---already---slug---"), "already-slug");
    }

    #[test]
    fn empty_and_symbol_only_input() {
        assert_eq!(slugify(""), "");
        assert_eq!(slugify("!!! ???"), "");
    }

    #[test]
    fn non_ascii_is_a_separator() {
        // Documented limit: no transliteration, non-ASCII becomes '-'.
        assert_eq!(slugify("café au lait"), "caf-au-lait");
    }

    #[test]
    fn slugify_is_idempotent_and_valid() {
        for input in ["Hello World", "a--b", "123 Go!", ""] {
            let once = slugify(input);
            assert_eq!(slugify(&once), once);
            assert!(once.is_empty() || is_valid_slug(&once));
        }
    }

    #[test]
    fn slugify_or_never_empty() {
        assert_eq!(slugify_or("My Post", "draft"), "my-post");
        assert_eq!(slugify_or("!!!", "My Draft"), "my-draft");
        assert_eq!(slugify_or("", "???"), "untitled");
        assert!(is_valid_slug(&slugify_or("", "")));
    }

    #[test]
    fn is_valid_slug_cases() {
        assert!(is_valid_slug("hello-world-2"));
        assert!(is_valid_slug("a"));
        assert!(!is_valid_slug(""));
        assert!(!is_valid_slug("-hello"));
        assert!(!is_valid_slug("hello-"));
        assert!(!is_valid_slug("hello--world"));
        assert!(!is_valid_slug("Hello"));
        assert!(!is_valid_slug("hello_world"));
        assert!(!is_valid_slug("hello world"));
    }
}
