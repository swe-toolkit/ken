---
id: LANG-LET-BOUND-TYPE-NAME-REFUSED-IN-LATER-ANNOTATION
title: "A let-bound name used inside a later binding's Equal type is refused by the kernel, although the let body is checked knowing the binding's value. The type-name form checked on 2026-12-20 and is refused on main today. Accept both forms"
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

# A let-bound name in a later annotation

## Objective

A `let` binding's value is known while the rest of the `let` is checked,
so a later binding whose type mentions the name checks when it would with
the value written out. Spec 18 section 2 (Let-Check) requires it.

## Fixed inputs

`ken check` with each build found in the worktrees:

| program | builds to 12-20 01:59 | builds from 12-21 17:17 |
|---|---|---|
| A: `o : Type = Bool; p : Equal o x y = h` | accepted | refused |
| B: `o : Type = Bool; p : o = x` | accepted | accepted |
| C: `z : Bool = x`, then `p : Equal Bool z y = h` | refused | refused |

- A is a two-binding `let` in a theorem of type `Equal Bool x y`, with
  `h` of that type and body `p`. C is the same with a term binding. Both
  are `KernelRejected`, a `TypeMismatch`.
- A build's date is not its base commit. The change that broke A landed
  before 12-21 17:17 and is not identified; the older builds may come from
  a base some days before their date.
- C has failed on every build tried, back to 12-10, so A and C may have
  different causes.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

First step: find the commit that broke A, from the commits to `elab.rs`
and `ken-kernel/src` since 12-17, and read what it was for. Then AC-0
(Architect): where the binding's value is lost, for A and for C, and the
repair. The ring builds the ruling.

## Acceptance

- **AC-1.** A, B and C check. A fourth program, A with `o : Type = Nat`
  in place of `Bool`, stays refused.
- **AC-2.** Reverting the repair refuses A again, and the tests of the
  commit that broke A still pass with the repair in place.
- **AC-3.** CI is green on the exact candidate.

## Stop

Hand back if the repair needs a kernel change, or if C needs a different
mechanism from A. In that case A lands alone.

Checks: 4 fired: A, B and C were run on fourteen builds dated 12-10 to
12-22. 6 fired: the bracket is on build dates, not commits, so the frame
does not name a cause. 8 fired: B passes on every build, so it cannot
show the repair and is a control only.
