# An inverted interval has width zero

Format: `../../README.md`.
Spec: `spec/50-stdlib/68-numerical.md` §28.
Frame: `docs/program/issues/SPEC-NUMERICAL-INTERVAL-INVERTED-WIDTH-ZERO.md`.
Architect AC-0: `evt_4bkw80rc3fh6g`; operative rows: AC-2 in the same event.

This seed covers the public law that an inverted interval's width is
rationally equivalent to zero. The law uses the comparison's false result
as its only premise and compares by rational value, not representation.
The open client keeps both endpoints and the false premise open.

Architect AC-0 reports a scratch check of the law and clients on base
`5c3b8cf0d` and exact trusted `GlobalId` sets unchanged at three loading
checkpoints (114 → 114 → 114). Those measurements are not execution of
this seed or the assembled candidate. CV did not run a Ken check, package
test, or official conformance runner for this seed. No CI, publication, or
landing is claimed. Provenance is the first-party spec, AC-0, and existing
Ken declarations; no external reference was consulted.

## Accepted client and closed controls

Check this complete client. Each refusal below starts from a fresh copy of
this accepted client and appends only that row's theorem. Do not accumulate
refusal rows in one program.

```ken
import Data.Numeric.Rational
  (Rational, MkRational, rational_leq, rational_equiv, rational_zero)
import Algorithm.Numeric.RationalInterval
  (MkInterval, interval_width, interval_width_inverted)

const one : Rational = MkRational (Suc Zero) Zero
const two : Rational = MkRational (Suc (Suc Zero)) Zero
const three : Rational = MkRational (Suc (Suc (Suc Zero))) Zero

theorem inverted_open (lo : Rational) (hi : Rational)
    : Equal Bool (rational_leq lo hi) False
      → rational_equiv (interval_width (MkInterval lo hi)) rational_zero =
  interval_width_inverted lo hi

theorem inverted_width_zero :
  rational_equiv (interval_width (MkInterval three one)) rational_zero = Proved

theorem ordered_width_two :
  rational_equiv (interval_width (MkInterval one three)) two = Proved
```

### stdlib/numerical/interval-inverted-width-zero-open

- spec: §28, `interval_width_inverted`.
- promise class: durable invariant.
- given: the accepted client with both endpoints and the inverted premise
  open.
- expect: `inverted_open` accepts and cites the public law.
- measured: one generic application of the law under its sole premise.
- claimed: every inverted interval has width rationally equivalent to zero.
- gap: these clients do not replace the generic law or characterize its
  implementation.
- why: §15 defines width as truncated upper-minus-lower subtraction;
  §28 states the law for every pair satisfying the displayed premise.

### stdlib/numerical/interval-inverted-width-zero-controls

- spec: §28 and §15, `interval_width`.
- promise class: durable invariant.
- given: the closed intervals `[3,1]` and `[1,3]` in the accepted client.
- expect: `inverted_width_zero` proves the first width is equivalent to
  zero; `ordered_width_two` proves the second width is equivalent to two.
- measured: closed width values proved without citing the new law.
- claimed: truncation gives zero on the inverted interval and width two
  on the ordered interval.
- gap: two closed intervals do not characterize every width.
- why: for `[3,1]`, `interval_width` is `1 ∸ 3`, truncated at zero;
  for `[1,3]`, it is `3 ∸ 1 = 2`. `Proved`, not `Refl`, avoids the
  existing closed-goal Refl defect.

## Isolated refusal rows

Each row is a separate complete program as described above. The `r1p`
row is required alongside `r1`: a Refl refusal alone cannot distinguish
non-conversion from the existing Refl defect on some closed goals. Do not
pin a Refl reason string.

### stdlib/numerical/interval-inverted-width-zero-open-refl-refused

- spec: §28, `interval_width_inverted`.
- promise class: durable invariant.
- given: a fresh accepted client plus only this theorem:

```ken
theorem r1_inverted_open_refl (lo : Rational) (hi : Rational)
    : Equal Bool (rational_leq lo hi) False
      → rational_equiv (interval_width (MkInterval lo hi)) rational_zero =
  λinverted. Refl
```

- expect: `ElabError::TypeMismatch` at the `Refl` token; do not pin a
  reason string.
- measured: `Refl` on the open generic inverted-width statement.
- claimed: the open conclusion does not close by conversion.
- gap: this refusal alone is not a discriminator for that property.
- why: with both endpoints open, `interval_width` remains the truncated
  subtraction of unknown endpoints. The paired `r1p` row checks the
  kernel-checked proof route.

### stdlib/numerical/interval-inverted-width-zero-open-proved-refused

- spec: §28, `interval_width_inverted`.
- promise class: durable invariant.
- given: a fresh accepted client plus only this theorem:

```ken
theorem r1p_inverted_open_proved (lo : Rational) (hi : Rational)
    : Equal Bool (rational_leq lo hi) False
      → rational_equiv (interval_width (MkInterval lo hi)) rational_zero =
  λinverted. Proved
```

- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- measured: the kernel rejects `Proved` on the open goal, while the
  closed controls accept with the same proof terminal.
- claimed: this `Proved` attempt does not establish the open generic
  statement.
- gap: one open row does not characterize prover completeness.
- why: `Proved` is kernel-checked. The closed controls of the same shape
  accept with `Proved`, while this open goal is rejected.

### stdlib/numerical/interval-inverted-width-zero-ordered-claim-refused

- spec: §28, `interval_width`.
- promise class: durable invariant.
- given: a fresh accepted client plus only this theorem:

```ken
theorem r2_ordered_width_zero_claim :
  rational_equiv (interval_width (MkInterval one three)) rational_zero = Proved
```

- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- measured: a premise-free claim that the ordered `[1,3]` interval has
  zero width.
- claimed: the law does not admit a false zero-width value claim.
- gap: one ordered interval does not characterize all positive widths.
- controls: `ordered_width_two` proves the same interval has width two,
  without citing the law.
- why: §15 defines width as truncated `3 ∸ 1`, which is two, not zero.

### stdlib/numerical/interval-inverted-width-zero-ordered-claim-by-law-refused

- spec: §28, `interval_width_inverted`.
- promise class: durable invariant.
- given: a fresh accepted client plus only this theorem:

```ken
theorem r3_ordered_width_zero_by_law :
  rational_equiv (interval_width (MkInterval one three)) rational_zero =
  interval_width_inverted one three Proved
```

- expect: `KernelRejected(TypeMismatch)` inside the appended theorem,
  enclosing the supplied premise proof.
- measured: the ordered `[1,3]` claim applies the law while discharging
  its false premise with `Proved`.
- claimed: the law cannot establish zero width for this ordered interval.
- gap: this row does not characterize every invalid law application.
- controls: `ordered_width_two` establishes the correct value without
  citing the law.
- why: `rational_leq one three` is true, so the law's premise that it is
  false cannot be supplied by `Proved`.

## Not rows

- Do not include the same-form twin with the false premise left as a
  hypothesis. That implication accepts vacuously; AC-2 requires `r3` to
  discharge the premise, not assume it.
- Do not pin a `Refl` refusal on either closed control or another closed
  goal. Those refusals can arise from the existing Refl defect rather
  than the width law.
- Do not pin a reason string for `Refl` refusals.

## Evidence boundary

The D0 scratch observations are Architect evidence, not evidence that this
seed or a package test ran. This child changes only
`conformance/stdlib/numerical/seed-interval-inverted-width-zero.md`. No
official seed execution, CI, publication, or landing is claimed.
