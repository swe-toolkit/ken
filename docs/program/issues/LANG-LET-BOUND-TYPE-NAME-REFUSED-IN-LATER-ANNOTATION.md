---
id: LANG-LET-BOUND-TYPE-NAME-REFUSED-IN-LATER-ANNOTATION
title: "A let-bound type name used inside a later binding's Equal type is refused by the kernel, although the let body is checked knowing the binding's value. It checked until c2405a97a. Accept it again"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Regression found by the Architect reviewing SPEC-DATA-FILESYSTEM-APPARENT-USAGE cb1e8d182 (evt_1txnq0m6pqgyr section 4), whose proofs had to be rewritten around it. Steward reproduced and dated it 2026-12-22. Steward-framed 2026-12-22."
---

# A let-bound type name in a later annotation

## Objective

A `let` binding's value is known while the rest of the `let` is checked,
so a later annotation that uses a let-bound type name checks when it would
with the type written out. Spec 18 section 2 (Let-Check) requires it.

## Fixed inputs (main `8cb945e03`)

Each program is a theorem of type `Equal Bool x y`, with `h` of that type
and body `p`; probes in `/workspaces/ken/tmp/let-type-name-ac0/`.

| program | today |
|---|---|
| A: `o : Type = Bool; p : Equal o x y = h` | refused, `K0004` |
| A with `o : Type = Nat` | refused |
| B: `o : Type = Bool; p : o = x` | accepted |
| C: `z : Bool = x; p : Equal Bool z y = h` | accepted |
| C with `z : Bool = y` | refused, `K0004` |

- **Cause:** `c2405a97a` (LANG-ELAB-NESTED-PATTERN-ARITY-PANIC). To stop a
  panic, `ensure_written_type_is_a_type` asks the kernel to classify each
  written body-level type. It asks in a context where an enclosing `let`
  binder is only an assumption. Removing its three calls accepts A and
  brings the panic back.
- An ascription regressed the same way:
  `let o : Type = Bool in (h : Equal o x y)`.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

AC-0 (Architect, asked in `evt_48gjn557k8xje`): how the query sees the
enclosing definitions. The ring builds the ruling.

## Acceptance

- **AC-1.**
  - A and the ascription form change from refused to accepted.
  - B and C stay accepted; A with `Nat` and C with `z = y` stay refused.
  - `let o : Type = Bool in let q : Result (Triple o) Int = p in match q`
    stays a diagnostic, not a panic.
- **AC-2.** Reverting the repair refuses A again, and the tests of
  `c2405a97a` still pass with the repair in place.
- **AC-3.** CI is green on the exact candidate.

## Stop

Hand back if the repair needs a kernel change. Two shapes that are refused
with or without `c2405a97a` belong to
`LANG-LET-VALUE-LOST-IN-REFL-AND-INDEXED-BRANCH`.

Checks: 7 fired: A, C and both wrong-value twins were rerun as theorems on
five builds. 8 fired: B and C pass on the base, so they are controls and
cannot show the repair.
