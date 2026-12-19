#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage:
  scripts/scripted-pr-automerge.sh \
    --target <sha-or-branch> \
    --title <pr-title> \
    (--description <text> | --description-file <path>) \
    [--doc-only]

Creates a PR for the target branch/commit and performs the publisher merge
gate.

Behavior:
  * doc-only: merge immediately.
  * non-doc: if the PR already existed and its latest CI run for this head
    failed or was cancelled, re-trigger a fresh run. Wait briefly
    (PUBLISHER_FIRST_WAIT_S, default 60s), then poll PR checks every 15s
    until they complete; stop on the first failing check. Merge only when
    the PR's latest CI run is
    green AND tested a merge commit whose first parent is the current
    origin/main tip and whose second parent is the routed head. If main has
    moved since that run, merge anyway when what landed in between is
    path-disjoint from the candidate (stale_base_disjoint; disable with
    PUBLISHER_DISJOINT_MERGE=0); otherwise close and reopen the PR to
    re-trigger CI and wait again (at most PUBLISHER_MAX_CI_RETRIGGERS times,
    default 3). A contended merge lock is waited for up to
    PUBLISHER_LOCK_WAIT_S (default 900s), so two publishers can run at once.

The pre-merge check authorizes the merge. No CI runs on the landed tree
after publication.
USAGE
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "missing required command: $1"
}

# report_failing_job_logs <failing-checks-json>
#
# When publication stops on red CI, fetch the failing jobs' logs and print the
# subset that shows WHY. Without this the operator gets two job URLs and no cause,
# and agents hold no GitHub credentials to go look -- so the diagnosis stalls on a
# human. The publisher already has a token; this reuses it.
#
# ⛔ NEVER let this diagnostic change the outcome. Every failure path here is
#    non-fatal: the caller still dies on the original red-checks condition. A
#    broken log fetch must not convert a red PR into a crash with no verdict, and
#    must never be mistaken for a merge.
#
# ⛔ GREP THE FULL STREAM, THEN CAP THE RESULT -- never `tail` before the grep.
#    A probe truncated before its filter is not a measurement of what the filter
#    was looking for: the real error is usually thousands of lines above the tail.
#
# ⚠ CI LOGS ARE LARGE (tens of MB is normal), so every axis is bounded:
#     jobs        PUBLISHER_FAILLOG_MAX_JOBS=3
#     download    PUBLISHER_FAILLOG_MAX_BYTES=20971520  (20 MiB)
#     hit lines   PUBLISHER_FAILLOG_MAX_HITS=40
#     line width  PUBLISHER_FAILLOG_MAX_COLS=400
#   ⛔ EVERY BOUND ANNOUNCES ITSELF WHEN IT BITES. A silently truncated log reads
#      as a complete diagnosis, which is worse than no diagnosis -- the reader
#      concludes "that's the whole failure" from a window that could not hold it.
#      The byte cap is deliberately far above real logs so it practically never
#      fires; if it does, we say so and the grep result is explicitly a FLOOR.
report_failing_job_logs() {
  local failing_json="$1"
  local max_jobs="${PUBLISHER_FAILLOG_MAX_JOBS:-3}"
  local max_bytes="${PUBLISHER_FAILLOG_MAX_BYTES:-20971520}"
  local max_hits="${PUBLISHER_FAILLOG_MAX_HITS:-40}"
  local max_cols="${PUBLISHER_FAILLOG_MAX_COLS:-400}"
  local name link job_id log_file hits total shown job_n total_jobs bytes truncated

  command -v gh >/dev/null 2>&1 || return 0

  total_jobs="$(printf '%s\n' "$failing_json" | jq 'length' 2>/dev/null || echo 0)"
  printf '\n===== AUTO-FETCHED FAILING JOB LOGS =====\n' >&2
  if [ "${total_jobs:-0}" -gt "$max_jobs" ]; then
    printf '⚠ %s failing check(s); fetching logs for the first %s only.\n' \
      "$total_jobs" "$max_jobs" >&2
  fi

  job_n=0
  while IFS=$'\t' read -r name link; do
    [ -n "${link:-}" ] || continue
    job_n=$((job_n + 1))
    [ "$job_n" -le "$max_jobs" ] || continue

    # Links look like .../actions/runs/<run>/job/<job>. Only the job id can fetch logs.
    job_id="$(printf '%s' "$link" | sed -nE 's#.*/job/([0-9]+).*#\1#p')"
    printf '\n--- %s ---\n' "${name:-<unnamed check>}" >&2
    if [ -z "$job_id" ]; then
      printf '  (no job id in %s -- not an Actions job; cannot fetch logs)\n' "$link" >&2
      continue
    fi

    log_file="$(mktemp)" || continue
    # {owner}/{repo} are gh placeholders resolved from the current remote.
    # ⛔ Do NOT hardcode the org -- this repo was renamed ken-topos -> swe-toolkit.
    #
    # ⛔ CHECK gh's OWN STATUS VIA PIPESTATUS, never the pipeline's.
    #    `if ! gh api ... | head -c ...` tests HEAD's exit code, so a failed fetch
    #    reports success and this branch becomes dead code. Measured: with an
    #    unusable token the error message never printed. Do not "fix" this by
    #    relying on `set -o pipefail` -- that couples a local correctness property
    #    to a global shell option someone can change far from here.
    #
    # ⚠ 141 = SIGPIPE, which is EXPECTED and benign: `head -c` closes the pipe once
    #   the cap is reached, killing a still-writing gh. Treating it as failure would
    #   report "could not fetch" for exactly the large logs we did fetch.
    gh api "repos/{owner}/{repo}/actions/jobs/${job_id}/logs" 2>/dev/null |
      head -c "$max_bytes" >"$log_file"
    gh_status="${PIPESTATUS[0]}"
    if [ "$gh_status" -ne 0 ] && [ "$gh_status" -ne 141 ]; then
      printf '  ⛔ could not fetch logs for job %s (gh exit %s).\n' "$job_id" "$gh_status" >&2
      printf '     The fetch can fail transiently on either side; it is not a\n' >&2
      printf '     CI result. The job URL remains authoritative: %s\n' "$link" >&2
      rm -f "$log_file"
      continue
    fi

    bytes="$(wc -c <"$log_file" | tr -d ' ')"
    truncated=no
    [ "${bytes:-0}" -ge "$max_bytes" ] && truncated=yes

    # Filter the WHOLE downloaded stream, then cap what we print.
    hits="$(grep -nEi \
      '(^|[^[:alnum:]])(error(\[E[0-9]+\])?:|##\[error\]|panicked at|assertion .*failed|test result: FAILED|^failures:|error: could not compile|SIGSEGV|SIGABRT|out of memory|Killed|No space left)' \
      "$log_file" 2>/dev/null || true)"
    total="$(printf '%s' "$hits" | grep -c . || true)"

    if [ "$truncated" = yes ]; then
      printf '  ⛔ LOG TRUNCATED at %s bytes -- the grep below saw ONLY that prefix.\n' \
        "$max_bytes" >&2
      printf '     Treat these hits as a FLOOR; the cause may be past the cut.\n' >&2
    fi

    if [ "${total:-0}" -eq 0 ]; then
      printf '  (no error-shaped lines matched in %s bytes; last 40 lines instead)\n' \
        "$bytes" >&2
      tail -n 40 "$log_file" | cut -c "1-${max_cols}" >&2 || true
    else
      shown="$total"
      [ "$total" -gt "$max_hits" ] && shown="$max_hits"
      printf '  %s error-shaped line(s) matched in %s bytes; showing %s.\n' \
        "$total" "$bytes" "$shown" >&2
      [ "$total" -gt "$max_hits" ] &&
        printf '  ⚠ %s further match(es) NOT shown.\n' "$((total - max_hits))" >&2
      printf '  ⚠ This filter is a FLOOR, not the whole failure. Authoritative: %s\n' \
        "$link" >&2
      printf '%s\n' "$hits" | head -n "$max_hits" | cut -c "1-${max_cols}" >&2
    fi
    rm -f "$log_file"
  done < <(printf '%s\n' "$failing_json" |
    jq -r '.[] | [(.name // ""), (.link // "")] | @tsv' 2>/dev/null || true)

  printf '\n===== END FAILING JOB LOGS =====\n' >&2
}

target=""
title=""
description=""
description_file=""
doc_only=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --target)
      [ "$#" -ge 2 ] || die "--target requires a value"
      target="$2"
      shift 2
      ;;
    --title)
      [ "$#" -ge 2 ] || die "--title requires a value"
      title="$2"
      shift 2
      ;;
    --description)
      [ "$#" -ge 2 ] || die "--description requires a value"
      description="$2"
      shift 2
      ;;
    --description-file)
      [ "$#" -ge 2 ] || die "--description-file requires a value"
      description_file="$2"
      shift 2
      ;;
    --doc-only)
      doc_only=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die "unknown argument: $1"
      ;;
  esac
done

[ -n "$target" ] || die "--target is required"
[ -n "$title" ] || die "--title is required"
if [ -n "$description" ] && [ -n "$description_file" ]; then
  die "use either --description or --description-file, not both"
fi
if [ -z "$description" ] && [ -z "$description_file" ]; then
  die "--description or --description-file is required"
fi

need_cmd gh
need_cmd git
need_cmd date
need_cmd jq

# A GitHub App installation token lives about one hour, and the non-doc path
# waits for CI before it first reads checks. With CI near an hour, the wait alone
# outlived the token: PR #4915 got `HTTP 401: Bad credentials` at its first
# `gh pr checks`, and every retry would too. So record when this process minted
# its token and re-mint before any GitHub call that follows a wait. A token
# handed in by the caller has an unknown age, so the first refresh replaces it.
# A stored `gh auth login` session (no GH_TOKEN) is not ours to replace.
gh_token_minted_s=0
gh_token_max_age_s="${GH_TOKEN_MAX_AGE_S:-2700}"

mint_gh_token() {
  local token
  token="$(.devcontainer/mint-gh-token.sh)" || die "could not mint a GitHub token"
  export GH_TOKEN="$token"
  gh_token_minted_s="$(date +%s)"
}

