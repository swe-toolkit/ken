# A waypoint inside the coordinate hull splits Manhattan distance

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §30.
Architect AC-0: `evt_21hhfypnjzm7d`.

This seed covers the public `manhattan_between_additive` law. It is red
until the §30 catalog theorem is available. Its sole premise uses the hull
of singleton boxes, so the waypoint may lie between the endpoints in
either orientation on either axis. The open client checks the law at
arbitrary points. Closed controls establish the mixed-orientation
boundary and the outside counterexample; they do not replace the generic
law application.

## Accepted open application

The three points remain open. The proof applies the public law and passes
the containment hypothesis to it.

```ken
import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox
  (Point, MkPoint, MkBox, hull, contains, manhattan,
   manhattan_between_additive)

theorem manhattan_between_additive_open
      (a : Point) (b : Point) (c : Point)
    : CatalogIsTrue (contains (hull (MkBox a a) (MkBox c c)) b)
      → Equal Nat
          (manhattan a c)
          (add (manhattan a b) (manhattan b c)) =
  λwithin. manhattan_between_additive a b c within
```

### `geometry/manhattan-between-additive-open-client`

- spec: `spec/50-stdlib/67-geometry.md` §30.
- promise class: durable invariant.
- given: arbitrary open points `a`, `b`, and `c`, with the hull
  containment as a hypothesis.
- expect: the client is accepted by applying
  `manhattan_between_additive` to the hypothesis.
- measured: AC-0 checked a corresponding open D0 application using direct
  partial application, not this seed's named-law declaration.
- claimed: a waypoint in the coordinate hull splits Manhattan distance.
- gap: the client checks public-law usability, not the generic proof body.
- why: all three points remain open, and the proof cites the public law.

## Mixed orientation: the hull premise and split hold

Let `a = (0,3)`, `c = (2,0)`, and `b = (1,1)`. The coordinate hull
contains `b`, though the box written directly from `a` to `c` is
inverted on the y axis and does not contain it. The distances are
`manhattan a c = 5`, `manhattan a b = 3`, and `manhattan b c = 2`.
The accepted split below is established by applying the law, not by
closing its conclusion with computation alone.

```ken
import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox
  (Point, MkPoint, MkBox, hull, contains, manhattan,
   manhattan_between_additive)

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const three : Nat = Suc two
const five : Nat = Suc (Suc (Suc (Suc (Suc zero))))

const a : Point = MkPoint zero three
const c : Point = MkPoint two zero
const b : Point = MkPoint one one

theorem waypoint_is_in_coordinate_hull :
  CatalogIsTrue (contains (hull (MkBox a a) (MkBox c c)) b) = Proved

theorem endpoint_box_does_not_contain_waypoint :
  Equal Bool (contains (MkBox a c) b) False = Proved

theorem mixed_direct_distance_is_five :
  Equal Nat (manhattan a c) five = Proved

theorem mixed_first_leg_is_three :
  Equal Nat (manhattan a b) three = Proved

theorem mixed_second_leg_is_two :
  Equal Nat (manhattan b c) two = Proved

theorem mixed_split_by_public_law :
  Equal Nat
    (manhattan a c)
    (add (manhattan a b) (manhattan b c)) =
  manhattan_between_additive a b c Proved
```

### `geometry/manhattan-between-additive-mixed-orientation-control`

- spec: `spec/50-stdlib/67-geometry.md` §30.
- promise class: durable invariant.
- given: the fixed mixed-orientation points above.
- expect: the hull contains `b`; the directly ordered box does not;
  the closed split is accepted by applying the public law.
- measured: AC-0 checked a corresponding closed-law D0 case using a
  named containment proof, not this seed's inline `Proved` witness. The
  narrow-premise probe rejected a positive containment claim, not this
  seed's accepted `Equal Bool ... False` control.
- claimed: `5 = 3 + 2` holds under the hull-containment premise.
- gap: the finite points do not establish the generic law.
- why: the control exercises the hull premise where `MkBox a c` would
  exclude the waypoint.

## The outside point does not split the distance

For `a = (0,3)`, `c = (2,0)`, and `outside = (3,1)`, the outside
point is not in the coordinate hull. The direct distance is `5`,
while the two legs are `5` and `2`; the claimed equation is therefore
`5 = 5 + 2`, which is false. Start from a fresh copy of the mixed-
orientation prefix; append the outside point and its value controls,
then the false claim.

```ken
const outside : Point = MkPoint three one

theorem outside_point_is_not_in_coordinate_hull :
  Equal Bool
    (contains (hull (MkBox a a) (MkBox c c)) outside)
    False = Proved

theorem outside_direct_distance_is_five :
  Equal Nat (manhattan a c) five = Proved

theorem outside_first_leg_is_five :
  Equal Nat (manhattan a outside) five = Proved

theorem outside_second_leg_is_two :
  Equal Nat (manhattan outside c) two = Proved

theorem false_outside_split_claim :
  Equal Nat
    (manhattan a c)
    (add (manhattan a outside) (manhattan outside c)) = Proved
```

### `geometry/manhattan-between-additive-outside-control`

- spec: `spec/50-stdlib/67-geometry.md` §30.
- promise class: durable invariant.
- given: a fresh accepted mixed-orientation prefix and the outside point.
- expect: the containment and distance-value controls are accepted; the
  false split claim is rejected. No diagnostic stage or wording is pinned.
- measured: AC-0 checked the outside false equation and total 7 in D0;
  the individual containment and distance assertions here are authored
  expectations, not D0 runs.
- claimed: hull containment is required; this outside point gives
  `5 = 5 + 2`, not a split of the endpoint distance.
- gap: the finite counterexample does not characterize all points
  outside the hull.
- why: the controls establish the false equation independently of the
  refusal.

## Dropping the premise does not supply its proof

Start from a fresh copy of the accepted open prefix and append the
same-form theorem below. It drops only the containment premise while
retaining the public law application. The law still requires a proof
that `b` lies in the coordinate hull.

```ken
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox
  (Point, manhattan, manhattan_between_additive)

theorem refused_without_containment
      (a : Point) (b : Point) (c : Point)
    : Equal Nat
        (manhattan a c)
        (add (manhattan a b) (manhattan b c)) =
  manhattan_between_additive a b c
```

### `geometry/manhattan-between-additive-premise-dropped-refusal`

- spec: `spec/50-stdlib/67-geometry.md` §30.
- promise class: durable invariant.
- given: the fresh open prefix with the containment premise removed.
- expect: the declaration is rejected because the cited law still
  requires its containment argument; no diagnostic is pinned.
- measured: AC-0 observed a corresponding missing-premise refusal in D0;
  this seed's exact declaration is an authored expectation.
- claimed: the law's sole premise is required for its application.
- gap: the refusal does not restrict other valid proofs of an
  unconditional equality at particular points.
- why: only the premise is dropped; the open points and law citation
  remain the same.

## Evidence boundary

The contract source is Spec child
`8b8994272934aafa28c150b814dcd36310bd4393`, §30. D0 observations are
from Architect AC-0 `evt_21hhfypnjzm7d`, with their scope clarified by
Spec-author review `evt_4aajb4w7rep6e`; they are not executions of these
literal seed fences. The task assignment is in Steward's frame message
`evt_3jsewvg3hyfeh`. No external references, `local/refs`, or copyleft
material were consulted.

Architect's open `Refl` and `Proved` outcomes are attributed D0
observations only. This seed does not require those refusals or pin any
diagnostic for them. The committed seed is an authored expectation; CV
ran no tests, and it has not been executed by the official conformance
runner. No assembled AC-T, CI, publication, landing, or measured landed-
trust result is claimed.
