---
id: LANG-NESTED-ARM-SCRUTINEE-NAME
title: "Inside a nested match arm, the inner scrutinee's name does not mean the constructor it was matched against, so a valid proof by Refl is refused. Rebind the name through the outer arm's refined alias"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-CONVOY-PLANNER-SIBLING-REFUSALS]
blocks: []
github: null
origin: "Adversary finding 3, evt_2cp4kdpghc88f. Reproduced by the Steward at 3ce2bbccd. L1b language: elaborator gaps. Steward-framed 2026-12-22."
---

# A nested scrutinee's name denotes its constructor

## Objective

In a nested arm, the variable matched by the inner `match` stands for the
arm's constructor pattern, as spec 34 §3.3 requires.

## Settled inputs (main `3ce2bbccd`)

- **Refused with `E0038`**, "Refl: the two sides of the goal are not
  convertible":

  ```ken
  fn s (n : Nat) (x : Fin n) (y : Fin n)
       (h : (a : Fin n) → (b : Fin n) → Equal (Fin n) a b → Nat) : Nat =
    match x {
      FZero m ↦ match y { FZero _ ↦ h y (FZero m) Refl; FSuc _ j ↦ Zero };
      FSuc m i ↦ Zero
    }
  ```

  Writing `h (FZero m) (FZero m) Refl` in that arm checks. So does the
  original when `y` is matched with no outer match (Adversary).
- **The site.** `install_arm_coordinates` (`elab.rs`) returns early when the
  frame has no `scrutinee_level`, and that level is set only for a plain
  variable scrutinee. After the outer arm moves `y` to a refined alias, the
  name is never rebound.
- **Evidence for the repair.** A switch that found the name through its alias
  made all 21 refused programs of this kind check, changed no other result in
  219 probes, and left a wrong arm refused (Adversary, not rerun).
- `LANG-NESTED-ARM-STALE-OUTER-COORDINATE` covers only a constructor field as
  the inner scrutinee.

## Deliverable

The name is rebound when the scrutinee resolves to a refined alias of a
variable.

## Acceptance

- **AC-1.** The program above checks, and so does its form with a premise,
  where `g y p` and `g (FSuc m j) p` are the same call.
- **AC-2.** The same program with a wrong constructor in the arm is still
  refused with its span in that arm. Reverting the repair reddens AC-1.
- **AC-3.** The existing `LANG-CONVOY-*`, `LANG-INDEX-CONVOY-*` and nested-arm
  test binaries stay green, `trusted_base()` is unchanged, and CI is green.

## Stop conditions

- The repair needs a kernel change or accepts a source the base refused with a
  user error other than this one.
