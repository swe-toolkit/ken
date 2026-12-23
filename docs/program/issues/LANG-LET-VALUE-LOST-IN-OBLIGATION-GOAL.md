---
id: LANG-LET-VALUE-LOST-IN-OBLIGATION-GOAL
title: "A proof obligation raised after a let closes over the binder and drops its value, so a valid program is refused with K0004 at the next a / b, requires call or refined type. Close the goal with the let's value known"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-LET-VALUE-LOST-IN-REFL-AND-INDEXED-BRANCH]
blocks: []
github: null
origin: "Adversary evt_34jctr4hexj9v on 1baca3cb2. Steward reproduced the first three rows and added the last here 2026-12-22. Steward-framed 2026-12-22."
---

# An obligation goal keeps the values of enclosing lets

## Objective

A program that checks with a `let` value written out also checks with the
name, when an obligation is raised inside the `let` body. Spec 18 section 2
(Let-Check) checks the body with the value known, and spec 22 section 3 lets
the `let` add its binder and its equation to the obligation's context.

## Fixed inputs

Programs in `/workspaces/ken/tmp/let-obligation-goal/`, `ken check`:

| Program | Body | Today |
|---|---|---|
| `m1` | `let o : Type = Bool; p : o = x in a / b` | refused, `K0004`, at `a / b` |
| `m2` | `let o : Type = Bool; p : Equal o x y = h in a / b` | refused, `K0004` |
| `m3` | `let z : Bool = x; r : W Bool z = q in a / b` | refused, `K0004` |
| `m4_nat` | `let n : Nat = Suc m; r : Tag n = q in a / b` | refused, `K0004` |

- `m1_inl` and `m3_inl` write the value out. Each is accepted with one open
  obligation, the division's.
- `m1_noob` returns `a` in place of `a / b` and is accepted.
- The Adversary reports the same refusal at Int64 `+`, a call to a function
  with `requires`, `ensures`, a refined return type, a refined argument and a
  refined inner `let`. The Steward did not rerun those.
- The Adversary built the reference patch for
  `LANG-LET-VALUE-LOST-IN-REFL-AND-INDEXED-BRANCH` (`be451b791`) and reports
  that these programs stay refused with it.
- By reading, `close_goal` and `close_refinement_goal_with` in
  `crates/ken-elaborator/src/elab.rs` rebuild the context as Pi binders from
  its types alone, so the closed goal holds `o` with no value.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0 (Architect): how a closed goal carries a `let` value, and what that does
to the goals, their recorded certificates and the proofs that discharge them
today. Then the ring builds the ruling. No kernel change.

## Acceptance

- **AC-1.** The four programs, and one program for each site in the
  Adversary's list, are accepted with the same open obligations as their
  written-out twins.
- **AC-2.** Each program has a twin whose `let` value is wrong (`o : Type =
  Nat`, `z : Bool = y`, `n : Nat = m`), and the twin stays refused.
- **AC-3.** An obligation that is discharged today is still discharged. One
  row proves a goal that needs the `let` value, and that row reddens when
  only the value is dropped from the closed goal.
- **AC-4.** CI is green on the exact candidate.

## Stop

Hand back if the repair needs a kernel change, or if it changes the statement
of an obligation that a catalog proof discharges today.

Checks: 3 fired: no issue file covers obligation goals after a `let`; two
closers build them. 8 fired: the written-out and no-obligation twins are
accepted, so the refusal comes from the goal and not from the program.
