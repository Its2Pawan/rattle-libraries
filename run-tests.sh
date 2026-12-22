#!/usr/bin/env bash
# Rattle libraries test runner — compiles each library with rustc --test
# (plain Rust, std only, zero external crates) and runs its unit tests.
# This verifies the logic with rustc. It does NOT verify anything with
# the Rattle compiler, which is not available in this environment.
set -u
cd "$(dirname "$0")"

LIBS="rattle-json rattle-http rattle-websocket rattle-discord rattle-tls rattle-lavalink rattle-queue rattle-config rattle-logging rattle-sha256 rattle-uuid rattle-cache rattle-retry rattle-redis rattle-discord-commands"
TOTAL_PASS=0
TOTAL_FAIL=0
FAILED_LIBS=""

for lib in $LIBS; do
  echo "=== $lib ==="
  BIN="/tmp/${lib}-test-bin"
  if ! rustc --edition 2021 --test "$lib/src/lib.rs" -o "$BIN" 2>&1; then
    echo "COMPILE FAILED: $lib"
    FAILED_LIBS="$FAILED_LIBS $lib(compile)"
    continue
  fi
  OUT="$("$BIN" 2>&1)"
  STATUS=$?
  echo "$OUT" | tail -n 3
  LINE="$(echo "$OUT" | grep -E '^test result:' | tail -n 1)"
  PASS="$(echo "$LINE" | sed -E 's/.* ([0-9]+) passed.*/\1/')"
  FAIL="$(echo "$LINE" | sed -E 's/.* ([0-9]+) failed.*/\1/')"
  case "$PASS" in ''|*[!0-9]*) PASS=0;; esac
  case "$FAIL" in ''|*[!0-9]*) FAIL=0;; esac
  TOTAL_PASS=$((TOTAL_PASS + PASS))
  TOTAL_FAIL=$((TOTAL_FAIL + FAIL))
  if [ "$STATUS" -ne 0 ] || [ "$FAIL" -ne 0 ]; then
    FAILED_LIBS="$FAILED_LIBS $lib"
    echo "$OUT"
  fi
done

echo
echo "=== SUMMARY ==="
echo "Passed: $TOTAL_PASS"
echo "Failed: $TOTAL_FAIL"
if [ -n "$FAILED_LIBS" ]; then
  echo "Failing libraries:$FAILED_LIBS"
  exit 1
fi
echo "All libraries passed."
