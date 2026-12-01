Orientation on the main diagonal

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §18.1 and §27.
Frame: `docs/program/issues/SPEC-GEOMETRY-ORIENT-DIAGONAL-COLLINEAR.md`.

These cases exercise the public law for three points on `x = y`. The
points may all be distinct. The off-diagonal twin changes only the last
point from `(1, 1)` to `(1, 0)`.

## Accepted client

```ken
import Algorithm.Geometry.NatOrientation (orient, orient_diagonal)
import Algorithm.Geometry.NatBox (Point, MkPoint)
import Core.Logic.OrdResult (OrdResult, Eq, Lt)

const n0 : Nat = Zero
const n1 : Nat = Suc n0
const n2 : Nat = Suc n1

const p00 : Point = MkPoint n0 n0
const p11 : Point = MkPoint n1 n1
const p22 : Point = MkPoint n2 n2
const p10 : Point = MkPoint n1 n0

theorem diagonal_closed_is_eq
  : Equal OrdResult (orient p00 p11 p22) Eq = Proved

theorem diagonal_closed_law_application
  : Equal OrdResult (orient p00 p11 p22) Eq =
    orient_diagonal n0 n1 n2

theorem diagonal_open_law_application
      (xa : Nat) (xb : Nat) (xc : Nat)
    : Equal OrdResult
        (orient (MkPoint xa xa) (MkPoint xb xb) (MkPoint xc xc)) Eq =
      orient_diagonal xa xb xc

theorem diagonal_twin_is_lt
  : Equal OrdResult (orient p00 p11 p10) Lt = Proved
```

### `stdlib/geometry/orient-diagonal-collinear`

- spec: §18.1 and §27.
- promise class: durable invariant.
- given: the closed diagonal triple, its public law application, the open
  diagonal law application, and the off-diagonal twin.
- expect: the closed diagonal result is `Eq`; both law applications
  typecheck; the twin's turn is `Lt`.
- why: for a diagonal triple, the cross sums in §18.1 both equal
  `add (add (mul xa xb) (mul xb xc)) (mul xc xa)`. The twin has cross
  sums 0 and 1, so its turn is `Lt`.

## Isolated refusals

For each refusal, start from a fresh copy of the complete accepted client
above and append only its theorem. Do not combine refusals in one source.

### `stdlib/geometry/refuse-open-diagonal-by-refl`

- spec: §18.1, §27, and `spec/30-surface/39-elaboration.md` §5.6.
- promise class: durable invariant.
- given: the accepted client and the open diagonal row, closed by `Refl`.
- expect: elaboration refuses with `ElabError::TypeMismatch` at the
  appended `Refl` expression.
- why: the open cross-sum comparison is not definitionally equal to `Eq`;
  the `compare::self_eq` proof is not a conversion rule.

```ken
theorem refuse_open_diagonal_by_refl
      (xa : Nat) (xb : Nat) (xc : Nat)
    : Equal OrdResult
        (orient (MkPoint xa xa) (MkPoint xb xb) (MkPoint xc xc)) Eq = Refl
```

### `stdlib/geometry/refuse-open-diagonal-by-proved`

- spec: §18.1 and §27.
- promise class: durable invariant.
- given: a fresh accepted-client prefix and the same open diagonal row,
  closed by `Proved`.
- expect: `KernelRejected(TypeMismatch)` at the appended theorem.
- why: `Proved` does not supply the general `compare::self_eq` proof;
  the accepted law application is a distinct proof route.

```ken
theorem refuse_open_diagonal_by_proved
      (xa : Nat) (xb : Nat) (xc : Nat)
    : Equal OrdResult
        (orient (MkPoint xa xa) (MkPoint xb xb) (MkPoint xc xc)) Eq = Proved
```

### `stdlib/geometry/refuse-off-diagonal-eq-by-proved`

- spec: §18.1 and §27.
- promise class: durable invariant.
- given: a fresh accepted-client prefix and its off-diagonal twin.
- expect: `KernelRejected(TypeMismatch)` when the twin's turn is claimed
  to be `Eq`.
- why: the accepted control establishes that the same triple turns `Lt`.

```ken
theorem refuse_off_diagonal_eq_by_proved
  : Equal OrdResult (orient p00 p11 p10) Eq = Proved
```

### `stdlib/geometry/refuse-off-diagonal-eq-by-diagonal-law`

- spec: §18.1 and §27.
- promise class: durable invariant.
- given: a fresh accepted-client prefix and the off-diagonal twin.
- expect: `KernelRejected(TypeMismatch)` when the twin's `Eq` claim is
  supplied by `orient_diagonal n0 n1 n1`.
- why: that application has third point `(1, 1)`, not the twin's
  third point `(1, 0)`.

```ken
theorem refuse_off_diagonal_eq_by_diagonal_law
  : Equal OrdResult (orient p00 p11 p10) Eq =
    orient_diagonal n0 n1 n1
```

### `stdlib/geometry/refuse-open-off-diagonal-eq-by-diagonal-law`

- spec: §18.1 and §27.
- promise class: durable invariant.
- given: a fresh accepted-client prefix and an open off-diagonal row.
- expect: `KernelRejected(TypeMismatch)` at the appended theorem.
- why: `orient_diagonal xa xb xc` has a third point `(xc, xc)`, while
  this row's third point is `(xc, xa)`.

```ken
theorem refuse_open_off_diagonal_eq_by_diagonal_law
      (xa : Nat) (xb : Nat) (xc : Nat)
    : Equal OrdResult
        (orient (MkPoint xa xa) (MkPoint xb xb) (MkPoint xc xa)) Eq =
      orient_diagonal xa xb xc
```

## Honest residual

The open diagonal row can also close by applying `compare::self_eq`
directly to the shared cross sum. The accepted row tests the open law
interface and distinguishes it from computation alone; it does not claim
the public law is the only proof.

## Evidence boundary

This seed is authored on exact base
`1adf6731fa2698a789d40a8bb321622e846ef81b` from the Architect's AC-0
ruling and the existing Ken specification. No external reference was
consulted or copied. The ruling's scratch checks are not this seed's
execution. No Ken check, package test, official conformance execution,
CI, publication, or landing is claimed.
