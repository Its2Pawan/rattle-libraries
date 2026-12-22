# rattle-tls — Design Document

> **Status: DESIGN ONLY — NOT IMPLEMENTED.**
> This crate contains an interface and this plan. It contains **no TLS
> code**: no handshake, no ciphers, no certificate parsing. Do not use it
> for real connections. Every operation returns `Error::NotImplemented`.

Author: Its2Pawan · Part of the Rattle libraries monorepo.

## 1. Why this exists

Rattle (anthropics/rattle) is a Rust-like verified language, currently a
research preview. Its standard library has no TLS and no cryptography.
Anything that talks to the real internet — Discord's HTTPS REST API and
`wss://` gateway, or any HTTPS endpoint — needs TLS. Without it, a Rattle
program cannot safely send a bot token or any other secret over a network.

This crate defines the interface such a program will code against
(`TlsConfig`, the `TlsStream` trait, `Error`, `CertificateInfo`) and
documents how a real backend will be attached later, so that dependent
libraries (HTTP client, WebSocket client, Discord client) can be designed
against a stable surface now.

## 2. Why TLS must not be written from scratch

Implementing TLS from scratch — in Rattle or anywhere else — is
irresponsible for production use:

- **The failure mode is silent.** A subtly wrong implementation still
  "connects" and still passes happy-path tests, while accepting forged
  certificates, leaking plaintext, or being downgradeable. You find out
  from an attacker, not from a test.
- **Certificate validation is a minefield.** Chain building, name
  constraints, EKU, expiry, revocation, wildcard rules, SAN vs CN —
  mature libraries have shipped CVEs in each of these areas
  (e.g. hostname-verification bugs that accepted any certificate).
- **Side channels.** Timing, padding oracles, and compression oracles
  (CRIME/BREACH class) require constant-time discipline that a fresh
  implementation will not have.
- **Protocol history.** TLS 1.0–1.2 carry a decade of attacks
  (POODLE, BEAST, Lucky13, DROWN, ROBOT…). Correctly supporting only the
  safe subset, with downgrade protection, is itself expert work.
- **Verification does not rescue this.** Rattle can prove properties of
  Rattle code, but a from-scratch TLS stack would need its *specification*
  to be complete and correct — including every attack above. Proving an
  incomplete spec gives false confidence, which is worse than no proof.

Conclusion: the cryptographic and protocol work must be delegated to a
vetted, widely deployed library. This crate's job is the interface and
the integration plan, nothing more.

## 3. Options compared

### Option A — rustls via a Rattle shim (preferred)

