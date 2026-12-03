# Hull and intersection bound the sum of box areas

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §29.
Frame: `docs/program/issues/SPEC-GEOMETRY-AREA-HULL-INTERSECT-BOUND.md`
at `16e1dad2e7693d202f6912c0b527352b0c9e4b43`.
Architect AC-0: `evt_7rs9vfnw82p2z`.

The accepted open client applies the public law to arbitrary `b` and
`c`. The closed controls use disjoint point boxes, overlapping two-by-two
boxes, and the same two-by-two box twice. They show the numerical
boundary, but do not establish the generic law. On the repeated-box
pair, the full bound is `8 ≤ 4 + 4`; dropping only the intersection term
gives the false `8 ≤ 4`.

## Accepted client and closed controls

```ken
import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue, leq_nat)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox
  (Box, MkPoint, MkBox, area, hull, intersect,
   area_hull_intersect_bound)

const one : Nat = Suc Zero
const two : Nat = Suc one
const four : Nat = Suc (Suc two)
const eight : Nat = Suc (Suc (Suc (Suc four)))
const nine : Nat = Suc eight

const cell_low : Box = MkBox (MkPoint Zero Zero) (MkPoint Zero Zero)
const cell_high : Box = MkBox (MkPoint two two) (MkPoint two two)
const square_low : Box = MkBox (MkPoint Zero Zero) (MkPoint one one)
const square_mid : Box = MkBox (MkPoint one one) (MkPoint two two)

theorem bound_open (b : Box) (c : Box)
    : CatalogIsTrue
        (leq_nat
          (add (area b) (area c))
          (add (area (hull b c)) (area (intersect b c)))) =
  area_hull_intersect_bound b c

theorem disjoint_cells_slack
    : CatalogIsTrue
        (leq_nat
          (add (area cell_low) (area cell_high))
          (add (area (hull cell_low cell_high))
               (area (intersect cell_low cell_high)))) =
  Proved

theorem disjoint_cells_low_area : Equal Nat (area cell_low) one = Proved
theorem disjoint_cells_high_area : Equal Nat (area cell_high) one = Proved
theorem disjoint_cells_hull_area : Equal Nat (area (hull cell_low cell_high)) nine = Proved
theorem disjoint_cells_intersection_area : Equal Nat (area (intersect cell_low cell_high)) Zero = Proved

theorem overlap_squares_slack
    : CatalogIsTrue
        (leq_nat
          (add (area square_low) (area square_mid))
          (add (area (hull square_low square_mid))
               (area (intersect square_low square_mid)))) =
  Proved

theorem overlap_low_area : Equal Nat (area square_low) four = Proved
theorem overlap_mid_area : Equal Nat (area square_mid) four = Proved
theorem overlap_hull_area : Equal Nat (area (hull square_low square_mid)) nine = Proved
theorem overlap_intersection_area : Equal Nat (area (intersect square_low square_mid)) one = Proved

theorem same_square_tight_bound
    : CatalogIsTrue
        (leq_nat
          (add (area square_low) (area square_low))
          (add (area (hull square_low square_low))
               (area (intersect square_low square_low)))) =
  Proved

theorem same_square_sum : Equal Nat (add (area square_low) (area square_low)) eight = Proved
theorem same_square_hull_area : Equal Nat (area (hull square_low square_low)) four = Proved
theorem same_square_intersection_area : Equal Nat (area (intersect square_low square_low)) four = Proved
```

### `stdlib/geometry/area-hull-intersect-bound-open`

- spec: `spec/50-stdlib/67-geometry.md` §29.
- promise class: durable invariant.
- given: open `b, c : Box`, with no premises.
- expect: the `bound_open` client is accepted by applying
  `area_hull_intersect_bound b c`.
- measured: Architect AC-0 reports that this client was accepted in its
  scratch D0.
- claimed: for every pair of boxes, the sum of their areas is bounded
  by the area of their hull plus the area of their intersection.
- gap: finite closed examples do not establish the generic theorem.
- controls: closed rows below show the inequality with slack for disjoint
  and overlapping boxes; the repeated-box row is tight.
- why: `b` and `c` remain open in the accepted theorem, so its proof
  depends on the public law rather than closed computation.

## The open goal is not closed by bare proof terminals

For each trial, start from a fresh copy of the accepted client's imports,
constants, and closed controls. Keep the same `bound_open` type and
replace only its body with the terminal shown.

```ken
theorem bound_open (b : Box) (c : Box)
    : CatalogIsTrue
        (leq_nat
          (add (area b) (area c))
          (add (area (hull b c)) (area (intersect b c)))) =
  Refl
```

### `stdlib/geometry/area-hull-intersect-bound-open-refl-refusal`

- spec: `spec/50-stdlib/67-geometry.md` §29.
- promise class: durable invariant.
- given: the same open theorem type, closed with bare `Refl` in a fresh
  copy of the accepted prefix.
- expect: the claim is refused at `bound_open`; no diagnostic message or
  finer source location is pinned.
- measured: Architect AC-0 observed this refusal in a scratch copy.
- claimed: bare reflexivity does not close this open proposition by
  conversion.
- gap: this does not characterize all valid proofs of the proposition.
- why: the boxes remain open, and `Refl` does not apply the public law.

