---
id: LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED
title: "A wrong type ascription is accepted when the term's own type fits the context: (True : Nat) checks as a Bool. Refuse an ascription whose term does not have the ascribed type"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [LANG-NAT-DECIMAL-LITERAL-KERNEL-MISMATCH]
blocks: []
github: null
origin: "Measured product defect: language-implementer evt_1gysxw3xfx9ha while closing LANG-NAT-DECIMAL-LITERAL-KERNEL-MISMATCH; Steward reproduced it 2026-12-21. Steward-framed 2026-12-21."
---

# A type ascription is enforced

## Objective

`(e : A)` elaborates only when `e` has type `A`. Spec 39's `RAsc` rule
requires it: `e' := check(Γ, e, A)`.

## Fixed inputs

Measured with `ken check` on an Adversary build from `db0b58c1d`, main
`0c90e87ac` merged:

| source | today | required |
|---|---|---|
| `const x : Bool = (True : Nat)` | accepted | refused |
| `const x : String = ("a" : Nat)` | accepted | refused |
| `fn f (i : Int) : Int = (i : Nat)` | accepted | refused |
| `fn f (i : Int) : Nat = (i : Nat)` | `KernelRejected` | refused |
| `fn f (i : Int) : Int = (i : Int)` | accepted | accepted |

The core is well-typed in each accepted row, so this is a missed error
and not an unsound one. `infer_ascription` (`elab.rs:14878`) checks the
term at the ascribed type, `check` leaves the mismatch to the kernel, and
the ascription is then erased before the kernel sees it.

Wrong numeric literals are already refused by the WP this depends on.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

AC-0 (Architect): where the ascribed type is enforced, and what happens at
a type that is still stuck inside a `let` body or a match branch. The
literal WP defers that case to the kernel; here the erased ascription
means the kernel never sees it. The ring then builds the ruling. Three
other sites strip an ascription (`elab.rs:2406`, `:3792`, `:15063`); state
for each whether the check has already run.

## Acceptance

- **AC-1.** Every row in the table gives its required outcome. The four
  refusals are surface errors located on the ascribed term.
- **AC-2.** Removing the check makes the first three rows accepted again.
- **AC-3.** CI is green on the exact candidate, with no catalog or example
  source changed.

## Stop

Hand back if a program on `main` that is accepted today is refused, and
its ascription is right.

Checks: 4 fired: all five rows were run. 2 fired: read `infer_ascription`
and found three more sites that strip an ascription. 8 fired: the fourth
row is refused today by the kernel, so it cannot show the repair on its
own.
