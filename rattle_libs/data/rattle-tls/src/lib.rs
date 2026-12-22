//! # rattle-tls — DESIGN ONLY, NOT IMPLEMENTED
//!
//! **This crate contains no TLS implementation.** There is no handshake, no
//! cipher, no record layer, and no certificate parsing here. It defines only
//! the interface (`TlsConfig`, the [`TlsStream`] trait, [`Error`]) that a
//! future, real backend will implement, plus one pure-logic hostname
//! validation helper.
//!
//! The only concrete type, [`NotImplementedTls`], fails every operation
//! with [`Error::NotImplemented`]. That is deliberate: a placeholder that
//! silently "worked" would be a security incident waiting to happen.
//! **Do not use this crate for real connections.**
//!
//! ## Why no from-scratch TLS?
//!
//! TLS is one of the easiest protocols to implement *almost* correctly and
//! one of the hardest to implement safely: certificate chain validation,
//! hostname matching, downgrade protection, side channels, and a long
//! history of subtle CVEs in mature libraries. A hand-rolled implementation
//! would be irresponsible. The real implementation must delegate to a
//! vetted library (see `DESIGN.md` for the OpenSSL-FFI vs rustls
//! comparison).
//!
//! ## FFI shim plan (summary)
//!
//! Rattle (anthropics/rattle) is a Rust-like verified language; its std has
//! no TLS/crypto. Per the Rattle guide, FFI calls become **axioms**: foreign
//! code lives outside the proof, so a TLS backend reached through FFI joins
//! the trusted base — proofs about callers say nothing about the backend.
//! The plan (detailed in `DESIGN.md`):
//!
//! 1. Keep this interface as the only surface Rattle code programs against.
//! 2. Write a thin shim exposing a small C-ABI surface (`connect`, `read`,
//!    `write`, `shutdown`, `peer_certificate_info`) over rustls (preferred)
//!    or OpenSSL (fallback).
//! 3. Declare the shim functions in Rattle as FFI axioms with contracts
//!    stating exactly what is being trusted (e.g. "returns plaintext only
//!    after a verified handshake for `server_name`").
//! 4. Keep certificate verification inside the vetted backend; never
//!    reimplement chain building or hostname matching in Rattle code.
//! 5. Audit the axiom list as the trusted base before any production use.
//!
//! Until that backend exists, everything here returns
//! [`Error::NotImplemented`].

use std::fmt;

/// Errors a TLS stream can report.
///
/// The variants are part of the interface contract for the future backend:
/// callers should be able to distinguish "the peer's certificate is bad"
/// (never retry blindly, never fall back to plaintext) from ordinary I/O
/// failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The TLS handshake failed (protocol error, alert from peer, no common
    /// version/cipher, …). The string carries backend detail for logging;
    /// do not parse it.
    HandshakeFailed(String),
    /// Certificate validation failed: untrusted chain, expired certificate,
    /// or hostname mismatch. This must be treated as a hard failure.
    CertificateInvalid(String),
    /// The underlying transport failed. The string carries backend detail
    /// for logging; do not parse it.
    Io(String),
    /// No TLS backend is implemented yet. Every operation on
    /// [`NotImplementedTls`] returns this. It exists so placeholder code
    /// fails loudly instead of pretending to be encrypted.
    NotImplemented,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::HandshakeFailed(detail) => write!(f, "TLS handshake failed: {detail}"),
            Error::CertificateInvalid(detail) => {
                write!(f, "TLS certificate invalid: {detail}")
            }
            Error::Io(detail) => write!(f, "TLS I/O error: {detail}"),
            Error::NotImplemented => write!(
                f,
                "TLS is not implemented in rattle-tls (design-only crate); \
                 refusing to pretend this connection is encrypted"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Configuration for a TLS client connection.
///
/// `verify_certificates` defaults to `true` and must stay `true` in
/// production. Setting it to `false` disables authentication of the peer:
/// the connection would be encrypted but to *anyone*, which defeats the
/// point of TLS for e.g. sending a Discord bot token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsConfig {
    /// DNS name of the server. Used for SNI and for certificate hostname
    /// verification. Must be a valid hostname (see [`is_valid_hostname`]),
    /// not an IP literal.
    pub server_name: String,
    /// ALPN protocol identifiers to offer, in preference order
    /// (e.g. `["h2", "http/1.1"]` for HTTPS, `["http/1.1"]` for a
    /// WebSocket gateway connection). Empty means "do not send ALPN".
    pub alpn_protocols: Vec<String>,
    /// Whether to verify the peer certificate chain and hostname.
    /// Defaults to `true`. Only ever set `false` for local debugging
    /// against a self-signed test server — never in production.
    pub verify_certificates: bool,
}

