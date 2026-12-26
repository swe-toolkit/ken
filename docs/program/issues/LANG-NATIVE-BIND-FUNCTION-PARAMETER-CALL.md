---
id: LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL
title: "Inside a recursive function, a host_bind whose first half calls the function's own parameter is refused by native-build, because the call is not recognised as one that performs its I/O"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-RECURSIVE-CALL-CLOSURE-WRITES-LOST, RT-NATIVE-FUNCTION-PARAMETER-FORWARDED]
blocks: []
github: null
origin: "Architect ruling evt_5nymvg6sf0vck (question c of RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION, thr_4qzb1q2qm9046). L1b. Steward-framed 2026-12-23."
---

# Binding a call of a function parameter builds natively

## Objective

`host_bind (step x) (λv. ...)` inside a recursive function, where `step` is
that function's own parameter, builds natively and equals `ken run`. This is
the ordinary shape of a loop that reads a file and hands each piece to a
caller's step.

## Fixed inputs

- **Programs:** the 28 in `/workspaces/ken/tmp/bind-parameter-call/`, and
  `w_rr_plain` in `/workspaces/ken/tmp/closure-argument-followups/`.
- **The refusals, rerun by the Steward on a compiler built from main:** `u3`
  stops with N0001, "a carried recursive hypothesis is an eliminated value, not
  a callable". `u5` stops with N0003, "a Var in value position is a
  value-producing position and a static worker binding has no value
  representation".
- **Cause:** such a call performs its I/O and answers with the result.
  `PerformedScrutinee` (`crates/ken-elaborator/src/erasure.rs`) recognises a
  call of a recursive I/O function there, but not a call of the parameter.
- **Reference:** `262ef7551da97caef4602a98b4cef84573de9604` on
  `architect/host-formal-call-ruled`, one commit on `92e82b5df`, one file,
  +50/-8. `host_formal_application` recognises the call, and
  `PerformedScrutinee::direct` counts binders on the way down.
- **Measured by the Architect on the reference:** `u3`, `u5`, `u6`, `u7` and 23
  more build and equal `ken run`; the 43 programs that built before still do.
  `g_brk` needs FORWARDED as well.

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch.

## Deliverable

The reference, on main after both dependencies have landed.

## Acceptance

- **AC-1.** All 28 programs build natively and equal `ken run`. `w_rr_plain`
  does too on its eight arguments, unless
  `RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION` has not landed. In that
  case the row goes to that package.
- **AC-2.** The programs that pass a parameter on to a second recursive
  function (`relay_*`, in `/workspaces/ken/tmp/language-closure-writes/c/`) are
  still refused by name. They belong to
  `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON`.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.d/` row.
- **Mutations.** The helper always answers no: `u3`, `u5` and `b_split` are
  refused again. The binder count in a match arm is left out: at least one of
  `g_field`, `g_nat` and `g_nest` goes red. Neither has been run yet.

## Stop

- A program builds and differs from `ken run`.
- A mutation stays green: report it to the Architect.

Checks: 4 fired: the reference was built and run by the Architect. 7 fired: `u3`
and `u5` were rerun on main's compiler and refuse as described.
