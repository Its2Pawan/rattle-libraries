# TLS Interface and FFI Design for the Rattle Language — rattle-tls (DESIGN ONLY)

![Status: design only](https://img.shields.io/badge/status-DESIGN%20ONLY-red)
![TLS implemented: no](https://img.shields.io/badge/TLS%20implemented-NO-red)
![Language](https://img.shields.io/badge/language-Rattle%20%2F%20Rust-orange)
![Tests](https://img.shields.io/badge/tests-9%20passing%20interface%20(rustc)-brightgreen)
![Rattle compiler](https://img.shields.io/badge/Rattle%20compiler-not%20yet%20verified-yellow)
![License](https://img.shields.io/badge/license-MIT-blue)
![Author](https://img.shields.io/badge/author-Its2Pawan-purple)

> # ⚠️ DESIGN ONLY — NOT IMPLEMENTED
>
> ## No TLS code in this crate. Do not use for real connections.
>
> There is no handshake, no encryption, and no certificate verification here. The only concrete type, `NotImplementedTls`, fails **every** operation with `Error::NotImplemented` — deliberately, so nothing built on this crate can accidentally pretend a plaintext (or nonexistent) connection is secure.

**rattle-tls is a TLS interface and FFI backend design for the Rattle language — `TlsConfig`, the `TlsStream` trait, hostname validation and a rustls/OpenSSL plan in [`DESIGN.md`](DESIGN.md); it is not a TLS implementation.**

By **Its2Pawan** · Part of [Rattle Libraries](https://github.com/Its2Pawan/rattle-libraries), unofficial libraries for [Rattle](https://github.com/anthropics/rattle), whose std has no TLS/crypto. Writing TLS from scratch would be irresponsible, so the plan delegates to a vetted library (rustls preferred, OpenSSL alternative) through FFI.

> **Unofficial, not affiliated with Anthropic.** Interface logic tested with `rustc` (plain Rust, std only, 9 tests); **not yet compiled or verified with the Rattle compiler.** Real `https://` / `wss://` connections (including Discord) are **impossible with this crate today**.

## Install rattle-tls (interface/design only)

```bash
# RattleHub (unofficial registry — one-time setup: https://its2pawan.github.io/rattlehub/)
rattle install rattle-tls

# Or with npx (Node 18+, straight from GitHub — not published on npm)
npx -y github:Its2Pawan/rattle-libraries install ./my-project --lib rattle-tls

# Or with pip (Python 3.9+, straight from GitHub — not published on PyPI)
pip install git+https://github.com/Its2Pawan/rattle-libraries
rattle-libs install ./my-project --lib rattle-tls
```

Installing this gives you the interface and design document — **not** working TLS.

## What exists today

| Piece | Status |
|---|---|
| Interface (`TlsConfig`, `TlsStream`, `Error`) | ✅ Defined |
| Hostname (SNI) syntax validation (`is_valid_hostname` / `validate_hostname`) | ✅ Implemented + tested |
| `NotImplementedTls` placeholder (always errors) | ✅ Implemented + tested |
| TLS handshake / encryption | ❌ **Not implemented** |
| Certificate verification | ❌ **Not implemented** (future backend's job) |
| rustls / OpenSSL FFI backend | ❌ Not started — see DESIGN.md |
| Real connections to Discord / HTTPS | ❌ **Impossible with this crate today** |

- `TlsConfig` — `server_name` (SNI + hostname verification), `alpn_protocols`, `verify_certificates` (**defaults to `true`**)
- `TlsStream` — trait a future backend will implement: `read`, `write_all`, `shutdown`, `peer_certificate_info`, `negotiated_alpn`
- `Error` — `HandshakeFailed`, `CertificateInvalid`, `Io`, `NotImplemented`

## Usage (interface only — this fails by design)

```rust
use rattle_tls::{NotImplementedTls, TlsConfig, TlsStream};

let config = TlsConfig::new("gateway.discord.gg")
    .with_alpn_protocols(["http/1.1"]);
assert!(config.verify_certificates); // default: verification ON
assert!(config.validate().is_ok());

// This fails with Error::NotImplemented — by design.
let mut stream = NotImplementedTls::new(config);
assert!(stream.write_all(b"GET / HTTP/1.1\r\n\r\n").is_err());
```

## Build and test

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-tls-test && /tmp/rattle-tls-test
```

`BUILD.bazel` declares a `rattle_library` target named `rattle-tls` depending only on `@rattle//library/std`.

## Security note

When the backend lands it will delegate to a vetted library (rustls preferred, OpenSSL fallback) through FFI. In Rattle, FFI calls become axioms — foreign code sits outside the proof — so the backend joins the trusted base and must be audited as such. See [`DESIGN.md`](DESIGN.md) before trusting any proof that crosses this boundary.

## FAQ — TLS and HTTPS in the Rattle language

**Does Rattle support HTTPS / TLS today?** Rattle's std has no TLS, and rattle-tls is design-only: interface + plan, no handshake, no encryption, no certificate verification. Real HTTPS is not possible with this crate today.

**Why not write TLS from scratch?** Hand-rolled cryptography is how secure connections become insecure. The design delegates to rustls (preferred) or OpenSSL via FFI instead.

**What can I use rattle-tls for now?** Coding against the `TlsStream` trait and `TlsConfig`, and validating SNI hostnames — so HTTP/WebSocket/Discord layers have a stable boundary for the future backend. `NotImplementedTls` always errors, so nothing silently falls back to plaintext.

**Is rattle-tls verified by the Rattle compiler?** No — the interface is `rustc`-tested (9 tests). Unofficial community project, not affiliated with Anthropic.

## Keywords

`rattle-tls`, TLS Rattle language, HTTPS design, rustls FFI, OpenSSL FFI, SNI hostname validation, TlsStream trait, wss Discord gateway TLS, Rattle libraries, Its2Pawan, RattleHub

## Author and links

- Author: **Its2Pawan** — [github.com/Its2Pawan](https://github.com/Its2Pawan)
- Source: [github.com/Its2Pawan/rattle-libraries](https://github.com/Its2Pawan/rattle-libraries)
- RattleHub (unofficial registry): [its2pawan.github.io/rattlehub](https://its2pawan.github.io/rattlehub/)
- HQ: [its2pawan.github.io/its2pawan-hq](https://its2pawan.github.io/its2pawan-hq/)
- Portfolio: [its2pawan.us.ci](https://its2pawan.us.ci)

## License

MIT. Author: Its2Pawan. Unofficial, not affiliated with Anthropic.
