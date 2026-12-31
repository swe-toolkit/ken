---
id: CI-READ-AUDIT-TWO-OPAQUE-THREADS-AT-AN-EXEC
title: "The read audit of CI fails a shard whose tests all pass when an exec ends two threads of its group that each left an opaque record"
status: active
owner: verify
size: S
tier: T2
gate: none
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-13: the Verify ring owns CI capacity. Red on PR 6605 (UNION-72), 2026-12-31, all 1,751 tests passed. Steward-framed the same day."
---

# Two opaque records at one exec

## Objective

`scripts/ci_read_audit.py` accepts the trace below. Each such red costs a full CI
run of 40 minutes.

## Fixed inputs

Job `163659408528`, test `ken-elaborator::r3_c2_source_mixed_branch`, group 44361:

```text
44361 execve("…/bin/rustfmt", …) <unfinished ...>
44363 ???( <unfinished ...>
44362 ???( <unfinished ...>
44365 +++ exited with 0 +++
44364 +++ exited with 0 +++
44363 +++ exited with 0 +++
44362 +++ exited with 0 +++
44361 <... execve resumed>)             = 0
```

- **The rule today** (`trace_events`, the arm for a successful exec): an entry is
  discharged if the exec was in flight at the entry, the entry's thread is reaped
  before the exec returns, and every record of the group between them is an exit
  reap. For 44363 the record of 44362 stands between them, so the rule fails.
- **The log and the audit's artifact:** `/workspaces/ken/tmp/stw-u72red.X6vX/`.
- The same test was red this way before (CI-READ-AUDIT-OPAQUE-UNGROUPED).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

Between an entry and the return of the exec, an opaque entry of another thread of the
group is allowed too, if that entry meets the same rule at the same exec. All of them
are discharged together, or none.

## Acceptance

- **AC-1.** A fixture with the records above in `scripts/test-ci-read-audit.py`
  passes, and one with three such threads. Both fail on the base.
- **AC-2.** These stay refused, each with its own fixture: the second thread is never
  reaped; it is reaped only after the exec has returned; it entered before the exec
  was in flight; it makes another call between the two; the exec fails.
- **AC-3.** Every existing row is unchanged. CI is green.
- **Mutation.** Without the condition on the second entry, a row of AC-2 is red.

## Stop

- It needs a change to a workflow file.

Checks: 2 fired: the refusal comes from the arm at the end of the trace, and the only
rule for an exec is the one quoted. 8 fired: the job's summary has 0 failed tests.
