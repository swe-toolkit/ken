---
id: RT-NATIVE-PLANNER-REPEATED-WORK
title: "The native planner derives the same tables again for each closure-argument specialization and scans every occurrence for each worker, so wc takes minutes to plan. Derive each table once per plan"
status: merged
owner: language
size: M
tier: T2
gate: architect
depends_on: [RT-NATIVE-WC-BUILD-DOES-NOT-FINISH]
blocks: []
github: null
origin: "Measured by language-implementer in RT-NATIVE-WC-BUILD-DOES-NOT-FINISH; the Architect asked for a successor (evt_thr7mzwq4a9h). Steward-framed 2026-12-23."
---

# One derivation per plan

## Objective

A native build derives each planning table once, so that `wc` and `mv` take a
time like that of the other tools. Object files do not change.

## Fixed inputs (measured 2026-12-23 on main `638570e0c`)

- With one retry instead of dozens, `wc` still took 6.6 minutes and `mv` 18.6
  on a busy machine.
- **The dispositions.** `closure_argument_worker_disposition_refusal`
  (`planning/static_transition/closure_arguments.rs`) calls
  `closure_argument_template_overrides` for each specialization, and each call
  derives the body dispositions again. `mv` has 349 specializations, at about
  0.2 s each per attempt.
- **The occurrences.** `emission_source_origins`
  (`planning/static_transition/joins_traps.rs`) reads all occurrences for each
  worker: 12,052 reads of 36,368 occurrences in `mv`, 438 million visits. An
  index from owner to origins made that 334,000 and halved the time, 17 s to
  8 s.
- **The constructed constructors** (Adversary, 2026-12-26, on `e5dfb7bc7`).
  `constructor_is_ever_constructed` (`planning/static_transition/occurrences.rs`)
  reads the whole occurrence table for one constructor.
  `provably_dead_arm_body_containing` asks it for the arms of every match,
  again for each effect that is lowered. For two generated programs with
  several resources, remembering the answers cut the build from 165 to 100 and
  from 220 to 111 processor seconds, with the same `ken-entrypoint.o`. Since
  `d999261f8` it is asked far more often, and one of the two programs is
  planned and lowered twice in full; which join asks for that is not traced.
  Programs, profile and the measuring patch:
  `/workspaces/ken/tmp/adversary-scratch/dead-arm-scan-cost/`.
- **`wc`'s remainder is not located.** The same index cut its visits, but its
  plan still took 35 to 39 s.
- **`tree_mirror`, one of the four exit programs, needs this** (research,
  2026-12-26, `evt_7p7sjr0sttchs`). With one place written around, the whole
  program builds, in 4,146 s on a machine with two to three times more work
  than cores. The copy is
  `/workspaces/ken/tmp/research-defcase.z8bH/t2.ken`. Where its time goes is
  not measured.
- **The package check** is the third item, and `RT-CHECKED-PACKAGE-VALIDATE-ONCE`
  already frames it. Build both on one branch, with one Decision.
- Counters, scripts and notes: `/workspaces/ken/tmp/language-wc-build/`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

1. The three tables derived once per plan and read by every caller. For the
   third, that is the set of constructors that the program constructs.
2. What `tree_mirror`'s and `wc`'s remaining build time is spent on, and its
   repair if it is also a table derived more than once.

## Acceptance

- **AC-1.** For each repaired table, a row counts its derivations or visits at
  two program sizes. It fails if the count grows with the number of
  specializations or workers times the size of the program. Undoing each
  repair makes its own row fail.
- **AC-2.** The object files of `echo`, `col4`, `col8` and two other tools that
  build natively, named in the handoff, and of `k111.ken` and `k124.ken`, are
  byte-identical before and after.
- **AC-3.** The handoff gives the build times of `echo`, `wc`, `mv` and `k124.ken`
  before and after, taken in turn on the same machine, and the processor time
  of `tree_mirror`. CI is green.

## Stop

- A table changes between two of its readers. Report which one.

Checks: 3 fired: searched the issue files by mechanism; the package check was
already framed. 8 fired: time alone depends on the machine's load, so AC-1
counts work.
