---
id: LANG-NESTED-ARM-OBLIGATION-AND-PREMISE
title: "Valid nested matches are refused: a partial operation in a nested arm sends an internal variable to the kernel (K0001), and an inner constructor with a constant index cannot solve a name the outer arm bound"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT]
blocks: []
github: null
origin: "Adversary evt_5634fryxfvbxq finding 2; Architect evt_1rr9jsm7vdcy7. The first shape was reproduced by the Steward on compilers from before and after f74951cbf. Steward-framed 2026-12-23."
---

# An obligation or a constant index does not stop a nested match

## Objective

The programs below check. `Fin` is the usual family; `feq` and `isz` are
Boolean functions on it.

## Fixed inputs (old and new compilers alike)

```ken
fn t (n : Nat) (x : Fin n) (y : Fin n) (q : Equal Bool (feq n y x) True)
     (G : Fin n → Type) (p : G y) (a : Int) (d : Int) : Int =
  match x { FZero m ↦ match y { FZero k ↦ a / d; FSuc k j ↦ a / d }; FSuc m i ↦ a / d }
```

- Refused: `K0001 VarOutOfScope { index: 1099511627781 }`. With `a` in place of
  each `a / d` it checks. The index is an internal marker, so the obligation is
  declared before its variables are put back.

- It needs three things at once: the premise `p : G y`, the premise `q` that
  names both `x` and `y`, and the obligation. `k3.ken` and `k4.ken` in
  `outer-name-probes/` on `architect/outer-name-ruled` are the smallest forms.
- **A second shape,** measured by the Architect on the same branch (`s2`, `s3`,
  `s6`, `s7`, `g1`, `g2`, `g4`, `g7`): an inner constructor whose index is a
  constant, for example `MkOne : One (Suc Zero)`, and which so solves a name the
  outer arm bound. It is refused, and was before `f74951cbf` too.
- A premise on the outer scrutinee alone is repaired by
  `LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT` and is not part of this.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the traced cause of each, and whether one
repair serves both. Then the repairs, landed separately if they are separate.

## Acceptance

- **AC-1.** The program above checks, with one obligation in each arm stated
  over the arm's own variables, and a caller that cannot meet it is told so. The
  eight programs of the second shape check.
- **AC-2.** Also checks: the first with a refined result in place of `/`.
- **AC-3.** A premise that really names a later binder is still refused with
  `E0038`. Reverting each repair fails its own row.

## Stop

The repair needs a kernel change.

Checks: 8 fired: the first program has a twin that differs in one place and
checks. 3 fired: no open issue file covers either shape.
