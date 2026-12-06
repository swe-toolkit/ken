# Repeated differentiation distributes over a sum

Format: `../../README.md`.
Spec: `spec/50-stdlib/66-symbolic-algebra.md` §32.
Architect AC-0: `evt_4p4dz3f6ndv9g`.
Spec child: `31f809abe9f66fc227c9927161efd012f2c81dc0`.
Authoring base: `cf6b6858452d0d532270eea3519cd2009d40cf0f`.

Status: authored expectations, not executed by CV. The open client uses
the public law; closed controls distinguish its structural equality
from the one-sided claim. CV ran no tests, `ken check`, or seed fences.
No assembled AC-T, official conformance, CI, publication, or landing is
claimed.

## Accepted prefix

The open client applies `deriv_iter_add` with `v`, `n`, `a`, and `b`
open. Closed rows use `Refl` as measured by AC-0. For `x = EVar 0`,
`sum_xx = EAdd x x`, `v = 0`, and `n = 1`, both sides of the law
reduce to `EAdd (EConst 1) (EConst 1)`. The one-sided result instead
has `EVar 0` as its second summand. At `n = 0`, the full and one-sided
routes agree.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EAdd, EMul, deriv, deriv_iter, deriv_iter_add)

theorem open_deriv_iter_add
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr
        (deriv_iter v n (EAdd a b))
        (EAdd (deriv_iter v n a) (deriv_iter v n b)) =
  deriv_iter_add v n a b

const zero : Nat = Zero
const one : Nat = Suc Zero
const x : Expr = EVar zero
const sum_xx : Expr = EAdd x x

theorem law_left_value
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem law_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x))
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem one_sided_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) x)
        (EAdd (EConst one) (EVar zero)) =
  Refl

theorem zero_iteration_agrees
    : Equal Expr
        (deriv_iter zero zero sum_xx)
        (EAdd (deriv_iter zero zero x) x) =
  Refl

theorem closed_law_application
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x)) =
  deriv_iter_add zero one x x
```

### `stdlib/symbolic-algebra/deriv-iter-add-open-and-closed-controls`

- spec: §32, `deriv_iter_add`.
- promise class: durable invariant.
- given: the accepted prefix above.
- expect: accept the open public-law application, the closed left and
  right values, the one-sided right value, the agreeing `n = 0`
  control, and the closed public-law application.
- measured: Architect AC-0 reports the open client and closed controls
  accepted in scratch; it did not execute this seed fence.
- claimed: repeated differentiation distributes over addition as
  structural `Equal Expr`, for every `v`, `n`, `a`, and `b`.
- gap: the closed controls do not establish the universal law or its
  checked proof body.
- why: the open client applies the public theorem; the closed values
  independently expose the endpoints used by the refused twins.

## Refuse the closed one-sided twin

Append only the false declaration below to a fresh copy of the complete
accepted prefix. It differentiates the first summand but leaves the
second unchanged.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EAdd, EMul, deriv, deriv_iter, deriv_iter_add)

theorem open_deriv_iter_add
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr
        (deriv_iter v n (EAdd a b))
        (EAdd (deriv_iter v n a) (deriv_iter v n b)) =
  deriv_iter_add v n a b

const zero : Nat = Zero
const one : Nat = Suc Zero
const x : Expr = EVar zero
const sum_xx : Expr = EAdd x x

theorem law_left_value
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem law_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x))
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem one_sided_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) x)
        (EAdd (EConst one) (EVar zero)) =
  Refl

theorem zero_iteration_agrees
    : Equal Expr
        (deriv_iter zero zero sum_xx)
        (EAdd (deriv_iter zero zero x) x) =
  Refl

theorem closed_law_application
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x)) =
  deriv_iter_add zero one x x

theorem closed_one_sided_twin
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (deriv_iter zero one x) x) =
  Refl
```

### `stdlib/symbolic-algebra/deriv-iter-add-closed-one-sided-refusal`

- spec: §32, the false one-sided structural equality.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `closed_one_sided_twin`
  alone.
- expect: refuse the false equality in this declaration. Do not pin a
  diagnostic class, message, or span.
- measured: Architect AC-0 reports the false closed twin refused by
  `Refl` in scratch; it did not execute this seed fence.
- claimed: the law does not permit leaving the second summand
  undifferentiated at `n = 1`.
- gap: this closed counterexample does not characterize all inputs.
- controls: both law-side values and the one-sided right value are
  separately accepted by `Refl` in the same fresh prefix.
- why: the law's left value is
  `EAdd (EConst one) (EConst one)`; the twin's right value is
  `EAdd (EConst one) (EVar zero)`. The differing constructors make
  this a contract-grounded inequality, not a guessed prover gap.

## Refuse the open one-sided law application

Append only the false declaration below to another fresh copy of the
complete accepted prefix. It keeps the four open binders but leaves `b`
unchanged on the right.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EAdd, EMul, deriv, deriv_iter, deriv_iter_add)

