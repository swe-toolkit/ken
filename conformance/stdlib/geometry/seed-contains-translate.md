# Shared translation preserves box membership

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §32, in Spec child
`47207f8bba1500749bb17a005966cc932252b7ae`.
Frame: `SPEC-GEOMETRY-CONTAINS-TRANSLATE`.
Architect AC-0: `evt_5mtfcnhw14fv`.
Authoring base: `20695985e3da93ead15c4eb44907b8fbf4d23b15`.

Status: authored expectations, not executed by CV. The seed checks the
open eight-coordinate application and the closed membership values for a
shared move and a point-only move. It does not verify the generic proof
body. Architect AC-0's scratch results are not execution of these seed
fences or of the official conformance runner. No tests, `ken check`, CI,
publication, or landing are claimed by CV.

## Accepted open client and closed controls

The open client applies the public `contains::translate` proof with all
eight naturals open. Closed controls pin the unit-box corner, its joint
translation, and the point-only move. Both sides of the same-form closed
equality are `True`.

```ken
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (Point, MkPoint, Box, MkBox, contains)

const one : Nat = Suc Zero
const two : Nat = Suc one

theorem contains_translate_open
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat)
      (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains
          (MkBox
            (MkPoint (add lx dx) (add ly dy))
            (MkPoint (add hx dx) (add hy dy)))
          (MkPoint (add px dx) (add py dy)))
        (contains
          (MkBox (MkPoint lx ly) (MkPoint hx hy))
          (MkPoint px py)) =
  (proof translate for contains) lx ly hx hy px py dx dy

const unit_box : Box = MkBox (MkPoint Zero Zero) (MkPoint one one)
const corner : Point = MkPoint one one
const moved_box : Box =
  MkBox (MkPoint (add Zero one) (add Zero one))
    (MkPoint (add one one) (add one one))
const moved_corner : Point = MkPoint (add one one) (add one one)
const far : Point = MkPoint two two

theorem v_original : Equal Bool (contains unit_box corner) True = Proved

theorem v_moved : Equal Bool (contains moved_box moved_corner) True = Proved

theorem v_point_only : Equal Bool (contains unit_box far) False = Proved

theorem c_closed_same
    : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) =
  Proved

theorem c_law_closed
    : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) =
  (proof translate for contains) Zero Zero one one one one one one
```

### geometry/contains-translate-open-and-closed-controls

- spec: §32, `contains::translate`.
- promise class: durable invariant.
- given: the complete prefix above, with all eight coordinates and offsets
  open in `contains_translate_open`.
- expect: the open public-law application and all five closed declarations
  accept.
- measured: Architect AC-0 reports the open application and closed values
  accepted in scratch; it did not execute this seed fence.
- claimed: translating both corners of a box and the point by the same
  offsets preserves membership. For the fixture, original and moved
  membership are `True`, and point-only membership is `False`.
- gap: the closed controls do not verify the generic proof body or establish
  the law for all eight inputs.
- controls: `c_closed_same` is the same-form positive equality control;
  `c_law_closed` applies the public proof to the same closed equality.
- why: the open inputs remain arbitrary in the public-law application;
  the concrete controls independently ground the closed values used below.

## Refuse the point-only closed equality

This false twin is appended alone to a fresh copy of the complete accepted
prefix above.

```ken
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (Point, MkPoint, Box, MkBox, contains)

const one : Nat = Suc Zero
const two : Nat = Suc one

theorem contains_translate_open
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat)
      (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains
          (MkBox
            (MkPoint (add lx dx) (add ly dy))
            (MkPoint (add hx dx) (add hy dy)))
          (MkPoint (add px dx) (add py dy)))
        (contains
          (MkBox (MkPoint lx ly) (MkPoint hx hy))
          (MkPoint px py)) =
  (proof translate for contains) lx ly hx hy px py dx dy

const unit_box : Box = MkBox (MkPoint Zero Zero) (MkPoint one one)
const corner : Point = MkPoint one one
const moved_box : Box =
  MkBox (MkPoint (add Zero one) (add Zero one))
    (MkPoint (add one one) (add one one))
const moved_corner : Point = MkPoint (add one one) (add one one)
const far : Point = MkPoint two two

theorem v_original : Equal Bool (contains unit_box corner) True = Proved

theorem v_moved : Equal Bool (contains moved_box moved_corner) True = Proved

theorem v_point_only : Equal Bool (contains unit_box far) False = Proved

theorem c_closed_same
    : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) =
  Proved

theorem c_law_closed
    : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) =
  (proof translate for contains) Zero Zero one one one one one one

theorem x_point_only_closed
    : Equal Bool (contains unit_box far) (contains unit_box corner) =
  Proved
```

