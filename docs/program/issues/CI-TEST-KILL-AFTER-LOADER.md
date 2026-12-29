---
id: CI-TEST-KILL-AFTER-LOADER
title: "The read audit of CI refuses an unreadable record of a process that killed itself, and so reddens a shard whose tests all passed. Accept it"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-13: the Verify ring owns CI capacity. First form framed 2026-12-16 after PR #6138; it landed with 339b32ec6 (PR #6158). Amended 2026-12-29 in thr_5x8g9se7fzdk3."
---

# A worker that kills itself does not redden a green shard

## Objective

A shard whose tests all pass is not refused by the read audit because a process sent
SIGKILL to itself while another of its threads entered a system call.

## Fixed inputs (`evt_6wy1rfjjybbxa`)

- **The first form of this package is on main** since `339b32ec6`: a helper waits
  until a target has left the loader before a test kills it.
- **What still goes red.** Of 24 failed runs from 25 to 29 December, one has an
  unreadable record: run 52408069701, shard 4, in
  `lang_elab_worker_parent_death`. The worker found its parent gone and sent SIGKILL
  to its own process while a second thread started.
- **Why:** the audit accepts such a record only if the `kill` returned 0. A process
  that kills itself never gets a return value.
- **No wait repairs it.** For `already_dead_parent_…` the early death is what the
  test shows, and for the others nothing in `/proc` marks the start of a quiet phase
  (`evt_55rtrb8y1s24p`).

## Acceptance (`evt_3n6zzr16e5n2x`, `evt_5sk9dy90h40vh`)

- **The rule (Architect).** A SIGKILL to the sender's own process that was in flight
  at the unreadable entry counts as sent if it shows no result before the entry ends.
  Every other condition of the audit stays.
- **AC-1.** The trace of run 52408069701 is accepted, and refused without the rule.
- **AC-2.** The nine refusals that the ruling lists stay refused.
- **AC-3.** The rows that exist do not change. The rate for `already_dead_parent_…`
  is measured again and stated, not asserted.

## Known leftovers

- `px10_signal_child` and `cat_coreutils_timeout` send SIGKILL from the Ken program
  through a pidfd, which the audit does not count. Neither has been red for it.
- If the end of the entry is recorded before the end of the sender, the shard still
  goes red. None of 129 measured records had that order.