impl TlsConfig {
    /// Create a config for `server_name` with certificate verification
    /// **on** and no ALPN protocols.
    pub fn new(server_name: impl Into<String>) -> Self {
        TlsConfig {
            server_name: server_name.into(),
            alpn_protocols: Vec::new(),
            verify_certificates: true,
        }
    }

    /// Offer the given ALPN protocols, in preference order.
    pub fn with_alpn_protocols(
        mut self,
        protocols: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.alpn_protocols = protocols.into_iter().map(Into::into).collect();
        self
    }

    /// Explicitly set certificate verification. Passing `false` is
    /// dangerous (see the struct docs); it exists only so a future backend
    /// has a defined knob for local self-signed testing.
    pub fn with_verify_certificates(mut self, verify: bool) -> Self {
        self.verify_certificates = verify;
        self
    }

    /// Validate the config's pure-logic invariants (hostname syntax, ALPN
    /// identifier syntax). This does **not** open a connection and does not
    /// verify any certificate — that is the future backend's job.
    pub fn validate(&self) -> Result<(), Error> {
        validate_hostname(&self.server_name)?;
        for protocol in &self.alpn_protocols {
            if protocol.is_empty() || protocol.len() > 255 || !protocol.is_ascii() {
                return Err(Error::HandshakeFailed(format!(
                    "invalid ALPN protocol identifier: {protocol:?}"
                )));
            }
        }
        Ok(())
    }
}

/// Information about the peer's certificate, as reported by the backend
/// after a verified handshake.
///
/// This is a reporting struct only — this crate never parses certificates.
/// A future backend fills it in from the vetted library's view of the
/// presented leaf certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateInfo {
    /// Subject distinguished name, if the backend exposes it.
    pub subject: Option<String>,
    /// Issuer distinguished name, if the backend exposes it.
    pub issuer: Option<String>,
    /// DNS subject-alt-names from the leaf certificate.
    pub dns_names: Vec<String>,
    /// Start of validity, as seconds since the Unix epoch, if known.
    pub not_before_unix: Option<i64>,
    /// End of validity, as seconds since the Unix epoch, if known.
    pub not_after_unix: Option<i64>,
}

/// A TLS client stream: the interface a real backend will implement.
///
/// Implementations must guarantee (and the FFI axiom contracts must state):
///
/// - `read`/`write_all` only ever move plaintext after a completed,
///   verified handshake for the configured `server_name`.
/// - Certificate or hostname failure is [`Error::CertificateInvalid`],
///   never a silent downgrade to plaintext.
/// - There is no method to "skip verification" at stream level; that knob
///   lives in [`TlsConfig`] and defaults to verification on.
pub trait TlsStream {
    /// Read decrypted bytes into `buf`, returning how many were read.
    /// `Ok(0)` means the peer closed the stream cleanly.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Error>;

    /// Write all of `buf` as encrypted application data.
    fn write_all(&mut self, buf: &[u8]) -> Result<(), Error>;

    /// Send `close_notify` and shut the stream down.
    fn shutdown(&mut self) -> Result<(), Error>;

    /// Report the peer certificate seen during the handshake.
    fn peer_certificate_info(&self) -> Result<CertificateInfo, Error>;

