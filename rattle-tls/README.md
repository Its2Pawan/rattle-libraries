# rattle-tls

![Status: design only](https://img.shields.io/badge/status-DESIGN%20ONLY-red)
![TLS implemented: no](https://img.shields.io/badge/TLS%20implemented-NO-red)
![Language: Rust interface](https://img.shields.io/badge/interface-Rust%20(std%20only)-orange)
![Author: Its2Pawan](https://img.shields.io/badge/author-Its2Pawan-blue)

> # ⚠️ DESIGN ONLY — NOT IMPLEMENTED
>
> ## No TLS code in this crate. Do not use for real connections.
>
> There is no handshake, no encryption, and no certificate verification
> here. The only concrete type, `NotImplementedTls`, fails **every**
> operation with `Error::NotImplemented` — deliberately, so nothing built
> on this crate can accidentally pretend a plaintext (or nonexistent)
> connection is secure.

**Author:** Its2Pawan · Part of the Rattle libraries monorepo.

## What this crate is

Rattle (anthropics/rattle) is a Rust-like verified language (research
preview) whose standard library has no TLS/crypto. Discord's HTTPS REST
API and `wss://` gateway — and HTTPS in general — are impossible without
TLS, and writing TLS from scratch would be irresponsible.

So this crate provides, for now:

- `TlsConfig` — `server_name` (SNI + hostname verification),
  `alpn_protocols`, and `verify_certificates` (**defaults to `true`**).
- `TlsStream` — the trait a future real backend will implement:
  `read`, `write_all`, `shutdown`, `peer_certificate_info`,
  `negotiated_alpn`.
- `Error` — `HandshakeFailed`, `CertificateInvalid`, `Io`,
  `NotImplemented`.
- `NotImplementedTls` — placeholder that errors on every operation.
- `is_valid_hostname` / `validate_hostname` — pure-logic SNI hostname
  syntax validation (the one piece of real, testable logic here).

And [`DESIGN.md`](DESIGN.md) provides the plan: why scratch crypto is
out, rustls-shim vs OpenSSL-FFI compared, the FFI-axiom trusted-base
warning, certificate-verification requirements, what Discord needs, a
step-by-step implementation plan for when a Rattle compiler is
available, and a security checklist.

## Status

| Piece | Status |
|---|---|
| Interface (`TlsConfig`, `TlsStream`, `Error`) | ✅ Defined |
| Hostname (SNI) syntax validation | ✅ Implemented + tested |
| `NotImplementedTls` placeholder (always errors) | ✅ Implemented + tested |
| TLS handshake / encryption | ❌ **Not implemented** |
| Certificate verification | ❌ **Not implemented** (backend's job) |
| rustls / OpenSSL FFI backend | ❌ Not started — see DESIGN.md |
| Real connections to Discord / HTTPS | ❌ **Impossible with this crate today** |

## Usage (interface only)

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

## Build & test

Plain Rust, std only (the Rattle compiler is not available on the build
VM; the interface will be ported when it is):

```sh
rustc --edition 2021 --test src/lib.rs -o /tmp/rattle-tls-test
/tmp/rattle-tls-test
```

In the monorepo, `BUILD.bazel` declares a `rattle_library` target named
`rattle-tls` depending on `@rattle//library/std`.

## Security note

When the backend lands it will delegate to a vetted library (rustls
preferred, OpenSSL fallback) through FFI. In Rattle, FFI calls become
axioms — foreign code sits outside the proof — so the backend joins the
trusted base and must be audited as such. See
[`DESIGN.md`](DESIGN.md) §4 before trusting any proof that crosses this
boundary.