refresh_gh_token() {
  [ -x .devcontainer/mint-gh-token.sh ] || return 0
  [ -n "${GH_TOKEN:-}" ] || return 0
  if [ $(( $(date +%s) - gh_token_minted_s )) -ge "$gh_token_max_age_s" ]; then
    mint_gh_token
  fi
}

if ! gh auth status >/dev/null 2>&1; then
  if [ -x .devcontainer/mint-gh-token.sh ]; then
    mint_gh_token
    gh auth setup-git >/dev/null
  else
    die "gh is not authenticated and .devcontainer/mint-gh-token.sh is absent"
  fi
fi
refresh_gh_token

tmpdir="$(mktemp -d)"
cleanup() {
  rm -rf "$tmpdir"
}
trap cleanup EXIT

body_file="$description_file"
if [ -n "$description" ]; then
  body_file="$tmpdir/pr-body.md"
  printf '%s\n' "$description" >"$body_file"
fi
[ -f "$body_file" ] || die "description file not found: $body_file"

# Startup fetch: see git_fetch_retry (defined below) for why it retries.
for fetch_try in 1 2 3 4 5; do
  git fetch origin >/dev/null && break
  [ "$fetch_try" -lt 5 ] || die "could not fetch origin"
  sleep "${PUBLISHER_FETCH_RETRY_S:-2}"
done

resolve_branch() {
  local ref="$1"

  if git show-ref --verify --quiet "refs/heads/$ref"; then
    printf '%s\n' "$ref"
    return 0
  fi

  if git show-ref --verify --quiet "refs/remotes/origin/$ref"; then
    git branch --track "$ref" "origin/$ref" >/dev/null 2>&1 || true
    printf '%s\n' "$ref"
    return 0
  fi

  if git rev-parse --verify --quiet "$ref^{commit}" >/dev/null; then
    local sha short local_matches remote_matches
    sha="$(git rev-parse "$ref^{commit}")"
    short="$(git rev-parse --short "$sha")"

    local_matches="$(git for-each-ref refs/heads/wp \
      --format='%(objectname) %(refname:short)' |
      awk -v sha="$sha" '$1 == sha { print $2 }')"
    remote_matches="$(git for-each-ref refs/remotes/origin/wp \
      --format='%(objectname) %(refname:short)' |
      awk -v sha="$sha" '$1 == sha { sub("^origin/", "", $2); print $2 }')"

    if [ "$(printf '%s\n' "$local_matches" | sed '/^$/d' | wc -l | tr -d ' ')" = "1" ]; then
      printf '%s\n' "$local_matches"
      return 0
    fi

    if [ "$(printf '%s\n' "$remote_matches" | sed '/^$/d' | wc -l | tr -d ' ')" = "1" ]; then
      local match="$remote_matches"
      if ! git show-ref --verify --quiet "refs/heads/$match"; then
        git branch --track "$match" "origin/$match" >/dev/null 2>&1 || true
      fi
      printf '%s\n' "$match"
      return 0
    fi

    local synthetic="wp/scripted-merge-$short"
    if git show-ref --verify --quiet "refs/heads/$synthetic"; then
      [ "$(git rev-parse "$synthetic")" = "$sha" ] ||
        die "synthetic branch $synthetic exists at a different commit"
    else
      git branch "$synthetic" "$sha"
    fi
    printf '%s\n' "$synthetic"
    return 0
  fi

  return 1
}

head_branch="$(resolve_branch "$target")" ||
  die "target does not resolve to a local branch, origin branch, or commit: $target"

head_sha="$(git rev-parse "$head_branch")"
git push --force-with-lease -u origin "refs/heads/$head_branch:refs/heads/$head_branch"

existing_pr="$(gh pr list --head "$head_branch" --state open --json number --jq '.[0].number // empty')"
if [ -n "$existing_pr" ]; then
  pr_number="$existing_pr"
else
  pr_url="$(gh pr create --base main --head "$head_branch" --title "$title" --body-file "$body_file")"
  pr_number="$(printf '%s\n' "$pr_url" | sed -n 's#.*/pull/\([0-9][0-9]*\).*#\1#p' | tail -1)"
fi
[ -n "$pr_number" ] || die "could not determine PR number"

printf 'PR #%s created or found for %s @ %s\n' "$pr_number" "$head_branch" "$head_sha"

merge_pr() {
  gh pr merge "$pr_number" \
    --admin \
    --squash \
    --match-head-commit "$head_sha" \
    --subject "$title" \
    --body-file "$body_file" \
    "$@"
}

# ── PART 2 (SRC-ATTEST): FRESH MERGE-RESULT AUTHORIZATION ────────────────────
#
# What this delivers, stated exactly — @architect ruling dec_50fdjy68gm01j.
# Read the boundary before trusting the guarantee.
#
#   1. UNCONDITIONAL. Old CI is never authorization. EVERY publish -- doc-only
#      and normal alike -- reconstructs the candidate on a freshly fetched
#      origin/main and runs origin/main's trusted checker immediately before
#      merge. This is what closes #885's stale-CI-authorization defect.
#
#   2. CONDITIONAL IDENTITY. "The tree we checked is the tree GitHub landed" is
#      true only within ADR-0003's exclusive-publisher model, and only because
#      all sanctioned merge attempts share ONE enforced critical section. That
#      is the lock below. Without it the claim has no support at all.
#
#   3. ⛔ RESIDUAL BOUNDARY -- NOT CLOSED, AND WE DO NOT CLAIM IT IS.
#      `gh pr merge --match-head-commit` pins the PR HEAD. GitHub exposes NO
#      base-SHA compare-and-swap. So an OUT-OF-BAND writer -- anything merging
#      outside this script -- can still move `main` inside the final API
#      round-trip, and the landed tree will not be the checked tree.
#      Step 4 narrows that window from the CI-poll duration (minutes) to one
#      round-trip. It does not eliminate it.
#      ⇒ "Closes #885's stale-CI authorization defect" is TRUE.
#        "Eliminates every final-round-trip race" is FALSE. Do not write it.
#
#   4. DETECTOR, NOT ROLLBACK. After the merge, compare the landed tree OID
#      against the synthetic checked tree OID and re-run the checker on what
#      actually landed. A mismatch or a red result is a loud publisher failure
#      that FREEZES further publication for diagnosis.
#      ⛔ NEVER auto-revert `main`. An automatic revert of a merge someone else
#        may already have built on is worse than the defect it responds to.
#
# ★ Why the dependency is enforced rather than documented: the previous version
#   of this gate was correct *because* the publisher happened to be serialized,
#   and nothing recorded that. That is the F13 finding, and it recurred one
#   layer up when the SRC-ATTEST frame asserted the identity claim outright. A
#   load-bearing precondition that lives only in prose is not a precondition --
#   it is a hope. So: acquire a real lock, or fail closed.

publisher_state_dir() {
  git rev-parse --path-format=absolute --git-common-dir 2>/dev/null ||
    die "publisher gate: cannot resolve the shared Git directory"
}

# Two publishers may run at once (PUBLISHER_LOCK_WAIT_S), and only the merge
# critical section is locked. So another publisher's fetch can hold the
# origin/main ref lock for a moment, and a single failed fetch is not yet a
# real failure: a failed post-merge fetch freezes publication fleet-wide
# (verify_landed_tree). Retry before giving up. PUBLISHER_FETCH_RETRY_S is the
# pause between the five attempts (default 2).
git_fetch_retry() {
  local i pause="${PUBLISHER_FETCH_RETRY_S:-2}"
  for i in 1 2 3 4 5; do
    git fetch "$@" && return 0
    [ "$i" -lt 5 ] && sleep "$pause"
  done
  return 1
}

# ⚠ The lock MUST live in the COMMON git dir, not a per-worktree path. This
#   repository is checked out as ~70 linked worktrees that share one object
#   store; a per-worktree lock file would be a different file for every agent
#   and would therefore never contend -- a lock that always succeeds, which is
#   indistinguishable from no lock at all until the day it matters.
acquire_merge_lock() {
  need_cmd flock
  local common_dir
  common_dir="$(publisher_state_dir)"
  # Two publishers may run at once (PARALLEL-PUBLISH, operator 2026-12-08), so
  # a contended lock WAITS for the other publish's critical section, which is
  # short (fetch, build, classify, merge, verify), rather than failing.
  local lock_wait="${PUBLISHER_LOCK_WAIT_S:-900}"
  case "$lock_wait" in ''|*[!0-9]*)
    die "PUBLISHER_LOCK_WAIT_S must be a whole number of seconds" ;;
  esac
  exec 8>"$common_dir/ken-publisher-merge.lock"
  flock -w "$lock_wait" 8 || die "publisher gate: another merge critical section is active.

Only one publish may hold the fetch -> check -> merge -> verify window at a
time; that mutual exclusion is the ONLY reason the checked tree is the landed
tree. Waited ${lock_wait}s for the other publish to finish. Re-run once it has.
Do not bypass."
}

# Closing the descriptor releases the flock. Used only when the tested-base
# check sends the publish back to wait for CI, so that a re-triggered run's
# wait does not hold the critical section other publishes need.
release_merge_lock() {
  exec 8>&- 2>/dev/null || true
}

freeze_marker_path() {
  printf '%s/ken-publisher-FROZEN\n' "$(publisher_state_dir)"
}

refuse_if_frozen() {
  local marker
  marker="$(freeze_marker_path)"
  if [ -f "$marker" ]; then
    die "publisher gate: PUBLICATION IS FROZEN -- a previous publish failed its
post-merge verification and further publishing is blocked pending diagnosis.

$(cat "$marker")

Diagnose the landed state on origin/main first. Clear the freeze deliberately,
by hand, once you understand what happened:
  rm $marker"
  fi
}

