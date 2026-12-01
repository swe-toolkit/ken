# Multiplying a point scales interval width

Format: `../../README.md`.
Spec: `spec/50-stdlib/68-numerical.md` §27.
Architect AC-0: `evt_4k239rz66wb16`.
Base: `d08c672349cfed66831c629a00f80beff1cfdd39`.

`interval_width_mul_point` states that multiplying an interval by a
point scales its width by that point, without an endpoint-order premise.
The open row needs the public law. The addition twin is false: for
`[1, 3]` and `2`, the product width is four while the sum width is two.
The inverted interval controls check that both sides scale to zero.

## Shared prefix

Use this prefix for each trial, with a fresh source for each refusal.

```ken
import Data.Numeric.Rational
  (Rational, MkRational, rational_equiv, rational_mul, rational_zero)
import Algorithm.Numeric.RationalInterval
  (Interval, MkInterval, interval_add, interval_mul, interval_point,
   interval_width, interval_width_mul_point)

const one : Rational = MkRational (Suc Zero) Zero
const two : Rational = MkRational (Suc (Suc Zero)) Zero
const three : Rational = MkRational (Suc (Suc (Suc Zero))) Zero
const four : Rational = MkRational (Suc (Suc (Suc (Suc Zero)))) Zero
const inverted : Interval = MkInterval three one
```

## Accepted open law application

```ken
theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_mul (MkInterval lo hi) (interval_point t)))
        (rational_mul (interval_width (MkInterval lo hi)) t) =
  interval_width_mul_point (MkInterval lo hi) t
```

### `stdlib/numerical/interval-width-mul-point-open-law`

- spec: §27, `interval_width_mul_point`.
- promise class: durable invariant.
- given: the shared prefix and `open_width`, open in `lo`, `hi`, and `t`.
- expect: `open_width` accepts by applying the public law without an
  endpoint-order premise.
- measured: the accepted declaration uses the law at open arguments.
- claimed: multiplication by a point scales every interval's width.
- gap: the client tests public law application, not the law's proof body.
- why: no closed computation supplies the result for the open arguments.

## The open goal does not close without the law

For each refusal, start from a fresh copy of the shared prefix. Keep the
open goal and its binders; change only the proof body.

```ken
theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_mul (MkInterval lo hi) (interval_point t)))
        (rational_mul (interval_width (MkInterval lo hi)) t) =
  Refl
```

### `stdlib/numerical/interval-width-mul-point-open-refl-refusal`

- spec: §27.
- promise class: durable invariant.
- given: a fresh shared prefix with `open_width` proved by `Refl`.
- expect: the declaration refuses.
- measured: only the proof body differs from the accepted open goal.
- claimed: conversion alone does not supply the generic equality.
- gap: this refusal does not establish the equality's truth.
- why: the open width equality is not definitionally supplied.

On another fresh copy of the shared prefix, keep the same open goal and
use `Proved` instead.

```ken
theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_mul (MkInterval lo hi) (interval_point t)))
        (rational_mul (interval_width (MkInterval lo hi)) t) =
  Proved
```

### `stdlib/numerical/interval-width-mul-point-open-proved-refusal`

- spec: §27.
- promise class: durable invariant.
- given: a fresh shared prefix with only `open_width` changed to `Proved`.
- expect: the declaration refuses.
- measured: only the proof body differs from the accepted open goal.
- claimed: `Proved` alone does not close the open equality.
- gap: this refusal does not establish the equality's truth.
- why: the open equality is not discharged by `Proved`.

## Closed controls and the addition twin

Use a fresh shared prefix for the controls. Append either negative case
only after the positive controls have accepted.

```ken
theorem mul_width_is_four
  : rational_equiv
      (interval_width (interval_mul (MkInterval one three) (interval_point two)))
      four = Proved

theorem scaled_base_width_is_four
  : rational_equiv
      (rational_mul (interval_width (MkInterval one three)) two)
      four = Proved

theorem add_width_is_two
  : rational_equiv
      (interval_width (interval_add (MkInterval one three) (interval_point two)))
      two = Proved
```

### `stdlib/numerical/interval-width-mul-point-closed-controls`

- spec: §27 and §26.
- promise class: durable invariant.
- given: the shared prefix, `[1, 3]`, the point `2`, and the three closed
  controls above.
- expect: all controls accept: the product width and scaled base width
  are four, while the addition width is two.
