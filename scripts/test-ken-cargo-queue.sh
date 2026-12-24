#!/usr/bin/env bash
# test-ken-cargo-queue: waiting builds start in the order they arrived.
#
# Usage: scripts/test-ken-cargo-queue.sh [ken-cargo to test]
#
# `cargo` is a stand-in, and both the lock directory and the semaphore directory
# are this test's own, so it never touches the machine's build queue. Each job
# below is one `ken-cargo test`, which builds the support archive and then runs.
set -euo pipefail

subject=${1:-$(cd "$(dirname "$0")" && pwd)/ken-cargo}
command -v sem >/dev/null || { echo 'test-ken-cargo-queue: needs GNU sem' >&2; exit 1; }
scratch=$(mktemp -d)
log="$scratch/log"
export PARALLEL_HOME="$scratch/parallel" KEN_LOCK_DIR="$scratch/locks"
export KEN_TMPDIR="$scratch/tmp" KEN_BUILD_SLOTS=2 SCRATCH="$scratch"
export PATH="$scratch/bin:$PATH"
unset KEN_CARGO_LOCK_HELD KEN_CARGO_PLACE KEN_RUNTIME_SUPPORT_STATICLIB
mkdir -p "$scratch"/{bin,locks,parallel,go}
: > "$log"
# Every process this test started, orphans too: each has the test's own scratch
# directory in its environment. `grep` also fails on processes it may not read.
ours() { { grep -lzxF "SCRATCH=$scratch" /proc/[0-9]*/environ 2>/dev/null || true; } | cut -d/ -f3; }
cleanup() {
  local status=$? left end=$((SECONDS + 10))
  trap - EXIT
  [[ "$status" = 0 ]] || { echo '--- log' >&2; cat "$log" >&2; }
  # After a failure some of them would wait forever, so end them all.
  while left=$(ours); [[ -n "$left" ]]; do
    if ((SECONDS >= end)); then
      echo "test-ken-cargo-queue: still running:" $left >&2
      [[ "$status" != 0 ]] || status=1
      break
    fi
    kill -9 $left 2>/dev/null || true
    sleep 0.05
  done
  rm -rf -- "$scratch"
  exit "$status"
}
trap cleanup EXIT

# The stand-in logs `start JOB`, waits until the test releases JOB, and logs
# `end JOB`. A build of the support archive logs `archive JOB` and reports a path;
# with HOLD_ARCHIVE set, it waits in between until the test releases archive-JOB.
cat > "$scratch/bin/cargo" <<'SH'
#!/usr/bin/env bash
if [[ "$*" == *ken-runtime-support* ]]; then
  echo "archive $JOB" >> "$SCRATCH/log"
  until [[ -z "${HOLD_ARCHIVE:-}" || -e "$SCRATCH/go/archive-$JOB" || -e "$SCRATCH/go/all" || ! -d "$SCRATCH" ]]; do sleep 0.05; done
  echo '{"reason":"compiler-artifact","target":{"name":"ken_runtime_support"},"filenames":["/x.a"]}'
  exit
fi
[[ "$1" != nested ]] || { echo "nested $JOB" >> "$SCRATCH/log"; exit; }
[[ -z "${NEST:-}" ]] || "$NEST" nested
echo "start $JOB ${KEN_RUNTIME_SUPPORT_STATICLIB:-no-archive}$(printf ' [%s]' "${@:2}")" >> "$SCRATCH/log"
until [[ -e "$SCRATCH/go/$JOB" || -e "$SCRATCH/go/all" || ! -d "$SCRATCH" ]]; do sleep 0.05; done
echo "end $JOB" >> "$SCRATCH/log"
SH
chmod +x "$scratch/bin/cargo"

