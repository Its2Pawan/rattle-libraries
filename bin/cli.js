#!/usr/bin/env node
'use strict';
// rattle-libs — installer CLI for rattle-libraries (by Its2Pawan, MIT).
// Zero dependencies. Copies library folders into <target>/rattle-libraries/.
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const VERSION = '0.3.0';
const ROOT = path.resolve(__dirname, '..');
const LIBRARIES = [
  { name: 'rattle-json', tests: 28, desc: 'Full JSON parser + serializer (order-preserved objects, escapes, surrogate pairs, pretty printing)' },
  { name: 'rattle-http', tests: 33, desc: 'HTTP/1.1 request builder + response parser, URL parser, percent/query codecs' },
  { name: 'rattle-websocket', tests: 33, desc: 'RFC 6455 WebSocket frames + handshake (own SHA-1/Base64 for handshake only)' },
  { name: 'rattle-discord', tests: 23, desc: 'Discord protocol logic: gateway payloads, REST builder, rate limits, embeds, snowflakes' },
  { name: 'rattle-tls', tests: 9, desc: 'Design only: TlsStream trait, config, hostname validation, FFI backend plan (no TLS implementation)' },
  { name: 'rattle-lavalink', tests: 28, desc: 'Lavalink v4 client protocol: REST paths, loadtracks/player payloads, WS events, reconnect backoff' },
  { name: 'rattle-queue', tests: 29, desc: 'Music queue core: loop modes, seeded shuffle, history, autoplay, progress formatting' },
  { name: 'rattle-config', tests: 31, desc: '.env parser, typed getters, secret masking for logs' },
  { name: 'rattle-logging', tests: 30, desc: 'Leveled logger core: civil-date timestamps, plain/JSON formats, ring buffer' },
  { name: 'rattle-sha256', tests: 12, desc: 'SHA-256 hash (FIPS 180-4): one-shot + streaming, hex output; checksum/integrity only, not password hashing' },
  { name: 'rattle-uuid', tests: 15, desc: 'UUID v4 generation from caller randomness, parse/format/validate, nil UUID' },
  { name: 'rattle-cache', tests: 18, desc: 'LRU cache with per-entry TTL and hit/miss/eviction stats; caller-supplied time' },
  { name: 'rattle-retry', tests: 24, desc: 'Retry policy: exponential backoff, seeded jitter, deadline, error classification (no sleeping)' },
  { name: 'rattle-redis', tests: 26, desc: 'Redis RESP2 protocol: command encoder + incremental response parser (no connection/TLS)' },
  { name: 'rattle-discord-commands', tests: 23, desc: 'Discord slash-command + interaction-response JSON payload builders with validation' },
];
const LIB_NAMES = LIBRARIES.map((l) => l.name);
const EXCLUDE = new Set(['node_modules', '__pycache__', '.git']);

function help() {
  console.log(`rattle-libs ${VERSION} — installer for rattle-libraries (by Its2Pawan)

Usage:
  rattle-libs install [target-dir] [--lib <name>...] [--force]
  rattle-libs list
  rattle-libs test
  rattle-libs --help | help
  rattle-libs --version

Commands:
  install   Copy libraries into <target-dir>/rattle-libraries/
            (default target-dir: current directory).
            --lib <name>...  install only the named libraries
                             (repeat --lib or list several names after it).
            --force          overwrite an existing rattle-libraries folder.
  list      List available libraries with test counts.
  test      Run run-tests.sh (needs bash + rustc).

Libraries: ${LIB_NAMES.join(', ')}

Example:
  npx -y github:Its2Pawan/rattle-libraries install
  npx -y github:Its2Pawan/rattle-libraries install ./my-bot --lib rattle-json rattle-discord`);
}

function fail(msg) {
  console.error(`Error: ${msg}`);
  process.exit(1);
}

function copyDir(src, dest) {
  fs.mkdirSync(dest, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    if (EXCLUDE.has(entry.name)) continue;
    const s = path.join(src, entry.name);
    const d = path.join(dest, entry.name);
    if (entry.isDirectory()) copyDir(s, d);
    else if (entry.isFile()) fs.copyFileSync(s, d);
    // symlinks and other types are skipped on purpose
  }
}