# ⛔ FAILURE TO PERSIST THE FREEZE MUST NOT BE SWALLOWED (@librarian QA).
#    This ended `|| true`. With the marker path unwritable, the function
#    returned 0, no marker existed, and the NEXT publish proceeded normally --
#    while every caller's message said publication was frozen. The artifact
#    promises persistent state; a write that did not happen cannot be reported
#    as success, least of all by the function whose entire job is that write.
#    ⇒ verify the marker EXISTS and is non-empty, and say so loudly if not.
#      There is nothing to fall back to: if the freeze cannot be persisted, the
#      only true statement is that this invocation failed and subsequent
#      publication is NOT frozen. Say that instead of claiming it is.
freeze_publication() {
  local marker
  marker="$(freeze_marker_path)"

  # ⛔ GUARD THE WRITE EXPLICITLY -- @architect. The previous version ran the
  #    redirect as a bare command under the script's `set -e`. A failed redirect
  #    therefore aborted the shell AT THE PRINTF: before this function's own
  #    `-s` check, before its diagnosis, and before the CALLER's die(). The
  #    operator saw an exit code and nothing else, on the one path whose entire
  #    job is to say something.
  #
  #    ⚠ And the probe missed it by `if`-wrapping the call, which puts the body
  #    in a condition context and SUPPRESSES `set -e` inside it -- so the probe
  #    exercised a different execution mode from production and reported the
  #    diagnosis firing when in production it could not. **A probe must call the
  #    function the way the caller does; the calling context is part of the
  #    behaviour under test.**
  #
  #    With the write guarded here, this function behaves identically whether or
  #    not a caller wraps it -- which is the property that makes it testable at
  #    all.
  if ! printf '%s\n' "$1" >"$marker" 2>/dev/null || [ ! -s "$marker" ]; then
    printf '%s\n' "
⛔⛔ PUBLICATION FREEZE COULD NOT BE PERSISTED at: $marker

The condition that triggered the freeze STILL HAPPENED, and the freeze that was
supposed to block the next publish DOES NOT EXIST. Subsequent publishes will
NOT be stopped. Do not read any later 'frozen' message as protection.

  reason: $1

Freeze publication BY HAND before anything else runs." >&2
    return 1
  fi
  return 0
}

gate_wt=""
checked_base=""
checked_tree_oid=""

release_gate_worktree() {
  if [ -n "$gate_wt" ]; then
    git worktree remove --force "$gate_wt" >/dev/null 2>&1 || true
    rm -rf "$gate_wt" >/dev/null 2>&1 || true
    gate_wt=""
  fi
}

# F12: CHAIN the pre-existing EXIT trap, never clobber it. Bash EXIT traps are
# single-slot; an earlier version overwrote `trap cleanup EXIT` and leaked
# $tmpdir on every run.
cleanup_gate() {
  release_gate_worktree
  cleanup
}
trap cleanup_gate EXIT

# Build the exact squash result on current origin/main and run origin/main's
# checker against it. Sets $checked_base and $checked_tree_oid.
build_and_check_merge_result() {
  # F13: guard the fetch. A silently stale origin/main makes the gate evaluate
  # one base while GitHub squashes onto another -- the F10 split, one layer
  # down, with no diff to review.
  git_fetch_retry origin main --quiet ||
    die "publisher gate: CANNOT EVALUATE -- could not refresh origin/main.

The gate must compare against the base the merge will actually land on."

  checked_base="$(git rev-parse origin/main)"

  gate_wt="$(mktemp -d -t ken-pubgate-XXXXXX)"
  git worktree add --detach "$gate_wt" "$checked_base" >/dev/null 2>&1 ||
    die "publisher gate: could not create a worktree at origin/main"

  # The probe commit uses the repository's default identity; who authored it
  # does not matter (operator, 2026-10-27). Setting one here wrote it into the
  # shared .git/config, which every worktree then committed under.

  # ⛔ `git merge --squash` STAGES without COMMITTING, so HEAD would still be
  #    origin/main and a checker that compares a recorded revision against HEAD
  #    -- a commit -- would not see the candidate's content at all. Caught once
  #    by this gate's own three-outcome falsification: the red probe returned
  #    PERMIT. Without the commit the whole mechanism silently degrades into
  #    "is origin/main currently green?", which is NOT what it claims.
  #    `--no-verify` because repo hooks regenerate tracked files, which would
  #    contaminate the very tree under test.
  # ⛔ SEPARATE the two failures. An earlier version ran merge and commit in one
  #    `&&` chain under a single diagnosis naming only the merge. A commit that
  #    failed for its OWN reasons -- no configured author identity being the
  #    live one, since this repo sets user.email per-repo and not globally --
  #    then reported "the candidate needs rebasing onto current origin/main",
  #    which is FALSE and sends the ring to rebase a branch that is fine.
  #    Measured, not imagined: it is how the row 9-11 probe harness first failed,
  #    and the misdiagnosis was convincing enough to survive two readings.
  ( cd "$gate_wt" && git merge --squash "$head_sha" >/dev/null 2>&1 ) ||
    die "publisher gate: CANNOT EVALUATE -- $head_sha does not merge cleanly onto origin/main.

This is NOT a currency-gate failure and re-running any generator will not help.
The candidate needs rebasing onto current origin/main."

  ( cd "$gate_wt" &&
      git commit --no-verify -q -m "publisher gate: merge-result probe" >/dev/null 2>&1 ) ||
    die "publisher gate: CANNOT EVALUATE -- the merge-result probe COMMIT failed.

$head_sha merges onto origin/main cleanly; the failure is in committing the
staged result inside the scratch worktree. This is an environment fault in the
publisher, NOT a defect in the candidate -- do NOT rebase it. Check that the
scratch worktree is writable and that git can create a commit there."

  # Capture the tree BEFORE the F11 overwrite below, so $checked_tree_oid is the
  # true merge result and is comparable with what GitHub lands.
  checked_tree_oid="$(git -C "$gate_wt" rev-parse 'HEAD^{tree}')"

  # REMOVED 2026-07-26 (operator): the library currency gate no longer runs here.
  #
  #   "no remove it. it's just friction. we can generate such a document at
  #    version release points. Including it as a CI-type system induces coupling
  #    that causes just the sort of slowdown and waffling that we're dealing
  #    with now."
  #
  # The ledger keys on the WHOLE-FILE blob OID, so any edit to a cited source
  # invalidated it -- including edits that cannot falsify any library claim.
  # Both recorded firings were spurious: a prose-only preamble edit in
  # SPEC-ALIGN-A1, and a `## Index` -> `## Contents` heading rename. Each cost a
  # full re-validation round on the publish path.
  #
  # `scripts/gen-source-attestations.sh` and `scripts/gen-doc-status.sh` are
  # KEPT -- run them to produce the ledger at version release points. What is
  # gone is the coupling of that document to every merge.
}

# Step 4: re-read origin/main after the check. If the base moved while we were
# evaluating, the result we just cleared is not the result that would land, so
# reconstruct against the new base.
fresh_result_gate() {
  local attempt=0
  while :; do
    build_and_check_merge_result

    git_fetch_retry origin main --quiet ||
      die "publisher gate: CANNOT EVALUATE -- could not re-read origin/main before merging."

    if [ "$(git rev-parse origin/main)" = "$checked_base" ]; then
      printf 'Publisher gate: merge result of %s onto %s built cleanly; base unchanged.\n' \
        "$head_sha" "$(git rev-parse --short "$checked_base")"
      return 0
    fi

    attempt=$((attempt + 1))
    if [ "$attempt" -ge 3 ]; then
      die "publisher gate: origin/main advanced during 3 consecutive evaluations.

The base is moving faster than the gate can evaluate it. Something else is
publishing concurrently -- which also means the lock above is not covering it.
Investigate before retrying."
    fi
    printf 'Publisher gate: origin/main advanced during evaluation; reconstructing (attempt %s).\n' \
      "$attempt"
    release_gate_worktree
  done
}

# ---------------------------------------------------------------------------
# TESTED-BASE GATE (operator, 2026-10-26). No CI runs on the landed tree
# after publication (operator, 2026-12-13), so this gate is the check. Normally a
# green PR run authorizes only THIS merge: a merge commit whose first parent is
# the origin/main tip we are about to merge onto and whose second parent is the
# routed head. The stale-base disjoint gate below handles the exception.
#
# Each run records that commit in its `ci-tested-tree` artifact
# (scripts/ci-tested-merge.py, recorded from the checked-out HEAD). This reads
# the PR's latest run of the CI workflow for the routed head and sets:
#
#   tested_state   current | stale | pending
#   tested_run_id  the run it read
#   tested_base    the first parent that run tested (current and stale only)
#
# FAILS CLOSED: every lookup that cannot produce an answer dies, which never
# merges. A red, cancelled or record-less latest run, a record that does not
# name this run, PR and head, a record GitHub's own view of the merge commit
# contradicts, a tested tree that is not the merge result we built, or a PR
# head that is not the routed SHA all stop the publish. Only `current` merges.
#
# Must run after fresh_result_gate, inside the lock: $1 is $checked_base and
# $2 is $checked_tree_oid.
# ---------------------------------------------------------------------------
tested_state=""
tested_run_id=""
tested_base=""
tested_tree=""

list_ci_runs_for_head() {
  gh api "repos/{owner}/{repo}/actions/workflows/ci.yml/runs?event=pull_request&head_sha=$head_sha&per_page=50" |
    jq -c --arg sha "$head_sha" --arg branch "$head_branch" --argjson pr "$pr_number" '
      [.workflow_runs[]?
       | select(.event == "pull_request"
                and .head_sha == $sha
                and .head_branch == $branch
                and .path == ".github/workflows/ci.yml"
                and .head_repository.full_name == .repository.full_name
                and ((.pull_requests | length) == 0
                     or any(.pull_requests[]; .number == $pr)))]
      | sort_by(.id)'
}

