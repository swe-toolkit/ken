# The hull width of intervals with a shared member

Format: `../../README.md`.
Spec: `spec/50-stdlib/68-numerical.md` §29.
Frame: `docs/program/issues/SPEC-NUMERICAL-INTERVAL-HULL-WIDTH-OVERLAP.md`.
Architect AC-0: `evt_6h1mhpkweapnp`; seed rows: `evt_57r4a2c96k4jh`.

Each row is an independent source file: concatenate the shared prefix below
with exactly one row declaration. Do not combine row declarations. The two
overlap-value controls in AC-0 row C4 are separate one-declaration cases
here. The closed controls ground the disjoint twin's false bound and
distinguish it from the accepted overlap bound. The open `Refl` and `Proved`
probes test those exact proof forms; they do not claim that no other proof
exists.

`MkRational n Zero` represents the natural value `n`. Thus `r0` through
`r4` denote zero through four. The closed intervals below are ordered, so
their widths are their upper endpoints minus their lower endpoints.

## Shared prefix

```ken
import Core.Classes.LawfulClasses (IsTrue)
import Data.Numeric.Rational (Rational, MkRational, rational_add, rational_leq, rational_equiv)
import Algorithm.Numeric.RationalInterval (Interval, MkInterval, interval_contains, interval_hull, interval_width, interval_width_hull)
const r0 : Rational = MkRational Zero Zero
const r1 : Rational = MkRational (Suc Zero) Zero
const r2 : Rational = MkRational (Suc (Suc Zero)) Zero
const r3 : Rational = MkRational (Suc (Suc (Suc Zero))) Zero
const r4 : Rational = MkRational (Suc (Suc (Suc (Suc Zero)))) Zero
```

## Accepted open law client

### stdlib/numerical/interval-hull-width-open

- spec: §29, `interval_width_hull`.
- promise class: durable invariant.
- given: the shared prefix and this open client (AC-0 A1).
- expect: accepts.
- measured: the public law applies with `i`, `j` and `x` open.
- claimed: a common member implies the width bound for the hull.
- gap: application checks the public type, not its generic proof body.
- why: no endpoint order or strict-overlap premise is supplied.

```ken
theorem open_hull_width (i : Interval) (j : Interval) (x : Rational)
    : IsTrue (interval_contains i x) → IsTrue (interval_contains j x) → IsTrue (rational_leq (interval_width (interval_hull i j)) (rational_add (interval_width i) (interval_width j))) = interval_width_hull i j x
```

## Open proof-form refusals

Each row is checked with a fresh copy of the shared prefix. Its type is the
same as the accepted open client; only the proof form changes.

### stdlib/numerical/interval-hull-width-open-refl-refused

- spec: §29, the open-law observation.
- promise class: durable invariant.
- given: the shared prefix and open goal with `Refl` as body (AC-0 R1).
- expect: refuses because the equality endpoints are not convertible; do
  not pin a diagnostic message or token span.
- measured: the goal retains open interval and rational variables.
- claimed: `Refl` does not close this non-convertible goal by computation.
- gap: this probe does not claim that another proof term cannot establish it.
- why: `Refl` requires its equality endpoints to be definitionally equal.

```ken
theorem open_hull_refl (i : Interval) (j : Interval) (x : Rational) : IsTrue (interval_contains i x) → IsTrue (interval_contains j x) → IsTrue (rational_leq (interval_width (interval_hull i j)) (rational_add (interval_width i) (interval_width j))) = λh1. λh2. Refl
```

### stdlib/numerical/interval-hull-width-open-proved-refused

- spec: §29, the open-law observation.
- promise class: durable invariant.
- given: the shared prefix and open goal with `Proved` as body (AC-0 R2).
- expect: refuses because `Proved : Top` does not inhabit this open goal;
  do not pin a diagnostic message or token span.
- measured: the goal does not reduce to `Top` by computation.
- claimed: this `Proved` term is not a substitute for the public law.
- gap: this does not claim that no other checked proof term exists.
- why: the successful open client applies `interval_width_hull` instead.

```ken
theorem open_hull_proved (i : Interval) (j : Interval) (x : Rational) : IsTrue (interval_contains i x) → IsTrue (interval_contains j x) → IsTrue (rational_leq (interval_width (interval_hull i j)) (rational_add (interval_width i) (interval_width j))) = λh1. λh2. Proved
```

## Disjoint-interval arithmetic controls

These independent closed controls establish the two values in the false
bound twin: the hull has width three and the sum of widths is two.

### stdlib/numerical/interval-hull-disjoint-width-three

- spec: §29, width and hull definitions.
- promise class: durable invariant.
- given: the shared prefix and disjoint intervals `[0,1]`, `[2,3]` (C1).
- expect: accepts, establishing the hull width is equivalent to three.
- measured: closed `rational_equiv` against `r3`.
- claimed: the computed hull is `[0,3]` by value.
- gap: this one fixture does not characterize all hull widths.
- why: it grounds the false bound's left-hand value independently.

```ken
theorem disjoint_hull_three : rational_equiv (interval_width (interval_hull (MkInterval r0 r1) (MkInterval r2 r3))) r3 = Proved
```

### stdlib/numerical/interval-hull-disjoint-width-sum-two

- spec: §29, width and addition definitions.
- promise class: durable invariant.
- given: the shared prefix and disjoint intervals `[0,1]`, `[2,3]` (C2).
- expect: accepts, establishing the width sum is equivalent to two.
- measured: closed `rational_equiv` against `r2`.
- claimed: the two unit widths sum to two.
- gap: this one fixture does not characterize all width sums.
- why: it grounds the false bound's right-hand value independently.

