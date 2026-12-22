"""Command line interface for the Rattle Libraries installer.

Usage:
    rattle-libs install [target-dir] [--lib name ...] [--force]
    rattle-libs list
    rattle-libs --help
    rattle-libs --version

``install`` copies the bundled libraries into ``<target-dir>/rattle-libraries/``
(default target-dir is the current directory, so ``./rattle-libraries/``).
If that directory already exists, install refuses unless ``--force`` is given.

Author: Its2Pawan. License: MIT.
"""

import argparse
import shutil
import sys
from pathlib import Path

from rattle_libs import __version__

LIBRARIES = [
    ("rattle-json", "Full JSON parser + serializer (order-preserved objects, escapes, depth limit)"),
    ("rattle-http", "HTTP/1.1 request builder + response parser, URL parser, codecs"),
    ("rattle-websocket", "RFC 6455 WebSocket frame encode/decode + handshake"),
    ("rattle-discord", "Discord gateway/REST protocol logic (payloads, intents, rate limits)"),
    ("rattle-tls", "TLS interface + FFI backend design (design only, no implementation)"),
    ("rattle-lavalink", "Lavalink v4 client protocol logic (REST, player payloads, WS events)"),
    ("rattle-queue", "Music queue core (loop modes, seeded shuffle, history, autoplay)"),
    ("rattle-config", ".env parser, typed getters, secret masking"),
    ("rattle-logging", "Leveled logger core (timestamps, plain/JSON formats, ring buffer)"),
    ("rattle-sha256", "SHA-256 hash (FIPS 180-4), streaming + hex; integrity only"),
    ("rattle-uuid", "UUID v4 generate/parse/validate"),
    ("rattle-cache", "LRU cache with TTL + stats"),
    ("rattle-retry", "Retry policy: backoff, seeded jitter, deadline"),
    ("rattle-redis", "Redis RESP2 protocol encoder/parser (no connection)"),
    ("rattle-discord-commands", "Discord slash-command payload builders"),
]

LIBRARY_NAMES = [name for name, _ in LIBRARIES]

DATA_DIR = Path(__file__).resolve().parent / "data"


def _flatten_libs(raw_groups):
    """Flatten --lib groups; also accept comma-separated names."""
    names = []
    for group in raw_groups or []:
        for item in group:
            for part in item.split(","):
                part = part.strip()
                if part:
                    names.append(part)
    return names


def cmd_list(_args):
    print("Rattle Libraries %s — available libraries:" % __version__)
    for name, description in LIBRARIES:
        print("  %-18s %s" % (name, description))
    print("  %-18s %s" % ("run-tests.sh", "Compile + run every library's tests with rustc"))
    return 0


def cmd_install(args):
    selected = _flatten_libs(args.lib) or list(LIBRARY_NAMES)

    unknown = [name for name in selected if name not in LIBRARY_NAMES]
    if unknown:
        print(
            "error: unknown library: %s" % ", ".join(unknown),
            file=sys.stderr,
        )
        print(
            "valid libraries: %s" % ", ".join(LIBRARY_NAMES),
            file=sys.stderr,
        )
        return 1

    # De-duplicate, keep the canonical order.
    selected = [name for name in LIBRARY_NAMES if name in selected]

    target = Path(args.target) if args.target else Path(".")
    dest = target / "rattle-libraries"

    if dest.exists() and not args.force:
        print(
            "error: %s already exists. Use --force to overwrite." % dest,
            file=sys.stderr,
        )
        return 1

    for name in selected:
        if not (DATA_DIR / name).is_dir():
            print(
                "error: bundled data missing for %s (looked in %s)" % (name, DATA_DIR),
                file=sys.stderr,
            )
            return 1

    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)

    for name in selected:
        shutil.copytree(DATA_DIR / name, dest / name)

    run_tests = DATA_DIR / "run-tests.sh"
    if run_tests.is_file():
        shutil.copy2(run_tests, dest / "run-tests.sh")

    print("Installed %d librar%s into %s" % (
        len(selected), "y" if len(selected) == 1 else "ies", dest))
    for name in selected:
        print("  %s" % name)
    print("  run-tests.sh")
    return 0


def build_parser():
    parser = argparse.ArgumentParser(
        prog="rattle-libs",
        description=(
            "Install the Rattle Libraries (by Its2Pawan) into your project. "
            "Libraries are bundled with this package, so install works offline."
        ),
    )
    parser.add_argument(
        "--version", action="version",
        version="rattle-libs %s" % __version__,
    )
    sub = parser.add_subparsers(dest="command")

    p_install = sub.add_parser(
        "install",
        help="copy libraries into <target-dir>/rattle-libraries/ (default: ./rattle-libraries/)",
    )
    p_install.add_argument(
        "target", nargs="?", default=None,
        help="target directory (default: current directory)",
    )
    p_install.add_argument(
        "--lib", nargs="+", action="append", metavar="name",
        help="only install these libraries (repeatable, comma-separated ok); "
             "valid: %s" % ", ".join(LIBRARY_NAMES),
    )
    p_install.add_argument(
        "--force", action="store_true",
        help="overwrite <target-dir>/rattle-libraries/ if it already exists",
    )
    p_install.set_defaults(func=cmd_install)

    p_list = sub.add_parser("list", help="list the bundled libraries")
    p_list.set_defaults(func=cmd_list)

    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    if not getattr(args, "func", None):
        parser.print_help()
        return 0
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