classify_tested_run() {
  local want_base="$1" want_tree="$2"
  local runs latest status conclusion pr_head dir rec mode api_view rec_view
  tested_state=""
  tested_run_id=""
  tested_base=""
  tested_tree=""

  pr_head="$(gh pr view "$pr_number" --json headRefOid,state \
    --jq 'select(.state == "OPEN") | .headRefOid')" ||
    die "publisher gate: CANNOT DETERMINE the tested base -- could not read PR #$pr_number. Not merging."
  [ "$pr_head" = "$head_sha" ] ||
    die "publisher gate: PR #$pr_number head is '${pr_head:-<not open>}', not the routed $head_sha. Not merging."

  runs="$(list_ci_runs_for_head)" ||
    die "publisher gate: CANNOT DETERMINE the tested base -- could not list CI runs for $head_sha. Not merging."
  latest="$(printf '%s\n' "$runs" | jq -c 'last // empty')" ||
    die "publisher gate: CANNOT DETERMINE the tested base -- unreadable CI run list. Not merging."
  [ -n "$latest" ] ||
    die "publisher gate: no CI run of PR #$pr_number exists for $head_sha. Not merging."

  tested_run_id="$(printf '%s\n' "$latest" | jq -r '.id')"
  status="$(printf '%s\n' "$latest" | jq -r '.status')"
  conclusion="$(printf '%s\n' "$latest" | jq -r '.conclusion')"
  case "$tested_run_id" in ''|*[!0-9]*)
    die "publisher gate: CANNOT DETERMINE the tested base -- malformed run id. Not merging." ;;
  esac

  if [ "$status" != completed ]; then
    tested_state=pending
    return 0
  fi
  [ "$conclusion" = success ] ||
    die "publisher gate: the latest CI run $tested_run_id of PR #$pr_number concluded '$conclusion', not success. Not merging."

  dir="$tmpdir/tested-$tested_run_id"
  rm -rf "$dir"
  gh run download "$tested_run_id" -n ci-tested-tree -D "$dir" >/dev/null 2>&1 ||
    die "publisher gate: CANNOT DETERMINE the tested base -- run $tested_run_id has no readable ci-tested-tree artifact. Not merging.

A run that predates scripts/ci-tested-merge.py, or whose record step failed,
cannot authorize a merge. Close and reopen the PR to get a run that records it."
  rec="$dir/record.json"
  [ -f "$rec" ] ||
    die "publisher gate: CANNOT DETERMINE the tested base -- run $tested_run_id's artifact holds no record.json. Not merging."

  jq -e --argjson run "$tested_run_id" --argjson pr "$pr_number" --arg head "$head_sha" '
      .schema == 2
      and .event == "pull_request"
      and .run_id == $run
      and .pr_number == $pr
      and .head_sha == $head
      and .merge_head_sha == $head
      and (.sha | test("^[0-9a-f]{40}$"))
      and (.base_sha | test("^[0-9a-f]{40}$"))
      and (.tree | test("^[0-9a-f]{40}$"))' "$rec" >/dev/null 2>&1 ||
    die "publisher gate: CANNOT DETERMINE the tested base -- run $tested_run_id's record does not name this run, PR #$pr_number and head $head_sha as a two-parent merge. Not merging."

  # Cross-check the record against GitHub's own view of the merge commit, so
  # the gate does not rest on one artifact alone.
  rec_view="$(jq -r '[.tree, .base_sha, .merge_head_sha] | join(" ")' "$rec")"
  api_view="$(gh api "repos/{owner}/{repo}/commits/$(jq -r '.sha' "$rec")" \
    --jq '[.commit.tree.sha, (.parents | map(.sha) | join(" "))] | join(" ")')" ||
    die "publisher gate: CANNOT DETERMINE the tested base -- could not read the tested merge commit from GitHub. Not merging."
  [ "$api_view" = "$rec_view" ] ||
    die "publisher gate: run $tested_run_id's record ($rec_view) disagrees with GitHub's merge commit ($api_view). Not merging."

  tested_base="$(jq -r '.base_sha' "$rec")"
  tested_tree="$(jq -r '.tree' "$rec")"
  mode="$(jq -r '.mode' "$rec")"
  if [ "$tested_base" != "$want_base" ]; then
    tested_state=stale
    return 0
  fi
  [ "$(jq -r '.tree' "$rec")" = "$want_tree" ] ||
    die "publisher gate: run $tested_run_id tested base $want_base and head $head_sha, but its tree $(jq -r '.tree' "$rec") is not the merge result built here ($want_tree). Not merging."
  printf 'Publisher gate: CI run %s (mode %s) tested merge of %s onto current origin/main %s.\n' \
    "$tested_run_id" "$mode" "$head_sha" "$want_base"
  tested_state=current
}

# ---------------------------------------------------------------------------
# STALE-BASE DISJOINT MERGE (PARALLEL-PUBLISH, operator 2026-12-08).
#
#   "given the way that we segregate work between teams, I think the risk of
#    post-merge semantic conflicts is low. let's try parallelizing CI and
#    re-evaluate when we hit a defect that was caused by a semantic mismatch
#    that only occurs in the main branch."
#
# A green run on a base that main has since moved past may still authorize the
# merge when nothing that landed in between touches what the candidate
# touches. Returns 0 only when ALL of these hold, and sets $disjoint_detail
# either way:
#
#   1. PUBLISHER_DISJOINT_MERGE is not 0 (the revert-to-serial switch);
#   2. the tested base is an ancestor of the current origin/main;
#   3. the tree that run tested is the merge of the routed head onto the
#      tested base, recomputed here (the stale run tested THIS candidate);
#   4. the paths changed tested_base..origin/main and the candidate's own
#      paths (merge-base..head) do not intersect;
#   5. neither side touches a workspace-wide input: root Cargo files, the
#      toolchain pin, .cargo/, .github/, or the CI selector implementation.
#      Selector/read-audit inventories are checked by recomputing and comparing
#      the selected groups on the tested and current merge trees below.
#
# The caller has already built the merge result on the current origin/main
# under the lock (fresh_result_gate), so the squash is known to apply cleanly.
#
# ACCEPTED RESIDUAL, by the operator's decision: path-disjoint changes can
# still interact semantically (a caller on main of an API the candidate changes
# in another file). No CI runs on main after landing to check that
# combination. The squash body records the use of this path so a main-only defect
# can be traced to it; such a defect is the trigger to set
# PUBLISHER_DISJOINT_MERGE=0 and return to serial retesting.
# ---------------------------------------------------------------------------
disjoint_detail=""
DISJOINT_GLOBAL_PATHS_RE='(^|/)(Cargo\.toml|Cargo\.lock)$|^(rust-toolchain(\.toml)?|\.cargo/|\.github/|scripts/(ci_group_selection\.py|ci-changed-paths\.py|ci_audit_exclusions\.py|ci_read_sets\.py|ci_shard_lanes\.py|ci_workspace_duration_basis\.py|ci_workspace_timings\.py|ci-z3-relevant\.py|ci-strip-catalog\.py|ci-doc-only\.py))'
# Any entry under the read-set fragment directory counts, not only *.tsv: the
# loader refuses a misnamed fragment, so recomputing selection fails closed.
DISJOINT_SELECTOR_INVENTORIES_RE='^scripts/(ci-read-sets|ci-workspace-consumers|ci-read-audit-untraced)\.tsv$|^scripts/ci-read-sets\.d/'

selector_groups_cover() {
  python3 - "$1" "$2" <<'PY'
import json
import sys


def load(path):
    with open(path, encoding="utf-8") as stream:
        selection = json.load(stream)
    required = {"targets", "pools", "parity", "write", "z3", "matrix"}
    if not isinstance(selection, dict) or not required <= selection.keys():
        raise ValueError("selector output lacks required fields")
    targets = selection["targets"]
    if targets is not None and not isinstance(targets, dict):
        raise ValueError("selector targets are malformed")
    if isinstance(targets, dict) and any(v not in {"all", "catalog"} for v in targets.values()):
        raise ValueError("selector target scope is malformed")
    if not isinstance(selection["matrix"], dict) or not isinstance(
            selection["matrix"].get("include"), list):
        raise ValueError("selector matrix is malformed")
    for seat in selection["matrix"]["include"]:
        if not isinstance(seat, dict) or not isinstance(seat.get("lane"), str):
            raise ValueError("selector matrix seat is malformed")
        if not isinstance(seat.get("pool"), str):
            raise ValueError("selector matrix pool is malformed")
        if not isinstance(seat.get("catalog_part", 0), int):
            raise ValueError("selector catalog part is malformed")
        if seat.get("catalog_part", 0) and not isinstance(seat.get("catalog_parts"), int):
            raise ValueError("selector catalog partition count is malformed")
    return selection


try:
    tested, merged = map(load, sys.argv[1:])
    old, new = tested["targets"], merged["targets"]
    missing = []
    if old is not None:
        if new is None:
            missing.append("all targets")
        else:
            for target, scope in new.items():
                old_scope = old.get(target)
                if old_scope is None or (scope == "all" and old_scope != "all"):
                    missing.append(target)
    for key in ("parity", "z3"):
        if merged[key] and not tested[key]:
            missing.append(key)
    if not isinstance(tested["write"], list) or not isinstance(merged["write"], list):
        raise ValueError("selector write groups are malformed")
    missing.extend(sorted(set(merged["write"]) - set(tested["write"])))
    if not isinstance(tested["pools"], list) or not isinstance(merged["pools"], list):
        raise ValueError("selector pools are malformed")
    missing.extend(sorted(set(merged["pools"]) - set(tested["pools"])))
    old_seats, new_seats = tested["matrix"]["include"], merged["matrix"]["include"]
    if new_seats and not old_seats:
        missing.append("test shards")
    old_lanes = {seat.get("lane") for seat in old_seats if isinstance(seat, dict)}
    new_lanes = {seat.get("lane") for seat in new_seats if isinstance(seat, dict)}
    missing.extend(sorted(str(lane) for lane in new_lanes - old_lanes))
    old_catalog_parts = max((seat.get("catalog_parts", 0) for seat in old_seats
                             if isinstance(seat, dict)), default=0)
    new_catalog_parts = max((seat.get("catalog_parts", 0) for seat in new_seats
                             if isinstance(seat, dict)), default=0)
    if new_catalog_parts > old_catalog_parts:
        missing.append("additional catalog-unit shards")
except (OSError, ValueError, TypeError, json.JSONDecodeError) as exc:
    print(f"selector coverage unavailable: {exc}")
    sys.exit(2)

if missing:
    print("uncovered merged CI groups: " + ", ".join(sorted(set(missing))))
    sys.exit(1)
print("tested CI groups cover merged tree")
PY
}