fail() { echo "FAIL: $*" >&2; exit 1; }
# until_true MESSAGE COMMAND...: a generous bound; a passing run never meets it.
until_true() {
  local message=$1 end=$((SECONDS + ${KEN_TEST_PATIENCE:-60}))
  shift
  until "$@"; do
    ((SECONDS < end)) || fail "$message"
    sleep 0.05
  done
}
logged() { grep -q "^$1\( \|$\)" "$log"; }
# places N: N places are held. A killed job's place is a file nobody locks.
places() {
  local place held=0
  for place in "$scratch"/locks/queue/*; do
    [[ ! -e "$place" ]] || flock -n "$place" true || held=$((held + 1))
  done
  [[ $held -eq "$1" ]]
}
running() { echo $(($(grep -c '^start ' "$log") - $(grep -c '^end ' "$log"))); }
release() { : > "$scratch/go/$1"; }
# A job needs its slot from the start of its archive build to the end of its cargo
# command. Read from the log's order, so a fast archive build cannot be missed.
slots_kept() {
  local most
  most=$(awk '$1 == "archive" && ++n > most { most = n } $1 == "end" { n-- } END { print most + 0 }' "$log")
  [[ $most = 2 ]] || fail "$most jobs were building an archive or running at once, not 2"
}

declare -A pid
start() { JOB=$1 "$subject" test "${@:2}" & pid[$1]=$!; }
# Start a job that must wait, and return once it has its place behind $2 others.
line_up() { start "$1"; until_true "$1 never joined the queue" places "$(($2 + 1))"; }
fill_slots() {
  local job
  for job in "$@"; do start "$job"; until_true "$job never started" logged "start $job"; done
}
idle() { [[ -z $(jobs -pr) ]]; }
finish() { release all; until_true "a job never ended" idle; rm "$scratch"/go/*; : > "$log"; places 0 || fail "the queue kept a place"; }

# AC-1: five waiting jobs start in order, never more than two at once.
fill_slots a b
for i in 1 2 3 4 5; do line_up "w$i" $((i - 1)); done
[[ $(running) = 2 ]] || fail "a waiting job started while both slots were full"
release a
order() { grep -o '^start w.' "$log" | tr -dc '0-9'; }
started() { [[ $(order | wc -c) -ge "$1" ]]; }
for i in 1 2 3 4 5; do
  until_true "only '$(order)' of 12345 started" started "$i"
  [[ $(running) -le 2 ]] || fail "more than two jobs ran at once"
  [[ 12345 = "$(order)"* ]] || fail "arrived 12345, started $(order)"
  release "w$i"
done
[[ $(grep -c '^start w. /x.a' "$log") = 5 ]] || fail "a job started without its archive"
slots_kept
# The order costs no slot: two free slots take the next two jobs together.
fill_slots c
line_up x1 0
line_up x2 1
release b
release c
until_true "x1 never started" logged "start x1"
until_true "x2 waited for x1 to end, with a slot free" logged "start x2"
finish

# AC-1: the one place and the one slot cover the archive too. While h builds its
# archive it has a slot, so w1 waits, and w1 builds no archive before its turn.
fill_slots a
HOLD_ARCHIVE=1 start h
until_true "h never built its archive" logged "archive h"
line_up w1 0
release archive-h
until_true "h never started" logged "start h"
! logged "archive w1" || fail "w1 built its archive while both slots were full"
release a
until_true "w1 never started" logged "start w1"
slots_kept
finish

# AC-2: killing waiters, the first in line and one behind it, does not block the
# next; killing a running job frees its slot.
fill_slots a b
for i in 1 2 3; do line_up "w$i" $((i - 1)); done
for job in w1 w2 a; do
  kill -9 "${pid[$job]}"
  wait "${pid[$job]}" 2>/dev/null || true
done
until_true "w3 never started after the jobs before it were killed" logged "start w3"
! logged 'start w[12]' || fail "a killed waiter started"
! logged "end b" || fail "w3 did not get the killed job's slot"
release a # Its stand-in outlives the killed `sem`, as cargo would.
until_true "a's stand-in never ended" logged "end a"
finish

# The same when the first in line dies while `sem` starts up: `sem` forks helpers
# then, and they outlive it. This stand-in for it does nothing else.
mkdir -p "$scratch/starting"
cat > "$scratch/starting/sem" <<'SH'
#!/usr/bin/env bash
sleep 300 &
echo $! > "$SCRATCH/helper"
wait
SH
chmod +x "$scratch/starting/sem"
fill_slots a
(PATH="$scratch/starting:$PATH" JOB=w1 exec "$subject" test) &
pid[w1]=$!
until_true "the stand-in for sem never ran" test -s "$scratch/helper"
line_up w2 1
kill -9 "${pid[w1]}"
wait "${pid[w1]}" 2>/dev/null || true
until_true "a dead job's helper kept its place" logged "start w2"
kill "$(cat "$scratch/helper")"
finish

# AC-3: a nested call inside a held slot runs at once, though both slots are full
# and another job waits. An older copy of the script asks `sem` itself: it shares
# the slots, so the two kinds together never run a third build.
fill_slots a
JOB=old sem --id ken-build --fg -j 2 -- cargo test &
until_true "old never started" logged "start old"
line_up w1 0
JOB=old2 sem --id ken-build --fg -j 2 -- cargo test &
sleep 3 # Longer than sem's polling interval at the start of a wait.
[[ $(running) = 2 ]] || fail "old and new copies ran $(running) jobs in two slots"
release a
release old
until_true "w1 never started" logged "start w1"
until_true "old2 never started" logged "start old2"
finish
fill_slots a
NEST=$subject start n; until_true "the nested call waited" logged "nested n"
until_true "n never started" logged "start n"
line_up w1 0
[[ $(running) = 2 ]] || fail "a job started beside a nested call"
finish

# Arguments reach cargo as they were written.
start q -- 'two words' '$HOME' "it's"
until_true "q never started" logged "start q"
grep -qF "[--] [two words] [\$HOME] [it's]" "$log" || fail "arguments changed on the way to cargo"
finish

echo 'ken-cargo queue: passed'
