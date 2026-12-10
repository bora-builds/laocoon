#!/usr/bin/env bash
# Tests the whole thing for real: right password, wrong password, no answer.
# It changes system files, so only run it on a throwaway machine or VM.
set -euo pipefail

BIN="$PWD/target/release/laocoon"
BAIT="$HOME/passwords.txt"
WORK="$(mktemp -d)"
JAIL=/sys/fs/cgroup/laocoon/cgroup.procs

cleanup() {
    sudo "$BIN" release || true
    sudo pkill -f "laocoon watch" || true
    echo "----- what laocoon printed -----"
    cat "$WORK/watch.log" || true
}
trap cleanup EXIT

fail() { echo "FAIL: $1"; exit 1; }

# password, again, 3 seconds, keep frozen, no Discord
printf 'hunter22\nhunter22\n3\n1\n\n' | sudo "$BIN" setup

mkfifo "$WORK/keyboard"
sudo "$BIN" watch <"$WORK/keyboard" >"$WORK/watch.log" 2>&1 &
exec 3>"$WORK/keyboard"
sleep 2

echo "== right password lets the program read the file"
timeout 20 cat "$BAIT" >"$WORK/right" &
reader=$!
sleep 1
echo hunter22 >&3
wait "$reader" || fail "the reader was not let through"
grep -q example.com "$WORK/right" || fail "the file came out empty"

echo "== wrong password freezes it and sounds the alarm"
timeout 60 cat "$BAIT" >"$WORK/wrong" 2>/dev/null &
reader=$!
sleep 1
echo nope >&3
sleep 2
[ "$(grep -c ALARM "$WORK/watch.log")" = 1 ] || fail "no alarm"
[ -n "$(cat $JAIL)" ] || fail "nothing is frozen"
[ ! -s "$WORK/wrong" ] || fail "it read the file"
sudo "$BIN" release
if wait "$reader"; then fail "it was allowed to read after release"; fi

echo "== no answer sounds the alarm too"
timeout 60 cat "$BAIT" >"$WORK/silent" 2>/dev/null &
reader=$!
sleep 6
[ "$(grep -c ALARM "$WORK/watch.log")" = 2 ] || fail "no alarm after the countdown"
[ ! -s "$WORK/silent" ] || fail "it read the file"
sudo "$BIN" release
if wait "$reader"; then fail "it was allowed to read after release"; fi

echo "ALL TESTS PASSED"
