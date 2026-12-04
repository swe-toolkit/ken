# Repeated differentiation of a variable power

Format: `../../README.md`.
Spec: `spec/50-stdlib/66-symbolic-algebra.md` §31.
Architect AC-0: `evt_1r4v2c9ezybg3`.

This seed is authored on base
`b3b298915c68d08e8726b6c6491eca42c90a5ddc`, against Spec child
`2c47c4d3513aaa321694382ff7cf370b0a64c938`. The Spec child remains a
separate assembly input.

Status: authored; not executed. The open applications use the public laws
rather than trying to compute their general proofs. Closed controls check
factorial values, the third derivative of a cube, the fourth derivative
of a cube, and the `n = 2` case where `n! = n`. Refusal probes pin only
the stated error kinds, not diagnostic text, spans, or `GlobalId`s.

## Accepted open applications and closed controls

The accepted source fence is the full prefix. It has ten declarations
(four constants and six theorems). Refusal probes below use fresh copies
of this prefix and append only the named declaration.

```ken
import Core.Classes.LawfulClasses (IsTrue)

import Data.Numeric.Nat.Arithmetic (factorial)

import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, poly_eq, deriv, expr_pow, deriv_iter, deriv_iter_var_pow,
   deriv_iter_var_pow_vanishes)

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const six : Nat = Suc (Suc (Suc three))

theorem iterated_power_open
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v n (expr_pow (EVar v) n)) (EConst (factorial n))) =
  deriv_iter_var_pow v n

theorem factorial_of_three_is_six : Equal Nat (factorial three) six = Proved

theorem third_derivative_of_cube_instance
    : IsTrue (poly_eq (deriv_iter Zero three (expr_pow (EVar Zero) three)) (EConst (factorial three))) =
  deriv_iter_var_pow Zero three

theorem vanishes_open
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v (Suc n) (expr_pow (EVar v) n)) (EConst Zero)) =
  deriv_iter_var_pow_vanishes v n

theorem third_derivative_of_cube_is_six :
  IsTrue (poly_eq (deriv_iter Zero three (expr_pow (EVar Zero) three)) (EConst six)) = Proved

theorem fourth_derivative_of_cube_vanishes :
  IsTrue (poly_eq (deriv_iter Zero (Suc three) (expr_pow (EVar Zero) three)) (EConst Zero)) = Proved
```

### stdlib/symbolic-algebra/iterated-derivative-power-open-and-controls

- spec: `spec/50-stdlib/66-symbolic-algebra.md` §31.
- promise class: durable invariant.
- given: the accepted source fence above.
- expect: all declarations are accepted.
- measured: the two open public-law applications and four closed
  declarations in this fixture.
- claimed: the public laws apply with both `v` and `n` open; the closed
  controls establish `3! = 6`, the third derivative of `x^3` is six,
  and the fourth derivative of `x^3` is zero.
- gap: the open applications do not prove the generic theorem bodies or
  measure the package's trusted-base delta.
- why: each open row cites its public law. The closed results are
  independently readable values, and the fourth-derivative control
  exercises the vanishing law at exponent three.

## Same-form false open factorial twin

Use a fresh copy of the accepted prefix and append only this theorem.
It keeps the open inputs and proof term of `iterated_power_open`, but
claims `EConst n` instead of `EConst (factorial n)`.

```ken
theorem iterated_power_is_n
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v n (expr_pow (EVar v) n)) (EConst n)) =
  deriv_iter_var_pow v n
```

### stdlib/symbolic-algebra/reject-iterated-power-equals-exponent-open

- spec: `spec/50-stdlib/66-symbolic-algebra.md` §31.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by the false twin alone.
- expect: `KernelRejected(TypeMismatch)` in the twin's declaration.
- measured: Architect AC-0 reports this exact error kind.
- claimed: the factorial law cannot establish the same-form claim
  `deriv_iter v n (expr_pow (EVar v) n) ~ EConst n` for open `n`.
- gap: the refusal alone does not show that `n!` and `n` differ at every
  closed exponent; the `n = 2` acceptance and `n = 3` refusal below
  delimit that claim.
- controls: the accepted open row uses the same public law and exact
  source shape. The parallel `Proved` control at `n = 2` accepts, while
  the false `n = 3` control refuses.
- why: the false twin changes only the right-hand expression from
  `EConst (factorial n)` to `EConst n`; its law evidence therefore has a
  different type.

## Closed exponent controls

For each declaration below, use a fresh copy of the accepted prefix and
append only that declaration.

The `n = 2` claim is accepted because `2! = 2`:

```ken
theorem iterated_power_two_is_two :
  IsTrue (poly_eq (deriv_iter Zero two (expr_pow (EVar Zero) two)) (EConst two)) = Proved
```