```ken
theorem bound_open (b : Box) (c : Box)
    : CatalogIsTrue
        (leq_nat
          (add (area b) (area c))
          (add (area (hull b c)) (area (intersect b c)))) =
  Proved
```

### `stdlib/geometry/area-hull-intersect-bound-open-proved-refusal`

- spec: `spec/50-stdlib/67-geometry.md` §29.
- promise class: durable invariant.
- given: the same open theorem type, closed with bare `Proved` in a
  fresh copy of the accepted prefix.
- expect: the claim is refused at `bound_open`; no diagnostic message or
  finer source location is pinned.
- measured: Architect AC-0 observed this refusal in a scratch copy.
- claimed: bare `Proved` does not close this open goal without supplying
  the law application.
- gap: this is not a statement that valid proofs of the generic law are
  unavailable.
- why: the open goal does not reduce to a closed proposition for
  `Proved` to introduce.

## Closed controls with slack

### `stdlib/geometry/area-hull-intersect-bound-disjoint-cells`

- spec: `spec/50-stdlib/67-geometry.md` §29.
- promise class: durable invariant.
- given: point boxes at `(0,0)` and `(2,2)`.
- expect: each area is 1, the hull area is 9, the intersection area is
  0, and the stated bound is accepted as `2 ≤ 9 + 0`.
- measured: Architect AC-0 reports the closed inequality and its hull
  and intersection area controls accepted in scratch. The seed adds
  explicit point-box area controls as authored expectations.
- claimed: disjoint boxes are covered by the no-premise law, with a
  disjoint intersection contributing zero area.
- gap: this fixed pair does not establish the generic law.
- why: neither box contains the other, and the hull contains the gap
  between the two point boxes.

### `stdlib/geometry/area-hull-intersect-bound-overlapping-squares`

- spec: `spec/50-stdlib/67-geometry.md` §29.
- promise class: durable invariant.
- given: two-by-two boxes from `(0,0)` to `(1,1)` and from `(1,1)` to
  `(2,2)`.
- expect: each area is 4, the hull area is 9, the intersection area is
  1, and the stated bound is accepted as `8 ≤ 9 + 1`.
- measured: Architect AC-0 reports the closed inequality and the
  intersection area control accepted in scratch. The seed adds explicit
  input-area controls as authored expectations.
- claimed: the law covers overlapping boxes with a shared corner.
- gap: this fixed pair does not establish the generic law.
- why: the shared point contributes intersection area 1, while the
  hull spans three inclusive positions on each axis.

## Refuse the same-form claim with the intersection omitted

For the refusal, start from a fresh copy of the accepted client and
append the following declarations. The accepted `same_square_tight_bound`
uses the same box pair and proof form, with the intersection term present.
The false-value control establishes that the dropped-term comparison is
false before the twin is checked.

```ken
theorem dropped_meet_value_false :
  Equal Bool
    (leq_nat
      (add (area square_low) (area square_low))
      (area (hull square_low square_low)))
    False = Proved

theorem dropped_meet_twin
    : CatalogIsTrue
        (leq_nat
          (add (area square_low) (area square_low))
          (area (hull square_low square_low))) =
  Proved
```

### `stdlib/geometry/area-hull-intersect-bound-drop-intersection-refusal`

- spec: `spec/50-stdlib/67-geometry.md` §29.
- promise class: durable invariant.
- given: the accepted prefix with `square_low` used for both boxes,
  followed by the closed false-value control and `dropped_meet_twin`.
- expect: `dropped_meet_value_false` is accepted and the twin is refused
  at its declaration; no diagnostic message or finer source location
  is pinned.
- measured: Architect AC-0 reports that the twin was refused with
  `KernelRejected(TypeMismatch)` in its scratch D0. The explicit
  same-square true bound and false-value equality are authored controls.
- claimed: the intersection term is necessary for this bound; dropping
  it makes the same-form `8 ≤ 4` claim false.
- gap: this counterexample does not replace the generic law or quantify
  over other pairs of boxes.
- controls: the accepted prefix establishes `area square_low = 4`,
  `area (hull square_low square_low) = 4`, and the full `8 ≤ 4 + 4`
  bound. The added value control establishes that the dropped comparison
  is false.
- why: only the intersection term is removed from the right side; the
  box pair, proposition shape, and `Proved` terminal stay fixed.

## Evidence boundary and provenance

Architect AC-0 `evt_7rs9vfnw82p2z` reports scratch D0 checks of the
accepted client, the closed controls, the two bare-terminal probes, and
the false twin. Its D0 was based on `de82614f5`; the Spec handoff
`evt_7ap040ynenqy3` records that NatBox, Nat Order, Nat Arithmetic, and
Spec 67 blobs are identical on assigned base `80a2f84e9`. The public
law is not present in that base's catalog, so this seed child has not
been checked against the base without the separately assigned catalog
addition. These are AC-0 scratch measurements, not CV execution or
official conformance-runner results. No assembled AC-T, CI, publication,
or landing is claimed.

Provenance: first-party Ken Spec §29, the Steward frame, Architect
AC-0, and direct arithmetic from the inclusive-span contract. No
external references, `local/refs`, copyleft sources, or source-expression
transcription were used. This seed records authored expectations; it
has not been run by CV or the official conformance runner.