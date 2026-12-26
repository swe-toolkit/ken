---
id: RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF
title: "A recursive function that builds a pair from a value known only at run time is refused natively. tree_mirror stops there next"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "verify-implementer evt_77956j0vr18cz: tree_mirror's next refusal on a composition with BIND, LIST-HEAD, NESTED-PATTERN, CONSOLE-READ and MUTUAL-RECURSION. Steward-framed 2026-12-26."
---

# A pair is built from run-time halves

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

- **The cause is wider than the type** (verify-implementer `evt_w57vha4z1e0w`).
  `mk_pair` in the program makes the record. A half that is a parameter of a
  function compiled as its own unit, or the answer of a call to one, is known
  only at run time. `w_plain`, a recursion over a `Nat` that builds a
  `List (Pair Int Int)`, is refused in the same way.
- **Where:** `lower_record_expr`,
  `crates/ken-runtime/src/cranelift_backend/lowering/core.rs`. It asks for a
  value known to the compiler for each field. The path for constructors has
  `transfer_constructor_operands` for run-time values; records have none.
- **The repair is ruled** (`evt_4p2zy7bxrgt2n`): `transfer_record_operands`, a
  twin for records, with an allocation site of its own. A `Residual` field stays
  refused.
- **Not caused by the MUTUAL-RECURSION package:** `own_empty` is refused with
  the same text by a compiler without it.
- **Not proved:** that `tree_mirror` stops in this function and not in another
  of the same shape. `mirror_plan`, which it calls, goes through
  `under_directories`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Answered; see the ruling.
- **AC-1.** The rows of the ruling build and equal `ken run`: `own`, `own_empty`,
  `catalog`, `own_find`, `catalog_two`, `w_plain`, `w_big`, `b_input`, `e_proof`,
  `r_buffer`. `norec` and `nopair` build as before.
- **AC-2.** A mutation that takes the repair out reddens the rows of `own` and
  `catalog`.
- **AC-3.** Report the next refusal of `tree_mirror` on a composition with this
  repair, or that it builds. CI is green.

**Out of scope:** a pair in the arm of a match, and `pair_snd` of a call with
arguments, are refused earlier: `LANG-NATIVE-PAIR-FROM-A-MATCH-ARM`.

## Stop

- The repair needs a new form of record at run time, not a use of one that the
  runtime has. Take that to the Architect with the count of places that read a
  record.