- measured: the controls assert the product, scaled-base and sum values
  independently with `Proved`.
- claimed: scaling `[1, 3]` by point `2` has width four, not the sum's
  width two.
- gap: these closed values do not prove the generic width law.
- why: they witness the false addition twin's distinct values.

With the same positive controls on a fresh prefix, claim the addition
width is four by `Proved`.

```ken
theorem add_width_is_four
  : rational_equiv
      (interval_width (interval_add (MkInterval one three) (interval_point two)))
      four = Proved
```

### `stdlib/numerical/interval-width-mul-point-add-width-is-not-four`

- spec: §27 and §26.
- promise class: durable invariant.
- given: a fresh prefix with the three closed controls accepted before
  `add_width_is_four`.
- expect: `add_width_is_four` refuses with `KernelRejected(TypeMismatch)`
  within its declaration.
- measured: the same sum input accepts at width two in the control row.
- claimed: the sum width is not four for this input.
- gap: this closed counterexample does not prove the generic multiplication
  law.
- why: `[1, 3] + [2, 2]` has width two.

On a fresh accepted prefix, use the multiplication law to close the
closed twin about addition. The three controls precede the twin.

```ken
theorem twin_add
    : rational_equiv
        (interval_width (interval_add (MkInterval one three) (interval_point two)))
        (rational_mul (interval_width (MkInterval one three)) two) =
  interval_width_mul_point (MkInterval one three) two
```

### `stdlib/numerical/interval-width-mul-point-add-twin`

- spec: §27.
- promise class: durable invariant.
- given: a fresh prefix with accepted `open_width` and all three closed
  controls before `twin_add`.
- expect: `twin_add` refuses with `KernelRejected(TypeMismatch)` within
  its declaration.
- measured: the law's product-width input does not match this addition
  goal; the closed values independently witness the mismatch.
- claimed: the multiplication law does not establish the addition claim.
- gap: this refusal alone does not establish the false equation.
- why: the controls establish widths four and two for the compared sides.

The same false claim is open in all three inputs on a fresh prefix. First
include the accepted `open_width` row, then append this twin.

```ken
theorem open_twin (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_add (MkInterval lo hi) (interval_point t)))
        (rational_mul (interval_width (MkInterval lo hi)) t) =
  interval_width_mul_point (MkInterval lo hi) t
```

### `stdlib/numerical/interval-width-mul-point-open-add-twin`

- spec: §27.
- promise class: durable invariant.
- given: a fresh shared prefix with accepted `open_width` before
  `open_twin`.
- expect: `open_twin` refuses with `KernelRejected(TypeMismatch)` within
  its declaration.
- measured: the open addition goal is distinct from the law's product
  goal.
- claimed: the multiplication law does not establish the open addition
  claim.
- gap: this refusal alone does not establish the false equation.
- why: the closed twin and controls supply the counterexample.

## Inverted interval controls

On a fresh shared prefix, prove both closed sides for the inverted
interval and apply the new law at the same input.

```ken
theorem inverted_product_width_is_zero
    : rational_equiv
        (interval_width (interval_mul inverted (interval_point two)))
        rational_zero = Proved

theorem inverted_scaled_width_is_zero
    : rational_equiv
        (rational_mul (interval_width inverted) two)
        rational_zero = Proved

theorem inverted_width_mul_point
    : rational_equiv
        (interval_width (interval_mul inverted (interval_point two)))
        (rational_mul (interval_width inverted) two) =
  interval_width_mul_point inverted two
```

### `stdlib/numerical/interval-width-mul-point-inverted-controls`

- spec: §27.
- promise class: durable invariant.
- given: the inverted interval `[3, 1]`, the point `2`, and all three
  declarations above.
- expect: both closed zero controls accept, and the law application
  `inverted_width_mul_point` accepts.
- measured: independent `Proved` controls precede the law application.
- claimed: the law covers inverted intervals without an order premise.
- gap: this fixed inverted interval does not establish the generic law.
- why: both the product width and the scaled base width are zero.

## Evidence boundary

Architect AC-0 `evt_4k239rz66wb16` records the open-law result, its
`Refl` and `Proved` refusals, the closed addition twin and its open twin,
and the closed and inverted controls. Those measurements do not execute
this Markdown seed. These are authored expectations; no tests or builds
were run for this child. No official conformance-runner, CI, publication,
or landing result is claimed.
