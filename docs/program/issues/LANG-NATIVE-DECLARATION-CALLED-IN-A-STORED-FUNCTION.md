---
id: LANG-NATIVE-DECLARATION-CALLED-IN-A-STORED-FUNCTION
title: "A program that keeps a function in a data value is refused natively when that function calls a declaration of the program, though the same function written out builds"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-PLANNER-COUNTS-CONTAINER-RESULTS]
blocks: []
github: null
origin: "language-implementer evt_38s6bq1gpe4vv, point 3, and Architect evt_7hg1pmcx37fm9: a package of its own. The remainder of research's program i1. Steward-framed 2026-12-27."
---

# A stored function may call the program's functions

## Objective

A program that chooses at run time between two data values, each holding a
function, builds natively and equals `ken run`, also when such a function calls a
recursive declaration.

## Fixed inputs

- Programs `i1a` to `i1f` in `/workspaces/ken/tmp/language-counts/p/`. In `i1e`,
  `boxed n` answers `MkFn (λv. Suc v)` or `MkFn (λv. plus m v)`, and `total` takes
  the function out and folds a tree with it.
- On the compiler of `edb0fcdce` such a program builds when the stored function
  calls no declaration (`λv. Suc (Suc v)`) and is refused with N0003 when it calls
  one (`plus m v`, also `plus v v`).
- The missing part is a planned call target for a declaration that is named inside
  such a function.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the call target is planned, and whether
  a stored function that captures a run-time value needs more than that.
- **AC-1.** `i1a` to `i1f` equal `ken run` with 0 to 3 arguments, or the handoff
  names the next refusal of each.
- **AC-2.** Two stored functions that call the same declaration with other
  arguments give two answers: a row that a mixed-up target would fail.
- **AC-3.** The repair taken out reddens AC-1. CI is green.

## Stop

- It needs a run-time form for closures that leave their function.

Checks: 3 fired: no open issue names a function kept in a data value. 9 fired: the
two forms of the stored function differ in the call alone.
