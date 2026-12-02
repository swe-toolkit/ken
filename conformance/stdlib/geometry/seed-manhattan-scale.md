# Manhattan scaling conformance seeds

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §28.
Frame: `docs/program/issues/SPEC-GEOMETRY-MANHATTAN-SCALE.md`.
Architect AC-0: `evt_4h60p6kykr2g3`.

The accepted client is open in both points and the scale factor. It applies
NatBox's attached public law `manhattan::scale`. Closed controls show the
unscaled distance is one and the distance after scaling by two is two.
`scaled_closed_by_law` applies the law to those same points; the same-form
`control_scaled_closed` proves the true closed equality without the law.

## Accepted open client and closed controls

### geometry/manhattan-scale-open-law-and-closed-controls

The accepted source fence is the full prefix:

```ken
import Data.Numeric.Nat.Arithmetic (mul)
import Algorithm.Geometry.NatBox (Point, MkPoint, manhattan)

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one

theorem scaled_distance_open
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (k : Nat)
    : Equal Nat
        (manhattan (MkPoint (mul px k) (mul py k)) (MkPoint (mul qx k) (mul qy k)))
        (mul (manhattan (MkPoint px py) (MkPoint qx qy)) k) =
  (proof scale for manhattan) px py qx qy k

const p : Point = MkPoint zero zero
const q : Point = MkPoint one zero
const scaled_p : Point = MkPoint (mul zero two) (mul zero two)
const scaled_q : Point = MkPoint (mul one two) (mul zero two)

theorem original_distance_is_one : Equal Nat (manhattan p q) one = Proved

theorem scaled_distance_is_two : Equal Nat (manhattan scaled_p scaled_q) two = Proved

theorem scaled_closed_by_law
    : Equal Nat (manhattan scaled_p scaled_q) (mul (manhattan p q) two) =
  (proof scale for manhattan) zero zero one zero two

theorem control_scaled_closed
    : Equal Nat (manhattan scaled_p scaled_q) (mul (manhattan p q) two) =
  Proved
```

- spec: `spec/50-stdlib/67-geometry.md` §28.
- promise class: durable invariant.
- given: the accepted source fence above.
- expect: the open theorem is accepted by applying `manhattan::scale`;
  all four closed controls are accepted.
- claimed: for arbitrary coordinates and `k`, scaling both points by `k`
  scales their Manhattan distance by `k`.
- gap: the open client establishes public-law usability, not the law's body
  or the package's trusted-base delta.
- controls: the original points have distance one; their scaled points have
  distance two; `scaled_closed_by_law` applies the law to these points; and
  `control_scaled_closed` proves the same true closed equality directly.
- why: all five law binders remain open in `scaled_distance_open`, so its
  accepted result is not obtained by fixing a computable instance. The D0
  reports that `Refl` and `Proved` refuse this open goal. The law case keeps
  `k` open; at `k = Zero` the goal computes away.

## Scaling the points does not preserve their distance

For this case, start from a fresh copy of the full accepted prefix above and
append only the twin below. The second source fence contains only that
appended declaration, so the accepted prefix does not include the twin.

```ken
theorem refuse_scale_preserves_distance
    : Equal Nat (manhattan scaled_p scaled_q) (manhattan p q) =
  Proved
```

### geometry/manhattan-scaling-invariance-refusal

- spec: `spec/50-stdlib/67-geometry.md` §28.
- promise class: durable invariant.
- given: a fresh copy of the accepted prefix followed by the twin alone.
- expect: the twin is refused with `KernelRejected(TypeMismatch)` within
  its declaration. Do not pin a finer span or diagnostic wording.
- claimed: scaling both points does not leave this distance unchanged.
- gap: the refusal alone does not establish that the claim is false.
- controls: in the accepted prefix, the distance from `(0, 0)` to `(1, 0)`
  is one, while the distance after scaling both points by two is two.
  The same-form `control_scaled_closed` proves the scaled distance equals
  the original distance multiplied by two.
- why: the twin asserts equality of the closed distances two and one using
  the same `Proved` form as the true closed control. Its rejection therefore
  discriminates the false invariance claim, not an unsupported proof form.

## Provenance and evidence boundary

The exact assigned base is
`0b4c434d7a7f33217d7de67ddd91f572441a94bf`. Architect AC-0 reports that
this open law application accepts and that `Refl` and `Proved` refuse the
open goal; it also reports the closed values one and two and the twin's
`KernelRejected(TypeMismatch)` result. These are D0 scratch observations,
not execution of this CV child. No external reference implementations were
consulted and there was no copyleft contact. This seed records authored
expectations; no official conformance runner, CI, assembly, publication, or
landing is claimed.