selector_groups_for_tree() {
  local root="$1" base="$2" merge="$3" output="$4" paths="$5" metadata="$6"
  ( cd "$root" && set -o pipefail &&
    git -c core.quotePath=true diff --name-only --no-renames "$base" "$merge" |
      python3 scripts/ci-changed-paths.py > "$paths" ) || return 1
  if ! ( cd "$root" && cargo metadata --format-version 1 --no-deps --offline > "$metadata" ); then
    printf 'null\n' > "$metadata"
  fi
  ( cd "$root" && PR_BASE="$base" python3 scripts/ci_group_selection.py \
      "$paths" "$metadata" > "$output" )
}

stale_base_disjoint() {
  local tested="$1" current="$2" tree="$3"
  local recomputed main_paths cand_base cand_paths overlap global inventories
  local selector_tmp tested_commit current_tree current_commit tested_wt current_wt
  local tested_selection current_selection coverage
  disjoint_detail=""

  if [ "${PUBLISHER_DISJOINT_MERGE:-1}" = 0 ]; then
    disjoint_detail="disjoint merge disabled (PUBLISHER_DISJOINT_MERGE=0)"
    return 1
  fi
  if ! git cat-file -e "$tested^{commit}" 2>/dev/null ||
     ! git merge-base --is-ancestor "$tested" "$current" 2>/dev/null; then
    disjoint_detail="tested base $tested is not an ancestor of origin/main $current"
    return 1
  fi
  if ! recomputed="$(git merge-tree --write-tree "$tested" "$head_sha" 2>/dev/null)" ||
     [ "$recomputed" != "$tree" ]; then
    disjoint_detail="the tested tree $tree is not the merge of $head_sha onto $tested"
    return 1
  fi
  main_paths="$(git diff --name-only --no-renames "$tested" "$current" | sort -u)" &&
    cand_base="$(git merge-base "$head_sha" "$current")" &&
    cand_paths="$(git diff --name-only --no-renames "$cand_base" "$head_sha" | sort -u)" || {
      disjoint_detail="could not list the changed paths"
      return 1
    }
  global="$(printf '%s\n%s\n' "$main_paths" "$cand_paths" |
    grep -E "$DISJOINT_GLOBAL_PATHS_RE" | sort -u | head -5 | tr '\n' ' ')"
  if [ -n "$global" ]; then
    disjoint_detail="a workspace-wide build path changed: $global"
    return 1
  fi
  overlap="$(comm -12 <(printf '%s\n' "$main_paths") <(printf '%s\n' "$cand_paths") |
    sed '/^$/d' | head -5 | tr '\n' ' ')"
  if [ -n "$overlap" ]; then
    disjoint_detail="paths changed on both main and the candidate: $overlap"
    return 1
  fi

  inventories="$(printf '%s\n%s\n' "$main_paths" "$cand_paths" |
    grep -E "$DISJOINT_SELECTOR_INVENTORIES_RE" | sort -u)"
  if [ -n "$inventories" ]; then
    selector_tmp="$(mktemp -d -t ken-pubselect-XXXXXX)" || {
      disjoint_detail="could not allocate selector-comparison scratch space"
      return 1
    }
    tested_commit="$(git commit-tree "$tree" -p "$tested" -p "$head_sha" 2>/dev/null)" || {
      rm -rf "$selector_tmp"
      disjoint_detail="could not materialize the tested merge tree for CI selection"
      return 1
    }
    current_tree="$(git merge-tree --write-tree "$current" "$head_sha" 2>/dev/null)" || {
      rm -rf "$selector_tmp"
      disjoint_detail="could not reconstruct the current merge tree for CI selection"
      return 1
    }
    current_commit="$(git commit-tree "$current_tree" -p "$current" -p "$head_sha" 2>/dev/null)" || {
      rm -rf "$selector_tmp"
      disjoint_detail="could not materialize the current merge tree for CI selection"
      return 1
    }
    tested_wt="$selector_tmp/tested"
    current_wt="$selector_tmp/current"
    if ! git worktree add --detach "$tested_wt" "$tested_commit" >/dev/null 2>&1 ||
       ! git worktree add --detach "$current_wt" "$current_commit" >/dev/null 2>&1; then
      git worktree remove --force "$tested_wt" >/dev/null 2>&1 || true
      git worktree remove --force "$current_wt" >/dev/null 2>&1 || true
      rm -rf "$selector_tmp"
      disjoint_detail="could not create selector-comparison worktrees"
      return 1
    fi
    tested_selection="$selector_tmp/tested-selection.json"
    current_selection="$selector_tmp/current-selection.json"
    if ! selector_groups_for_tree "$tested_wt" "$tested" "$tested_commit" \
         "$tested_selection" "$selector_tmp/tested-paths.json" "$selector_tmp/tested-metadata.json" ||
       ! selector_groups_for_tree "$current_wt" "$current" "$current_commit" \
         "$current_selection" "$selector_tmp/current-paths.json" "$selector_tmp/current-metadata.json"; then
      git worktree remove --force "$tested_wt" >/dev/null 2>&1 || true
      git worktree remove --force "$current_wt" >/dev/null 2>&1 || true
      rm -rf "$selector_tmp"
      disjoint_detail="could not recompute CI selection on both merge trees"
      return 1
    fi
    if coverage="$(selector_groups_cover "$tested_selection" "$current_selection")"; then
      git worktree remove --force "$tested_wt" >/dev/null 2>&1 || true
      git worktree remove --force "$current_wt" >/dev/null 2>&1 || true
      rm -rf "$selector_tmp"
      disjoint_detail="$(printf '%s\n' "$main_paths" | sed '/^$/d' | wc -l | tr -d ' ') path(s) changed on main; $coverage"
      return 0
    fi
    git worktree remove --force "$tested_wt" >/dev/null 2>&1 || true
    git worktree remove --force "$current_wt" >/dev/null 2>&1 || true
    rm -rf "$selector_tmp"
    disjoint_detail="selector inventories changed CI selection: $coverage"
    return 1
  fi

  disjoint_detail="$(printf '%s\n' "$main_paths" | sed '/^$/d' | wc -l | tr -d ' ') path(s) changed on main since the tested base; none is the candidate's"
  return 0
}

# A PR's test merge ref can lag after open/reopen. Do not spend a CI run on
# that stale ref: read the API's merge_commit_sha and its first parent against a
# freshly fetched origin/main before waiting on CI.
PUBLISHER_MERGE_REF_POLLS="${PUBLISHER_MERGE_REF_POLLS:-20}"
PUBLISHER_MERGE_REF_POLL_S="${PUBLISHER_MERGE_REF_POLL_S:-15}"
pr_merge_sha=""
pr_merge_parent=""
pr_merge_main=""

wait_for_current_pr_merge_ref() {
  local attempt=0 merge_ref first_parent
  case "$PUBLISHER_MERGE_REF_POLLS" in ''|*[!0-9]*|0)
    die "PUBLISHER_MERGE_REF_POLLS must be a positive whole number" ;;
  esac
  case "$PUBLISHER_MERGE_REF_POLL_S" in ''|*[!0-9]*)
    die "PUBLISHER_MERGE_REF_POLL_S must be a whole number" ;;
  esac

  while [ "$attempt" -lt "$PUBLISHER_MERGE_REF_POLLS" ]; do
    attempt=$((attempt + 1))
    if ! git_fetch_retry origin main --quiet; then
      pr_merge_sha=""
      pr_merge_parent=""
      pr_merge_main="unreadable"
      printf 'Publisher gate: could not refresh origin/main while checking PR #%s merge ref (%s of %s).\n' \
        "$pr_number" "$attempt" "$PUBLISHER_MERGE_REF_POLLS" >&2
    else
      pr_merge_main="$(git rev-parse origin/main)" ||
        die "publisher gate: could not resolve freshly fetched origin/main."
      merge_ref="$(gh api "repos/{owner}/{repo}/pulls/$pr_number" \
        --jq '.merge_commit_sha // empty' 2>/dev/null)" || merge_ref=""
      case "$merge_ref" in
        *[!0-9a-f]*|'') pr_merge_sha="" ;;
        *)
          if [ "${#merge_ref}" -eq 40 ]; then pr_merge_sha="$merge_ref"; else pr_merge_sha=""; fi
          ;;
      esac
      pr_merge_parent=""
      if [ -n "$pr_merge_sha" ]; then
        first_parent="$(gh api "repos/{owner}/{repo}/commits/$pr_merge_sha" \
          --jq '.parents[0].sha // empty' 2>/dev/null)" || first_parent=""
        case "$first_parent" in
          *[!0-9a-f]*|'') pr_merge_parent="" ;;
          *)
            if [ "${#first_parent}" -eq 40 ]; then pr_merge_parent="$first_parent"; fi
            ;;
        esac
      fi
      if [ -n "$pr_merge_parent" ] && [ "$pr_merge_parent" = "$pr_merge_main" ]; then
        printf 'Publisher gate: PR #%s merge ref %s has first parent current origin/main %s.\n' \
          "$pr_number" "$pr_merge_sha" "$pr_merge_main"
        return 0
      fi
      printf 'Publisher gate: PR #%s merge ref first parent %s does not match current origin/main %s (%s of %s).\n' \
        "$pr_number" "${pr_merge_parent:-<unavailable>}" "$pr_merge_main" \
        "$attempt" "$PUBLISHER_MERGE_REF_POLLS" >&2
    fi
    [ "$attempt" -lt "$PUBLISHER_MERGE_REF_POLLS" ] || break
    sleep "$PUBLISHER_MERGE_REF_POLL_S"
  done
  return 1
}