```ken
theorem disjoint_sum_two : rational_equiv (rational_add (interval_width (MkInterval r0 r1)) (interval_width (MkInterval r2 r3))) r2 = Proved
```

## Refuse the bound for disjoint intervals

Append each refusal declaration separately to a fresh shared prefix. The
arithmetic controls above show the claim is `3 ≤ 2`, not a prover gap.

### stdlib/numerical/reject-disjoint-hull-width-bound

- spec: §29, the bound's shared-member premise.
- promise class: durable invariant.
- given: the shared prefix and `[0,1]`, `[2,3]`, with no shared member (T1).
- expect: kernel refusal as `TypeMismatch` at this declaration; do not pin
  an error code, message or span.
- measured: the claim says the width-three hull is bounded by a width sum
  of two, established by the preceding arithmetic controls.
- claimed: the bound does not hold for this disjoint pair.
- gap: one false instance does not characterize all disjoint pairs.
- controls: the overlap control accepts the same bound form.
- why: the premise is absent and the numeric conclusion is false.

```ken
theorem disjoint_hull_width : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r1) (MkInterval r2 r3))) (rational_add (interval_width (MkInterval r0 r1)) (interval_width (MkInterval r2 r3)))) = Proved
```

### stdlib/numerical/reject-disjoint-law-application

- spec: §29, both ordered membership premises.
- promise class: durable invariant.
- given: the shared prefix and `x = 1` for `[0,1]`, `[2,3]` (T2).
- expect: kernel refusal as `TypeMismatch` at this declaration; do not pin
  an error code, message or span.
- measured: the first membership is true and the second is false.
- claimed: the law requires evidence that the same `x` belongs to both.
- gap: the false second premise is distinct from the false bound twin.
- controls: the overlap-law client supplies two true membership proofs.
- why: `1` is not a member of `[2,3]`.

```ken
theorem disjoint_by_law : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r1) (MkInterval r2 r3))) (rational_add (interval_width (MkInterval r0 r1)) (interval_width (MkInterval r2 r3)))) = interval_width_hull (MkInterval r0 r1) (MkInterval r2 r3) r1 Proved Proved
```

## Overlapping-interval controls

For `[0,2]` and `[1,3]`, the shared member is one, the hull width is
three, and the sum of widths is four. The closed bound is accepted both
by `Proved` and by the public law application.

### stdlib/numerical/interval-hull-overlap-width-bound

- spec: §29, width bound for a shared member.
- promise class: durable invariant.
- given: the shared prefix and `[0,2]`, `[1,3]` (C3).
- expect: accepts the closed bound by `Proved`.
- measured: the hull width is three and the width sum is four.
- claimed: this overlapping pair satisfies the public bound.
- gap: a closed instance does not establish the generic law.
- why: this is the positive control for the disjoint false twin.

```ken
theorem overlap_hull_width : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r2) (MkInterval r1 r3))) (rational_add (interval_width (MkInterval r0 r2)) (interval_width (MkInterval r1 r3)))) = Proved
```

### stdlib/numerical/interval-hull-overlap-hull-width-three

- spec: §29, width and hull definitions.
- promise class: durable invariant.
- given: the shared prefix and `[0,2]`, `[1,3]` (C4, hull width).
- expect: accepts, establishing the hull width is equivalent to three.
- measured: closed `rational_equiv` against `r3`.
- claimed: the computed hull is `[0,3]` by value.
- gap: this one fixture does not characterize all hull widths.
- why: it grounds the positive bound's left-hand value.

```ken
theorem overlap_hull_three : rational_equiv (interval_width (interval_hull (MkInterval r0 r2) (MkInterval r1 r3))) r3 = Proved
```

### stdlib/numerical/interval-hull-overlap-width-sum-four

- spec: §29, width and addition definitions.
- promise class: durable invariant.
- given: the shared prefix and `[0,2]`, `[1,3]` (C4, width sum).
- expect: accepts, establishing the width sum is equivalent to four.
- measured: closed `rational_equiv` against `r4`.
- claimed: the two widths sum to four.
- gap: this one fixture does not characterize all width sums.
- why: it grounds the positive bound's right-hand value.

```ken
theorem overlap_sum_four : rational_equiv (rational_add (interval_width (MkInterval r0 r2)) (interval_width (MkInterval r1 r3))) r4 = Proved
```

### stdlib/numerical/interval-hull-overlap-law-application

- spec: §29, `interval_width_hull`.
- promise class: durable invariant.
- given: the shared prefix and `[0,2]`, `[1,3]`, with shared member one (A2).
- expect: accepts by application of the public law.
- measured: the law receives two true membership proofs for the same `x`.
- claimed: the overlapping pair satisfies the law through its public API.
- gap: closed application does not establish the generic proof body.
- controls: the open law client checks generic application separately.
- why: it is the accepted control for the disjoint law-application twin.

```ken
theorem overlap_by_law : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r2) (MkInterval r1 r3))) (rational_add (interval_width (MkInterval r0 r2)) (interval_width (MkInterval r1 r3)))) = interval_width_hull (MkInterval r0 r2) (MkInterval r1 r3) r1 Proved Proved
```

## Evidence boundary

Architect AC-0 measured these source rows with `ken check` on its D0,
including the open law application, both open proof-form refusals, the
disjoint arithmetic controls and twins, and the overlap controls. Those are
scratch measurements, not execution of this authored seed. CV ran no Ken
check, package test, or official conformance runner. No assembled AC-T,
CI, publication, landing, or landed trusted-base measurement is claimed.

The seed was authored from first-party Ken, the Steward frame, and Architect
AC-0 only. No external or `local/refs` material was consulted.