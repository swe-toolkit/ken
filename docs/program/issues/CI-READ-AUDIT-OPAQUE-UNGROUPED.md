---
id: CI-READ-AUDIT-OPAQUE-UNGROUPED
title: "The CI read audit fails shards whose tests all pass when an unfinished opaque record from a known thread group is left undischarged at end of trace because its fatal-signal reap follows it. Discharge that case soundly so a green shard is not reddened"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-13: the Verify ring owns CI capacity. Measured on PR CI 2026-12-13..15. Steward-framed, 2026-12-15; objective corrected to the measured line-600 arm by the Architect's AC-0 ruling (thr_ga88kehh574r)."
---

# Opaque records discharged by a later fatal-signal reap

The WP ID is kept for thread continuity. The frame first named the
`group is None` arm; AC-0 measured a different arm, and this text states
the measured one.

## Objective

`scripts/ci_read_audit.py` `trace_events` raises
`audit inconclusive (opaque record) without known group exit` from two
arms. The `:522` arm fires on a `???` record whose group is unknown. The
`:600` arm fires at end of trace on the first `???( <unfinished ...>`
record from a known group that had no witness before it
(`group in killed_groups or group_exits[group] - {pid}`, the
CI-READ-AUDIT-OPAQUE-UNFINISHED-r2 rule, `2c9968e4c`). The one retained
failing trace reaches `:600`: the group is killed by a fatal signal and
the reaps that witness it follow the opaque record. Discharge that case
by the Architect's rule below so a shard whose tests all pass is not
failed by the audit alone. **The `:522` arm is untouched and stays
fail-closed.**

## Settled inputs

- **Measured.** Four shard reds in three days. In each one, nextest
  reports every test passed and the only error is this audit line:

  | run | job | test | pid |
  |---|---|---|---|
  | 49550203419 | 152562419622 | `ken-cli::mrc_4a1_feature_gate_artifact` | 19914 |
  | 49476971049 | 152312130636 | `ken-elaborator::r3_c2_source_mixed_branch` | 30281 |
  | 49476326174 | 152308972088 | `ken-cli::lang_elab_native_stack_depth` | 17176 |
  | 49298532197 | 151684727287 | `ken-cli::mrc_4a1_feature_gate_artifact` | 18709 |

  Each red costs a full PR rerun. The raw trace is uploaded as artifact
  `read-audit-workspace-<shard>`. Only run 49476326174 (pid 17176) is
  retained whole; it reaches `:600` with the group known. The other three
  uploads are cut by the 8 MiB evidence cap before the failing pid, so
  which arm they hit is unknown.
- **Rule.** The Architect's latest ruling in thr_ga88kehh574r governs;
  at framing that is evt_7jsmk2hbhf73k, which withdrew the first AC-0
  rule. Discharge `E = p ???( <unfinished ...>` in known group `g` only
  if: (a) `E` never resumes; (b) `p`'s next record is its own
  `+++ killed by SIG_X +++`; (c) every record of `g` from `E` through that
  reap is a `killed by SIG_X` reap; (d) before `E` the trace holds a
  delivery stop `G --- SIG_X {...} ---` with `G` in `g`, the same signal,
  not SIGKILL (a `stopped by` line does not qualify). Otherwise raise the
  existing error at end of trace. The three r2 pins stay unchanged and
  green. Widening any clause is an Architect question.
- **Coverage residual.** The rule is measured against one failing record.
  A later red with this message is triage of which arm, not a regression
  of this WP.
- **Fail-closed stays.** An opaque record that could hide an undeclared
  read must still fail the audit.

## Acceptance

- **AC-0 (met).** Evidence evt_7618hn3bgxdn9; ruling evt_6335yp4wre1ay.
- **AC-1.** Replaying the complete trace from run 49476326174 passes.
  Add its minimal excerpt (the CLONE_THREAD creation, `E`, and the reaps)
  as a fixture in `scripts/test-ci-read-audit.py`.
- **AC-2.** The refusal controls c1-c7 named in the governing ruling
  each raise the opaque-record error with nothing discharged, alongside
  the existing input-read-after-`E` control and the three r2 pins. The
  ruling's two mutations are run and recorded: dropping the signal-match
  conjunct turns c1, c3 and c4 green; dropping the SIGKILL exclusion
  leaves r2's own-SIGKILL pin red through (d).
- **AC-3.** `scripts/test-ci-read-audit.py` is green; full PR CI green.

## Stop

- AC-1 replay trips a clause, or a signal record does not reach
  `trace_events` on every path: stop and ask the Architect; do not widen.
- The repair needs a change to the CI workflow file rather than the audit
  script.