function cmdInstall(args) {
  let target = null;
  let force = false;
  const libs = [];
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a === '--force') {
      force = true;
    } else if (a === '--lib') {
      // consume following non-flag names
      let took = 0;
      while (i + 1 < args.length && !args[i + 1].startsWith('-')) {
        libs.push(args[++i]);
        took++;
      }
      if (took === 0) fail('--lib needs at least one library name. Valid: ' + LIB_NAMES.join(', '));
    } else if (a.startsWith('--lib=')) {
      const v = a.slice('--lib='.length);
      if (!v) fail('--lib needs at least one library name. Valid: ' + LIB_NAMES.join(', '));
      libs.push(...v.split(',').filter(Boolean));
    } else if (a.startsWith('-')) {
      fail(`unknown option "${a}". Run: rattle-libs --help`);
    } else if (target === null) {
      target = a;
    } else {
      fail(`unexpected extra argument "${a}". Run: rattle-libs --help`);
    }
  }

  const selected = libs.length ? [...new Set(libs)] : LIB_NAMES.slice();
  const invalid = selected.filter((n) => !LIB_NAMES.includes(n));
  if (invalid.length) {
    fail(`unknown library: ${invalid.join(', ')}. Valid libraries: ${LIB_NAMES.join(', ')}`);
  }

  const targetDir = path.resolve(target || process.cwd());
  const destRoot = path.join(targetDir, 'rattle-libraries');
  if (fs.existsSync(destRoot) && !force) {
    fail(`${destRoot} already exists. Refusing to overwrite (your files stay safe). Re-run with --force to replace it.`);
  }
  if (force && fs.existsSync(destRoot)) {
    fs.rmSync(destRoot, { recursive: true, force: true });
  }

  fs.mkdirSync(destRoot, { recursive: true });
  for (const name of selected) {
    const src = path.join(ROOT, name);
    if (!fs.existsSync(src)) fail(`library folder missing in package: ${name}`);
    copyDir(src, path.join(destRoot, name));
    console.log(`  installed ${name}`);
  }
  // Always include README so license/status notes travel with the code.
  // run-tests.sh expects every library, so ship it only on a full install.
  const extras = selected.length === LIB_NAMES.length ? ['run-tests.sh', 'README.md'] : ['README.md'];
  for (const extra of extras) {
    const s = path.join(ROOT, extra);
    if (fs.existsSync(s)) {
      fs.copyFileSync(s, path.join(destRoot, extra));
      if (extra.endsWith('.sh')) fs.chmodSync(path.join(destRoot, extra), 0o755);
    }
  }
  console.log(`Done. ${selected.length} librar${selected.length === 1 ? 'y' : 'ies'} installed to ${destRoot}`);
}

function cmdList() {
  console.log(`rattle-libraries ${VERSION} by Its2Pawan (MIT)`);
  for (const l of LIBRARIES) {
    console.log(`${l.name} (${l.tests} tests) — ${l.desc}`);
  }
  console.log('Total: 362 tests (rustc; not yet Rattle-compiler verified). Note: rattle-tls is design-only.');
}

function cmdTest() {
  const script = path.join(ROOT, 'run-tests.sh');
  if (!fs.existsSync(script)) fail('run-tests.sh not found next to this package.');
  const rustc = spawnSync('rustc', ['--version'], { encoding: 'utf8' });
  if (rustc.error || rustc.status !== 0) {
    fail('rustc not found. Install Rust (https://rustup.rs) and try again — the tests compile each library with rustc --test.');
  }
  const r = spawnSync('bash', [script], { stdio: 'inherit', cwd: ROOT });
  if (r.error) fail(`could not run bash: ${r.error.message}`);
  process.exit(r.status === null ? 1 : r.status);
}

const [cmd, ...rest] = process.argv.slice(2);
switch (cmd) {
  case undefined:
  case '--help':
  case '-h':
  case 'help':
    help();
    break;
  case '--version':
  case '-v':
  case 'version':
    console.log(VERSION);
    break;
  case 'install':
    cmdInstall(rest);
    break;
  case 'list':
    cmdList();
    break;
  case 'test':
    cmdTest();
    break;
  default:
    console.error(`Error: unknown command "${cmd}".`);
    help();
    process.exit(1);
}
