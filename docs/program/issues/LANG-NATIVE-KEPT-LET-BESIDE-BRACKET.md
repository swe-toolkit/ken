---
id: LANG-NATIVE-KEPT-LET-BESIDE-BRACKET
title: "Regression: a native build refuses a loop that keeps the result of its function parameter in a let and opens a resource bracket. The same programs built before SERIAL-BATCH-NATIVE-ERASURE"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NODES-DOUBLE-PER-CONNECTION, RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE]
blocks: [LANG-NATIVE-ARGUMENT-EVALUATED-ONCE]
github: null
origin: "Adversary evt_4wz1s8h7aq9zk section 1, on 9f4adcd8f. Reproduced by the Steward on both builds, 2026-12-23. L1b (operator 2026-11-27). Steward-framed 2026-12-23."
---

# A kept `let` beside a resource bracket builds natively

## Objective

A program that binds the result of a call in a `let`, and opens a resource
bracket, builds natively and equals `ken run`, as it did on `d7b9b0410`.

## Fixed inputs

The programs, both compilers and `probe.sh` are in
`/workspaces/ken/tmp/kept-let-bracket/`. The Steward ran the rows marked (s);
the others are the Adversary's.

| program | the call's result `b` | `d7b9b0410` | main `9f4adcd8f` |
|---|---|---|---|
| `h_in1` (s) | `let b = f a`, a write, then `run rest b f`, in the bracket | builds, equal | N0001 |
| `f_let` (s) | used twice in the bracket | builds, equal | N0001 |
| `f_match`, `f_out`, `f_bind` | other uses in the bracket | build, equal | N0001 |
| `h_after` (s) | bound before the bracket, used after it | builds, equal | N0003 |
| `f_once` (s) | `run rest (f a) f`, no `let` | builds, equal | builds, equal |
| `f_nobr` | `f_let` without the bracket | builds, equal | builds, equal |
| `g_let` | `f_let` with a named recursive function for `f` | builds, equal | builds, equal |

- N0001: "StaticBracketResponsePlane: a bracket-bearing response plane is
  statically infeasible: a K capture has no closed static source coordinate".
- N0003: "bracket rows are not resolved before synthesized seat ownership".
- **Cause, from the Adversary's one-word test.** `KeptWork::of`
  (`omega_erasure.rs`) counts every call of an unknown function as one that can
  lead back, so `enter` now keeps a `let` that was substituted before. The
  bracket planner has no source for the kept variable. With
  `unknown_calls: false`, `h_in1`, `f_let`, `f_match` and `h_after` build and
  match. That is not the repair: the landed row `a_call_of_an_unknown_function`
  needs the flag.
- **`RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` does not close it.** Merged
  with main, it still refuses `f_let`, `f_match`, `f_out` and `f_bind` (N0001),
  and a larger program with `h_after`'s error.
- `path_uses` counts one use under a continuation lambda as many. `h_in1` uses
  `b` once.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

**Split 2026-12-23.** The first of the two ruled changes lands inside
`RT-NATIVE-FUNCTION-PARAMETER-FORWARDED` (`fcd68267b`), which builds all six
refused programs. This package keeps the second change and its rows.

## Deliverable

AC-0, to the Architect before code: which side changes. Either the bracket
planner gains a source for a kept `let`, or the rule keeps fewer of them.
Substituting whenever a bracket is near would bring the doubling back there,
so say what each choice costs. Then the repair.

## Acceptance

- **AC-1.** The six refused programs build and equal `ken run`. The three
  controls stay as they are.
- **AC-2.** `rt_native_repeated_call_sharing` stays green, with
  `a_call_of_an_unknown_function` unchanged. A row with a repeated call inside
  a bracket shows node counts that grow by a constant per level, or the
  handoff states why the ruling leaves that shape out.
- **AC-3.** Undoing the repair brings back both refusals. CI is green.

## Stop

- The repair changes the order of effects, or when a resource is acquired or
  released.

Checks: 4 fired: four programs were run on both compilers and in the
interpreter. 7 fired: the pending K-CAPTURE repair was tried and does not
close it. 9 fired: `f_nobr`, `g_let` and `f_once` each change one thing.
