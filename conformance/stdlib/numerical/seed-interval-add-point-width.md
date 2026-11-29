# Adding a point preserves interval width

Format: `../../README.md`.
Spec: `spec/50-stdlib/68-numerical.md` §26.
Architect AC-0: `evt_63nqfcv7f3jyr`.
Base: `0e18f4fcd0aa1a8835afbcf5f0ed82a8cc4d37bd`.

The accepted row is open in both endpoints and the added point. The law
has no ordered-endpoint premise, including for inverted intervals. The
multiplication twin is false; its controls establish widths four and two
before the refusal. A closed add-point row at `[1, 3]` and `2` is not a
discriminator: AC-0 measured that `Proved` closes it without the law.

## Shared prefix

Use this prefix for each trial.

```ken
import Data.Numeric.Rational (Rational, MkRational, rational_equiv)

import Algorithm.Numeric.RationalInterval
  (Interval, MkInterval, interval_add, interval_mul, interval_point,
   interval_width, interval_width_add_point)

const one : Rational = MkRational (Suc Zero) Zero

const two : Rational = MkRational (Suc (Suc Zero)) Zero

const three : Rational = MkRational (Suc (Suc (Suc Zero))) Zero

const four : Rational = MkRational (Suc (Suc (Suc (Suc Zero)))) Zero
```

## Accepted open law application

The accepted row follows the shared prefix.

```ken
theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_add (MkInterval lo hi) (interval_point t)))
        (interval_width (MkInterval lo hi)) =
  interval_width_add_point (MkInterval lo hi) t
```

### `stdlib/numerical/interval-width-add-point-open-law`

- spec: §26, `interval_width_add_point`.
- promise class: durable invariant.
- given: the shared prefix and accepted row, open in `lo`, `hi`, and `t`.
- expect: `open_width` accepts by applying the law without an order
  argument.
- measured: Architect AC-0 checked this open client in scratch.
- claimed: adding a point preserves the width of every interval.
- gap: the client tests the public law application, not its proof body.
- why: the open endpoints and `t` cannot be discharged by a closed
  computation, and the theorem has no endpoint-order premise.

## The open claim does not close without the law

For each refusal, start from a fresh copy of the shared prefix and
accepted row. Keep the theorem type and binders; change only its body.

```ken
theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_add (MkInterval lo hi) (interval_point t)))
        (interval_width (MkInterval lo hi)) =
  Refl
```

### `stdlib/numerical/interval-width-add-point-open-refl-refusal`

- spec: §26.
- promise class: durable invariant.
- given: a fresh accepted prefix with only `open_width` changed to
  `Refl`.
- expect: `Refl: the two sides of the goal are not convertible`,
  reported at the `Refl` token.
- measured: Architect AC-0 checked the refusal in scratch.
- claimed: the open width equality needs the law, not conversion.
- gap: the refusal alone does not establish the law's truth.
- why: with open endpoints, adding `t` before subtracting the shifted
  endpoints is not definitionally equal to the original width.

```ken
theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_add (MkInterval lo hi) (interval_point t)))
        (interval_width (MkInterval lo hi)) =
  Proved
```

### `stdlib/numerical/interval-width-add-point-open-proved-refusal`

- spec: §26.
- promise class: durable invariant.
- given: a fresh accepted prefix with only `open_width` changed to
  `Proved`.
- expect: `KernelRejected(TypeMismatch)` over the declaration.
- measured: Architect AC-0 checked the refusal in scratch.
- claimed: `Proved` alone cannot close the open equality.
- gap: this refusal does not establish the law's truth.
- why: the open equality does not reduce to `Top`.

## Multiplication twin and closed controls

Use a fresh copy of the shared prefix. The two closed controls come
first; append the twin only after both controls.

```ken
theorem mul_width_is_four
  : rational_equiv (interval_width (interval_mul (MkInterval one three) (interval_point two))) four = Proved

theorem base_width_is_two
  : rational_equiv (interval_width (MkInterval one three)) two = Proved
```

### `stdlib/numerical/interval-width-add-point-multiplication-controls`

- spec: §26 and §15.
- promise class: durable invariant.
- given: the shared prefix and both closed controls.
- expect: both controls accept; the multiplied interval has width
  `four`, and the base interval has width `two`.
- measured: Architect AC-0 checked both controls in scratch.
- claimed: `[1, 3] * [2, 2]` has width four, while `[1, 3]` has
  width two.
- gap: these closed values do not test the generic addition law.
- why: they independently establish the false twin's conclusion.

Append this same-form multiplication claim after the two controls in a
fresh copy of the shared prefix.

```ken
theorem twin_mul
    : rational_equiv
        (interval_width (interval_mul (MkInterval one three) (interval_point two)))
        (interval_width (MkInterval one three)) =
  interval_width_add_point (MkInterval one three) two
```

### `stdlib/numerical/interval-width-add-point-multiplication-twin`

- spec: §26.
- promise class: durable invariant.
- given: a fresh prefix with both closed controls before `twin_mul`.
- expect: the controls accept, then `twin_mul` refuses with
  `KernelRejected(TypeMismatch)` within its declaration. Do not pin a
  finer source span.
- measured: Architect AC-0 checked this refusal in scratch.
- claimed: the addition-width law does not establish the analogous
  multiplication equality.
- gap: the refusal alone does not establish falsity; the two controls
  establish `four` versus `two` first.
- why: multiplication by `[2, 2]` doubles `[1, 3]`'s width rather
  than preserving it.

On another fresh prefix, keep the controls and `twin_mul` type, but use
`Proved` as its body.

```ken
theorem twin_mul
    : rational_equiv
        (interval_width (interval_mul (MkInterval one three) (interval_point two)))
        (interval_width (MkInterval one three)) =
  Proved
```

### `stdlib/numerical/interval-width-add-point-multiplication-proved-refusal`

- spec: §26.
- promise class: durable invariant.
- given: a fresh prefix with both closed controls before `twin_mul`,
  whose body is changed to `Proved`.
- expect: `KernelRejected(TypeMismatch)` within the declaration.
- measured: Architect AC-0 checked this refusal in scratch.
- claimed: the false multiplication equality does not close by `Proved`.
- gap: the controls, not the refusal, establish the unequal widths.
- why: the two widths are independently witnessed as four and two.

## Evidence boundary

Architect AC-0 measured the accepted open row, both open-row refusals,
both closed controls, the law-application twin refusal, and its `Proved`
variant in detached scratch on base `0e18f4fcd`. Those measurements do
not execute this Markdown seed. This seed is authored and has not run
through the official conformance runner. CV ran no tests or builds. No
CI, publication, landing, or landed-trust result is claimed.
