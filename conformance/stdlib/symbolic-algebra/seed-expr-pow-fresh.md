# Powers preserve freshness

Format: `../../README.md`.
Spec: `spec/50-stdlib/66-symbolic-algebra.md` §28.
Architect AC-0: `evt_2nd9c9p56nhns`.
Base: `803c21e67ce6dceb57db76ea73820cd0da2431f3`.

These authored source cases target the generic `expr_pow_fresh` law. The
open client keeps `v`, `e`, and `n` abstract under the syntactic-absence
premise. Closed controls show that the zeroth power removes an occurrence
while a positive power can keep it. The reverse implication is false.

Architect AC-0 reports that D0 checked the law, open client, and closed
controls in scratch on this base, with the trusted `GlobalId` identity
set unchanged (114 → 114). This is not execution of this seed or the
official conformance runner. I ran no tests or local seed execution. No
CI, publication, or landing result is claimed.

## Shared prefix

Use this prefix independently for the accepted and refused blocks. The
closed controls use `Proved`.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, occurs, expr_pow, expr_pow_fresh)

const x0 : Expr = EVar Zero

theorem x0_mentions_zero : Equal Bool (occurs Zero x0) True = Proved

theorem zeroth_power_is_unit
    : Equal Expr (expr_pow x0 Zero) (EConst (Suc Zero)) =
  Proved

theorem zeroth_power_is_fresh
    : Equal Bool (occurs Zero (expr_pow x0 Zero)) False =
  Proved

theorem square_keeps_zero
    : Equal Bool (occurs Zero (expr_pow x0 (Suc (Suc Zero)))) True =
  Proved
```

## Accepted open law and converse refutation

### `stdlib/symbolic-algebra/expr-pow-fresh-preserves-absence`

- spec: §28, `expr_pow_fresh`.
- promise class: durable invariant.
- given: arbitrary open `v`, `e`, and `n`, with
  `Equal Bool (occurs v e) False`.
- expect: accept `open_expr_pow_fresh` by applying the public law.
- measured: the law application at open inputs under the
  syntactic-absence premise.
- claimed: raising a fresh expression to any natural power preserves
  absence.
- gap: one open client does not prove the generic theorem.
- controls: `x0_mentions_zero`, `zeroth_power_is_unit`,
  `zeroth_power_is_fresh`, and `square_keeps_zero` check both answers of
  `occurs`; replacing the law application with `Refl`, `Proved`, or the
  bare `absent` premise refuses on the same open type.
- why: the open inputs do not compute to a closed result, so the client
  needs the law.

### `stdlib/symbolic-algebra/expr-pow-fresh-converse-refuted`

- spec: §28, `expr_pow_fresh` and its converse.
- promise class: normative compatibility vector.
- given: `x0` and the closed controls in the shared prefix.
- expect: accept `converse_refuted`; assuming the converse yields
  `Bottom`.
- measured: `x0` contains `Zero`; its zeroth power reduces to the unit
  constant and contains no `Zero`.
- claimed: freshness of a power does not imply freshness of its base.
- gap: this closed witness refutes the converse but does not characterize
  every expression.
- controls: `square_keeps_zero` shows that a positive power can keep
  the variable.
- why: the zeroth power discards the input expression and returns the
  unit constant.

The accepted block contains both the open client and the closed
converse refutation:

```ken
theorem open_expr_pow_fresh
      (v : Nat) (e : Expr) (n : Nat) (absent : Equal Bool (occurs v e) False)
    : Equal Bool (occurs v (expr_pow e n)) False =
  expr_pow_fresh v e n absent

theorem converse_refuted
    : (Equal Bool (occurs Zero (expr_pow x0 Zero)) False
        → Equal Bool (occurs Zero x0) False)
      → Bottom =
  λclaim. absurd (claim Proved)
```

For the same open type, AC-0 measured refusal when the body is `Refl`,
`Proved`, or the bare `absent` premise. No diagnostic wording is pinned.
These controls show that the open result closes through the law.

## Refused converse twin

### `stdlib/symbolic-algebra/reject-expr-pow-fresh-converse`

- spec: §28, `expr_pow_fresh` and its direction.
- promise class: normative compatibility vector.
- given: a fresh copy of the shared prefix without the accepted block.
- expect: refuse `twin_converse`; no diagnostic stage, variant, message,
  or span is pinned.
- measured: the source asks for the reverse implication while the
  public law supplies only the forward implication.
- claimed: `expr_pow_fresh` cannot be used as a converse theorem.
- gap: refusal alone does not establish that the converse is false.
- controls: the accepted `converse_refuted` case and shared prefix
  establish the closed counterexample: `x0` contains `Zero`, its zeroth
  power is fresh, and its positive square contains `Zero`.
- why: at exponent zero the power is the unit constant even when its
  base contains the variable.

Append this block to a fresh copy of the shared prefix, without the
accepted block:

```ken
theorem twin_converse
    : Equal Bool (occurs Zero (expr_pow x0 Zero)) False
      → Equal Bool (occurs Zero x0) False =
  expr_pow_fresh Zero x0 Zero
```

An open converse twin is omitted: its mismatched arrow could refuse even
if the converse were true. The closed counterexample and
`converse_refuted` establish falsity at the same input; refusal alone is
not the counterexample evidence.