    /// The ALPN protocol negotiated during the handshake, if any.
    fn negotiated_alpn(&self) -> Result<Option<String>, Error>;
}

/// Placeholder that implements [`TlsStream`] by failing every operation.
///
/// **This is not TLS.** It encrypts nothing, connects to nothing, and
/// verifies nothing. It exists so code can be written and tested against
/// the interface before a real backend lands, and it returns
/// [`Error::NotImplemented`] on every operation so it can never be
/// mistaken for a working encrypted connection in production.
#[derive(Debug, Clone)]
pub struct NotImplementedTls {
    config: TlsConfig,
}

impl NotImplementedTls {
    /// Build the placeholder for `config`. Construction succeeds so callers
    /// can wire up their code; every operation then fails with
    /// [`Error::NotImplemented`].
    pub fn new(config: TlsConfig) -> Self {
        NotImplementedTls { config }
    }

    /// The config this placeholder was built with.
    pub fn config(&self) -> &TlsConfig {
        &self.config
    }

    /// Attempt to "connect". Always fails with [`Error::NotImplemented`] —
    /// there is no backend, so there is no connection, encrypted or
    /// otherwise.
    pub fn connect(config: TlsConfig) -> Result<Self, Error> {
        let _ = config;
        Err(Error::NotImplemented)
    }
}

impl TlsStream for NotImplementedTls {
    fn read(&mut self, _buf: &mut [u8]) -> Result<usize, Error> {
        Err(Error::NotImplemented)
    }

    fn write_all(&mut self, _buf: &[u8]) -> Result<(), Error> {
        Err(Error::NotImplemented)
    }

    fn shutdown(&mut self) -> Result<(), Error> {
        Err(Error::NotImplemented)
    }

    fn peer_certificate_info(&self) -> Result<CertificateInfo, Error> {
        Err(Error::NotImplemented)
    }

    fn negotiated_alpn(&self) -> Result<Option<String>, Error> {
        Err(Error::NotImplemented)
    }
}

/// Check whether `name` is a syntactically valid DNS hostname suitable for
/// SNI and certificate hostname verification.
///
/// Pure logic, no I/O. Rules:
///
/// - total length 1–253 characters;
/// - dot-separated labels of 1–63 characters each (so no leading, trailing,
///   or consecutive dots);
/// - labels contain only ASCII letters, digits, and hyphens, and must not
///   start or end with a hyphen;
/// - the final label must not be all-numeric, which rejects IPv4 literals
///   (SNI must carry a DNS name, RFC 6066) and bare numbers.
///
/// Punycode labels (`xn--…`) are ordinary labels under these rules.
/// Underscores are rejected: they appear in some DNS records but are not
/// valid in hostnames presented for TLS.
///
/// Note: this validates *syntax only*. It does not check that a certificate
/// matches the name — the future backend does that during the handshake.
pub fn is_valid_hostname(name: &str) -> bool {
    validate_hostname(name).is_ok()
}