Expose a small C-ABI shim crate (plain Rust, `extern "C"`) wrapping
[rustls](https://github.com/rustls/rustls), and declare the shim functions
to Rattle as FFI axioms.

- **Pros:** memory-safe implementation (no C parser surface); TLS 1.2 and
  1.3 only — no legacy versions to misconfigure; safe defaults
  (verification on, no weak ciphers); actively audited; certificate
  verification via `rustls-webpki` with Mozilla roots via
  `webpki-roots`, or platform roots via `rustls-platform-verifier`.
- **Cons:** requires building/linking a Rust shim into the Rattle
  toolchain's output; smaller ecosystem than OpenSSL for exotic features
  (client certificates, OCSP stapling nuances); the shim itself is new
  code that must be reviewed (it is small, but it is trusted).

### Option B — OpenSSL FFI (fallback)

Call libssl/libcrypto directly through Rattle FFI.

- **Pros:** ubiquitous; every platform ships it; full feature set;
  FIPS-validated builds exist where that matters.
- **Cons:** a very large C codebase joins the trusted base, including its
  long CVE history; API is easy to misuse (verification must be
  explicitly enabled and hostname checking wired up by hand — historically
  the #1 source of TLS bugs in applications); memory-safety of the
  backend is not guaranteed; configuration surface is huge and dangerous
  defaults exist.

### Recommendation

**Option A (rustls shim)** if the Rattle toolchain can link a Rust static
library; **Option B (OpenSSL)** only if platform constraints force it,
and then with the strict configuration in §5. Either way, the Rattle-side
interface in `src/lib.rs` does not change — that is the point of defining
it first.

| Criterion | rustls shim | OpenSSL FFI |
|---|---|---|
| Implementation language | Rust (memory-safe) | C |
| TLS versions | 1.2, 1.3 only | 1.0–1.3 (must disable old) |
| Verification defaults | On, hard to disable | Off unless wired up |
| Trusted-base size | Smaller | Very large |
| Platform availability | Needs Rust shim build | Ships everywhere |
| Misuse resistance | High | Low |

## 4. The axiom / trusted-base warning

Per the Rattle guide, **FFI calls become axioms**: the foreign function is
assumed to behave as its declared contract says, and its implementation is
outside the proof. Consequences that must be understood before shipping:

1. **Proofs stop at the FFI boundary.** A proof that "the Discord client
   only sends the token over a verified connection" is only as strong as
   the axiom contract on the TLS shim. If the shim (or rustls/OpenSSL
   beneath it) is buggy, the proof still passes and the token still leaks.
2. **The trusted base grows** to include: the shim code, the TLS library,
   the root certificate store, the system RNG, and the clock (for expiry
   checks). Each must be listed, versioned, and auditable.
3. **Axiom contracts must be minimal and explicit.** Each shim function
   gets a contract stating exactly what is trusted, e.g.:
   "`tls_connect` returns success only after a completed handshake with
   chain + hostname verification for the configured `server_name`, or an
   error." Vague contracts hide trust; precise ones expose it for review.
4. **No axiom laundering.** Do not wrap the shim in layers of Rattle code
   that re-state the contract as if it were proven. The boundary must stay
   visible in code review and in the axiom list.
5. **Audit gate:** before any production use, the full axiom list for the
   binary is reviewed as the trusted computing base. If that list is not
   acceptable, the program does not ship — regardless of how good the
   proofs above it are.

## 5. Certificate verification requirements

A backend is acceptable only if **all** of these hold. These are
requirements on the integration, to be verified by tests (§7), not
assumptions:

1. Chain validation to a trusted root store (Mozilla roots via
   `webpki-roots`, or the platform verifier). No bundled self-signed
   exceptions.
2. Hostname verification against SAN dNSName entries (wildcard rules per
   RFC 6125). CN fallback is not acceptable.
3. Expiry / not-yet-valid checks against a trustworthy clock.
4. `verify_certificates` defaults to `true` (already the case in
   `TlsConfig`); `false` exists only for local self-signed debugging and
   must log a loud warning if ever used.
5. SNI sent for every named host (Discord's infrastructure requires it).
6. TLS 1.2 minimum, TLS 1.3 preferred; no SSLv3/TLS 1.0/1.1, no
   NULL/export/RC4/DES ciphers, forward-secret key exchange only.
7. ALPN offered as configured (`h2`, `http/1.1` for HTTPS; `http/1.1`
   for the WebSocket gateway upgrade).
8. Certificate failure is a hard error (`Error::CertificateInvalid`):
   no retry-without-verification, no plaintext fallback, ever.
9. Hostname syntax validated before connecting
   (`is_valid_hostname` in this crate) so malformed SNI is never sent.

## 6. What Discord needs from this crate

- **REST API:** HTTPS to `discord.com` (and media/CDN hosts). Needs
  verified TLS + ALPN `h2`/`http/1.1`, then an HTTP client on top of
  `TlsStream`. The bot token travels in the `Authorization` header, so
  verification failure must abort before any request bytes are written.
- **Gateway:** `wss://gateway.discord.gg` — TLS first (SNI
  `gateway.discord.gg`, ALPN `http/1.1`), then a WebSocket upgrade over
  the decrypted stream. Long-lived connection: the backend must support
  partial reads, write flushing, and clean `close_notify` shutdown.
- **Both:** reconnect logic lives in the Discord library, not here; this
  crate only guarantees that a stream either is verified-encrypted or
  errors. Rate-limit and resume semantics are out of scope.

Until the backend lands, Discord libraries built on this interface can
compile and be unit-tested against `NotImplementedTls`, but **cannot
connect to Discord**. Any demo claiming otherwise is faking it.

## 7. Implementation plan (when a Rattle compiler is available)

The Rattle compiler cannot be built on the current VM, so this crate is
plain Rust (std only, rustc 1.75) for the interface. When a compiler and
linking story exist:

1. **Port the interface** (`TlsConfig`, `TlsStream`, `Error`,
   `CertificateInfo`, hostname validation) to Rattle, keeping names and
   semantics identical. Port the existing tests first.
2. **Build the shim crate** (Option A): a small Rust `staticlib` wrapping
   rustls + `webpki-roots` (or platform verifier), exposing a C ABI:
   `rattle_tls_connect`, `rattle_tls_read`, `rattle_tls_write_all`,
   `rattle_tls_shutdown`, `rattle_tls_peer_cert_info`,
   `rattle_tls_negotiated_alpn`, `rattle_tls_free`. No callbacks into
   Rattle; all buffers caller-owned; every function returns an error code
   mapped to `Error` variants.
3. **Declare FFI axioms** in Rattle for each shim function, with the
   precise contracts from §4. Keep them in one auditable module.
4. **Implement `TlsStream`** over the axioms; delete
   `NotImplementedTls` from the default build (keep it behind a test-only
   flag for downstream unit tests).
5. **Verification test suite** against local test servers: valid cert,
   expired cert, wrong-host cert, self-signed cert, untrusted chain,
   TLS 1.1-only server (must fail), SNI routing, ALPN negotiation.
   Use a local CA for tests — never disable verification to make a test
   pass.
6. **Interop test** against `discord.com` and `gateway.discord.gg`
   (handshake + HTTP/WebSocket upgrade only; no token until verification
   tests are green).
7. **Trusted-base review:** publish the axiom list, shim source, rustls
   version, and root-store source alongside the release. Pin versions;
   track rustls security advisories as release blockers.
8. **Only then** flip the README status table from DESIGN ONLY to
   IMPLEMENTED, with the backend and version named.

## 8. Security checklist

Before any real connection is made with this crate:

- [ ] Backend is rustls (or OpenSSL with §5 configuration) — no
      hand-rolled crypto anywhere in the tree.
- [ ] `verify_certificates` is `true` in every production config;
      `false` paths log a warning and are absent from release builds if
      possible.
- [ ] Wrong-host / expired / self-signed test servers are rejected with
      `Error::CertificateInvalid` (automated tests, §7 step 5).
- [ ] TLS < 1.2 is refused; weak ciphers are not offered.
- [ ] SNI and hostname verification use the same `server_name` value —
      no divergence between the two.
- [ ] No plaintext fallback on any error path; no retry that weakens
      verification.
- [ ] Secrets (bot tokens) are only written after a verified handshake,
      and never logged.
- [ ] FFI axiom list reviewed and published as the trusted base (§4).
- [ ] Shim + TLS library versions pinned; security advisories monitored.
- [ ] `NotImplementedTls` cannot be selected in production builds.
- [ ] Root store source is documented and updates with the OS/library.
- [ ] Clock source for expiry checks is the system clock; large clock
      skew fails closed (certificate error), not open.

## 9. Non-goals

- No server-side TLS in v1 (client only; Discord needs client only).
- No client-certificate (mTLS) support until a concrete need appears.
- No session-resumption/0-RTT tuning until basic correctness is proven —
  0-RTT has replay implications that need their own design note.
- No attempt to prove properties of the backend itself; see §4.