theorem open_deriv_iter_add
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr
        (deriv_iter v n (EAdd a b))
        (EAdd (deriv_iter v n a) (deriv_iter v n b)) =
  deriv_iter_add v n a b

const zero : Nat = Zero
const one : Nat = Suc Zero
const x : Expr = EVar zero
const sum_xx : Expr = EAdd x x

theorem law_left_value
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem law_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x))
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem one_sided_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) x)
        (EAdd (EConst one) (EVar zero)) =
  Refl

theorem zero_iteration_agrees
    : Equal Expr
        (deriv_iter zero zero sum_xx)
        (EAdd (deriv_iter zero zero x) x) =
  Refl

theorem closed_law_application
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x)) =
  deriv_iter_add zero one x x

theorem open_one_sided_twin
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr
        (deriv_iter v n (EAdd a b))
        (EAdd (deriv_iter v n a) b) =
  deriv_iter_add v n a b
```

### `stdlib/symbolic-algebra/deriv-iter-add-open-one-sided-refusal`

- spec: §32, the open one-sided counterexample.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `open_one_sided_twin`
  alone.
- expect: refuse the claim in this declaration. Do not pin an
  unspecified diagnostic class, message, or span.
- measured: Architect AC-0 reports the open twin refused in scratch
  with `KernelRejected(TypeMismatch)`; it did not execute this seed
  fence.
- claimed: the public law cannot establish a claim that leaves the
  second summand unchanged for arbitrary open inputs.
- gap: this open refusal does not replace the closed counterexample.
- why: the public law differentiates both summands; the target changes
  only the first and retains `b` on the right.

## Refuse the wrong closed value

Append only the false declaration below to a third fresh copy of the
complete accepted prefix. It uses `Refl`, the same terminal as the
accepted closed value controls.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EAdd, EMul, deriv, deriv_iter, deriv_iter_add)

theorem open_deriv_iter_add
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr
        (deriv_iter v n (EAdd a b))
        (EAdd (deriv_iter v n a) (deriv_iter v n b)) =
  deriv_iter_add v n a b

const zero : Nat = Zero
const one : Nat = Suc Zero
const x : Expr = EVar zero
const sum_xx : Expr = EAdd x x

theorem law_left_value
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem law_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x))
        (EAdd (EConst one) (EConst one)) =
  Refl

theorem one_sided_right_value
    : Equal Expr
        (EAdd (deriv_iter zero one x) x)
        (EAdd (EConst one) (EVar zero)) =
  Refl

theorem zero_iteration_agrees
    : Equal Expr
        (deriv_iter zero zero sum_xx)
        (EAdd (deriv_iter zero zero x) x) =
  Refl

theorem closed_law_application
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (deriv_iter zero one x) (deriv_iter zero one x)) =
  deriv_iter_add zero one x x

theorem wrong_closed_value
    : Equal Expr
        (deriv_iter zero one sum_xx)
        (EAdd (EConst one) (EVar zero)) =
  Refl
```

### `stdlib/symbolic-algebra/deriv-iter-add-wrong-closed-value`

- spec: §32, the closed value of the law's left side.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `wrong_closed_value`
  alone.
- expect: refuse the false equality in this declaration. Do not pin a
  diagnostic class, message, or span.
- measured: Architect AC-0 reports the wrong closed value refused by
  `Refl` in scratch; it did not execute this seed fence.
- claimed: the law's left side is not the one-sided value.
- gap: this finite value does not establish the generic law.
- controls: `law_left_value` and `one_sided_right_value` establish
  the respective endpoints independently by `Refl`.
- why: the left endpoint reduces to
  `EAdd (EConst one) (EConst one)`, not
  `EAdd (EConst one) (EVar zero)`.

## Independent expected-result derivation

By §5, `deriv zero (EVar zero) = EConst one` and differentiation
recurses over `EAdd`. By §31, `deriv_iter zero Zero e = e`, and
`deriv_iter zero (Suc Zero) e = deriv zero e`. Therefore the law's
left and right sides at `EAdd x x` both reduce to
`EAdd (EConst one) (EConst one)`. The one-sided expression reduces
to `EAdd (EConst one) (EVar zero)`, a different `Expr` constructor
in its second summand. At zero iterations, both expressions reduce
to `EAdd x x`.

## Evidence boundary and provenance

Architect AC-0 reports these open and closed outcomes from scratch on
`cf6b68584`, with exact trusted `GlobalId` sets unchanged at 114 → 114.
Those observations are not execution of these seed fences, assembled
AC-T, or official conformance. CV ran no tests, `ken check`, or seed
fences. No CI, publication, or landing is claimed.

Provenance: first-party Ken materials only—the frame, Spec child
`31f809abe9f66fc227c9927161efd012f2c81dc0`, Architect AC-0
`evt_4p4dz3f6ndv9g`, existing NatPolynomial seeds, and the §5/§31
defining equations. No external references, `local/refs`, or copyleft
material were consulted or copied.