# Re-trigger CI on a moved base. `gh run rerun` is refused (COORDINATION
# §12a) and would retest the stale merge ref anyway. Reopen until GitHub exposes
# a merge ref based on freshly fetched origin/main, then wait for the new run.
retrigger_ci_by_reopen() {
  local stale_run="$1" waited=0 newest
  : "${retriggers:=0}"
  : "${max_retriggers:=${PUBLISHER_MAX_CI_RETRIGGERS:-3}}"
  while :; do
    retriggers=$((retriggers + 1))
    if [ "$retriggers" -gt "$max_retriggers" ]; then
      die "publisher gate: PR #$pr_number merge ref remained stale after $max_retriggers close/reopen retries.

Latest merge ref $pr_merge_sha has first parent ${pr_merge_parent:-<unavailable>};
current origin/main is $pr_merge_main. Not merging or waiting on CI until the
PR merge ref can be refreshed."
    fi
    gh pr close "$pr_number" >/dev/null ||
      die "publisher gate: could not close PR #$pr_number to re-trigger CI."
    gh pr reopen "$pr_number" >/dev/null ||
      die "publisher gate: PR #$pr_number was CLOSED to re-trigger CI and could NOT be reopened.
Reopen it by hand: gh pr reopen $pr_number"
    if wait_for_current_pr_merge_ref; then break; fi
    printf 'Publisher gate: PR #%s merge ref stayed stale; reopening again (%s of %s).\n' \
      "$pr_number" "$retriggers" "$max_retriggers"
  done

  while :; do
    newest="$(list_ci_runs_for_head | jq -r 'map(.id) | max // 0')" || newest=0
    case "$newest" in ''|*[!0-9]*) newest=0 ;; esac
    if [ "$newest" -gt "$stale_run" ]; then
      printf 'Publisher gate: re-triggered CI run %s for PR #%s.\n' "$newest" "$pr_number"
      return 0
    fi
    [ "$waited" -lt 300 ] ||
      die "publisher gate: no new CI run appeared within 300s of reopening PR #$pr_number."
    sleep 15
    waited=$((waited + 15))
  done
}

# A re-route of an unchanged SHA pushes nothing, so GitHub starts no run and
# the PR's latest run is the one that already finished red. Polling would read
# that old red as this attempt's result (PR #5020, run 40651051812). Start one
# fresh run instead, before the first wait. A green or still-running latest run
# is left alone; the main loop handles a green run on a moved base.
retrigger_if_latest_run_red() {
  local latest run_id status conclusion
  latest="$(list_ci_runs_for_head | jq -c 'last // empty')" ||
    die "publisher gate: could not list CI runs for $head_sha. Not merging."
  [ -n "$latest" ] || return 0
  run_id="$(printf '%s\n' "$latest" | jq -r '.id')"
  status="$(printf '%s\n' "$latest" | jq -r '.status')"
  conclusion="$(printf '%s\n' "$latest" | jq -r '.conclusion')"
  case "$run_id" in ''|*[!0-9]*)
    die "publisher gate: malformed CI run id for $head_sha. Not merging." ;;
  esac
  [ "$status" = completed ] || return 0
  [ "$conclusion" = success ] && return 0
  printf 'Publisher gate: latest CI run %s of PR #%s for unchanged head %s concluded %s; re-triggering a fresh run.\n' \
    "$run_id" "$pr_number" "$head_sha" "$conclusion"
  retrigger_ci_by_reopen "$run_id"
}

# Checks attach to the commit, not to a run. When a reopen starts a second CI
# run, the superseded run's cancelled checks stay on the head and read as a
# failure on every later poll of that SHA. Drop the checks that belong to an
# older ci.yml run for this head; checks from the latest run and from other
# workflows are kept. If the runs cannot be listed, nothing is dropped, so the
# poll fails closed as before. classify_tested_run still requires the latest
# run to be green before anything merges.
drop_superseded_run_checks() {
  local checks_json="$1" runs older filtered
  runs="$(list_ci_runs_for_head 2>/dev/null)" &&
    older="$(printf '%s\n' "$runs" | jq -c '[.[:-1][] | .id | tostring]' 2>/dev/null)" &&
    [ -n "$older" ] || { printf '%s\n' "$checks_json"; return 0; }
  filtered="$(printf '%s\n' "$checks_json" | jq -c --argjson older "$older" '
      [.[] | select(
        ((((.link // "") | capture("/actions/runs/(?<id>[0-9]+)/") | .id) // "") as $id
         | $older | index($id)) == null)]' 2>/dev/null)" &&
    [ -n "$filtered" ] || { printf '%s\n' "$checks_json"; return 0; }
  printf '%s\n' "$filtered"
}

# A check can read pending after its workflow run has finished. On PR #5441
# (2026-11-22), GitHub left run 45015302548's "build + test" check-run at
# status in_progress with conclusion success after the run had completed
# green. wait_for_green_checks polled it for 90 minutes and the publisher
# exited without a landing or a red.
#
# Reads the run behind each pending check, from the check's Actions link, and
# prints one answer:
#   running             a pending check has no Actions run link, or its run
#                       is still going, or the run cannot be read. This is a
#                       genuine wait.
#   finished            every pending check belongs to a run that completed
#                       with success.
#   failed <conclusion> a pending check belongs to a run that completed with
#                       any other conclusion.
# `finished` only ends the poll. classify_tested_run still decides whether the
# latest green run authorizes the merge, so this cannot merge on its own.
pending_check_runs_state() {
  local checks_json="$1" ids id view
  ids="$(printf '%s\n' "$checks_json" | jq -r '
      [.[] | select(.bucket == "pending")
       | ([(.link // "") | capture("/actions/runs/(?<id>[0-9]+)/") | .id]
          | first // "none")]
      | unique | .[]' 2>/dev/null)" || { printf 'running\n'; return 0; }
  [ -n "$ids" ] || { printf 'running\n'; return 0; }
  for id in $ids; do
    [ "$id" != none ] || { printf 'running\n'; return 0; }
    view="$(gh api "repos/{owner}/{repo}/actions/runs/$id" \
      --jq '"\(.status) \(.conclusion)"' 2>/dev/null)" ||
      { printf 'running\n'; return 0; }
    case "$view" in
      "completed success") ;;
      completed\ *) printf 'failed %s\n' "${view#completed }"; return 0 ;;
      *) printf 'running\n'; return 0 ;;
    esac
  done
  printf 'finished\n'
}

# Polls of a stuck check (above) to see before the wait ends. At 15s a poll,
# four is a minute's grace for GitHub's check roll-up to catch up with a run
# that has just finished.
STUCK_CHECK_POLLS="${PUBLISHER_STUCK_CHECK_POLLS:-4}"

# After a short first wait, CI may not have posted any check yet, and
# `gh pr checks` then exits 1 with "no checks reported" (or lists none). Polls
# of that state
# to see before giving up: at 15s a poll, forty is ten minutes.
NO_CHECKS_POLLS="${PUBLISHER_NO_CHECKS_POLLS:-40}"

# Poll the PR's checks until none is pending. Dies on any failing or cancelled
# check of the latest CI run or of another workflow, after printing the failing
# jobs' logs (drop_superseded_run_checks). A check that stays pending
# after its run has completed green ends the wait (pending_check_runs_state).
# A PR with no checks yet is polled again, up to NO_CHECKS_POLLS times.
wait_for_green_checks() {
  local checks_json checks_status checks_err pending_count failing failing_count
  local run_state stuck_polls=0 no_checks_polls=0 err_file
  while :; do
    refresh_gh_token
    err_file="$(mktemp)"
    set +e
    checks_json="$(gh pr checks "$pr_number" --json name,bucket,state,link 2>"$err_file")"
    checks_status=$?
    set -e
    checks_err="$(cat "$err_file")"
    rm -f "$err_file"
    if { [ "$checks_status" -ne 0 ] && [ "$checks_status" -ne 8 ] &&
           grep -q 'no checks reported' <<<"$checks_err"; } ||
       { [ "$checks_status" -eq 0 ] &&
           [ "$(printf '%s\n' "$checks_json" | jq 'length' 2>/dev/null)" = 0 ]; }; then
      no_checks_polls=$((no_checks_polls + 1))
      [ "$no_checks_polls" -lt "$NO_CHECKS_POLLS" ] ||
        die "PR #$pr_number has no CI checks after $no_checks_polls polls; CI did not start. Not merging."
      printf 'PR #%s has no checks yet; polling again in 15s.\n' "$pr_number"
      sleep 15
      continue
    fi
    if [ "$checks_status" -ne 0 ] && [ "$checks_status" -ne 8 ]; then
      printf '%s\n' "$checks_err" >&2
      die "could not read checks for PR #$pr_number"
    fi
    checks_json="$(drop_superseded_run_checks "$checks_json")"

    pending_count="$(printf '%s\n' "$checks_json" |
      jq '[.[] | select(.bucket == "pending")] | length')"
    failing="$(printf '%s\n' "$checks_json" |
      jq '[.[] | select(.bucket == "fail" or .bucket == "cancel")]')"
    failing_count="$(printf '%s\n' "$failing" | jq 'length')"

    if [ "$failing_count" -gt 0 ]; then
      printf '%s\n' "$failing" | jq -r '.[] | "- \(.name): \(.bucket) \(.link)"' >&2
      # Two job URLs and no cause stalls the diagnosis on a human with credentials.
      # Non-fatal by construction: we still die on the original condition below.
      report_failing_job_logs "$failing" || true
      die "PR #$pr_number has failing checks"
    fi

    if [ "$pending_count" -eq 0 ]; then
      return 0
    fi

    run_state="$(pending_check_runs_state "$checks_json")"
    case "$run_state" in
      finished)
        stuck_polls=$((stuck_polls + 1))
        if [ "$stuck_polls" -ge "$STUCK_CHECK_POLLS" ]; then
          printf 'PR #%s: %s check(s) still read pending, but every CI run they belong to completed with success (%s polls); ending the wait. The tested-base gate decides the merge.\n' \
            "$pr_number" "$pending_count" "$stuck_polls"
          return 0
        fi
        ;;
      failed\ *)
        die "PR #$pr_number has a check still pending whose CI run concluded '${run_state#failed }'."
        ;;
      *)
        stuck_polls=0
        ;;
    esac

    printf 'PR #%s checks still pending (%s); polling again in 15s.\n' "$pr_number" "$pending_count"
    sleep 15
  done
}

