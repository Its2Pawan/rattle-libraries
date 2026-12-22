# Security Policy

## Honest status first

Rattle Libraries is a young project built on a research-preview
language. Nothing here has been verified with the Rattle compiler,
`rattle-tls` is design-only with no TLS implementation, and the
upstream Rattle language itself is not security audited and has known
holes. **Do not use this in production, and do not use it to verify
untrusted or malicious code.**

## Supported versions

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes       |

## Reporting a vulnerability

Please do not open a public issue for a security problem. Instead,
contact the author privately:

- GitHub: [@Its2Pawan](https://github.com/Its2Pawan)
- Website: https://its2pawan.us.ci

Include what you found, a minimal input that triggers it, and which
library and version are affected. You should get a reply within a few
days.

## Things that are known and not vulnerabilities

- SHA-1 in `rattle-websocket` is required by RFC 6455 for the
  handshake accept key. It is not used for security anywhere.
- `rattle-tls` placeholder operations always return
  `Error::NotImplemented`. That is deliberate, so it cannot be used
  by accident.
- `rattle-discord` never stores or logs bot tokens; examples use the
  placeholder `YOUR_BOT_TOKEN`. Keeping real tokens out of source
  code is the user's responsibility.
