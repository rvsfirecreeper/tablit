#!/usr/bin/env bash
# End-to-end round-trip smoke test for the tablit CLI: init, add, commit twice,
# check log order/content, then checkout backward and forward and verify the
# working directory matches exactly at each point. Exits non-zero on any
# mismatch so it can gate CI.
set -euo pipefail

if [ $# -ne 1 ]; then
    echo "usage: $0 <path-to-tablit-binary>" >&2
    exit 2
fi

BIN="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
[ -x "$BIN" ] || { echo "not an executable: $BIN" >&2; exit 2; }

WORKDIR="$(mktemp -d)"
trap 'rm -rf "$WORKDIR"' EXIT
cd "$WORKDIR"

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

"$BIN" init

echo "hello" >a.txt
"$BIN" add a.txt
C1="$("$BIN" commit -m "first")"
[ -n "$C1" ] || fail "commit did not print a hash"

echo "world" >>a.txt
mkdir -p sub
echo "nested" >sub/b.txt
"$BIN" add a.txt sub/b.txt
C2="$("$BIN" commit -m "second")"
[ -n "$C2" ] || fail "second commit did not print a hash"
[ "$C2" != "$C1" ] || fail "second commit hash equals the first"

LOG_OUTPUT="$("$BIN" log)"
echo "$LOG_OUTPUT" | grep -q "commit $C2" || fail "log missing second commit hash"
echo "$LOG_OUTPUT" | grep -q "commit $C1" || fail "log missing first commit hash"
echo "$LOG_OUTPUT" | grep -q "second" || fail "log missing second commit message"
echo "$LOG_OUTPUT" | grep -q "first" || fail "log missing first commit message"

NEWEST_HASH="$(echo "$LOG_OUTPUT" | grep '^commit ' | head -n1 | awk '{print $2}')"
[ "$NEWEST_HASH" = "$C2" ] || fail "log did not list the newest commit first"

"$BIN" checkout "$C1"
[ "$(cat a.txt)" = "hello" ] || fail "checkout \$C1 did not restore a.txt to its original content"
[ ! -e sub/b.txt ] || fail "checkout \$C1 should have removed sub/b.txt"
[ ! -d sub ] || fail "checkout \$C1 should have pruned the now-empty sub directory"

"$BIN" checkout main
[ "$(cat a.txt)" = "$(printf 'hello\nworld')" ] || fail "checkout main did not restore a.txt"
[ "$(cat sub/b.txt)" = "nested" ] || fail "checkout main did not restore sub/b.txt"

echo "Round-trip check passed: init/add/commit/log/checkout all behaved as expected."