# A pull_request run tests the merge ref GitHub held when it dispatched the
# run (GITHUB_SHA), not the one the API reports later. A reopen while the ref
# is stale, or a PR opened while it is stale, starts a run against the old base
# even when the next poll of the API already shows the fresh ref
# (evt_2hj60rcpadv6y). Waiting on that run spends a full CI cycle on a result
# classify_tested_run will then call stale.
#
# So read what the latest run tested, from the ci-tested-tree record its first
# job uploads, and compare its first parent with the fresh merge ref's first
# parent ($pr_merge_parent, set by wait_for_current_pr_merge_ref). Returns 1
# only when a still-running latest run has a readable record of another base;
# the caller then reopens for a run of the fresh ref. Sets dispatched_run_id
# and dispatched_base.
#
# This decides only which run the publisher waits on. classify_tested_run reads
# the same record after the run completes and stays the merge authority. So
# every case this cannot decide returns 0 and waits as before:
#   - no run yet: wait_for_green_checks already polls a PR with no checks;
#   - a completed run: waiting costs nothing, and a green run on an older base
#     may still merge through stale_base_disjoint;
#   - no readable record after PUBLISHER_TESTED_REF_POLLS polls, taken
#     PUBLISHER_MERGE_REF_POLL_S apart (five minutes by default), for example
#     a run that failed before recording: the CI wait reports the red.
PUBLISHER_TESTED_REF_POLLS="${PUBLISHER_TESTED_REF_POLLS:-20}"
dispatched_run_id=""
dispatched_base=""

latest_run_tests_fresh_ref() {
  local attempt=0 latest status dir
  dispatched_run_id=""
  dispatched_base=""
  case "$PUBLISHER_TESTED_REF_POLLS" in ''|*[!0-9]*|0)
    die "PUBLISHER_TESTED_REF_POLLS must be a positive whole number" ;;
  esac

  while [ "$attempt" -lt "$PUBLISHER_TESTED_REF_POLLS" ]; do
    attempt=$((attempt + 1))
    latest="$(list_ci_runs_for_head 2>/dev/null | jq -c 'last // empty' 2>/dev/null)" || latest=""
    [ -n "$latest" ] || return 0
    dispatched_run_id="$(printf '%s\n' "$latest" | jq -r '.id')"
    status="$(printf '%s\n' "$latest" | jq -r '.status')"
    case "$dispatched_run_id" in ''|*[!0-9]*) dispatched_run_id=""; return 0 ;; esac
    [ "$status" != completed ] || return 0

    dir="$(mktemp -d)" || dir=""
    if [ -n "$dir" ] &&
       gh run download "$dispatched_run_id" -n ci-tested-tree -D "$dir" >/dev/null 2>&1 &&
       dispatched_base="$(jq -er --argjson run "$dispatched_run_id" --argjson pr "$pr_number" \
         --arg head "$head_sha" '
           select(.run_id == $run and .pr_number == $pr and .head_sha == $head
                  and (.base_sha | test("^[0-9a-f]{40}$")))
           | .base_sha' "$dir/record.json" 2>/dev/null)"; then
      rm -rf "$dir"
      if [ "$dispatched_base" = "$pr_merge_parent" ]; then
        printf 'Publisher gate: CI run %s tested first parent %s, as the fresh merge ref has.\n' \
          "$dispatched_run_id" "$dispatched_base"
        return 0
      fi
      return 1
    fi
    [ -z "$dir" ] || rm -rf "$dir"
    dispatched_base=""
    [ "$attempt" -lt "$PUBLISHER_TESTED_REF_POLLS" ] || break
    sleep "$PUBLISHER_MERGE_REF_POLL_S"
  done
  printf 'Publisher gate: no readable tested-tree record for CI run %s after %s polls; waiting on it. classify_tested_run decides the merge.\n' \
    "$dispatched_run_id" "$PUBLISHER_TESTED_REF_POLLS" >&2
  return 0
}

# A stale PR merge ref is detected and retriggered before the first CI wait,
# and again after every close/reopen. A running CI run dispatched against an
# older merge ref is retriggered too (latest_run_tests_fresh_ref). The
# post-run artifact gate remains the authority for which CI result may
# authorize a merge.
wait_for_pr_ci() {
  local wait_seconds="$1" latest_run
  while :; do
    if ! wait_for_current_pr_merge_ref; then
      printf 'Publisher gate: stale or unavailable PR merge ref detected before the CI wait; requesting a fresh ref.\n' >&2
      latest_run="$(list_ci_runs_for_head 2>/dev/null | jq -r 'map(.id) | max // 0')" || latest_run=0
      case "$latest_run" in ''|*[!0-9]*) latest_run=0 ;; esac
      retrigger_ci_by_reopen "$latest_run"
      continue
    fi
    latest_run_tests_fresh_ref && break
    printf 'Publisher gate: CI run %s is testing first parent %s, but the fresh merge ref has %s; reopening for a run of the fresh ref.\n' \
      "$dispatched_run_id" "$dispatched_base" "$pr_merge_parent" >&2
    retrigger_ci_by_reopen "$dispatched_run_id"
  done
  printf 'Waiting %ss before polling PR #%s checks.\n' "$wait_seconds" "$pr_number"
  sleep "$wait_seconds"
  wait_for_green_checks
}

# Clause 4: the detector. Runs AFTER the merge, still holding the lock.
# ⛔ TERMINAL REPORTING MUST BE CONDITIONAL ON PERSISTENCE -- @architect.
#    Every caller used to run `freeze_publication ... || true` and then die()
#    with text asserting "Publication is now FROZEN ... clear the freeze by
#    hand." When the marker could not be written, the SAME output said both
#    "Subsequent publishes will NOT be stopped" AND "Publication is now FROZEN".
#    The second is false, and it is the one an operator acts on.
#
#    ⚠ Probe 12c could not see this because it substituted `echo
#    REACHED_DIE_POINT` for the real caller's terminal diagnosis -- a probe that
#    replaces the thing under test cannot observe the thing under test. Fourth
#    instance today of a probe passing by supplying the condition it was meant
#    to detect.
#
#    ⇒ ONE exit point for every freeze alarm, and the protection claim is made
#      only when the protection actually exists.
freeze_and_alarm() {
  local marker_reason="$1" alarm_body="$2"
  if freeze_publication "$marker_reason"; then
    die "$alarm_body

Publication is now FROZEN. Diagnose before publishing again, then clear it
deliberately, by hand."
  fi
  die "$alarm_body

⛔ AND THE FREEZE DID NOT PERSIST. Publication is **NOT** frozen and the next
publish will proceed unblocked -- see the diagnosis above. There is nothing
protecting main right now. Freeze by hand before anything else runs."
}

verify_landed_tree() {
  git_fetch_retry origin main --quiet || {
    freeze_and_alarm \
      "Could not fetch origin/main after merging PR #$pr_number ($head_sha). Landed state UNVERIFIED." \
      "publisher gate: merged PR #$pr_number but could NOT verify the landed tree."
  }

  local landed_tree
  landed_tree="$(git rev-parse 'origin/main^{tree}')"

  if [ "$landed_tree" != "$checked_tree_oid" ]; then
    freeze_and_alarm \
      "PR #$pr_number ($head_sha) landed tree $landed_tree but the checked tree was $checked_tree_oid. origin/main moved inside the final round-trip -- an out-of-band writer, or a second publish path outside the lock." \
      "PUBLISHER ALARM: PR #$pr_number merged, but the LANDED TREE IS NOT THE
CHECKED TREE.

  checked: $checked_tree_oid
  landed:  $landed_tree

This is the residual boundary in clause 3 -- something moved origin/main inside
the final API round-trip. The merge HAS happened and is NOT being reverted:
an automatic revert of a commit others may already have built on is worse than
the defect."
  fi

  # Redundant BY CONSTRUCTION when the OIDs match -- identical tree, identical
  # checker, identical result. It is here deliberately anyway: it is the check
  # on the OID comparison ITSELF. If the comparison logic above is ever wrong,
  # this is what still catches a red main.
  release_gate_worktree
  gate_wt="$(mktemp -d -t ken-pubverify-XXXXXX)"

  # ⛔ FAILS OPEN -- @librarian QA. This was one condition:
  #      if worktree_add && ! checker; then alarm; fi
  #    A FAILED `worktree add` makes the whole condition false, so the alarm is
  #    SKIPPED and control falls through to the success message -- claiming the
  #    checker is green on a checker THAT NEVER RAN. Proved by wrapping only
  #    `git worktree add`: verify_landed_tree returned 0 and printed the green
  #    sentence, after a merge.
  #
  #    This is the SAME fail-open default the runtime ring hit today in the
  #    visibility walk: a step that cannot reach an answer returning the
  #    permissive one. "Cannot determine" is a THIRD outcome and it must fail.
  if ! git worktree add --detach "$gate_wt" origin/main >/dev/null 2>&1; then
    freeze_and_alarm \
      "PR #$pr_number ($head_sha) merged, but the post-merge verification worktree could not be created. The landed state was never checked." \
      "PUBLISHER ALARM: PR #$pr_number MERGED and the landed state is UNVERIFIED.

Could not create the verification worktree at origin/main, so the landed tree
was never compared with the checked tree. This is NOT evidence that main is
green -- it is the absence of evidence either way, after a merge that has
already happened.
Not reverting."
  fi

  # REMOVED 2026-07-26 (operator) -- see the note in build_and_check_merge_result.
  # The tree-OID match above is the post-merge verification; the currency ledger
  # is no longer coupled to merges.
  release_gate_worktree

  # ⛔ THIS SENTENCE USED TO CLAIM "and the currency checker is green on
  #    origin/main". The currency gate was REMOVED above on 2026-07-26, so from
  #    that moment the claim asserted a check THAT NO LONGER RAN -- on every
  #    publish, including `--doc-only` ones. Measured 2026-07-26: it printed
  #    green for PR #1031 and #1034 while #1031 was invalidating twelve
  #    attestations and a measured-token count.
  #
  #    ⭐ The removal was correct and is the operator's. What was wrong is that
  #    the OUTPUT was not removed with the check, so the publisher kept sourcing
  #    a guarantee it had stopped computing. A message is part of a gate's
  #    surface: deleting the check and leaving the sentence converts a real
  #    signal into a false one, which is worse than having neither.
  printf 'Post-merge verification: landed tree %s matches the checked tree. ⚠ No currency/attestation check ran (removed 2026-07-26) -- this says NOTHING about whether main is green.\n' \
    "$(git rev-parse --short 'origin/main^{tree}')"
}

