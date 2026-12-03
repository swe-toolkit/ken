# Positive powers preserve occurrence

Format: `../../README.md`.
Spec: `spec/50-stdlib/66-symbolic-algebra.md` §30; power definition §16.
Architect AC-0: `evt_46khknxvbv29d`.
Base: `5d4b5c2f8a2e998425bd2ffd5cc5d55c22354b32`.

No external, `local/refs`, or copyleft references were consulted. This seed
is grounded in first-party Ken `/spec`, the base catalog, and Architect AC-0.
It records authored expectations; it has not been run through a conformance
runner.

The law applies to a positive power, expressed as `Suc k`. When the source
expression contains `v`, the power's right operand contains `v`; `or_right`
proves the disjunction without deciding whether the preceding power contains
it. At exponent zero, `expr_pow` is the constant one and contains no variable.

Every case has promise class **durable invariant**.

## Accepted client

### `stdlib/symbolic-algebra/expr-pow-occurs-positive`

- spec: §30, `expr_pow_occurs`; §16, `expr_pow`.
- promise class: durable invariant.
- given: the open law client and the closed controls below.
- expect: accept the open client and instance by applying the public law;
  accept the closed value and occurrence controls in the stated forms.
- measured: the open client keeps `v`, `e`, and `k` abstract and applies
  `expr_pow_occurs` to the premise. Closed controls independently show the
  base occurrence, the zero-power value and absence, and the exponent-two
  value and occurrence.
- claimed: if `v` occurs in `e`, it occurs in `expr_pow e (Suc k)` for
  every `k`.
- gap: a client application and finite values do not prove the generic law
  or its checked body.
- why: the public law application tests the specified open premise and
  conclusion; the closed controls ground the positive-power and zero-power
  observations independently of that application.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, occurs, expr_pow, expr_pow_occurs)

const one : Nat = Suc Zero
const two : Nat = Suc one

theorem expr_pow_occurs_open
      (v : Nat) (e : Expr) (k : Nat)
    : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True =
  expr_pow_occurs v e k

theorem base_occurs : Equal Bool (occurs Zero (EVar Zero)) True = Proved

theorem at_zero_value : Equal Expr (expr_pow (EVar Zero) Zero) (EConst one) = Proved

theorem at_zero_absent : Equal Bool (occurs Zero (expr_pow (EVar Zero) Zero)) False = Proved

theorem at_two_value :
  Equal Expr (expr_pow (EVar Zero) two) (EMul (EMul (EConst one) (EVar Zero)) (EVar Zero)) = Refl

theorem at_two_occurs : Equal Bool (occurs Zero (expr_pow (EVar Zero) two)) True = Proved

theorem at_two_instance : Equal Bool (occurs Zero (expr_pow (EVar Zero) two)) True =
  expr_pow_occurs Zero (EVar Zero) one base_occurs
```

`expr_pow_occurs_open` and `at_two_instance` cite the law. The base,
zero-power, and direct exponent-two controls do not. Closed Bool rows use
`Proved`; `at_two_value` uses `Refl` for the exact expression tree. That value
is an illustration of §16's power definition, not a substitute for the
occurrence law.

Architect AC-0 measured open probes on the law result using `λpresent. Refl`,
`λpresent. Proved`, and the premise alone. These probes did not close that
open goal. They are not seed rows and do not claim that no other proof route
exists; the seed's open expectation is the law application above. A closed
Bool `Refl` probe is also excluded: it is not the form used by the accepted
Bool controls.

## Refused twin: occurrence at exponent zero

### `stdlib/symbolic-algebra/reject-expr-pow-occurs-at-zero`

- spec: §30's positive-exponent boundary and §16's zero-power equation.
- promise class: durable invariant.
- given: a fresh copy of the accepted client, with only the false claim below
  appended.
- expect: the accepted prefix succeeds; the appended claim is rejected as
  `KernelRejected(TypeMismatch)` within its own declaration. No finer span
  or diagnostic wording is pinned.
- measured: `base_occurs` establishes a true source occurrence;
  `at_zero_absent` establishes that the zero power lacks it; `at_two_occurs`
  is a true same-form positive-power control.
- claimed: the occurrence law does not extend to exponent zero.
- gap: this fixed expression refutes the zero-exponent claim but does not
  characterize all expressions or powers.
- why: the zero-power claim is a direct closed `Proved` assertion, not an
  application of the `Suc k` law. The accepted false-at-zero and
  true-at-two controls distinguish its false conclusion from a premise
  refusal or an unsupported proof form.

The refused input is a fresh copy of the accepted client above, followed
only by the false claim:

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, occurs, expr_pow, expr_pow_occurs)

const one : Nat = Suc Zero
const two : Nat = Suc one

theorem expr_pow_occurs_open
      (v : Nat) (e : Expr) (k : Nat)
    : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True =
  expr_pow_occurs v e k

theorem base_occurs : Equal Bool (occurs Zero (EVar Zero)) True = Proved

theorem at_zero_value : Equal Expr (expr_pow (EVar Zero) Zero) (EConst one) = Proved

theorem at_zero_absent : Equal Bool (occurs Zero (expr_pow (EVar Zero) Zero)) False = Proved

theorem at_two_value :
  Equal Expr (expr_pow (EVar Zero) two) (EMul (EMul (EConst one) (EVar Zero)) (EVar Zero)) = Refl

theorem at_two_occurs : Equal Bool (occurs Zero (expr_pow (EVar Zero) two)) True = Proved

theorem at_two_instance : Equal Bool (occurs Zero (expr_pow (EVar Zero) two)) True =
  expr_pow_occurs Zero (EVar Zero) one base_occurs

theorem refuse_occurs_at_zero :
  Equal Bool (occurs Zero (expr_pow (EVar Zero) Zero)) True = Proved
```

The accepted `at_zero_absent` row proves the opposite Boolean value for the
same expression. The accepted `at_two_occurs` row uses the same `Proved` form
for the true positive-power result. `base_occurs` verifies the input occurrence.
Together they ground the refusal in the value boundary, not prover
incompleteness or the law's premise.

## Evidence boundary

Architect AC-0 reports that the checked law used existing `or_right`, with no
helper or import. Its D0 `ken check` returned exit 0; the scratch package test
passed 1/1 with equal exact trusted `GlobalId` sets (114 → 114), and the
law-breaking `or_left` mutation was kernel-rejected. Those are Architect
scratch measurements, not execution of this seed or the official conformance
runner. This CV child ran no tests. No CI, publication, or landing is claimed.
