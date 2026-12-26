---
id: RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF
title: "A function that recurs over a type which holds itself inside a list of pairs is refused natively: a record field's value is known only at run time. tree_mirror stops there next"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "verify-implementer evt_77956j0vr18cz: tree_mirror's next refusal on a composition with BIND, LIST-HEAD, NESTED-PATTERN, CONSOLE-READ and MUTUAL-RECURSION. Steward-framed 2026-12-26."
---

# Recursion over a type inside a list of pairs builds

## Objective

A function that recurs over `data Tree = MkTree Bool (List (Pair Int Tree))`
builds natively and gives the answer of `ken run`. `tree_mirror` gets past this
refusal.

## Fixed inputs

- **The refusal**, for `tree_mirror` after 797 s, and for the small programs:
  `BoundaryCarrier: a record field's value is a specialized-only surface and a
  carried boundary word has no compile-time template for it to read`.
- **Programs:** `/workspaces/ken/tmp/tagseat/rec/`, run with `one.sh NAME`. `ken
  run` accepts all five.

| Program | What it has | Native build |
|---|---|---|
| `catalog` | `under_directories` of `Capability.Filesystem.TreeMirror`, on a path from the arguments | refused |
| `own_empty`, `own` | the type above and an insert that recurs over it | refused |
| `norec` | the same type and list walk; the insert does not recur | builds, equal |
| `nopair` | `data Tree = MkTree Bool (List Tree)`, recursive in the same way | builds, equal |

- **It takes both** the pair in the type and a function that recurs over the
  type.
- **Where:** `lower_record_expr`,
  `crates/ken-runtime/src/cranelift_backend/lowering/core.rs`. It asks for a
  value known to the compiler for each field (`specialized_at("a record field's
  value")`), and here one is known only at run time.
- **Likely cause, read and not traced:** no program here writes a record.
  Erasure makes records only from dependent pairs, so this one should come from
  the recursion's results for a `Pair`.
- **Not caused by the MUTUAL-RECURSION package:** `own_empty` is refused with
  the same text by a compiler without it.
- **Not proved:** that `tree_mirror` stops in this function and not in another
  of the same shape. `mirror_plan`, which it calls, goes through
  `under_directories`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, to the Architect before code.** Which expression makes the record,
  which field is known only at run time and why, and the repair. Say whether a
  pair written in the program itself, with a run-time half, reaches the same
  code.
- **AC-1.** `own`, `own_empty` and `catalog` are rows that build and equal `ken
  run`, with a path of two names in one of them so that the recursion runs. The
  two that build today still do.
- **AC-2.** A mutation that takes the repair out reddens the rows of `own` and
  `catalog`.
- **AC-3.** Report the next refusal of `tree_mirror` on a composition with this
  repair, or that it builds. CI is green.

## Stop

- The repair needs a new form of record at run time, not a use of one that the
  runtime has. Take that to the Architect with the count of places that read a
  record.
