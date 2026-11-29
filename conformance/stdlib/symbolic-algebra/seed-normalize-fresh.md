# Normalization preserves freshness

Format: `../../README.md`.
Spec: `spec/50-stdlib/66-symbolic-algebra.md` §27.
Architect AC-0: `evt_4p4tm7231evxb`.

These authored source cases target the generic `normalize_fresh` law. An open
client applies it under the syntactic-absence premise. A closed zero-factor
witness separately establishes that the converse is false: normalization drops
an occurrence in a zero-coefficient product.

Architect AC-0 checked the generic law and closed controls in scratch on
`5990af398872a53d69cad0dfa75d5df7f81e2e92`; its reported trusted `GlobalId`
sets were unchanged (114 → 114). This is not execution of this seed or the
official conformance runner. The seed is authored expectation; no CI,
publication, landing, or landed trust measurement is claimed.

## Shared prefix

Use this prefix independently for the accepted and refused blocks. The three
closed controls use `Proved`. AC-0 measured that `Refl` is rejected as a proof
argument to a Boolean equality, with diagnostic
``Refl expects an `Eq`-shaped goal``.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, occurs, normalize, normalize_fresh)

const zero_factor : Expr = EMul (EConst Zero) (EVar Zero)

theorem zero_factor_mentions_zero : Equal Bool (occurs Zero zero_factor) True = Proved

theorem zero_factor_normalizes_to_constant
    : Equal Expr (normalize zero_factor) (EConst Zero) =
  Proved

theorem normalized_zero_factor_is_fresh
    : Equal Bool (occurs Zero (normalize zero_factor)) False =
  Proved
```

## Accepted open law and converse refutation

### stdlib/symbolic-algebra/normalize-preserves-absence

- spec: §27, `normalize_fresh`.
- promise class: durable invariant.
- given: arbitrary open `v` and `e`, with `occurs v e = False`.
- expect: accept `open_normalize_fresh` by applying the public law.
- measured: the law application at open `v` and `e`, under exactly the
  syntactic-absence premise.
- claimed: normalization preserves absence for arbitrary expressions.
- gap: this client does not prove the generic theorem.
- why: both `v` and `e` remain open, so computation alone cannot discharge
  the conclusion.

### stdlib/symbolic-algebra/normalize-fresh-converse-refuted

- spec: §27, `normalize_fresh` and its converse.
- promise class: normative compatibility vector.
- given: `zero_factor` and the three closed controls in the shared prefix.
- expect: accept `converse_refuted`; assuming the converse yields `Bottom`.
- measured: the source contains `Zero`, while normalization produces
  `EConst Zero` with no occurrence.
- claimed: the converse implication is false at this input.
- gap: one closed counterexample does not characterize every expression.
- why: the zero coefficient removes its factor from the normalized form.

```ken
theorem open_normalize_fresh
      (v : Nat) (e : Expr) (absent : Equal Bool (occurs v e) False)
    : Equal Bool (occurs v (normalize e)) False =
  normalize_fresh v e absent

theorem converse_refuted
    : (Equal Bool (occurs Zero (normalize zero_factor)) False
        → Equal Bool (occurs Zero zero_factor) False)
      → Bottom =
  λclaim. absurd (claim Proved)
```

For the same open type, AC-0 measured refusal with body `Refl` because the
sides are not convertible, with `Proved` as `KernelRejected TypeMismatch`, and
with the bare `absent` premise as `KernelRejected TypeMismatch`. These controls
show the open client needs the law; they are not seed-runner results.

## Refused converse twin

### stdlib/symbolic-algebra/reject-normalize-fresh-converse

- spec: §27, `normalize_fresh` and its direction.
- promise class: normative compatibility vector.
- given: the same `zero_factor` prefix and the converse in the law's arrow
  shape.
- expect: refuse `twin_converse` with `KernelRejected TypeMismatch`, bounded
  to its declaration. The `Proved`-body variant also refuses with
  `KernelRejected TypeMismatch`.
- measured: the law's forward implication is used where the converse is
  required.
- claimed: freshness of the normalized expression does not imply freshness
  of its source.
- gap: the finite witness refutes the converse but does not establish the
  generic forward law.
- controls: the accepted prefix proves source occurrence, normalization to
  `EConst Zero`, and absence after normalization.
- why: the same `Zero` occurrence is present before normalization and absent
  afterward because the zero-coefficient product is dropped.

Append this block to a fresh copy of the shared prefix, without the accepted
block:

```ken
theorem twin_converse
    : Equal Bool (occurs Zero (normalize zero_factor)) False
      → Equal Bool (occurs Zero zero_factor) False =
  normalize_fresh Zero zero_factor
```

An open converse twin is intentionally omitted: it can refuse from the
mismatched arrow form even if the converse were true. The closed controls and
`converse_refuted` establish falsity at the same point; refusal alone is not
used as counterexample evidence.
