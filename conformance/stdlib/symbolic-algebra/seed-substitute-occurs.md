# Substitution propagates an occurrence — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/66-symbolic-algebra.md` §29.
Frame: `docs/program/issues/SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-OCCURS.md`.
Architect AC-0: `evt_5jc0f2f36s6xg`.

The fixture replaces index zero with variable two and every positive
index with constant three. Thus substitution of `EVar one` yields
`EConst three`, while substitution of `EVar Zero` yields `EVar two`.
The accepted client checks the open law, these values, and an instance
through a sum. The refused twin drops only the occurrence premise.

Every case has promise class **durable invariant**.

## Accepted client

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EAdd, occurs, substitute, substitute_occurs)

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

fn repl (w : Nat) : Expr =
  match w {
    Zero ↦ EVar two;
    Suc a ↦ EConst three
  }

theorem substitute_occurs_open
      (u : Nat) (w : Nat) (s : Nat → Expr) (e : Expr)
    : Equal Bool (occurs w e) True
      → Equal Bool (occurs u (s w)) True
      → Equal Bool (occurs u (substitute s e)) True =
  substitute_occurs u w s e

theorem at_one_value :
  Equal Expr (substitute repl (EVar one)) (EConst three) = Proved

theorem at_one_lacks_two :
  Equal Bool (occurs two (substitute repl (EVar one))) False = Proved

theorem at_zero_value :
  Equal Expr (substitute repl (EVar Zero)) (EVar two) = Proved

theorem at_zero_has_two :
  Equal Bool (occurs two (substitute repl (EVar Zero))) True = Proved

theorem control_occurs_at_zero :
  Equal Bool (occurs two (repl Zero)) True
    → Equal Bool (occurs two (substitute repl (EVar Zero))) True =
  λhu. Proved

theorem occurs_in_sum :
  Equal Bool
    (occurs two (substitute repl (EAdd (EVar one) (EVar Zero))))
    True =
  substitute_occurs two Zero repl (EAdd (EVar one) (EVar Zero)) Proved Proved
```

### stdlib/symbolic-algebra/substitute-occurs

- spec: `spec/50-stdlib/66-symbolic-algebra.md` §29.
- promise class: durable invariant.
- given: the open generic law client, four direct closed controls, a
  same-form true control at `EVar Zero`, and an application through a sum.
- expect: the open client accepts by applying `substitute_occurs` with
  both premises; all closed controls and the sum instance accept by
  `Proved`.
- measured: the open client has occurrence premises in the specified
  order. Substitution at `EVar one` computes to `EConst three` and
  lacks variable two; at `EVar Zero` it computes to `EVar two`, which
  contains variable two. The sum instance contains the zero-index
  occurrence and its substituted result contains variable two.
- claimed: if `w` occurs in `e` and `u` occurs in `s w`, then `u`
  occurs in `substitute s e` for every `u`, `w`, replacement function
  `s`, and expression `e`.
- gap: these finite values and closed law application do not establish
  the generic theorem or its proof body.
- why: the open application exercises both premises at the exact public
  type; independent value controls prevent it from being its own oracle.
  The sum instance also exercises occurrence propagation through a
  compound expression.

## Refused twin: drops the occurrence premise

The input below is a fresh copy of the entire accepted client above,
with only the false claim appended. The remaining premise is true: the
replacement for index zero contains variable two. But index zero does
not occur in `EVar one`, and substitution yields `EConst three`.

```ken
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EAdd, occurs, substitute, substitute_occurs)

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

fn repl (w : Nat) : Expr =
  match w {
    Zero ↦ EVar two;
    Suc a ↦ EConst three
  }

theorem substitute_occurs_open
      (u : Nat) (w : Nat) (s : Nat → Expr) (e : Expr)
    : Equal Bool (occurs w e) True
      → Equal Bool (occurs u (s w)) True
      → Equal Bool (occurs u (substitute s e)) True =
  substitute_occurs u w s e

theorem at_one_value :
  Equal Expr (substitute repl (EVar one)) (EConst three) = Proved

theorem at_one_lacks_two :
  Equal Bool (occurs two (substitute repl (EVar one))) False = Proved

theorem at_zero_value :
  Equal Expr (substitute repl (EVar Zero)) (EVar two) = Proved

theorem at_zero_has_two :
  Equal Bool (occurs two (substitute repl (EVar Zero))) True = Proved

theorem control_occurs_at_zero :
  Equal Bool (occurs two (repl Zero)) True
    → Equal Bool (occurs two (substitute repl (EVar Zero))) True =
  λhu. Proved

theorem occurs_in_sum :
  Equal Bool
    (occurs two (substitute repl (EAdd (EVar one) (EVar Zero))))
    True =
  substitute_occurs two Zero repl (EAdd (EVar one) (EVar Zero)) Proved Proved

-- Refuse: the replacement introduces two at an index absent from EVar one.
theorem refuse_occurs_without_occurrence :
  Equal Bool (occurs two (repl Zero)) True
    → Equal Bool (occurs two (substitute repl (EVar one))) True =
  λhu. Proved
```

### stdlib/symbolic-algebra/reject-occurrence-without-source-occurrence

- spec: `spec/50-stdlib/66-symbolic-algebra.md` §29.
- promise class: durable invariant.
- given: a fresh copy of the entire accepted client, followed only by
  `refuse_occurs_without_occurrence`.
- expect: the accepted prefix passes; the appended declaration is
  refused within its own body with `KernelRejected(TypeMismatch)`.
  Do not pin a finer span or diagnostic wording.
- measured: the remaining premise holds because `repl Zero` is
  `EVar two`. The accepted prefix shows `EVar one` substitutes to
  `EConst three` and lacks variable two, while the same-form control
  at `EVar Zero` accepts.
- claimed: occurrence in a replacement alone does not guarantee
  occurrence in the substituted result when its source index is absent
  from the expression.
- gap: this counterexample does not characterize all expressions or
  replacement functions that violate the dropped premise.
- why: the remaining premise is independently true, while the result
  is independently shown to lack variable two. The true same-form
  control at `EVar Zero` rules out rejection of the proof form or
  replacement premise as the cause.

## Evidence boundary

Architect AC-0 `evt_5jc0f2f36s6xg` reports an isolated D0 on base
`dd59481cf46b1cb2b1b808e43d452169af4eca8b`, including
`arch_d0_occurs.rs` 1/1 at rc 0, no new `Axiom`, and unchanged trusted
identity sets (114 → 114). Its open client accepts by applying the law;
scratch probes using `Refl`, `Proved`, or the bare second premise do
not close the open goal. Closed values compute, and the premise-dropped
twin is refused. These are Architect scratch results, not execution of
this committed seed or of the official conformance runner. The vacuous
same-form case and premise-refusal variants are not seed rows. This CV
child ran no tests or seed runner. No official conformance execution,
CI, publication, or landing is claimed. No external references were
consulted.
