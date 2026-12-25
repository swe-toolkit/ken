---
id: CI-READ-AUDIT-OPAQUE-CONTEXT
title: "When the CI read audit stops on an opaque record, the trace it keeps is cut before that record, so the cause cannot be found and the next red is a rerun again. Print the records that decide the case"
status: merged
owner: verify
size: S
tier: T2
gate: none
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-13: the Verify ring owns CI capacity. Red on PR 6365, run 51256567097, all 1395 tests passed. Steward-framed 2026-12-23."
---

# The audit shows what it stopped on

## Objective

When `scripts/ci_read_audit.py` raises "audit inconclusive (opaque record)
without known group exit", the job log holds what is needed to say whether
the record could have hidden a read.

## Fixed inputs

- **The red:** job `158328634922`, test
  `ken-cli::dasm_c2_observation_artifact_identity`, record
  `18901 ???( <unfinished ...>`. After the two landed repairs, `48c04e1b2` and
  `fa0d56e03`, this is a case neither covers.
- **The evidence is lost.** The kept trace is the first 8 MiB, 52,836 lines.
  It has no line for thread 18901 and no opaque record. A copy is in
  `/workspaces/ken/tmp/read-audit-opaque-51256567097/`. Three of the four reds
  in `CI-READ-AUDIT-OPAQUE-UNGROUPED` lost theirs the same way.
- **The error has two sources with one text:** the thread's group is unknown,
  or the group is known and nothing discharged the record by the end.
- **Cost:** each red repeats a full CI run.

## Deliverable

On this error the audit prints which of the two sources raised it, the
thread's group, and the raw records of that group from shortly before the
record to its last reap, up to a fixed count. What the audit accepts or
refuses does not change.

## Acceptance

- **AC-1.** A fixture for each source in `scripts/test-ci-read-audit.py`
  checks the printed source, the group and the records.
- **AC-2.** A fixture with a trace longer than the kept size still prints the
  records.
- **AC-3.** Every existing accept and refuse row is unchanged.

## Stop

- It needs a change to a workflow file.

Checks: 6 fired: searched the whole kept trace for the thread and for any
opaque record; neither is there.
