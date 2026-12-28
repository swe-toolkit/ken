---
id: RT-NATIVE-LIBRARY-FUNCTION-ARGUMENT-IN-A-RECURSION
title: "A library build refuses every export that reaches a recursive function with a function argument, such as map or a fold. Build them"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LIBRARY-EMIT]
blocks: []
github: null
origin: "Adversary evt_1r1akmkx06b2w on UNION-32, reproduced by the Steward. L1, separate library compilation (operator 2026-12-27). Steward-framed 2026-12-28."
---

# A library may map and fold

## Objective

`ken native-build --library` builds a pure `Int`/`Bool` export whose code passes a
function to a recursive function. An ordinary program with the same functions
builds today and equals `ken run`.

## Fixed inputs (on `96d5ec64f`)

The programs are in
`/workspaces/ken/tmp/adversary-scratch/library-refuses-a-fold-with-a-function/`;
`run.sh KEN LIB_A` runs them all. The Steward repeated the first two and the
last.

```ken
fn times (k : Nat) (g : Int → Int) (x : Int) : Int =
  match k { Zero ↦ x; Suc less ↦ times less g (g x) }
pub fn f (n : Int) : Int = times (Suc (Suc Zero)) (λx. add_int x (1 : Int)) n
```

| Export | `--library` |
|---|---|
| `times` above; `map` and a sum; a fold of `g x`; `all p` | refused: `SelectedCall: a library function may not choose a call at run time` |
| `times` with `add_int x 1` in place of `g`; `twice g x = g (g x)`; a recursive sum | builds |

- **Cause, by reading:** a call of a function that arrives as an argument asks for
  a ticket (`issue_selected_call_ticket`, `lowering/calls.rs`), though its target
  is resolved at that point. A library declares neither ticket helper.
- **The refusal was ruled** (`evt_3xg2pv80h3284`) on seven programs, and none of
  them passed a function through a recursion.
- **Spec 49 §4** sets no condition on what the exported function calls inside.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: whether a call with a resolved target needs a
ticket at all in a library, or whether the two helpers join the library's profile,
and what that does to `library_abi_profile_id`. Then the change.

## Acceptance

- **AC-1.** The four refused exports build, and a C caller gets the values of `ken
  run` for small and large integers. Each is a row in CI.
- **AC-2.** A call that a program does choose at run time either builds with the
  right value or is still refused, and the words of the refusal are true for it.
- **AC-3.** The objects of ordinary programs are the same octets as before. CI is
  green.

## Stop

- A ticket would have to be left out where two targets are possible.

Checks: 4 fired: the refusals and one control were built again with the compiler
of `96d5ec64f`. 8 fired: the control without a recursion separates the recursion
from the function argument.
