---
id: RT-NATIVE-ONE-FUNCTION-OF-SORT-IS-TOO-LARGE
title: "The native build of sort ends in Cranelift: one of its functions is larger than the register allocator takes"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LINES-TAKEN-WITH-THE-PLAN-OF-SORT]
blocks: []
github: null
origin: "foundation-implementer evt_gcg2xcfmz8xp, 2027-01-02: where sort stops once its plan reaches the loop. Operator 2026-12-31: clear the common native refusals before linux ABI 2. Steward-framed the same day."
---

# No function of `sort` is too large

## Objective

`examples/sort` builds natively, unchanged, and equals `ken run`.

## Fixed inputs

- **The refusal,** in the first try of the build, after 4,549 s on a loaded machine
  (about half an hour of processor time) and with 1.9 GB: "function u2:1007 is too
  large for Cranelift register allocation". Log:
  `/workspaces/ken/tmp/fi-sort-ev/sort_first_try.log`.
- **The limit:** about 2^20 values in one function
  (`RT-NATIVE-DEFINE-CODE-TOO-LARGE-CAPACITY`). It is Cranelift's and stays.
- **Cuts of `sort` up to `arrange` build,** with 1,060 functions and 25 MB. So the
  function is likely in what follows, the job.
- **Not known:** which function it is, what fills it, and whether a try without kept
  procedures would end differently.
- **The same refusal had two causes before:** in `env` a pure text was written out at
  every call, in `mv` the work after each match was compiled up to 24 times along
  one path. Both are repaired. The size profile used there is in
  `/workspaces/ken/tmp/research-size.GXSG/` (`README.txt`, `prof.sh`).
- **Two packages in work may take part of it:**
  `RT-NATIVE-A-LET-COPIES-WHAT-FOLLOWS-IT` and
  `RT-NATIVE-A-TABLE-IS-COMPILED-WHERE-IT-IS-USED`.
- **Rows against a native `sort`:** `/workspaces/ken/tmp/fi-sort-ev/rows.py PROGRAM`
  runs 1,293 of the 1,298 rows in seconds.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, before code.** The function by name, what fills it with its share of the
  instructions, and a small program whose function grows in the same way go to the
  Architect.
- **AC-1.** `examples/sort`, unchanged, builds and equals `ken run` in the rows of
  `cat_coreutils_sort.rs` that need no clock. Time, memory and size are in the
  handoff.
- **AC-2.** A row on the small program holds how its largest function grows. It is
  red without the repair.
- **AC-3, added 2027-01-02.** No example that builds today takes clearly longer or
  more memory. The first repair failed here: with UNION-103's compiler `factor`
  takes 6 s of processor time and 158 MiB; with the repair it had not ended after
  100 s and held more than 560 MiB. `factor`, `kv_service` and `datagram_probe` are
  compared with the compiler of the base; times and peaks stand in the handoff.
- **No program that builds today is refused.** CI is green.

## Stop

- The cause is that of one of the two packages in work: report it, and only what they
  leave stays here.
- After the repair a further refusal shows that has another cause.
- A build of `sort` needs more than 6 GB.

Checks: 6 fired: one build of `sort` was run to this refusal, with one profile, and
only its first try. 4 fired: the log, the profile and the row script are on disk.

## Ruled 2027-01-02

- **The first cause** (`evt_1krrdnh1kg139`): a nested pattern with a field behind it
  makes the rest of a bind go into each arm. Every arm binds all its fields first.
  The same repair carries `LANG-NATIVE-NESTED-PATTERN-ARM-UNDER-A-BIND` and
  `LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD`. It lands when the small
  programs are right, whether or not `sort` builds by then.
- **A second form that multiplies** (`evt_7qadm7nkb8xhw`): a step that is decided at
  run time and only answers in both arms. Six such steps grow the largest function
  from 32,584 to 417,064 octets. It is looked at only if `sort` is still too large.
