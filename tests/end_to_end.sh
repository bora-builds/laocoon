#!/usr/bin/env bash
# Tests the whole thing for real: right password, wrong password, no answer.
# It changes system files, so only run it on a throwaway machine or VM.
set -euo pipefail

BIN="$PWD/target/release/laocoon"
BAIT="$HOME/passwords.txt"
WORK="$(mktemp -d)"
JAIL=/sys/fs/cgroup/laocoon/cgroup.procs

cleanup() {
    sudo "$BIN" autostart off || true
    sudo journalctl -u laocoon --no-pager | tail -30 || true
    sudo "$BIN" release || true
    sudo pkill -f "laocoon watch" || true
    echo "----- what laocoon printed -----"
    cat "$WORK"/watch*.log || true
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

echo "== level 3 kills the script that ran the program too"
sudo pkill -f "laocoon watch"
exec 3>&-
sleep 1
printf '3\n' | sudo "$BIN" severity
sudo "$BIN" watch </dev/null >"$WORK/watch2.log" 2>&1 &
sleep 2
# If the script survives its stolen file being refused, it leaves a note.
printf 'cat "%s"\necho survived >"%s"\n' "$BAIT" "$WORK/survived" >"$WORK/stealer.sh"
timeout 60 bash "$WORK/stealer.sh" >/dev/null 2>&1 || true
sleep 1
grep -q "so has the script behind it" "$WORK/watch2.log" || fail "the script was not killed"
[ ! -e "$WORK/survived" ] || fail "the script carried on"

echo "== level 4 cuts off someone who came in over SSH"
sudo pkill -f "laocoon watch"
sleep 1
printf '4\n' | sudo "$BIN" severity
sudo systemctl start ssh
chmod go-w "$HOME"
mkdir -p "$HOME/.ssh"
chmod 700 "$HOME/.ssh"
ssh-keygen -q -t ed25519 -N '' -f "$WORK/key"
cat "$WORK/key.pub" >>"$HOME/.ssh/authorized_keys"
chmod 600 "$HOME/.ssh/authorized_keys"
sudo "$BIN" watch </dev/null >"$WORK/watch3.log" 2>&1 &
sleep 2
# The intruder leaves something running, then goes for the passwords.
intrusion="sleep 300 </dev/null >/dev/null 2>&1 & echo \$! >$WORK/left-behind; cat $BAIT; echo stayed >$WORK/stayed"
timeout 40 ssh -i "$WORK/key" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null \
    "$(id -un)@127.0.0.1" "$intrusion" || true
sleep 2
grep -q "Their connection has been cut" "$WORK/watch3.log" || fail "the connection was not cut"
[ ! -e "$WORK/stayed" ] || fail "the intruder carried on"
if kill -0 "$(cat "$WORK/left-behind")" 2>/dev/null; then fail "what they left behind is still running"; fi

echo "== in the background, the pop-up window takes the password"
sudo pkill -f "laocoon watch"
sleep 1
printf '1\n' | sudo "$BIN" severity
sudo install -m 755 "$BIN" /usr/local/bin/laocoon
sudo laocoon autostart on
sleep 2
systemctl is-active --quiet laocoon || fail "the service is not running"
systemctl is-enabled --quiet laocoon || fail "it will not start at boot"
timeout 20 cat "$BAIT" >"$WORK/popup" &
reader=$!
sleep 1
[ -f /run/laocoon/alert ] || fail "no pop-up was asked for"
echo hunter22 | laocoon answer
wait "$reader" || fail "the pop-up password did not let it through"
grep -q example.com "$WORK/popup" || fail "the file came out empty"

echo "== in the background, no answer still stops it"
timeout 60 cat "$BAIT" >"$WORK/ignored" 2>/dev/null &
reader=$!
sleep 6
# (-a: the log hides lines with colour codes in them without it.)
sudo journalctl -u laocoon -a --no-pager | grep ALARM >/dev/null || fail "no alarm"
[ ! -s "$WORK/ignored" ] || fail "it read the file"
sudo laocoon release
if wait "$reader"; then fail "it was allowed to read after release"; fi
sudo laocoon autostart off
if systemctl is-active --quiet laocoon; then fail "it is still running"; fi

echo "ALL TESTS PASSED"