# ---------------------------------------------------------------------------
# Keep the PRIMARY checkout current with main.
#
# The publisher runs inside the LIEUTENANT's worktree and merges to the REMOTE
# main, so the primary checkout at /workspaces/ken -- the one humans and `moot`
# read -- drifts behind origin/main after every merge. This advances it, and is
# called only AFTER verify_landed_tree has confirmed the landed tree (so it
# never runs while main is in an alarm state).
#
# ⛔ NON-FATAL BY CONSTRUCTION. The merge has already happened and is verified
#    by the time this runs; a sync failure must NEVER fail an already-succeeded
#    publish. Every path returns 0. Mirrors report_failing_job_logs's discipline
#    (see the `|| true` at its two call sites).
#
# ⛔ ROBUST TO A LOCAL moot.toml OVERRIDE. moot.toml is the version-controlled
#    launch profile, but a live reseat can sit UNCOMMITTED in the primary's
#    working tree for a window. A fast-forward that would overwrite a dirty
#    tracked file is refused by git; we let it refuse and skip (logged), never
#    clobber. Once the reseat is committed and lands, the tree is clean and the
#    sync resumes on its own on the next merge.
#
# ⛔ ONLY EVER FAST-FORWARDS branch `main`. If the primary is detached, on some
#    other branch, or carries local commits on main (HEAD not an ancestor of
#    origin/main), it is left untouched -- advancing it could discard work.
# ---------------------------------------------------------------------------
sync_primary_checkout() {
  local primary="/workspaces/ken"

  if [ ! -e "$primary/.git" ]; then
    printf 'primary-sync: %s is not a git checkout; skipping (non-fatal).\n' "$primary" >&2
    return 0
  fi

  if ! git -C "$primary" fetch origin main --quiet 2>/dev/null; then
    printf 'primary-sync: fetch of origin/main failed; skipping (non-fatal).\n' >&2
    return 0
  fi

  local primary_head origin_main primary_branch
  primary_head="$(git -C "$primary" rev-parse HEAD 2>/dev/null || true)"
  origin_main="$(git -C "$primary" rev-parse origin/main 2>/dev/null || true)"
  if [ -z "$primary_head" ] || [ -z "$origin_main" ]; then
    printf 'primary-sync: could not resolve HEAD/origin/main; skipping (non-fatal).\n' >&2
    return 0
  fi

  if [ "$primary_head" = "$origin_main" ]; then
    printf 'primary-sync: %s already at origin/main (%s).\n' \
      "$primary" "$(git -C "$primary" rev-parse --short HEAD 2>/dev/null || echo '?')"
    return 0
  fi

  primary_branch="$(git -C "$primary" symbolic-ref --quiet --short HEAD 2>/dev/null || true)"
  if [ "$primary_branch" != "main" ]; then
    printf 'primary-sync: %s is not on branch main (on: %s); skipping (non-fatal).\n' \
      "$primary" "${primary_branch:-detached}" >&2
    return 0
  fi

  if ! git -C "$primary" merge-base --is-ancestor "$primary_head" "$origin_main" 2>/dev/null; then
    printf 'primary-sync: %s HEAD is not an ancestor of origin/main (local commits on main?); skipping (non-fatal). Reconcile by hand.\n' \
      "$primary" >&2
    return 0
  fi

  local ff_err
  if ff_err="$(git -C "$primary" merge --ff-only origin/main 2>&1)"; then
    printf 'primary-sync: advanced %s to %s (ff-only).\n' \
      "$primary" "$(git -C "$primary" rev-parse --short HEAD 2>/dev/null || echo '?')"
  else
    printf 'primary-sync: ff-only advance refused (likely a dirty tracked file, e.g. an uncommitted moot.toml reseat); skipping (non-fatal). Reconcile by hand.\n  git said: %s\n' \
      "$ff_err" >&2
  fi
  return 0
}

refuse_if_frozen

if [ "$doc_only" -eq 1 ]; then
  # `--doc-only` merges with NO CI. That is the point of the flag, and it is
  # also why this path needs the guard MOST: a doc-only merge can redden `main`,
  # and without the guard it is structurally incapable of noticing that it did.
  #
  # Measured, 2026-07-22: `a5d3a13b` ("tracker: DOC-W1 closed") touched
  # `docs/program/issues/DOC-W1.md`, which three `library/` chapters cite as a
  # currency source. It merged clean because it never ran the gate it broke.
  # `main` sat red ~25 minutes and surfaced on the next `crates/` PR, where it
  # read as that PR's own failure.
  #
  # ★ The coupling is CITATION-DIRECTED, not path-directed. The doc and build
  #   tracks are concurrent on the premise that one touches `library/` and the
  #   other `crates/`. True of file paths, FALSE of evidence:
  #   `library/manifest.toml` cites `crates/` and `docs/program/` files, so
  #   either side can invalidate the other's claim without sharing a path.
  acquire_merge_lock
  # ⛔ RE-CHECK THE FREEZE HERE, not only at startup -- @librarian QA.
  #    The startup `refuse_if_frozen` runs BEFORE the lock and, on the normal
  #    path, before a minutes-long wait for CI. Another publisher's alarm can
  #    freeze publication inside that window: this invocation passed the startup
  #    check, waits, acquires the now-released lock, and merges into a state
  #    someone else has already declared unsafe. Proved to the merge boundary.
  #    The freeze is only meaningful if it is read INSIDE the lock, immediately
  #    before evaluating and merging.
  refuse_if_frozen
  refresh_gh_token
  fresh_result_gate
  merge_pr
  printf 'Doc-only PR #%s merge command succeeded.\n' "$pr_number"
  verify_landed_tree
  sync_primary_checkout || true
  exit 0
fi

gh pr merge "$pr_number" --disable-auto >/dev/null 2>&1 || true

max_retriggers="${PUBLISHER_MAX_CI_RETRIGGERS:-3}"
retriggers=0
if [ -n "$existing_pr" ]; then
  retrigger_if_latest_run_red
fi

# A short first wait, then polling. CI's earliest jobs fail within minutes,
# and wait_for_green_checks stops on the first failing check, so a red run is
# reported promptly. A first wait sized from a full run (about an hour) held
# every red candidate that long before anyone saw it. Polling a run that is
# still going costs only polls.
wait_seconds="${PUBLISHER_FIRST_WAIT_S:-60}"
case "$wait_seconds" in ''|*[!0-9]*)
  die "PUBLISHER_FIRST_WAIT_S must be a whole number of seconds" ;;
esac

poll_wait="$wait_seconds"

while :; do
  wait_for_pr_ci "$poll_wait"

  # ⛔ GREEN CI IS NOT AUTHORIZATION. This is the whole point of SRC-ATTEST
  #   Part 2, and the normal path needs it MORE than `--doc-only` does, not
  #   less: this path just spent minutes polling, and `main` can advance many
  #   times inside that window. The checks that passed attest to a merge
  #   result computed when the run STARTED.
  #
  #   #885, measured: a PR's green check formed against a base with zero
  #   citations; `main` then gained those citations; the PR merged on the old
  #   green and left `main` red. Nothing in the PR changed — the base did.
  #
  #   So re-derive the merge result on a freshly fetched origin/main and run
  #   origin/main's checker on it, under the lock, immediately before merging.
  #   Then require a green run for that base and head (classify_tested_run),
  #   unless the stale-base disjoint gate below permits the older base. No CI
  #   runs on main after landing.
  acquire_merge_lock
  # ⛔ RE-CHECK THE FREEZE HERE, not only at startup -- @librarian QA.
  #    The startup `refuse_if_frozen` runs BEFORE the lock and, on the normal
  #    path, before a minutes-long wait for CI. Another publisher's alarm can
  #    freeze publication inside that window: this invocation passed the startup
  #    check, waits, acquires the now-released lock, and merges into a state
  #    someone else has already declared unsafe. Proved to the merge boundary.
  #    The freeze is only meaningful if it is read INSIDE the lock, immediately
  #    before evaluating and merging.
  refuse_if_frozen
  refresh_gh_token
  fresh_result_gate
  classify_tested_run "$checked_base" "$checked_tree_oid"
  if [ "$tested_state" = current ]; then
    merge_pr
    printf 'PR #%s checks passed and merge command succeeded.\n' "$pr_number"
    verify_landed_tree
    sync_primary_checkout || true
    exit 0
  fi

  if [ "$tested_state" = stale ]; then
    if stale_base_disjoint "$tested_base" "$checked_base" "$tested_tree"; then
      printf 'Publisher gate: stale-base disjoint merge -- CI run %s tested base %s; origin/main is %s; %s.\n' \
        "$tested_run_id" "$tested_base" "$checked_base" "$disjoint_detail"
      # Recorded in the squash body so a main-only defect can be traced to the
      # merge that took this path (git log --grep 'stale-base disjoint merge').
      # Copy first: $body_file may be the caller's own --description-file.
      cp "$body_file" "$tmpdir/pr-body-disjoint.md" && body_file="$tmpdir/pr-body-disjoint.md"
      printf '\nPublisher: stale-base disjoint merge. CI run %s tested base %s;\nlanded on %s. %s.\n' \
        "$tested_run_id" "$tested_base" "$checked_base" "$disjoint_detail" >>"$body_file"
      merge_pr
      printf 'PR #%s merge command succeeded (stale-base disjoint merge).\n' "$pr_number"
      verify_landed_tree
      sync_primary_checkout || true
      exit 0
    fi
    printf 'Publisher gate: no disjoint merge -- %s.\n' "$disjoint_detail"
  fi

  # Not mergeable yet: leave the critical section before any further wait.
  release_gate_worktree
  release_merge_lock

  if [ "$tested_state" = pending ]; then
    printf 'Publisher gate: CI run %s of PR #%s has not completed; waiting.\n' \
      "$tested_run_id" "$pr_number"
    poll_wait=15
    continue
  fi

  # stale: the green run tested a base that is no longer origin/main.
  printf 'Publisher gate: CI run %s tested base %s but origin/main is %s; re-triggering CI (%s of %s).\n' \
    "$tested_run_id" "$tested_base" "$checked_base" "$((retriggers + 1))" "$max_retriggers"
  refresh_gh_token
  retrigger_ci_by_reopen "$tested_run_id"
  poll_wait="$wait_seconds"
done
