#!/usr/bin/env bash
# Publisher merge-gate probes -- SRC-ATTEST Part 2, acceptance rows 9, 10, 11.
#
# WHY THIS FILE EXISTS
#
# Rows 9-11 are the probes nobody writes, for the same reason the frame's row 5
# is: each requires MANUFACTURING a condition orthogonal to the change. A base
# that advances mid-evaluation, a landed tree that is not the checked tree, and
# a checker that is green during the gate and red afterwards do not occur on any
# happy path, so a happy-path suite reports green while proving none of them.
#
# ⛔ THIS HARNESS SOURCES THE REAL FUNCTION DEFINITIONS out of
#    scripts/scripted-pr-automerge.sh. It does not carry a copy. A copied gate
#    drifts from the shipped gate silently, and then the suite proves a fiction
#    -- which is exactly how scripts/pane-busy.sh came to have an arm-check
#    suite that asserted its own defect as the specification.
#
# The synthetic repository stands in for origin, and a stand-in currency checker
# stands in for gen-doc-status.sh. That substitution is deliberate and bounded:
# rows 9-11 are about the GATE'S CONTROL FLOW under adverse base/tree movement.
# Whether the real checker computes currency correctly is rows 1-7, which run
# against the real checker in crates/ken-cli/tests/library_documentation_gates.rs.
#
# Usage: scripts/publisher-gate-probes.sh [path/to/scripted-pr-automerge.sh]

set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PUBLISHER="${1:-$REPO_ROOT/scripts/scripted-pr-automerge.sh}"
[ -r "$PUBLISHER" ] || { echo "cannot read publisher script: $PUBLISHER" >&2; exit 2; }

# The sandbox clones carry no per-repo identity, and a container without a
# global one cannot commit the gate's merge-result probe: every row that runs
# build_and_check_merge_result then fails for that reason alone (measured
# 2026-12-08: 39 rows). Give the sandbox its own identity.
export GIT_AUTHOR_NAME=probe GIT_AUTHOR_EMAIL=probe@example.invalid
export GIT_COMMITTER_NAME=probe GIT_COMMITTER_EMAIL=probe@example.invalid

pass=0; fail=0
ok()   { pass=$((pass+1)); printf '  ✅ %s\n' "$1"; }
bad()  { fail=$((fail+1)); printf '  ❌ %s\n' "$1"; }
head_() { printf '\n=== %s\n' "$1"; }

# ---------------------------------------------------------------------------
# Extract the gate's function definitions from the real script.
#
# The slice runs from the first gate function to the line where the script's
# top-level flow begins. If either anchor ever moves, extraction yields the
# wrong slice -- so the extraction is itself asserted below before anything
# uses it. A harness that silently sources nothing passes every negative check.
# ---------------------------------------------------------------------------
GATE_LIB="$(mktemp -t ken-gatelib-XXXXXX.sh)"
sed -n '/^publisher_state_dir() {/,/^refuse_if_frozen$/p' "$PUBLISHER" \
  | sed '$d' > "$GATE_LIB"

head_ "Extraction integrity (the harness's own plumbing)"

# ⛔ FIRST: is the slice WELL-FORMED? An earlier version asked only "are the
#    nine functions I know about present?", which asserts each function's
#    OPENING LINE and never its body. Truncation removes TAILS, so that check
#    was structurally blind to the one drift it existed to catch: a slice cut
#    mid-function passed all nine name assertions, failed `bash -n`, and -- the
#    runner having no `set -e` and no guard on `source` -- still exited 0 with
#    every negative assertion passing vacuously.
#
#    That is the exact failure this file's own header warns about. It was
#    written down at the top and implemented forty lines below it.
#
#    `bash -n` subsumes the whole class: it catches ANY truncation regardless of
#    where it lands, and it needs no one to maintain a list.
if bash -n "$GATE_LIB" 2>/dev/null; then
  ok "the extracted slice PARSES (bash -n) -- not truncated mid-function"
else
  bad "the extracted slice does NOT parse -- truncated or malformed; every probe below would be vacuous"
fi

# ⛔ SECOND: assert SET EQUALITY against the set DERIVED from the publisher's
#    gate region -- not containment against a hand-kept list. Containment proves
#    "my names are present"; it cannot notice a TENTH function, so anything
#    added to the gate is invisible to it forever. Measured: `cleanup_gate` was
#    in the slice and unasserted, green, live on the branch.
#    Adding it to a list is the enumeration move. Deriving the list is the fix.
expected_fns="$(sed -n 's/^\([a-z_][a-z_0-9]*\)() {$/\1/p' "$GATE_LIB" | sort -u)"
declared_fns="$( ( set +u; unset -f $(compgen -A function) 2>/dev/null
                   cleanup() { :; }; die() { :; }   # the slice installs an EXIT trap calling these
                   # shellcheck disable=SC1090
                   source "$GATE_LIB" >/dev/null 2>&1
                   compgen -A function ) | sort -u )"
if [ -z "$expected_fns" ]; then
  bad "derived ZERO function names from the slice -- extraction anchors have drifted entirely"
else
  ok "derived $(printf '%s\n' "$expected_fns" | wc -l | tr -d ' ') gate function names from the publisher"
fi
missing="$(comm -23 <(printf '%s\n' "$expected_fns") <(printf '%s\n' "$declared_fns"))"
if [ -z "$missing" ]; then
  ok "every function in the gate region actually DEFINES on source (set equality, not containment)"
else
  bad "in the slice but not defined after sourcing: $(printf '%s' "$missing" | tr '\n' ' ')"
fi

