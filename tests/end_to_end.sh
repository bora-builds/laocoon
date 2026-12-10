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

# password, again, 3 seconds, keep frozen, no Discord, 5 random baits
printf 'hunter22\nhunter22\n3\n1\n\n1\n5\n' | sudo "$BIN" setup

list() { sudo "$BIN" list | sort; }
all_exist() { list | while IFS= read -r f; do sudo test -f "$f" || exit 1; done; }

echo "== 5 baits, then 4: one is removed and the other 4 stay"
list >"$WORK/five"
[ "$(wc -l <"$WORK/five")" = 5 ] || fail "expected 5 baits"
all_exist || fail "a bait is missing"
printf '1\n4\n' | sudo "$BIN" baits
list >"$WORK/four"
[ "$(wc -l <"$WORK/four")" = 4 ] || fail "expected 4 baits"
[ -z "$(comm -13 "$WORK/five" "$WORK/four")" ] || fail "a different bait appeared"
removed="$(comm -23 "$WORK/five" "$WORK/four")"
[ ! -e "$removed" ] || fail "the dropped bait is still there"

echo "== hidden mode"
printf '2\n10\n' | sudo "$BIN" baits
[ "$(list | wc -l)" = 10 ] || fail "expected 10 hidden baits"
all_exist || fail "a hidden bait is missing"

echo "== advanced mode: just the password list, where we say"
printf '3\n1\n~/passwords.txt\n' | sudo "$BIN" baits
[ "$(list)" = "$BAIT" ] || fail "advanced mode put it somewhere else"
all_exist || fail "the chosen bait is missing"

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