### geometry/contains-translate-point-only-closed-refusal

- spec: §32, the closed point-only counterexample.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `x_point_only_closed` alone.
- expect: the prefix accepts; the twin is refused with
  `KernelRejected(TypeMismatch)` within its own declaration. Do not pin a
  message, exact span, or `GlobalId`.
- measured: Architect AC-0 reports this closed false equality refused in
  scratch with `KernelRejected(TypeMismatch)` in its declaration; it did not
  execute this seed fence.
- controls: `v_original` gives `True` for the unit-box corner and
  `v_point_only` gives `False` for the far point in that same box.
- claimed: moving only the point does not preserve membership in general.
- gap: this finite counterexample does not characterize all boxes or points.
- why: the claimed equality compares `False` with `True`; the same-form
  `c_closed_same` control compares `True` with `True`.

## Refuse the point-only open law application

This second false twin is appended alone to another fresh copy of the
complete accepted prefix above. It keeps the eight binders and proof form
of the open client but leaves the box untranslated.

```ken
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (Point, MkPoint, Box, MkBox, contains)

const one : Nat = Suc Zero
const two : Nat = Suc one

theorem contains_translate_open
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat)
      (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains
          (MkBox
            (MkPoint (add lx dx) (add ly dy))
            (MkPoint (add hx dx) (add hy dy)))
          (MkPoint (add px dx) (add py dy)))
        (contains
          (MkBox (MkPoint lx ly) (MkPoint hx hy))
          (MkPoint px py)) =
  (proof translate for contains) lx ly hx hy px py dx dy

const unit_box : Box = MkBox (MkPoint Zero Zero) (MkPoint one one)
const corner : Point = MkPoint one one
const moved_box : Box =
  MkBox (MkPoint (add Zero one) (add Zero one))
    (MkPoint (add one one) (add one one))
const moved_corner : Point = MkPoint (add one one) (add one one)
const far : Point = MkPoint two two

theorem v_original : Equal Bool (contains unit_box corner) True = Proved

theorem v_moved : Equal Bool (contains moved_box moved_corner) True = Proved

theorem v_point_only : Equal Bool (contains unit_box far) False = Proved

theorem c_closed_same
    : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) =
  Proved

theorem c_law_closed
    : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) =
  (proof translate for contains) Zero Zero one one one one one one

theorem x_point_only_law
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat)
      (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains
          (MkBox (MkPoint lx ly) (MkPoint hx hy))
          (MkPoint (add px dx) (add py dy)))
        (contains
          (MkBox (MkPoint lx ly) (MkPoint hx hy))
          (MkPoint px py)) =
  (proof translate for contains) lx ly hx hy px py dx dy
```

### geometry/contains-translate-point-only-open-law-refusal

- spec: §32, the open point-only false law application.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `x_point_only_law` alone.
- expect: the prefix accepts; the twin is refused with
  `KernelRejected(TypeMismatch)` within its own declaration. Do not pin a
  message, exact span, or `GlobalId`.
- measured: Architect AC-0 reports the point-only law application refused
  in scratch with `KernelRejected(TypeMismatch)` within its declaration; it
  did not execute this seed fence.
- controls: the accepted `contains_translate_open` applies the same public
  proof with both box and point translated. The closed controls show the
  point-only behavior differs from the joint move on the chosen input.
- claimed: the public shared-translation proof does not establish
  point-only invariance.
- gap: this refusal does not show the correct shared-translation law false;
  it tests the separately stated point-only relation.
- why: the proof's left endpoint translates the box as well as the point,
  while the twin's expected type translates only the point.

## Evidence boundary and provenance

Architect AC-0 reports the open accepted client, closed controls, and both
point-only refusals from scratch on `20695985e`. Those observations are not
execution of these seed fences or of the official conformance runner. CV
ran no tests, `ken check`, or seed-fence execution. No assembled AC-T, CI,
publication, or landing is claimed.

Provenance: first-party Ken materials only—the Steward frame, Spec child
`47207f8bba1500749bb17a005966cc932252b7ae`, Architect AC-0
`evt_5mtfcnhw14fv`, the existing NatBox package and Geometry seeds, and
first principles. No external references, `local/refs`, Yon, or copyleft
material were consulted.