# ⛔ THIRD: every gate function must be ACCOUNTED FOR -- driven by a named probe,
#    or excluded with a stated reason. Asserted as SET EQUALITY against the
#    derived set, so a function added to the gate cannot slip in silently.
#
#    ⚠ This is a DECLARED map, not a measurement. An earlier version grepped the
#    probe file for each function name, which is a PROXY: `freeze_publication`
#    is genuinely exercised (probe 11 asserts the marker it writes) but is never
#    named, so the proxy called it uncovered -- while a mere mention in a comment
#    would have satisfied it. A name-grep measures neither direction correctly.
#    A declared map at least states a claim someone can check.
COVERAGE="
acquire_merge_lock|probe 8 (cross-worktree mutual exclusion; a contended lock waits, then refuses)
build_and_check_merge_result|probes 9a/9b/10/11 (every probe runs it)
fresh_result_gate|probes 9a (reconstruct) and 9b (abort)
verify_landed_tree|probes 10, 11a, 11b
refuse_if_frozen|probe 11a (the freeze must BITE the next publish)
freeze_publication|probes 11a/11b + probe 12c (persistence failure is reported)
freeze_and_alarm|probe 12c (terminal text conditional on persistence) + 11a/11b
publisher_state_dir|EXCLUDED: pure accessor, driven by the containment guard
freeze_marker_path|EXCLUDED: pure accessor, driven by every freeze assertion
release_gate_worktree|EXCLUDED: cleanup helper, no observable of its own
cleanup_gate|EXCLUDED: EXIT trap, not reachable as a unit under test
release_merge_lock|probe 8b (a released lock is acquirable from another worktree)
list_ci_runs_for_head|probe 13 (run selection, through a stubbed gh)
classify_tested_run|probe 13 (current, stale, pending, and each fail-closed refusal)
git_fetch_retry|probe 20 (a fetch that fails then succeeds is retried; five failures give up)
stale_base_disjoint|probes 19/19b (path-disjoint merge, path/build guards, inventory selection coverage, non-ancestor base, wrong tested tree and off switch)
selector_groups_for_tree|probe 19b (runs a selector-contract fixture on both merge trees)
selector_groups_cover|probe 19b (requires tested CI groups to cover merged-tree groups)
retrigger_ci_by_reopen|probe 13 (returns on a newer run; dies if reopen fails)
retrigger_if_latest_run_red|probe 14 (fresh run on a red or cancelled latest run only)
drop_superseded_run_checks|probe 17 (an older CI run's checks are dropped; the latest run's and other workflows' are kept)
pending_check_runs_state|probe 15 (running, finished and failed runs behind a pending check)
wait_for_green_checks|probes 15 and 21 (stuck checks are bounded; PR merge-ref freshness precedes the CI wait)
wait_for_current_pr_merge_ref|probe 21 (freshly fetched main matches the PR merge ref's first parent, or the bounded poll refuses)
wait_for_pr_ci|probes 21 and 22 (a stale ref is reopened before any CI wait; a current ref proceeds; a running run dispatched on a stale ref is replaced)
latest_run_tests_fresh_ref|probe 22 (the latest run's record names the fresh first parent, or it is replaced; completed and record-less runs are waited on)
sync_primary_checkout|EXCLUDED: writes to the real primary checkout at /workspaces/ken, unsafe to drive here
"
declared_cov="$(printf '%s' "$COVERAGE" | sed '/^$/d' | cut -d'|' -f1 | sort -u)"
if [ "$declared_cov" = "$expected_fns" ]; then
  ok "coverage map accounts for ALL $(printf '%s\n' "$expected_fns" | wc -l | tr -d ' ') gate functions (set equality)"
else
  bad "coverage map does not match the gate's function set"
  printf '     | in gate, unaccounted: %s\n' "$(comm -23 <(printf '%s\n' "$expected_fns") <(printf '%s\n' "$declared_cov") | tr '\n' ' ')"
  printf '     | in map, not in gate:  %s\n' "$(comm -13 <(printf '%s\n' "$expected_fns") <(printf '%s\n' "$declared_cov") | tr '\n' ' ')"
fi
printf '%s' "$COVERAGE" | sed '/^$/d' | grep 'EXCLUDED' | while IFS='|' read -r f r; do
  printf '  ▪ %s -- %s\n' "$f" "$r"
done

[ "$fail" -eq 0 ] || { echo; echo "Extraction failed; refusing to report on probes that would be vacuous."; exit 1; }

# ---------------------------------------------------------------------------
# Sandbox
# ---------------------------------------------------------------------------
SANDBOX="$(mktemp -d -t ken-gateprobe-XXXXXX)"
cleanup_all() {
  # Remove any worktrees the gate registered before dropping the tree.
  if [ -d "$SANDBOX/clone" ]; then
    git -C "$SANDBOX/clone" worktree prune >/dev/null 2>&1 || true
  fi
  rm -rf "$SANDBOX" "$GATE_LIB" >/dev/null 2>&1 || true
}
trap cleanup_all EXIT

# The stand-in currency checker. Green unless a control file says otherwise, and
# it can advance origin/main from inside the evaluation window -- which is how
# probe 9 manufactures the race without stubbing the gate itself.
write_checker() {
  local dest="$1"
  mkdir -p "$(dirname "$dest")"
  cat >"$dest" <<'CHK'
#!/usr/bin/env bash
# stand-in for gen-doc-status.sh --check
CTL="${KEN_PROBE_CTL:?probe control dir not set}"
if [ -f "$CTL/advance_every" ] || { [ -f "$CTL/advance_once" ] && [ ! -f "$CTL/advanced" ]; }; then
  touch "$CTL/advanced"
  n=$(cat "$CTL/advance_n" 2>/dev/null || echo 0); n=$((n+1)); echo "$n" >"$CTL/advance_n"
  ( cd "$CTL/advancer" \
    && date +%s%N >> drift.txt \
    && git add -A >/dev/null 2>&1 \
    && git -c user.email=p@x -c user.name=p commit -q -m "out-of-band advance $n" >/dev/null 2>&1 \
    && git push -q origin HEAD:main >/dev/null 2>&1 )
fi
[ -f "$CTL/red" ] && { echo "stand-in checker: RED"; exit 1; }
exit 0
CHK
  chmod +x "$dest"
}

write_changed_paths_fixture() {
  local dest="$1"
  mkdir -p "$(dirname "$dest")"
  cat >"$dest" <<'CHANGED'
#!/usr/bin/env python3
import json
import sys
json.dump([line[:-1] for line in sys.stdin if line.endswith("\n")], sys.stdout)
print()
CHANGED
  chmod +x "$dest"
}

write_selector_fixture() {
  local dest="$1"
  mkdir -p "$(dirname "$dest")"
  cat >"$dest" <<'SELECTOR'
#!/usr/bin/env python3
import json
import sys
from pathlib import Path

paths = json.loads(Path(sys.argv[1]).read_text())
if any(path.startswith("scripts/") for path in paths):
    targets = None
    pools = ["core", "cli", "catalog"]
    parity, write, z3 = True, ["write"], True
    seats = [{"lane": "language", "pool": "mixed", "catalog_part": 0},
             {"lane": "catalog", "pool": "mixed", "catalog_part": 1,
             "catalog_parts": 3}]
else:
    inventory = Path("scripts/ci-read-sets.tsv")
    fragment_dir = Path("scripts/ci-read-sets.d")
    # Mirror ci_read_sets.inventory_files: a non-.tsv entry is refused.
    if fragment_dir.is_dir() and any(e.suffix != ".tsv" for e in fragment_dir.iterdir()):
        sys.exit("read-set fragment is not a regular .tsv file")
    fragments = sorted(fragment_dir.glob("*.tsv"))
    try:
        text = inventory.read_text() + "".join(f.read_text() for f in fragments)
        rows = [line.split("\t") for line in text.splitlines() if line]
    except FileNotFoundError:
        rows = []
        targets = None
    else:
        targets = {row[1]: "all" for row in rows if len(row) == 2 and row[0] in paths}
    pools = ["core", "cli", "catalog"] if targets is None else sorted(
        {"cli" if name == "group-b" else "core" for name in targets})
    parity, write, z3 = targets is None, ["write"] if targets is None else [], targets is None
    seats = ([{"lane": "language", "pool": "mixed", "catalog_part": 0},
              {"lane": "catalog", "pool": "mixed", "catalog_part": 1,
              "catalog_parts": 3}] if targets is None else
             ([{"lane": "language", "pool": "mixed", "catalog_part": 0}] if targets else []))
print(json.dumps({"targets": targets, "pools": pools, "parity": parity,
                  "write": write, "z3": z3, "matrix": {"include": seats}}))
SELECTOR
  chmod +x "$dest"
}

build_sandbox() {
  local candidate_path="${1:-content.txt}"
  rm -rf "$SANDBOX/origin.git" "$SANDBOX/clone" "$SANDBOX/ctl" "$SANDBOX/advancer"
  mkdir -p "$SANDBOX/ctl"
  git init -q --bare "$SANDBOX/origin.git"

  git init -q "$SANDBOX/seed"
  ( cd "$SANDBOX/seed"
    git symbolic-ref HEAD refs/heads/main
    echo base > content.txt
    mkdir -p scripts
    printf 'content.txt\tgroup-a\n' > scripts/ci-read-sets.tsv
    write_checker scripts/gen-doc-status.sh
    write_changed_paths_fixture scripts/ci-changed-paths.py
    write_selector_fixture scripts/ci_group_selection.py
    git add -A && git -c user.email=p@x -c user.name=p commit -q -m base
    git remote add origin "$SANDBOX/origin.git" && git push -q origin main ) >/dev/null 2>&1
  # Without this the bare repo's HEAD still names master, every clone comes up
  # on an unborn branch, and the "candidate" becomes an unrelated ROOT commit --
  # which the gate then correctly refuses as unmergeable, making every probe
  # below fail for a reason that has nothing to do with what it tests.
  git -C "$SANDBOX/origin.git" symbolic-ref HEAD refs/heads/main

  git clone -q "$SANDBOX/origin.git" "$SANDBOX/clone"
  git clone -q "$SANDBOX/origin.git" "$SANDBOX/advancer"
  ln -sfn "$SANDBOX/advancer" "$SANDBOX/ctl/advancer"

  # The candidate branch: one changed path, pushed to the sandbox origin.
  ( cd "$SANDBOX/clone" && git checkout -q -B candidate origin/main &&
    mkdir -p "$(dirname "$candidate_path")" && echo candidate > "$candidate_path" &&
    git add -A && git -c user.email=p@x -c user.name=p commit -q -m "candidate change" &&
    git push -q origin candidate && git checkout -q main ) >/dev/null 2>&1 || return
  rm -rf "$SANDBOX/seed"
}

# Simulate what GitHub's squash-merge lands: the merge result committed onto main.
land_squash() {
  ( cd "$SANDBOX/advancer"
    git fetch -q origin
    git checkout -q -B main origin/main
    git merge -q --squash origin/candidate >/dev/null 2>&1
    git -c user.email=p@x -c user.name=p commit -q --no-verify -m "squash: candidate (#$1)"
    git push -q origin main ) >/dev/null 2>&1
}

# Run a gate function inside the sandbox clone, with the real definitions sourced
# and only the script's ambient helpers stubbed.
run_gate() {
  local snippet="$1"
  ( cd "$SANDBOX/clone"
    export KEN_PROBE_CTL="$SANDBOX/ctl"
    # shellcheck disable=SC1090
    cat >"$SANDBOX/run.sh" <<RUNNER
set -uo pipefail
die() { printf '%s\n' "\$*" >&2; exit 1; }
need_cmd() { command -v "\$1" >/dev/null 2>&1 || die "missing \$1"; }
cleanup() { :; }
head_sha="\$(git rev-parse origin/candidate)"
pr_number=9001
# ⛔ GUARD THE SOURCE. Without this the runner has no 'set -e', so a slice that
#    fails to parse produces a syntax error, execution CONTINUES into the
#    snippet, and the run exits 0 with every negative assertion passing
#    vacuously -- the harness reporting green about a gate it never loaded.
source "$GATE_LIB" || { echo "HARNESS BROKEN: could not source the gate slice"; exit 3; }
$snippet
RUNNER
    bash "$SANDBOX/run.sh" 2>&1 )
}

state_dir() { git -C "$SANDBOX/clone" rev-parse --path-format=absolute --git-common-dir; }
marker() { printf '%s/ken-publisher-FROZEN\n' "$(state_dir)"; }

# ---------------------------------------------------------------------------
# ⛔ Containment guard. publisher_state_dir() resolves the git common dir of the
#    CWD. If a probe ever ran with the real repository as its cwd, probe 11
#    would write a freeze marker into the REAL publisher state and block the
#    fleet's merges. Assert containment before manufacturing any freeze.
# ---------------------------------------------------------------------------
build_sandbox
head_ "Containment guard"
sd="$(state_dir)"
case "$sd" in
  "$SANDBOX"/*) ok "publisher state dir resolves inside the sandbox ($sd)" ;;
  *) bad "STATE DIR ESCAPED THE SANDBOX: $sd -- refusing to run freeze probes"; echo; exit 1 ;;
esac
[ -f "$(marker)" ] && { bad "sandbox started already frozen"; exit 1; }
ok "no freeze marker present at start (negative control for probe 11)"

# ---------------------------------------------------------------------------
# PROBE 8 -- two publisher invocations cannot both hold the merge critical
# section. Proved ACROSS TWO WORKTREES sharing one object store, never two
# shells in one: the lock lives in the COMMON git dir, so a per-worktree lock
# path would pass a same-worktree test and then never contend in production --
# a lock that always succeeds, indistinguishable from no lock until it matters.
#
# This row was previously discharged by a hand-run transcript. A transcript is
# not re-runnable and does not fail when someone changes the lock path, which is
# exactly the change it exists to catch.
# ---------------------------------------------------------------------------
head_ "Probe 8 -- the merge lock excludes ACROSS WORKTREES"
build_sandbox
LOCK_WT="$SANDBOX/second-worktree"
git -C "$SANDBOX/clone" worktree add --detach "$LOCK_WT" HEAD >/dev/null 2>&1

lock_snippet='acquire_merge_lock && echo LOCK=ACQUIRED || echo LOCK=REFUSED'
mk_runner() {
  cat >"$1" <<RUNNER
set -uo pipefail
die() { printf '%s\n' "\$*" >&2; echo LOCK=REFUSED; exit 1; }
need_cmd() { command -v "\$1" >/dev/null 2>&1 || die "missing \$1"; }
cleanup() { :; }
head_sha=HEAD
pr_number=9001
source "$GATE_LIB" || { echo "HARNESS BROKEN"; exit 3; }
$lock_snippet
sleep "\${HOLD:-0}"
RUNNER
}
mk_runner "$SANDBOX/lock.sh"

# NEGATIVE CONTROL FIRST: with nobody holding it, the second worktree must
# ACQUIRE. Without this, "REFUSED" below could mean the lock is simply broken.
out="$( cd "$LOCK_WT" && bash "$SANDBOX/lock.sh" 2>&1 )"
if grep -q 'LOCK=ACQUIRED' <<<"$out"; then ok "control: uncontended, the second worktree ACQUIRES"; else bad "control FAILED: lock refused with nobody holding it"; fi

# Now hold it from worktree A and attempt from worktree B.
( cd "$SANDBOX/clone" && HOLD=6 bash "$SANDBOX/lock.sh" >"$SANDBOX/holder.out" 2>&1 ) &
holder_pid=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do grep -q 'LOCK=' "$SANDBOX/holder.out" 2>/dev/null && break; sleep 0.3; done
if grep -q 'LOCK=ACQUIRED' "$SANDBOX/holder.out" 2>/dev/null; then ok "worktree A ACQUIRED the lock"; else bad "worktree A failed to acquire"; fi
out="$( cd "$LOCK_WT" && PUBLISHER_LOCK_WAIT_S=1 bash "$SANDBOX/lock.sh" 2>&1 )"
if grep -q 'LOCK=REFUSED' <<<"$out"; then ok "worktree B REFUSED while A holds it past B's wait (cross-worktree exclusion)"; else bad "worktree B acquired a lock A was holding -- the lock does not contend"; fi
if grep -q 'another merge critical section is active' <<<"$out"; then ok "refusal carries the diagnosis, not a bare failure"; else bad "refusal has no diagnosis"; fi
wait "$holder_pid" 2>/dev/null
# And it must be RELEASED, not permanently stuck.
out="$( cd "$LOCK_WT" && bash "$SANDBOX/lock.sh" 2>&1 )"
if grep -q 'LOCK=ACQUIRED' <<<"$out"; then ok "lock RELEASED after the holder exits"; else bad "lock never released -- the gate would deadlock the fleet"; fi

head_ "Probe 8a -- a contended lock WAITS for the holder (two publishers)"
( cd "$SANDBOX/clone" && HOLD=3 bash "$SANDBOX/lock.sh" >"$SANDBOX/holder3.out" 2>&1 ) &
holder_pid=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do grep -q 'LOCK=' "$SANDBOX/holder3.out" 2>/dev/null && break; sleep 0.3; done
t0=$SECONDS
out="$( cd "$LOCK_WT" && PUBLISHER_LOCK_WAIT_S=30 bash "$SANDBOX/lock.sh" 2>&1 )"
waited=$((SECONDS - t0))
if grep -q 'LOCK=ACQUIRED' "$SANDBOX/holder3.out" && grep -q 'LOCK=ACQUIRED' <<<"$out" && [ "$waited" -ge 1 ]; then
  ok "worktree B waited ${waited}s and ACQUIRED once A finished"
else
  bad "worktree B did not wait for the holder (waited ${waited}s): $out"
fi
wait "$holder_pid" 2>/dev/null
out="$( cd "$LOCK_WT" && PUBLISHER_LOCK_WAIT_S=x bash "$SANDBOX/lock.sh" 2>&1 )"
if grep -q 'LOCK=REFUSED' <<<"$out" && grep -q 'whole number' <<<"$out"; then ok "a malformed PUBLISHER_LOCK_WAIT_S refuses"; else bad "malformed wait accepted: $out"; fi

head_ "Probe 8b -- release_merge_lock releases while the holder still runs"
# The tested-base gate leaves the critical section to wait for a re-triggered
# CI run. The holder process stays alive, so only an explicit release frees it.
lock_snippet='acquire_merge_lock && release_merge_lock && echo LOCK=RELEASED-EARLY'
mk_runner "$SANDBOX/lock-release.sh"
lock_snippet='acquire_merge_lock && echo LOCK=ACQUIRED || echo LOCK=REFUSED'
( cd "$SANDBOX/clone" && HOLD=6 bash "$SANDBOX/lock-release.sh" >"$SANDBOX/holder2.out" 2>&1 ) &
holder_pid=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do grep -q 'LOCK=' "$SANDBOX/holder2.out" 2>/dev/null && break; sleep 0.3; done
out="$( cd "$LOCK_WT" && bash "$SANDBOX/lock.sh" 2>&1 )"
if grep -q 'LOCK=RELEASED-EARLY' "$SANDBOX/holder2.out" 2>/dev/null && grep -q 'LOCK=ACQUIRED' <<<"$out"; then
  ok "worktree B ACQUIRES while A is alive but has released"
else
  bad "worktree B could not acquire after A released -- a re-trigger wait would block every other publish"
fi
wait "$holder_pid" 2>/dev/null
git -C "$SANDBOX/clone" worktree remove --force "$LOCK_WT" >/dev/null 2>&1 || true

# ---------------------------------------------------------------------------
# PROBE 9a -- a base advance during evaluation forces RECONSTRUCTION.
# The advance is manufactured from inside build_and_check_merge_result, by the
# checker it invokes, so the gate is not stubbed and the race is real.
# ---------------------------------------------------------------------------
head_ "Probe 9a -- base advance during evaluation forces reconstruction"
build_sandbox
touch "$SANDBOX/ctl/advance_once"
before_9a="$(git -C "$SANDBOX/clone" rev-parse origin/main)"
out="$(run_gate 'fresh_result_gate; echo "GATE_RC=$?"; echo "CHECKED_BASE=$checked_base"')"
rc9a=$?
if grep -q 'reconstructing (attempt 1)' <<<"$out"; then ok "gate reported reconstruction"; else bad "no reconstruction reported"; printf '%s\n' "$out" | sed 's/^/     | /'; fi
if grep -q 'GATE_RC=0' <<<"$out"; then ok "gate then passed on the NEW base"; else bad "gate did not recover after reconstruction"; fi
newbase="$(git -C "$SANDBOX/clone" rev-parse origin/main 2>/dev/null; git -C "$SANDBOX/advancer" rev-parse origin/main 2>/dev/null | head -1)"
if grep -q "CHECKED_BASE=$(git -C "$SANDBOX/advancer" ls-remote origin main | cut -f1)" <<<"$out"; then
  ok "the base it finally checked is the ADVANCED base, not the stale one"
else
  bad "final checked_base is not the advanced base -- the reconstruction did not re-anchor"
  printf '%s\n' "$out" | grep CHECKED_BASE | sed 's/^/     | /'
fi
[ "$before_9a" != "$(git -C "$SANDBOX/advancer" ls-remote origin main | cut -f1)" ] \
  && ok "positive control: origin/main genuinely moved during the window" \
  || bad "positive control FAILED: origin/main never moved, so 9a proved nothing"

# ---------------------------------------------------------------------------
# PROBE 9b -- a base that keeps advancing forces ABORT, not an endless loop.
# ---------------------------------------------------------------------------
head_ "Probe 9b -- a base advancing on every evaluation ABORTS after 3"
build_sandbox
touch "$SANDBOX/ctl/advance_every"
out="$(run_gate 'fresh_result_gate; echo "GATE_RC=$?"')"
if grep -q 'advanced during 3 consecutive evaluations' <<<"$out"; then ok "gate aborted with the bounded-retry diagnosis"; else bad "gate did not abort on a continuously advancing base"; printf '%s\n' "$out" | sed 's/^/     | /'; fi
if grep -q 'GATE_RC=0' <<<"$out"; then bad "gate reported SUCCESS on a base it never pinned"; else ok "gate did not report success"; fi
n="$(cat "$SANDBOX/ctl/advance_n" 2>/dev/null || echo 0)"
[ "$n" -ge 3 ] && ok "positive control: $n evaluations actually occurred (loop ran, not short-circuited)" \
               || bad "positive control FAILED: only $n evaluations -- the abort may be for another reason"

# ---------------------------------------------------------------------------
# PROBE 10 -- on the normal path the LANDED tree equals the CHECKED tree.
# ---------------------------------------------------------------------------
head_ "Probe 10 -- landed tree OID == checked tree OID on the normal path"
build_sandbox
out="$(run_gate '
  fresh_result_gate
  echo "CHECKED_TREE=$checked_tree_oid"
  ( cd '"$SANDBOX"'/advancer && git fetch -q origin && git checkout -q -B main origin/main \
      && git merge -q --squash origin/candidate >/dev/null 2>&1 \
      && git -c user.email=p@x -c user.name=p commit -q --no-verify -m "squash: candidate (#9001)" \
      && git push -q origin main ) >/dev/null 2>&1
  verify_landed_tree; echo "VERIFY_RC=$?"')"
if grep -q 'VERIFY_RC=0' <<<"$out"; then ok "post-merge verification PASSED on a faithful squash"; else bad "verification failed on the normal path"; printf '%s\n' "$out" | sed 's/^/     | /'; fi
if grep -q 'matches the checked tree' <<<"$out"; then ok "gate reported the tree match explicitly"; else bad "no match report"; fi
ct="$(grep -o 'CHECKED_TREE=[0-9a-f]*' <<<"$out" | cut -d= -f2)"
lt="$(git -C "$SANDBOX/advancer" rev-parse 'origin/main^{tree}' 2>/dev/null)"
if [ -n "$ct" ] && [ "$ct" = "$lt" ]; then ok "independently confirmed: checked $ct == landed $lt"; else bad "OIDs differ independently: checked=$ct landed=$lt"; fi
[ -f "$(marker)" ] && bad "NEGATIVE CONTROL FAILED: the happy path wrote a freeze marker" || ok "negative control: happy path left publication UNFROZEN"

# ---------------------------------------------------------------------------
# PROBE 11a -- a planted landed-tree MISMATCH alarms, freezes, does NOT revert.
# ---------------------------------------------------------------------------
head_ "Probe 11a -- planted landed-tree mismatch: alarm + freeze + NO revert"
build_sandbox
out="$(run_gate '
  fresh_result_gate
  echo "CHECKED_TREE=$checked_tree_oid"
  ( cd '"$SANDBOX"'/advancer && git fetch -q origin && git checkout -q -B main origin/main \
      && git merge -q --squash origin/candidate >/dev/null 2>&1 \
      && echo "out-of-band writer" > intruder.txt && git add -A \
      && git -c user.email=p@x -c user.name=p commit -q --no-verify -m "squash + intruder" \
      && git push -q origin main ) >/dev/null 2>&1
  echo "LANDED_BEFORE=$( (cd '"$SANDBOX"'/advancer && git ls-remote origin main | cut -f1) )"
  verify_landed_tree; echo "VERIFY_RC=$?"')"
if grep -q 'LANDED TREE IS NOT THE' <<<"$out"; then ok "alarmed on the mismatch"; else bad "no alarm on a planted mismatch"; printf '%s\n' "$out" | sed 's/^/     | /'; fi
if grep -q 'VERIFY_RC=0' <<<"$out"; then bad "reported success despite a mismatch"; else ok "did not report success"; fi
if [ -f "$(marker)" ]; then ok "publication FROZEN (marker written)"; else bad "no freeze marker written"; fi
lb="$(grep -o 'LANDED_BEFORE=[0-9a-f]*' <<<"$out" | cut -d= -f2)"
la="$(cd "$SANDBOX/advancer" && git ls-remote origin main | cut -f1)"
if [ -n "$lb" ] && [ "$lb" = "$la" ]; then ok "NO REVERT: origin/main unchanged at ${la:0:8} after the alarm"; else bad "origin/main MOVED after the alarm ($lb -> $la) -- something reverted"; fi
# The freeze must actually bite the next publish.
out2="$(run_gate 'refuse_if_frozen; echo "REFUSE_RC=$?"')"
if grep -q 'PUBLICATION IS FROZEN' <<<"$out2"; then ok "the freeze BITES: the next publish refuses to start"; else bad "freeze marker written but the next publish proceeded"; fi
rm -f "$(marker)"

# ---------------------------------------------------------------------------
# PROBE 11b -- a planted RED checker on the landed tree alarms, freezes, does
# NOT revert. The checker is green during the gate and red afterwards, which is
# the only way to exercise the second arm: with a matching tree OID that arm is
# redundant by construction, so it can only be reached if the OID comparison is
# itself wrong. This plants exactly that world.
# ---------------------------------------------------------------------------
head_ "Probe 11b -- planted red checker on the landed tree: alarm + freeze + NO revert"
build_sandbox
out="$(run_gate '
  fresh_result_gate
  ( cd '"$SANDBOX"'/advancer && git fetch -q origin && git checkout -q -B main origin/main \
      && git merge -q --squash origin/candidate >/dev/null 2>&1 \
      && git -c user.email=p@x -c user.name=p commit -q --no-verify -m "squash: candidate" \
      && git push -q origin main ) >/dev/null 2>&1
  touch "$KEN_PROBE_CTL/red"
  echo "LANDED_BEFORE=$( (cd '"$SANDBOX"'/advancer && git ls-remote origin main | cut -f1) )"
  verify_landed_tree; echo "VERIFY_RC=$?"')"
if grep -q 'currency checker is RED on origin/main' <<<"$out"; then ok "alarmed on the red landed tree"; else bad "no alarm on a planted red checker"; printf '%s\n' "$out" | sed 's/^/     | /'; fi
if grep -q 'VERIFY_RC=0' <<<"$out"; then bad "reported success despite a red landed tree"; else ok "did not report success"; fi
if [ -f "$(marker)" ]; then ok "publication FROZEN (marker written)"; else bad "no freeze marker written"; fi
lb="$(grep -o 'LANDED_BEFORE=[0-9a-f]*' <<<"$out" | cut -d= -f2)"
la="$(cd "$SANDBOX/advancer" && git ls-remote origin main | cut -f1)"
if [ -n "$lb" ] && [ "$lb" = "$la" ]; then ok "NO REVERT: origin/main unchanged at ${la:0:8} after the alarm"; else bad "origin/main MOVED after the alarm ($lb -> $la)"; fi
rm -f "$(marker)"


# ---------------------------------------------------------------------------
# PROBE 12 -- @librarian QA, three fail-closed defects in Part 2. Each is a
# state that had to be MANUFACTURED, and each previously produced a green,
# confident, wrong answer.
# ---------------------------------------------------------------------------
head_ "Probe 12a -- the freeze must be re-read INSIDE the lock, on BOTH paths"
# ⚠ STRUCTURAL, and labelled as such. The ordering under test lives in the
#   script's TOP-LEVEL flow, which is not in the sourced slice, so this asserts
#   the publisher's control flow as text rather than executing it.
#
#   ⛔ The first version of this probe drove `refuse_if_frozen` twice from its
#      OWN snippet and then asserted the merge boundary was not reached. It
#      PASSED against the unfixed publisher, because it was testing the sequence
#      the probe wrote, not the sequence the script runs. A probe that supplies
#      the behaviour it is checking for is vacuous no matter how green it is.
flow="$(sed -n '/^refuse_if_frozen$/,$p' "$PUBLISHER")"
# One record per publish path: from each `acquire_merge_lock` to the FIRST
# `merge_pr` after it, flattened to a single line so the reader below counts
# PATHS and not lines. (The first version read line-by-line and reported 8
# "paths" for 2 -- a wrong denominator makes the ratio meaningless even when
# the pass/fail verdict happens to land correctly.)
blocks="$(printf '%s\n' "$flow" | awk '
  /acquire_merge_lock/ { cap=1; buf=""; next }
  cap && /merge_pr/    { print buf; cap=0; next }
  cap                  { buf = buf " " $0 }')"
paths="$(printf '%s\n' "$blocks" | sed '/^[[:space:]]*$/d' | wc -l | tr -d ' ')"
guarded="$(printf '%s\n' "$blocks" | sed '/^[[:space:]]*$/d' | grep -c 'refuse_if_frozen' || true)"
if [ "$paths" -eq 2 ]; then ok "found exactly 2 publish paths (doc-only + normal) between the lock and the merge"; else bad "found $paths publish paths, expected 2 -- the scan is not seeing what it claims to"; fi
if [ "$paths" -gt 0 ] && [ "$guarded" -eq "$paths" ]; then
  ok "ALL $paths paths re-read the freeze inside the lock before merging"
else
  bad "only $guarded of $paths paths re-check the freeze inside the lock -- a freeze created during the CI wait would be ignored"
fi

head_ "Probe 12b -- an unbuildable verification worktree must NOT read as green"
build_sandbox
out="$(run_gate '
  fresh_result_gate
  ( cd '"$SANDBOX"'/advancer && git fetch -q origin && git checkout -q -B main origin/main \
      && git merge -q --squash origin/candidate >/dev/null 2>&1 \
      && git -c user.email=p@x -c user.name=p commit -q --no-verify -m squash \
      && git push -q origin main ) >/dev/null 2>&1
  # Break ONLY `git worktree add`; every other git operation stays real.
  git() { if [ "${1:-}" = "worktree" ] && [ "${2:-}" = "add" ]; then return 1; fi; command git "$@"; }
  verify_landed_tree; echo "VERIFY_RC=$?"')"
if grep -q 'VERIFY_RC=0' <<<"$out"; then bad "FAILS OPEN: reported success though the checker never ran"; else ok "did not report success when the checker could not run"; fi
if grep -q 'UNVERIFIED' <<<"$out"; then ok "alarmed as UNVERIFIED -- absence of evidence, not evidence of green"; else bad "no UNVERIFIED alarm"; fi
if grep -q 'currency checker is green' <<<"$out"; then bad "printed the GREEN sentence about a checker that never ran"; else ok "did not print the green sentence"; fi
if [ -f "$(marker)" ]; then ok "publication FROZEN"; else bad "no freeze marker"; fi
rm -f "$(marker)"

head_ "Probe 12c -- unpersistable freeze, driven through the REAL caller"
# ⛔ The previous 12c substituted `echo REACHED_DIE_POINT` for the caller's
#    terminal diagnosis, so it could not observe what the operator actually
#    reads. @architect ran the real `verify_landed_tree` mismatch branch with an
#    unwritable marker and got BOTH "Subsequent publishes will NOT be stopped"
#    and "Publication is now FROZEN ... clear the freeze by hand." The second is
#    false and it is the one an operator acts on.
#    ⇒ Drive the REAL branch and assert on the COMPLETE output. A probe that
#      replaces the thing under test cannot observe the thing under test.
build_sandbox
out="$(run_gate '
  set -e
  fresh_result_gate >/dev/null 2>&1
  ( cd '"$SANDBOX"'/advancer && git fetch -q origin && git checkout -q -B main origin/main \
      && git merge -q --squash origin/candidate >/dev/null 2>&1 \
      && echo intruder > intruder.txt && git add -A \
      && git -c user.email=p@x -c user.name=p commit -q --no-verify -m "squash + intruder" \
      && git push -q origin main ) >/dev/null 2>&1
  freeze_marker_path() { printf "%s\n" "/nonexistent-dir-$$/ken-publisher-FROZEN"; }
  verify_landed_tree || true
  echo PROBE_END=1')"

if grep -q 'LANDED TREE IS NOT THE' <<<"$out"; then ok "the real alarm fired and still reports the TRIGGER"; else bad "trigger not reported"; fi
if grep -q 'COULD NOT BE PERSISTED' <<<"$out"; then ok "the persistence failure is reported"; else bad "persistence failure not reported"; fi
# ★ The discriminator: the COMPLETE output must never claim protection exists.
if grep -qE 'Publication is now FROZEN|Publication is FROZEN|clear the freeze' <<<"$out"; then
  bad "output CLAIMS PUBLICATION IS FROZEN while no marker exists -- the operator acts on a protection that is not there"
else
  ok "output never claims FROZEN/protection after persistence failed"
fi
if grep -q 'NOT.*frozen\|will proceed unblocked' <<<"$out"; then ok "and it says plainly that the next publish is NOT blocked"; else bad "does not state that main is unprotected"; fi
# And prove it: the next publish really does proceed.
out2="$(run_gate 'refuse_if_frozen && echo NEXT_PUBLISH_PROCEEDED=1')"
if grep -q 'NEXT_PUBLISH_PROCEEDED=1' <<<"$out2"; then ok "proved: the next publish proceeds (so the FROZEN claim would have been false)"; else bad "next publish blocked -- then a marker exists and this probe is not testing what it claims"; fi

# ---------------------------------------------------------------------------
# PROBE 13 -- the tested-base gate (operator, 2026-10-26: no post-merge run on
# main). The real classify_tested_run runs against a real fresh_result_gate in
# the sandbox; only `gh` is stubbed, and each knob below manufactures one
# state. The record is built from the sandbox's real merge base and tree, so
# the accepting case is not supplied by the stub.
# ---------------------------------------------------------------------------
head_ "Probe 13 -- merge only on a green run that tested the current base"
build_sandbox
TESTED_STUB='
  fresh_result_gate >/dev/null 2>&1 || { echo FRESH_FAILED; exit 1; }
  tmpdir="$(mktemp -d)"
  sleep() { :; }
  head_branch=candidate
  T_BASE="${T_BASE:-$checked_base}"
  T_TREE="${T_TREE:-$checked_tree_oid}"
  T_MHEAD="${T_MHEAD:-$head_sha}"
  T_PRHEAD="${T_PRHEAD:-$head_sha}"
  T_MERGE=dddddddddddddddddddddddddddddddddddddddd
  T_REF=ffffffffffffffffffffffffffffffffffffffff
  gh() {
    case "$1 $2" in
      "pr view") printf "%s\n" "$T_PRHEAD" ;;
      "api repos/{owner}/{repo}/pulls/9001") printf "%s\n" "$T_REF" ;;
      "api repos/{owner}/{repo}/commits/$T_REF") printf "%s\n" "$T_BASE" ;;
      "pr close") echo CLOSED >&2 ;;
      "pr reopen") [ -z "${T_NOREOPEN:-}" ] || return 1
        T_IDS="${T_IDS_AFTER:-${T_IDS:-[500]}}" ;;
      "run list") printf "%s\n" "${T_RUNLIST:-[]}" ;;
      "run download")
        [ -z "${T_NOART:-}" ] || return 1
        mkdir -p "$7"
        jq -n --argjson schema "${T_SCHEMA:-2}" --argjson run "${T_RUN:-500}" \
          --arg head "$head_sha" --arg mhead "$T_MHEAD" --arg sha "$T_MERGE" \
          --arg base "$T_BASE" --arg tree "$T_TREE" \
          "{schema: \$schema, event: \"pull_request\", run_id: \$run, pr_number: 9001,
            mode: \"full\", head_sha: \$head, sha: \$sha, base_sha: \$base,
            merge_head_sha: \$mhead, tree: \$tree}" > "$7/record.json" ;;
      *)
        case "$2" in
          *"/actions/workflows/ci.yml/runs?"*)
            jq -n --arg sha "$head_sha" --arg st "${T_STATUS:-completed}" \
              --arg concl "${T_CONCLUSION:-success}" --argjson ids "${T_IDS:-[500]}" \
              "{workflow_runs: [\$ids[] | {id: ., event: \"pull_request\", head_sha: \$sha,
                head_branch: \"candidate\", path: \".github/workflows/ci.yml\",
                status: \$st, conclusion: \$concl,
                head_repository: {full_name: \"o/r\"}, repository: {full_name: \"o/r\"},
                pull_requests: [{number: 9001}]}]}" ;;
          *"/commits/"*)
            if [ -n "${T_APIBAD:-}" ]; then printf "%s\n" "$T_TREE $T_BASE $T_BASE"
            else printf "%s\n" "$T_TREE $T_BASE $T_MHEAD"; fi ;;
          *) echo "unexpected gh call: $*" >&2; return 9 ;;
        esac ;;
    esac
  }
'
tested_case() {
  run_gate "$TESTED_STUB"'
  classify_tested_run "$checked_base" "$checked_tree_oid"
  echo "STATE=$tested_state RUN=$tested_run_id"'
}
other=eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee

out="$(tested_case)"
if grep -q 'STATE=current RUN=500' <<<"$out"; then ok "control: a green run that tested (origin/main, routed head) is current"; else bad "accepting case did not accept: $out"; fi
out="$(T_BASE=$other tested_case)"
if grep -q 'STATE=stale' <<<"$out"; then ok "a green run on an older base is stale (re-trigger, not merge)"; else bad "moved base not reported stale: $out"; fi
out="$(T_STATUS=in_progress tested_case)"
if grep -q 'STATE=pending' <<<"$out"; then ok "an incomplete latest run is pending"; else bad "incomplete run not pending: $out"; fi
out="$(T_IDS='[400,500]' T_RUN=400 tested_case)"
if grep -q 'STATE=' <<<"$out"; then bad "accepted the record of a run that is not the latest: $out"; else ok "the latest run's record must name that run"; fi

refuses() {
  local label="$1"; shift
  out="$( export "$@"; tested_case 2>&1 )" || true
  if grep -q 'STATE=' <<<"$out" || ! grep -q 'Not merging' <<<"$out"; then
    bad "FAILS OPEN on $label: $out"
  else
    ok "refuses on $label"
  fi
}
refuses "a red latest run"              T_CONCLUSION=failure
refuses "a cancelled latest run"        T_CONCLUSION=cancelled
refuses "a run with no artifact"        T_NOART=1
refuses "a schema-1 record (no parents)" T_SCHEMA=1
refuses "a record whose second parent is not the routed head" T_MHEAD=$other
refuses "a record GitHub's merge commit contradicts" T_APIBAD=1
refuses "a PR head that is not the routed SHA" T_PRHEAD=$other
refuses "a tested tree that is not the merge result built here" T_TREE=$other

out="$(run_gate "$TESTED_STUB"'
  T_IDS="[500,501]"
  retrigger_ci_by_reopen 500 && echo RETRIGGERED=1')"
if grep -q 'RETRIGGERED=1' <<<"$out"; then ok "retrigger returns once a newer run exists"; else bad "retrigger did not see the newer run: $out"; fi
out="$(T_NOREOPEN=1 run_gate "$TESTED_STUB"'
  retrigger_ci_by_reopen 500 && echo RETRIGGERED=1')"
if grep -q 'could NOT be reopened' <<<"$out" && ! grep -q 'RETRIGGERED=1' <<<"$out"; then
  ok "a failed reopen stops with the hand-reopen instruction"
else
  bad "a failed reopen was not reported: $out"
fi

head_ "Probe 14 -- an unchanged-SHA re-route gets a fresh run"
build_sandbox
red_case() {
  run_gate "$TESTED_STUB"'
  retrigger_if_latest_run_red && echo RETURNED=1'
}
out="$(T_CONCLUSION=failure T_IDS_AFTER='[500,501]' red_case)"
if grep -q 're-triggered CI run 501' <<<"$out" && grep -q 'RETURNED=1' <<<"$out"; then
  ok "a red latest run on the unchanged head is replaced by a fresh run"
else
  bad "a red latest run was not re-triggered: $out"
fi
out="$(T_CONCLUSION=cancelled T_IDS_AFTER='[500,501]' red_case)"
if grep -q 're-triggered CI run 501' <<<"$out"; then ok "a cancelled latest run is replaced by a fresh run"; else bad "a cancelled latest run was not re-triggered: $out"; fi
for c in "T_CONCLUSION=success" "T_STATUS=in_progress" "T_IDS=[]"; do
  out="$( export "$c"; red_case )"
  if grep -q 'RETURNED=1' <<<"$out" && ! grep -q 'CLOSED' <<<"$out"; then
    ok "no re-trigger when $c"
  else
    bad "re-triggered or failed when $c: $out"
  fi
done

# ---------------------------------------------------------------------------
# PROBE 15 -- a check stuck at pending after its run finished (PR #5441,
# 2026-11-22: run 45015302548 completed green, its "build + test" check-run
# stayed in_progress, and the poll waited 90 minutes). Only `gh`, `sleep` and
# the token refresh are stubbed. S_RUN is the run behind the pending check:
# "<status> <conclusion>".
# ---------------------------------------------------------------------------
head_ "Probe 15 -- a check pending on a finished run is read from its run"
build_sandbox
STUCK_STUB='
  refresh_gh_token() { :; }
  sleep() { :; }
  S_LINK="${S_LINK:-https://github.com/o/r/actions/runs/700/job/9}"
  S_POLLS_FILE="$(mktemp)"; echo 0 > "$S_POLLS_FILE"
  gh() {
    case "$1 $2" in
      "pr checks")
        n=$(( $(cat "$S_POLLS_FILE") + 1 )); echo "$n" > "$S_POLLS_FILE"
        if [ -n "${S_NOCHECKS_UNTIL:-}" ] && [ "$n" -le "$S_NOCHECKS_UNTIL" ]; then
          echo "no checks reported on the '"'"'wp/x'"'"' branch" >&2; return 1
        elif [ -n "${S_EMPTY_UNTIL:-}" ] && [ "$n" -le "$S_EMPTY_UNTIL" ]; then
          printf "%s\n" "[]"
        elif [ -n "${S_OTHER_ERR:-}" ]; then
          echo "HTTP 502: Bad Gateway" >&2; return 1
        elif [ -n "${S_CLEARS_AFTER:-}" ] && [ "$n" -gt "$S_CLEARS_AFTER" ]; then
          printf "%s\n" "[{\"name\":\"build + test\",\"bucket\":\"pass\",\"state\":\"SUCCESS\",\"link\":\"$S_LINK\"}]"
        else
          printf "%s\n" "[{\"name\":\"shard\",\"bucket\":\"pass\",\"state\":\"SUCCESS\",\"link\":\"x\"},{\"name\":\"build + test\",\"bucket\":\"pending\",\"state\":\"IN_PROGRESS\",\"link\":\"$S_LINK\"}]"
        fi ;;
      "api repos/{owner}/{repo}/actions/runs/"*)
        [ -z "${S_APIFAIL:-}" ] || return 1
        printf "%s\n" "${S_RUN:-completed success}" ;;
      *) echo "unexpected gh call: $*" >&2; return 9 ;;
    esac
  }
'
state_case() {
  run_gate "$STUCK_STUB"'
  echo "STATE=$(pending_check_runs_state "$(gh pr checks 9001)")"'
}
out="$(state_case)"
if grep -q 'STATE=finished$' <<<"$out"; then ok "a pending check on a run that completed green reads finished"; else bad "stuck check on a green run not finished: $out"; fi
out="$(S_RUN='in_progress null' state_case)"
if grep -q 'STATE=running$' <<<"$out"; then ok "a pending check on a live run reads running"; else bad "live run not running: $out"; fi
out="$(S_RUN='completed failure' state_case)"
if grep -q 'STATE=failed failure$' <<<"$out"; then ok "a pending check on a red run reads failed"; else bad "red run not failed: $out"; fi
out="$(S_LINK='https://example.invalid/status/1' state_case)"
if grep -q 'STATE=running$' <<<"$out"; then ok "a pending check with no Actions run link stays a genuine wait"; else bad "non-Actions pending check not running: $out"; fi
out="$(S_APIFAIL=1 state_case)"
if grep -q 'STATE=running$' <<<"$out"; then ok "an unreadable run stays a genuine wait (fails closed)"; else bad "unreadable run not running: $out"; fi

wait_case15() {
  run_gate "$STUCK_STUB"'
  PUBLISHER_STUCK_CHECK_POLLS=4 STUCK_CHECK_POLLS=4
  wait_for_green_checks && echo "RETURNED polls=$(cat "$S_POLLS_FILE")"'
}
out="$(wait_case15)"
if grep -q 'ending the wait' <<<"$out" && grep -q 'RETURNED polls=4$' <<<"$out"; then
  ok "the wait ends after four polls of a check stuck on a green run"
else
  bad "stuck check on a green run did not end the wait at four polls: $out"
fi
out="$(S_RUN='completed failure' wait_case15 2>&1)"
if grep -q "concluded 'failure'" <<<"$out" && ! grep -q RETURNED <<<"$out"; then
  ok "a check stuck on a red run stops the publish"
else
  bad "a check stuck on a red run did not stop: $out"
fi
out="$(S_RUN='in_progress null' S_CLEARS_AFTER=6 wait_case15)"
if grep -q 'RETURNED polls=7$' <<<"$out" && ! grep -q 'ending the wait' <<<"$out"; then
  ok "control: a live run is waited out until its checks pass"
else
  bad "a live run did not wait until its checks passed: $out"
fi

# A short first wait can poll before CI has posted any check.
wait_case15n() {
  run_gate "$STUCK_STUB"'
  STUCK_CHECK_POLLS=4 NO_CHECKS_POLLS=5
  wait_for_green_checks && echo "RETURNED polls=$(cat "$S_POLLS_FILE")"'
}
out="$(S_RUN='in_progress null' S_NOCHECKS_UNTIL=3 S_CLEARS_AFTER=5 wait_case15n 2>&1)"
if grep -q 'has no checks yet' <<<"$out" && grep -q 'RETURNED polls=6$' <<<"$out"; then
  ok "no checks reported yet is polled again, then the checks are waited out"
else
  bad "no-checks-yet was not polled through: $out"
fi
out="$(S_RUN='in_progress null' S_EMPTY_UNTIL=3 S_CLEARS_AFTER=5 wait_case15n 2>&1)"
if grep -q 'has no checks yet' <<<"$out" && grep -q 'RETURNED polls=6$' <<<"$out"; then
  ok "an empty check list is polled again, not read as all passed"
else
  bad "an empty check list was not polled through: $out"
fi
out="$(S_NOCHECKS_UNTIL=999 wait_case15n 2>&1)"
if grep -q 'no CI checks after 5 polls' <<<"$out" && ! grep -q RETURNED <<<"$out"; then
  ok "a PR whose CI never posts a check is refused after NO_CHECKS_POLLS polls"
else
  bad "a PR with no checks ever was not refused: $out"
fi
out="$(S_OTHER_ERR=1 wait_case15n 2>&1)"
if grep -q 'could not read checks' <<<"$out" && grep -q 'HTTP 502' <<<"$out" && ! grep -q 'no checks yet' <<<"$out"; then
  ok "control: any other checks-read error still stops at once, with its message"
else
  bad "another checks-read error was not refused at once: $out"
fi

# ---------------------------------------------------------------------------
# PROBE 17 -- checks of a superseded CI run do not fail the poll. Run 500 is
# the older ci.yml run for the head, 501 the latest, 777 another workflow.
# ---------------------------------------------------------------------------
head_ "Probe 17 -- a superseded CI run's checks are dropped, the latest run's kept"
build_sandbox
SUPER_STUB='
  refresh_gh_token() { :; }
  sleep() { :; }
  list_ci_runs_for_head() {
    [ -z "${R_LISTFAIL:-}" ] || return 1
    [ -n "${R_RUNS:-}" ] || R_RUNS="[{\"id\":500},{\"id\":501}]"
    printf "%s\n" "$R_RUNS"
  }
  [ -n "${R_CHECKS:-}" ] || R_CHECKS="[{\"name\":\"test shard matrix/7\",\"bucket\":\"cancel\",\"link\":\"https://github.com/o/r/actions/runs/500/job/1\"},{\"name\":\"build + test\",\"bucket\":\"pass\",\"link\":\"https://github.com/o/r/actions/runs/501/job/2\"},{\"name\":\"path-guard\",\"bucket\":\"pass\",\"link\":\"https://github.com/o/r/actions/runs/777/job/3\"}]"
  gh() {
    case "$1 $2" in
      "pr checks") printf "%s\n" "$R_CHECKS" ;;
      *) echo "unexpected gh call: $*" >&2; return 9 ;;
    esac
  }
'
names_case() {
  run_gate "$SUPER_STUB"'
  echo "NAMES=$(drop_superseded_run_checks "$R_CHECKS" | jq -r "[.[].name] | join(\",\")")"'
}
out="$(names_case)"
if grep -q 'NAMES=build + test,path-guard$' <<<"$out"; then ok "the older run's cancelled check is dropped; the latest run's and another workflow's are kept"; else bad "superseded-run filter wrong: $out"; fi
out="$(R_LISTFAIL=1 names_case)"
if grep -q 'NAMES=test shard .*,build + test,path-guard$' <<<"$out"; then ok "unlistable runs drop nothing (fails closed)"; else bad "unlistable runs changed the checks: $out"; fi
out="$(R_RUNS='[{"id":500}]' names_case)"
if grep -q 'NAMES=test shard .*,build + test,path-guard$' <<<"$out"; then ok "with a single run nothing is superseded"; else bad "single run dropped checks: $out"; fi

poll_case() {
  run_gate "$SUPER_STUB"'
  wait_for_green_checks && echo RETURNED'
}
out="$(poll_case 2>&1)"
if grep -q RETURNED <<<"$out" && ! grep -q 'failing checks' <<<"$out"; then
  ok "a superseded run's cancelled check does not fail the poll"
else
  bad "a superseded run's cancelled check failed the poll: $out"
fi
out="$(R_CHECKS='[{"name":"build + test","bucket":"cancel","link":"https://github.com/o/r/actions/runs/501/job/2"}]' poll_case 2>&1)"
if grep -q 'failing checks' <<<"$out" && ! grep -q RETURNED <<<"$out"; then
  ok "control: a cancelled check of the latest run still stops the publish"
else
  bad "a cancelled check of the latest run did not stop: $out"
fi

# ---------------------------------------------------------------------------
# PROBE 19 -- the stale-base disjoint merge (PARALLEL-PUBLISH, operator
# 2026-12-08). Real git in the sandbox: the tested base is the old main, the
# advancer lands one change, and stale_base_disjoint decides from the real
# paths and the real recomputed merge tree. Nothing about the answer is
# stubbed.
# ---------------------------------------------------------------------------
head_ "Probe 19 -- a stale base merges only when main's change is path-disjoint"
advance_main() {
  ( cd "$SANDBOX/advancer"
    git fetch -q origin && git checkout -q -B main origin/main
    mkdir -p "$(dirname "$1")" && echo "$2" > "$1"
    git add -A && git -c user.email=p@x -c user.name=p commit -q -m "advance $1"
    git push -q origin main ) >/dev/null 2>&1
}
advance_main_inventory() {
  ( cd "$SANDBOX/advancer"
    git fetch -q origin && git checkout -q -B main origin/main
    mkdir -p "$(dirname "$1")" && printf '%s\n' "$2" >> "$1"
    git add -A && git -c user.email=p@x -c user.name=p commit -q -m "append $1"
    git push -q origin main ) >/dev/null 2>&1
}
rename_main_inventory() {
  ( cd "$SANDBOX/advancer"
    git fetch -q origin && git checkout -q -B main origin/main
    git mv "$1" scripts/renamed-inventory.tsv
    git -c user.email=p@x -c user.name=p commit -q -m "rename $1"
    git push -q origin main ) >/dev/null 2>&1
}
advance_candidate_inventory() {
  ( cd "$SANDBOX/clone"
    git checkout -q -B candidate origin/candidate
    mkdir -p "$(dirname "$1")" && printf '%s\n' "$2" >> "$1"
    git add -A && git -c user.email=p@x -c user.name=p commit -q -m "append $1"
    git push -q origin candidate && git checkout -q main ) >/dev/null 2>&1
}
disjoint_case() {
  run_gate '
  git fetch -q origin
  tested="$(git rev-parse origin/main~1)"
  current="$(git rev-parse origin/main)"
  tree="${D_TREE:-$(git merge-tree --write-tree "$tested" "$head_sha")}"
  [ -n "${D_TESTED:-}" ] && tested="$D_TESTED"
  if stale_base_disjoint "$tested" "$current" "$tree"; then echo "DISJOINT=yes $disjoint_detail"
  else echo "DISJOINT=no $disjoint_detail"; fi'
}
build_sandbox; advance_main other.txt landed
out="$(disjoint_case)"
if grep -q 'DISJOINT=yes 1 path' <<<"$out"; then ok "control: main changed only other.txt; the candidate (content.txt) merges"; else bad "disjoint change refused: $out"; fi
out="$(PUBLISHER_DISJOINT_MERGE=0 disjoint_case)"
if grep -q 'DISJOINT=no disjoint merge disabled' <<<"$out"; then ok "PUBLISHER_DISJOINT_MERGE=0 returns to serial retesting"; else bad "off switch ignored: $out"; fi
out="$(D_TREE=eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee disjoint_case)"
if grep -q 'DISJOINT=no the tested tree' <<<"$out"; then ok "a tested tree that is not this candidate's merge refuses"; else bad "wrong tested tree accepted: $out"; fi
out="$(run_gate 'git fetch -q origin; D=$(git rev-parse origin/candidate); echo D=$D')"
cand_sha="$(sed -n 's/^D=//p' <<<"$out")"
out="$(D_TESTED="$cand_sha" disjoint_case)"
if grep -q 'DISJOINT=no tested base .* is not an ancestor' <<<"$out"; then ok "a tested base off main's history refuses"; else bad "non-ancestor base accepted: $out"; fi
build_sandbox; advance_main content.txt clash
out="$(disjoint_case)"
if grep -q 'DISJOINT=no paths changed on both main and the candidate: content.txt' <<<"$out"; then ok "main changed the candidate's own path: retest"; else bad "overlapping path accepted: $out"; fi
build_sandbox; advance_main Cargo.lock lock
out="$(disjoint_case)"
if grep -q 'DISJOINT=no a workspace-wide build path changed: Cargo.lock' <<<"$out"; then ok "main changed Cargo.lock: retest even though disjoint"; else bad "global build path accepted: $out"; fi
build_sandbox; advance_main crates/fixture/Cargo.toml manifest
out="$(disjoint_case)"
if grep -q 'DISJOINT=no a workspace-wide build path changed: crates/fixture/Cargo.toml' <<<"$out"; then ok "main changed a nested Cargo.toml: retest even though disjoint"; else bad "nested Cargo.toml accepted: $out"; fi
build_sandbox; advance_main .github/workflows/ci.yml ci
out="$(disjoint_case)"
if grep -q 'DISJOINT=no a workspace-wide build path changed: .github/workflows/ci.yml' <<<"$out"; then ok "main changed CI config: retest"; else bad "CI config change accepted: $out"; fi

# The minimal sandbox cannot host the full CI workspace. Its selector fixture
# has the production output shape and makes inventory-to-target changes
# observable; the classifier's own behavior remains covered by
# test-ci-group-selection.py.
head_ "Probe 19b -- inventory edits require tested selection coverage"
for inventory in scripts/ci-read-sets.tsv scripts/ci-read-sets.d/probe.tsv scripts/ci-workspace-consumers.tsv scripts/ci-read-audit-untraced.tsv; do
  if ! build_sandbox || ! advance_main_inventory "$inventory" $'other.txt\tgroup-b'; then
    bad "could not create unchanged-selection fixture (main changes $inventory)"
    continue
  fi
  out="$(disjoint_case)"
  if grep -q 'DISJOINT=yes .*tested CI groups cover merged tree' <<<"$out"; then
    ok "main appends an unrelated row to $inventory: unchanged selection remains disjoint"
  else
    bad "main's unrelated add-only row in $inventory refused: $out"
  fi

done
if ! build_sandbox || ! advance_main_inventory scripts/ci-read-sets.tsv $'content.txt\tgroup-b'; then
  bad "could not create selected-group-change fixture"
else
  out="$(disjoint_case)"
  if grep -q 'DISJOINT=no selector inventories changed CI selection: uncovered merged CI groups: cli, group-b' <<<"$out"; then
    ok "main adds a row matching the candidate input: newly selected group refuses"
  else
    bad "inventory-induced group change was not refused: $out"
  fi
fi
if ! build_sandbox || ! advance_main_inventory scripts/ci-read-sets.d/probe.tsv $'content.txt\tgroup-b'; then
  bad "could not create fragment selected-group-change fixture"
else
  out="$(disjoint_case)"
  if grep -q 'DISJOINT=no selector inventories changed CI selection: uncovered merged CI groups: cli, group-b' <<<"$out"; then
    ok "main adds a read-set fragment row matching the candidate input: newly selected group refuses"
  else
    bad "fragment-induced group change was not refused: $out"
  fi
fi
if ! build_sandbox || ! advance_main_inventory scripts/ci-read-sets.d/probe.README 'not a fragment'; then
  bad "could not create misnamed-fragment fixture"
else
  out="$(disjoint_case)"
  if grep -q 'DISJOINT=no could not recompute CI selection on both merge trees' <<<"$out"; then
    ok "main adds a non-.tsv entry to the fragment directory: it is checked, not skipped"
  else
    bad "non-.tsv fragment entry escaped the inventory guard: $out"
  fi
fi
if ! build_sandbox || ! advance_candidate_inventory scripts/ci-read-sets.d/candidate.tsv $'other.txt\tgroup-b' ||
   ! advance_main_inventory scripts/ci-read-sets.d/landed.tsv $'landed.txt\tgroup-b'; then
  bad "could not create sibling-fragment fixture"
else
  out="$(disjoint_case)"
  if grep -q 'DISJOINT=yes .*tested CI groups cover merged tree' <<<"$out"; then
    ok "candidate and main each add their own fragment: no shared path, merges without retest"
  else
    bad "sibling fragments refused: $out"
  fi
fi
if ! build_sandbox || ! rename_main_inventory scripts/ci-read-sets.tsv; then
  bad "could not create inventory-rename fixture"
else
  out="$(disjoint_case)"
  if grep -q 'DISJOINT=no selector inventories changed CI selection:' <<<"$out"; then
    ok "main renames a selector inventory: recomputed full selection is not covered"
  else
    bad "renamed selector inventory escaped the inventory guard: $out"
  fi
fi

for inventory in scripts/ci-read-sets.tsv scripts/ci-read-sets.d/probe.tsv scripts/ci-workspace-consumers.tsv scripts/ci-read-audit-untraced.tsv; do
  if ! build_sandbox || ! advance_candidate_inventory "$inventory" $'other.txt\tgroup-b' ||
     ! advance_main other.txt landed; then
    bad "could not create candidate-side inventory fixture ($inventory)"
    continue
  fi
  out="$(disjoint_case)"
  if grep -q 'DISJOINT=yes .*tested CI groups cover merged tree' <<<"$out"; then
    ok "candidate appends an unrelated row to $inventory: full tested selection covers merged tree"
  else
    bad "candidate-side add-only row in $inventory refused: $out"
  fi
done

echo
echo "=== Probe 20 -- a transiently failing fetch is retried, a persistent one is not hidden"
# Two publishers may fetch at once; a lost ref lock must not freeze publication.
# git is shadowed by a function that fails the first N fetches.
fetch_case() {
  ( source "$GATE_LIB" >/dev/null 2>&1
    n=0
    git() { if [ "$1" = fetch ]; then n=$((n+1)); [ "$n" -gt "$FAILS" ]; return; fi; command git "$@"; }
    if PUBLISHER_FETCH_RETRY_S=0 git_fetch_retry origin main; then echo "RESULT=ok n=$n"; else echo "RESULT=fail n=$n"; fi ) 2>/dev/null
}
out="$(FAILS=2 fetch_case)"
if grep -q 'RESULT=ok n=3' <<<"$out"; then ok "two lost fetches, third succeeds: retried"; else bad "transient fetch failure not retried: $out"; fi
out="$(FAILS=9 fetch_case)"
if grep -q 'RESULT=fail n=5' <<<"$out"; then ok "five failed fetches give up and report failure"; else bad "persistent fetch failure hidden or retried forever: $out"; fi

head_ "Probe 21 -- refresh the PR merge ref before waiting on CI"
REF_GATE_STUB='
  refresh_gh_token() { :; }
  sleep() { :; }
  PUBLISHER_MERGE_REF_POLLS=1
  PUBLISHER_MERGE_REF_POLL_S=0
  TEST_REF=ffffffffffffffffffffffffffffffffffffffff
  gh() {
    case "$1 $2" in
      "api repos/{owner}/{repo}/pulls/9001") printf "%s\n" "$TEST_REF" ;;
      "api repos/{owner}/{repo}/commits/$TEST_REF") printf "%s\n" "$TEST_REF_PARENT" ;;
      *) echo "unexpected gh call: $*" >&2; return 9 ;;
    esac
  }
'
ref_gate_case() {
  run_gate "$REF_GATE_STUB"'
  fresh_result_gate >/dev/null 2>&1
  if wait_for_current_pr_merge_ref; then echo RESULT=current; else echo RESULT=stale; fi'
}
current_parent="$(git -C "$SANDBOX/clone" rev-parse origin/main)"
out="$(TEST_REF_PARENT="$current_parent" ref_gate_case)"
if grep -q 'RESULT=current' <<<"$out" && grep -q 'has first parent current origin/main' <<<"$out"; then
  ok "a current PR merge-ref parent is accepted against freshly fetched origin/main"
else
  bad "a current PR merge ref was not accepted: $out"
fi
out="$(TEST_REF_PARENT=eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee ref_gate_case)"
if grep -q 'RESULT=stale' <<<"$out" && grep -q 'does not match current origin/main' <<<"$out"; then
  ok "a stale PR merge-ref parent is refused after the bounded poll"
else
  bad "a stale PR merge ref was not refused: $out"
fi

ORCHESTRATE_STUB='
  sleep() { :; }
  max_retriggers=3
  retriggers=0
  wait_calls=0
  events=""
  head_branch=candidate
  wait_for_current_pr_merge_ref() {
    wait_calls=$((wait_calls + 1))
    if [ "${START_CURRENT:-}" = yes ] || [ "$wait_calls" -gt 1 ]; then
      for event in $events; do echo "$event"; done
      echo REF_CURRENT
      return 0
    fi
    echo REF_STALE
    return 1
  }
  list_ci_runs_for_head() {
    if [ "$retriggers" -eq 0 ]; then printf "[{\"id\":500}]\n";
    else printf "[{\"id\":500},{\"id\":501}]\n"; fi
  }
  gh() {
    case "$1 $2" in
      "pr close") events="$events PR_CLOSE" ;;
      "pr reopen") events="$events PR_REOPEN" ;;
      *) echo "unexpected gh call: $*" >&2; return 9 ;;
    esac
  }
  wait_for_green_checks() { echo CI_WAIT_REACHED; }
'
out="$(run_gate "$ORCHESTRATE_STUB"'
  wait_for_pr_ci 0
  echo RESULT=waited
')"
stale_line="$(grep -n 'stale or unavailable PR merge ref detected before the CI wait' <<<"$out" | head -1 | cut -d: -f1)"
close_line="$(grep -n 'PR_CLOSE' <<<"$out" | head -1 | cut -d: -f1)"
reopen_line="$(grep -n 'PR_REOPEN' <<<"$out" | head -1 | cut -d: -f1)"
current_line="$(grep -n 'REF_CURRENT' <<<"$out" | head -1 | cut -d: -f1)"
wait_line="$(grep -n 'CI_WAIT_REACHED' <<<"$out" | head -1 | cut -d: -f1)"
if [ -n "$stale_line" ] && [ -n "$close_line" ] && [ -n "$reopen_line" ] && [ -n "$current_line" ] && [ -n "$wait_line" ] &&
   [ "$stale_line" -lt "$close_line" ] && [ "$close_line" -lt "$reopen_line" ] &&
   [ "$reopen_line" -lt "$current_line" ] && [ "$current_line" -lt "$wait_line" ] &&
   grep -q 'RESULT=waited' <<<"$out"; then
  ok "a stale merge ref is reopened and refreshed before the CI wait"
else
  bad "stale merge ref did not trigger a fresh ref before CI wait: $out"
fi
out="$(START_CURRENT=yes run_gate "$ORCHESTRATE_STUB"'
  wait_for_pr_ci 0
  echo RESULT=waited
')"
if grep -q 'REF_CURRENT' <<<"$out" && grep -q 'CI_WAIT_REACHED' <<<"$out" &&
   ! grep -q 'PR_CLOSE\|PR_REOPEN\|stale or unavailable' <<<"$out"; then
  ok "a current merge ref proceeds to CI without reopening"
else
  bad "a current merge ref did not proceed directly: $out"
fi


head_ "Probe 22 -- never wait on a run dispatched against a stale merge ref"
# The Adversary's #6040 gap (evt_2hj60rcpadv6y). A pull_request run tests the
# merge ref GitHub held at dispatch. A reopen while the ref is stale starts a
# run of the old base, and a later poll of the API sees the fresh ref anyway.
# Everything runs for real except gh and the CI wait itself: the stubbed reopen
# appends a run whose record names the first parent of the merge ref the API
# held AT THAT MOMENT, so the stale dispatch is manufactured by the stub's
# state, not asserted by it. The CI-wait stub reports which run it would wait
# on and the base that run tested.
build_sandbox
DISPATCH_STUB='
  refresh_gh_token() { :; }
  sleep() { :; }
  head_branch=candidate
  max_retriggers=3
  retriggers=0
  PUBLISHER_MERGE_REF_POLLS=3
  PUBLISHER_MERGE_REF_POLL_S=0
  PUBLISHER_TESTED_REF_POLLS="${D_RECORD_POLLS:-3}"
  D=$KEN_PROBE_CTL/dispatch
  mkdir -p "$D"
  STALE_PARENT=eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
  FRESH_PARENT="$(git rev-parse origin/main)"
  STALE_REF=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  FRESH_REF=ffffffffffffffffffffffffffffffffffffffff
  # How many more API reads report the stale ref before it turns fresh.
  printf "%s\n" "${D_STALE_READS:-0}" > "$D/stale_reads"
  # The run GitHub dispatched before the publisher started.
  case "${D_FIRST_BASE:-stale}" in stale) b=$STALE_PARENT ;; *) b=$FRESH_PARENT ;; esac
  jq -n --arg b "$b" --arg st "${D_FIRST_STATUS:-in_progress}" \
    "[{id: 500, base: \$b, status: \$st}]" > "$D/runs"
  : > "$D/events"
  current_ref() {
    local n; n="$(cat "$D/stale_reads")"
    if [ "$n" -gt 0 ]; then printf "%s\n" "$STALE_REF"; else printf "%s\n" "$FRESH_REF"; fi
  }
  gh() {
    case "$1 $2" in
      "api repos/{owner}/{repo}/pulls/9001")
        current_ref
        n="$(cat "$D/stale_reads")"; [ "$n" -le 0 ] || echo $((n - 1)) > "$D/stale_reads" ;;
      "api repos/{owner}/{repo}/commits/$STALE_REF") printf "%s\n" "$STALE_PARENT" ;;
      "api repos/{owner}/{repo}/commits/$FRESH_REF") printf "%s\n" "$FRESH_PARENT" ;;
      "pr close") echo close >> "$D/events" ;;
      "pr reopen")
        if [ "$(current_ref)" = "$STALE_REF" ]; then b=$STALE_PARENT; else b=$FRESH_PARENT; fi
        jq --arg b "$b" ". + [{id: ((map(.id) | max) + 1), base: \$b, status: \"in_progress\"}]" \
          "$D/runs" > "$D/runs.new" && mv "$D/runs.new" "$D/runs"
        echo "reopen dispatched base=$b" >> "$D/events" ;;
      "run download")
        [ -z "${D_NOART:-}" ] || return 1
        b="$(jq -r --argjson id "$3" ".[] | select(.id == \$id) | .base" "$D/runs")"
        mkdir -p "$7"
        jq -n --argjson run "$3" --arg head "$head_sha" --arg b "$b" \
          "{schema: 2, event: \"pull_request\", run_id: \$run, pr_number: 9001,
            head_sha: \$head, merge_head_sha: \$head, base_sha: \$b}" > "$7/record.json" ;;
      *)
        case "$2" in
          *"/actions/workflows/ci.yml/runs?"*)
            jq --arg sha "$head_sha" "{workflow_runs: [.[] | {id, status,
                conclusion: null, event: \"pull_request\", head_sha: \$sha,
                head_branch: \"candidate\", path: \".github/workflows/ci.yml\",
                head_repository: {full_name: \"o/r\"}, repository: {full_name: \"o/r\"},
                pull_requests: [{number: 9001}]}]}" "$D/runs" ;;
          *) echo "unexpected gh call: $*" >&2; return 9 ;;
        esac ;;
    esac
  }
  wait_for_green_checks() {
    jq -r --arg fresh "$FRESH_PARENT" \
      "last | \"CI_WAIT run=\(.id) tested=\(if .base == \$fresh then \"fresh\" else \"stale\" end)\"" "$D/runs"
  }
'
dispatch_case() {
  run_gate "$DISPATCH_STUB"'
  wait_for_pr_ci 0
  echo "REOPENS=$(grep -c "^reopen" "$D/events")"
  echo "STALE_DISPATCHES=$(grep -c "^reopen dispatched base=$STALE_PARENT" "$D/events")"'
}

# The AC row. The API reports the stale ref for three pre-wait polls and the
# first poll after the reopen, then the fresh ref. The reopen therefore
# dispatches run 501 against the stale base.
out="$(D_STALE_READS=4 dispatch_case)"
if grep -q 'STALE_DISPATCHES=1' <<<"$out"; then
  ok "positive control: the first reopen dispatched a run against the stale ref"
else
  bad "positive control FAILED: no stale dispatch was manufactured, so the row proves nothing: $out"
fi
if grep -q 'CI_WAIT run=[0-9]* tested=fresh' <<<"$out" && ! grep -q 'tested=stale' <<<"$out"; then
  ok "a reopen dispatched on a stale ref is not waited on; the run waited on tested the fresh ref"
else
  bad "waited on a run dispatched against the stale merge ref: $out"
fi
if grep -q 'CI run 501 is testing first parent' <<<"$out" && grep -q 'REOPENS=2' <<<"$out"; then
  ok "the stale-dispatched run is named and reopened once more, within the retrigger budget"
else
  bad "expected one further reopen naming run 501: $out"
fi

# The pre-wait shape: the PR was opened while its ref was stale, and the API
# shows the fresh ref by the time the publisher first looks.
out="$(D_STALE_READS=0 dispatch_case)"
if grep -q 'CI_WAIT run=501 tested=fresh' <<<"$out" && grep -q 'REOPENS=1' <<<"$out"; then
  ok "a run dispatched at PR open against a stale ref is replaced before the CI wait"
else
  bad "waited on the run dispatched at open against a stale ref: $out"
fi

# Controls: what is not a stale dispatch must still wait without a reopen.
out="$(D_FIRST_BASE=fresh dispatch_case)"
if grep -q 'CI_WAIT run=500 tested=fresh' <<<"$out" && grep -q 'REOPENS=0' <<<"$out"; then
  ok "control: a running run of the fresh ref is waited on without a reopen"
else
  bad "a run of the fresh ref was not waited on directly: $out"
fi
out="$(D_FIRST_STATUS=completed dispatch_case)"
if grep -q 'CI_WAIT run=500 tested=stale' <<<"$out" && grep -q 'REOPENS=0' <<<"$out"; then
  ok "a completed run is left to the tested-base gate (the disjoint merge may still use it)"
else
  bad "a completed run was reopened before the tested-base gate saw it: $out"
fi
out="$(D_NOART=1 D_RECORD_POLLS=2 dispatch_case)"
if grep -q 'CI_WAIT run=500' <<<"$out" && grep -q 'REOPENS=0' <<<"$out" &&
   grep -q 'no readable tested-tree record for CI run 500 after 2 polls' <<<"$out"; then
  ok "a run with no readable record is waited on after a bounded poll, and says so"
else
  bad "an unreadable record did not fall back to the bounded wait: $out"
fi
out="$(PUBLISHER_TESTED_REF_POLLS=0 run_gate "$DISPATCH_STUB"'
  PUBLISHER_TESTED_REF_POLLS=0
  latest_run_tests_fresh_ref; echo RC=$?')"
if grep -q 'must be a positive whole number' <<<"$out" && ! grep -q 'RC=0' <<<"$out"; then
  ok "a zero PUBLISHER_TESTED_REF_POLLS refuses"
else
  bad "a zero record poll count was accepted: $out"
fi

printf '\n=== %s passed, %s failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
