# Contributing to Rattle Libraries

Thanks for looking at this project. It is small, young, and honest about
what it is: libraries for the Rattle language, logic-tested with plain
`rustc`, not yet verified with the Rattle compiler.

## Ground rules

- **No fake claims.** If something is not tested, say so. If a feature
  does not work yet, label it clearly instead of shipping a placeholder
  that pretends to work. `rattle-tls` is the example: design only, and
  it says so everywhere.
- **No hand-written cryptography.** TLS and friends must come from a
  vetted library through FFI. The SHA-1 in `rattle-websocket` exists
  only because RFC 6455 requires it for the handshake.
- **Zero external crates** in library code. Std only, so the same source
  works in Rattle's Rust dialect and plain Rust.
- **Every change needs a test.** Run `./run-tests.sh` before opening a
  pull request; all tests must pass.
- **Never commit tokens or secrets.** Examples use `YOUR_BOT_TOKEN`.

## How to contribute

1. Fork the repo and create a branch.
2. Make your change in the relevant library folder
   (`rattle-json/`, `rattle-http/`, `rattle-websocket/`,
   `rattle-discord/`, `rattle-tls/`).
3. If you change a library, keep its pip-bundled copy in sync:
   `rattle_libs/data/<library>/` must match `<library>/`.
4. Add or update tests in the same `src/lib.rs`.
5. Update `CHANGELOG.md` under an "Unreleased" heading.
6. Open a pull request describing what changed and how you tested it.

## Especially welcome

- Rattle compiler verification: contracts, specs, and proofs for any
  library, if you have a machine that can build the compiler.
- A TLS FFI backend following `rattle-tls/DESIGN.md`.
- Bug reports with a minimal failing input (see the issue templates).

## License

By contributing, you agree that your contributions are licensed under
the MIT License, same as the project.