/// [`is_valid_hostname`] with a reason: returns
/// [`Error::CertificateInvalid`] describing the first syntax problem found.
pub fn validate_hostname(name: &str) -> Result<(), Error> {
    let invalid = |reason: &str| {
        Err(Error::CertificateInvalid(format!(
            "invalid hostname {name:?}: {reason}"
        )))
    };

    if name.is_empty() {
        return invalid("hostname is empty");
    }
    if name.len() > 253 {
        return invalid("hostname is longer than 253 characters");
    }
    if !name.is_ascii() {
        return invalid("hostname is not ASCII (use punycode for IDN names)");
    }

    let labels: Vec<&str> = name.split('.').collect();
    for label in &labels {
        if label.is_empty() {
            return invalid("hostname contains an empty label");
        }
        if label.len() > 63 {
            return invalid("a label is longer than 63 characters");
        }
        if label.starts_with('-') || label.ends_with('-') {
            return invalid("a label starts or ends with a hyphen");
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return invalid("a label contains characters other than letters, digits, hyphens");
        }
    }

    if let Some(last) = labels.last() {
        if last.bytes().all(|b| b.is_ascii_digit()) {
            return invalid("final label is all-numeric (IP literals are not valid SNI names)");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_to_verifying_certificates() {
        let config = TlsConfig::new("gateway.discord.gg");
        assert!(config.verify_certificates);
        assert!(config.alpn_protocols.is_empty());
        assert_eq!(config.server_name, "gateway.discord.gg");
    }

    #[test]
    fn config_builders_set_alpn_and_verify_flag() {
        let config = TlsConfig::new("discord.com")
            .with_alpn_protocols(["h2", "http/1.1"])
            .with_verify_certificates(false);
        assert_eq!(config.alpn_protocols, vec!["h2", "http/1.1"]);
        assert!(!config.verify_certificates);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn not_implemented_connect_always_fails() {
        let result = NotImplementedTls::connect(TlsConfig::new("discord.com"));
        assert_eq!(result.unwrap_err(), Error::NotImplemented);
    }

    #[test]
    fn not_implemented_every_operation_fails() {
        let mut stream = NotImplementedTls::new(TlsConfig::new("discord.com"));
        let mut buf = [0u8; 16];
        assert_eq!(stream.read(&mut buf), Err(Error::NotImplemented));
        assert_eq!(stream.write_all(b"hello"), Err(Error::NotImplemented));
        assert_eq!(stream.shutdown(), Err(Error::NotImplemented));
        assert_eq!(
            stream.peer_certificate_info(),
            Err(Error::NotImplemented)
        );
        assert_eq!(stream.negotiated_alpn(), Err(Error::NotImplemented));
    }

    #[test]
    fn valid_hostnames_are_accepted() {
        for name in [
            "discord.com",
            "gateway.discord.gg",
            "localhost",
            "a.b.c.d.example",
            "xn--nxasmq6b.example", // punycode label
            "host-1.example-2.com",
            "123.example.com", // numeric non-final label is fine
        ] {
            assert!(is_valid_hostname(name), "expected valid: {name}");
        }
    }

    #[test]
    fn invalid_hostnames_are_rejected() {
        for name in [
            "",
            ".discord.com",
            "discord.com.",
            "discord..com",
            "-discord.com",
            "discord-.com",
            "dis_cord.com",
            "discord .com",
            "discord/com",
            "192.168.0.1", // IPv4 literal: not a valid SNI name
            "12345",       // all-numeric final (only) label
            "münchen.example", // non-ASCII: must be punycode
        ] {
            assert!(!is_valid_hostname(name), "expected invalid: {name}");
        }
    }

    #[test]
    fn hostname_length_limits_are_enforced() {
        let label_63 = "a".repeat(63);
        assert!(is_valid_hostname(&format!("{label_63}.com")));
        let label_64 = "a".repeat(64);
        assert!(!is_valid_hostname(&format!("{label_64}.com")));

        // 4 labels of 63 + 3 dots = 255 chars: over the 253 limit.
        let too_long = vec!["a".repeat(63); 4].join(".");
        assert_eq!(too_long.len(), 255);
        assert!(!is_valid_hostname(&too_long));
    }

    #[test]
    fn config_validate_rejects_bad_hostname_and_alpn() {
        assert!(TlsConfig::new("not a host").validate().is_err());
        assert!(TlsConfig::new("discord.com")
            .with_alpn_protocols([""])
            .validate()
            .is_err());
        assert!(TlsConfig::new("gateway.discord.gg")
            .with_alpn_protocols(["http/1.1"])
            .validate()
            .is_ok());
    }

    #[test]
    fn error_display_is_clear_about_not_implemented() {
        let message = Error::NotImplemented.to_string();
        assert!(message.contains("not implemented"));
        assert!(message.contains("refusing to pretend"));
    }
}
