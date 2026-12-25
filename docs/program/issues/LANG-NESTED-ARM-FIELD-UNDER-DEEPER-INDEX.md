---
id: LANG-NESTED-ARM-FIELD-UNDER-DEEPER-INDEX
title: "A regression on main: when the outer index is Suc (Suc n), an inner match that refines n leaves the outer arm's own fields behind, and valid programs are refused with K0004. Refine a field solved to a term as well as one solved to a variable"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT]
blocks: []
github: null
origin: "Adversary evt_2e85z77ybjyv2, on L1B-CI-OPTIMIZED-UNION 5ae3c283a. Reproduced by the Steward on the landed compiler and on the language candidate ken-b3. Steward-framed 2026-12-24."
---

# An outer arm's fields follow an inner split of a deeper index

## Objective

Inside `match v { VCons b h r ↦ match u { ... } }`, the names `b`, `r`, `v`
and the term `VCons b h r` agree in every inner arm (spec 34 §3.3), however
many successors the type of `v` starts with.

## Fixed inputs

`Vec`, `Fin`, `len` and `val` are the usual definitions. The 14 programs are in
`/workspaces/ken/tmp/adversary-scratch/nested-arm-two-successors/`, and
`run.sh <ken>...` prints the exit code of `ken check` for each.

```ken
fn t (n : Nat) (v : Vec Nat (Suc (Suc n))) (u : Vec Nat n) : Nat =
  match v { VCons b h r ↦ match u { VNil ↦ Zero; VCons c i s ↦ len (Suc b) v } }

fn t (n : Nat) (v : Vec Nat (Suc (Suc n))) : Nat =
  match v { VCons b h r ↦ match r { VCons c i s ↦
    match s { VNil ↦ Zero; VCons d j q ↦ len b r } } }
```

- **Four `regression-*` programs,** the first above among them, checked before
  `f74951cbf` and are refused on `5ae3c283a`: `K0004`, expected
  `Vec Nat (Suc (Suc @15))`, found `Vec Nat (Suc (Suc (Suc @6)))`.
- **Four `refused-*` programs,** the second above among them, are refused by
  the older compilers too. `len b r`, the arm's own tail, is one of them.
- **Six `control-*` programs** check. With an outer index of `Suc n` the same
  uses check, because there `b` is the variable `n` itself.
- **Cause, by reading only:** `install_arm_coordinates` (`elab.rs`) skips an
  index that is not a bare variable. So `b`, solved to `Suc n`, gets no
  coordinate; the inner arm refines the type of `r` through `n`, and `b` stays.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the traced cause, and one repair for the
four regressions and the four older refusals, or the reason they differ. Then
the repair.

## Acceptance

- **AC-1.** All eight refused programs check, and so do the same uses with an
  outer index of three successors. The six controls still check.
- **AC-2.** A use that is ill-typed in the arm is still refused: `len b v`, and
  `len (Suc b) r`.
- **AC-3.** The rows of `lang_nested_arm_scrutinee_name`, the test of
  `LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT` and
  `lang_convoy_planner_sibling_refusals` stay green. Undoing the repair fails
  AC-1's rows and no other.

## Stop

The repair needs a kernel change or a new conversion rule.

Checks: 7 fired: the landed repair's own shape (`Suc m`) checks and this one,
one successor deeper, does not; AC-1 adds the third depth. 8 fired: six
controls differ from the refused programs in one place each and all check.