The false `n = 3` claim is refused, while the prefix's
`third_derivative_of_cube_is_six` control is accepted:

```ken
theorem third_derivative_of_cube_is_three :
  IsTrue (poly_eq (deriv_iter Zero three (expr_pow (EVar Zero) three)) (EConst three)) = Proved
```

### stdlib/symbolic-algebra/iterated-derivative-power-closed-exponent-controls

- spec: `spec/50-stdlib/66-symbolic-algebra.md` §31.
- promise class: durable invariant.
- given: a fresh accepted prefix with one appended declaration per
  input, as described above.
- expect: `iterated_power_two_is_two` accepts;
  `third_derivative_of_cube_is_three` is refused with
  `KernelRejected(TypeMismatch)`.
- measured: Architect AC-0 reports both outcomes.
- claimed: the open `EConst n` twin is not false at every exponent, but
  is false at exponent three.
- gap: these values do not establish the factorial law for other
  exponents.
- controls: the prefix proves the `n = 3` result with `EConst six`;
  the appended `n = 2` result uses the same `Proved` form and accepts.
- why: `2! = 2`, while `3! = 6` and `6 != 3`.

The fourth derivative has the expected zero result; claiming six instead
is refused:

```ken
theorem fourth_derivative_of_cube_is_six :
  IsTrue (poly_eq (deriv_iter Zero (Suc three) (expr_pow (EVar Zero) three)) (EConst six)) = Proved
```

### stdlib/symbolic-algebra/reject-fourth-derivative-of-cube-equals-six

- spec: `spec/50-stdlib/66-symbolic-algebra.md` §31.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by the false claim alone.
- expect: `KernelRejected(TypeMismatch)` in the appended declaration.
- measured: Architect AC-0 reports this error kind.
- claimed: the fourth derivative of `x^3` is not equivalent to six.
- gap: this closed refusal does not establish the general vanishing
  theorem.
- controls: the same prefix accepts `fourth_derivative_of_cube_vanishes`
  with `EConst Zero`.
- why: the left expression and `Proved` form are unchanged; only the
  claimed result changes from zero to six.

## Non-contractual open-row proof-form observations

Architect AC-0 D0 recorded four separate scratch inputs, each made from a
fresh copy of the accepted prefix plus one declaration. Section 31 makes
these proof-form outcomes non-contractual. They are retained only as
attributed D0 observations; no conformance case requires these bare
proof forms to refuse.

| Open row | Appended proof | D0-reported result |
| --- | --- | --- |
| `iterated_power_open` | `Refl` | `TypeMismatch` |
| `iterated_power_open` | `Proved` | `KernelRejected(TypeMismatch)` |
| `vanishes_open` | `Refl` | `TypeMismatch` |
| `vanishes_open` | `Proved` | `KernelRejected(TypeMismatch)` |

For the first row, the appended declaration recorded in AC-0 is:

```ken
theorem iterated_power_open_refl
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v n (expr_pow (EVar v) n)) (EConst (factorial n))) =
  Refl
```

AC-0 also recorded the same declaration with `Proved` in place of
`Refl`, reporting `KernelRejected(TypeMismatch)`. For the vanishing
row, the recorded declaration is:

```ken
theorem vanishes_open_refl
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v (Suc n) (expr_pow (EVar v) n)) (EConst Zero)) =
  Refl
```

AC-0 also recorded this declaration with `Proved` in place of `Refl`,
reporting `KernelRejected(TypeMismatch)`. These outcomes do not state
what a conforming implementation must do for the bare proof forms.

For the closed true cube result, AC-0 recorded that `Proved` accepts
and the following `Refl` input reports `TypeMismatch`. This is D0
history only, not a conformance expectation or a restriction on the
closed law result.

```ken
theorem third_derivative_of_cube_is_six_refl :
  IsTrue (poly_eq (deriv_iter Zero three (expr_pow (EVar Zero) three)) (EConst six)) = Refl
```

## Evidence boundary

Architect AC-0's D0 reports a checked ten-declaration prefix, the open
law applications, and the listed closed controls. Its logged proof-form
refusals above are attributed observations, not conformance expectations.
CV did not rerun D0, execute this seed, or run the official conformance
runner. The seed does not claim the generic theorem bodies, an assembled
AC-T result, a trusted-base delta, CI, publication, or landing.

## Clean-room provenance

This seed was authored from first-party Ken materials: Spec child
`2c47c4d3513aaa321694382ff7cf370b0a64c938`, Architect AC-0
`evt_1r4v2c9ezybg3`, and its D0 observations. Existing Ken specs and
conformance seeds were read for API and format context. No external
reference, `local/refs`, or copyleft material was consulted or copied.
