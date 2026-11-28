# A factor without the variable leaves the derivative

Format: `../../README.md`.
Spec: `spec/50-stdlib/66-symbolic-algebra.md` §26.
Architect AC-0: `/workspaces/ken/tmp/architect-deriv-right-ac0.txt`.
Routed in: `evt_3dby6twpfvwcd`.
Base: `bdf5caa40875fdb2b5fd265b047dc8262be9b60a`.

The right-factor law is the mirror of §25's left-factor law. The
variable differentiated must be syntactically absent from the right
factor; the expression on the left is unrestricted. The open client
exercises the law with an arbitrary expression. A closed accepted row
shows that the factoring conclusion is false when the right factor is
`EVar Zero` and the left expression is `EConst 1`.

## Accepted client

Use this complete prefix for the accepted rows and as the starting
point for the isolated refusal.

```ken
import Core.Classes.LawfulClasses (IsTrue)
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, deriv, poly_eq, deriv_absent_factor_right)

theorem factor_right_absent_open (e : Expr) :
  IsTrue (poly_eq (deriv Zero (EMul e (EVar (Suc Zero))))
                  (EMul (deriv Zero e) (EVar (Suc Zero)))) =
  deriv_absent_factor_right Zero (EVar (Suc Zero)) e Proved

theorem factor_right_present_decides_false :
  Equal Bool
    (poly_eq
      (deriv Zero (EMul (EConst (Suc Zero)) (EVar Zero)))
      (EMul (deriv Zero (EConst (Suc Zero))) (EVar Zero)))
    False = Proved
```

### stdlib/symbolic-algebra/derivative-absent-right-factor-open

- spec: §26's public law and syntactic-absence premise.
- promise class: durable invariant.
- given: the accepted open theorem above, with `v = Zero`,
  `c = EVar (Suc Zero)`, and arbitrary `e : Expr`.
- expect: `factor_right_absent_open` is accepted by applying the public
  right-factor law.
- measured: Architect AC-0 D0 measured the law application accepted;
  closing the same open claim with `Proved` alone refused. Substituting
  the §25 left-factor law also refused.
- claimed: the public law applies to every left expression when the
  differentiated variable is absent from the right factor.
- gap: this fixed `v` and `c` application does not establish the law's
  generic quantifiers or its implementation.
- why: `e` remains open, so the conclusion is not established by closed
  computation; the client exercises the §26 public law.

### stdlib/symbolic-algebra/derivative-present-right-factor-is-not-equal

- spec: §26's absence-only premise and `poly_eq` conclusion.
- promise class: durable invariant.
- given: `v = Zero`, `e = EConst (Suc Zero)`, and right factor
  `c = EVar Zero`.
- expect: `factor_right_present_decides_false` is accepted, proving
  that this closed `poly_eq` result is `False`.
- measured: Architect AC-0 D0 measured the `Equal Bool` false result
  for this closed pair.
- claimed: this instance of the proposed right-factor equation is false
  when its factor contains the differentiated variable.
- gap: this one counterexample does not characterize every present
  factor or every left expression.
- why: differentiating `1 * x₀` yields a polynomial unequal to
  `deriv 1 * x₀`; the closed result witnesses falsity rather than only
  a refusal to apply the absent-factor law.

## Refused present-factor application

Append only the declaration below to a fresh complete copy of the
accepted client. The refusal must occur inside this declaration, not in
an import or the accepted prefix.

```ken
theorem factor_right_present_refused (e : Expr) :
  IsTrue (poly_eq (deriv Zero (EMul e (EVar Zero)))
                  (EMul (deriv Zero e) (EVar Zero))) =
  deriv_absent_factor_right Zero (EVar Zero) e Proved
```

### stdlib/symbolic-algebra/reject-present-right-factor-as-absent

- spec: §26's syntactic-absence premise.
- promise class: durable invariant.
- given: a fresh copy of the complete accepted client, followed by
  `factor_right_present_refused` with `c = EVar Zero`.
- expect: the new declaration refuses with
  `KernelRejected(TypeMismatch)` inside its own body.
- measured: Architect AC-0 D0 measured this law-closing twin refused
  inside the new declaration, beginning at its `theorem` keyword.
- claimed: the absent-right-factor law cannot be applied when the
  differentiated variable occurs in that factor.
- gap: this refusal does not by itself prove the conclusion false;
  the separate closed row witnesses a concrete false instance.
- why: the accepted and refused applications share their result form,
  open expression, differentiated variable, and proof. Only the factor
  changes from absent to present.

## Evidence boundary

Architect's AC-0 file reports scratch measurements on base
`bdf5caa40875fdb2b5fd265b047dc8262be9b60a`: the law owner is
Transparent, no `Axiom` was added, and the exact `trusted_base()`
identity set remained 114 to 114. It also reports measurements of the
accepted open client, the closed false result, the isolated refusal,
and the `Proved`-alone and §25-left-law discriminators. Foundation
Leader routed this ruling in `evt_3dby6twpfvwcd`. These are
Architect's scratch measurements, not execution of this authored
Markdown seed.

CV has not run Ken checks, package tests, or the official conformance
runner on this seed. The seed's rows state expected behavior; they do
not claim official runner execution. No CI, publication, landing, or
landed-trust result is claimed.

## Clean-room provenance

This seed is grounded in the approved §26 ruling, §25's behavioral
contract, and first principles. No external reference implementation
or source was consulted or copied.
