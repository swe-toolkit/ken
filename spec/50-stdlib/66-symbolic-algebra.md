# Polynomial expressions over natural coefficients

> **Status: DRAFT v0 (SPEC-SYMBOLIC-ALGEBRA-CONTRACT §1;
> SPEC-SYMBOLIC-ALGEBRA-CANONICAL-EQUALITY §2;
> SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTION §3;
> SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTION-COMPOSITION §4;
> SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE §5;
> SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-COMMUTATION §6;
> SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-INDEPENDENT-VARIABLE §7;
> SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-SUBSTITUTION §8;
> SPEC-SYMBOLIC-ALGEBRA-NORMALIZE-TRANSPARENT §9;
> SPEC-SYMBOLIC-ALGEBRA-POLY-EQ-CONGRUENCE §10;
> SPEC-SYMBOLIC-ALGEBRA-POLY-EQ-EQUIVALENCE §11;
> SPEC-SYMBOLIC-ALGEBRA-DERIV-CONSTANT-FACTOR §12;
> SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTION-POINTWISE-CONGRUENCE §13;
> SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-ABSENT-VARIABLE §14;
> SPEC-SYMBOLIC-ALGEBRA-NORMALIZE-CONGRUENCE §15;
> SPEC-SYMBOLIC-ALGEBRA-EXPR-POWER §16;
> SPEC-SYMBOLIC-ALGEBRA-EXPR-POWER-MUL §17;
> SPEC-SYMBOLIC-ALGEBRA-EXPR-POWER-CONGRUENCE §18;
> SPEC-SYMBOLIC-ALGEBRA-EVAL-ABSENT-VARIABLE §19;
> SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-ABSENT-VARIABLE §20;
> SPEC-SYMBOLIC-ALGEBRA-EVAL-COINCIDENCE §21;
> SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-COINCIDENCE §22;
> SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-FRESH §23;
> SPEC-SYMBOLIC-ALGEBRA-DERIV-FRESH §24;
> SPEC-SYMBOLIC-ALGEBRA-DERIV-ABSENT-FACTOR §25;
> SPEC-SYMBOLIC-ALGEBRA-DERIV-ABSENT-FACTOR-RIGHT §26;
> SPEC-SYMBOLIC-ALGEBRA-DERIV-ITER-ADD §32).**
> The §1–9 catalog
> operations, checked laws and authored seeds are present on this base;
> historical scratch D0 and package checks do not establish official
> conformance or landed trust. Section 8's conditional
> derivative-after-substitution law keeps both derivative-value
> premises. Section 9's three premise-free checked laws preserve
> `poly_eq` through normalization, derivative and substitution; its
> checked exports, seed and package-owned test are present on this base.
> Architect's §9 D0 on `757b2bd12` checked the generic compositions
> with no new `Axiom` and equal scratch trusted identities 114 → 114.
> Sections 10–13's checked catalog exports, authored seeds and
> package-owned tests are present on this base. Architect's isolated
> §10 AC-0 on `b557bac0a` and §12 AC-0 on `bddc92ad3` each measured
> identical scratch trusted GlobalId identity sets 114 → 114 with no
> new `Axiom`; the earlier candidate-local and assembled-working-tree
> checks remain distinct from official conformance or landed trust.
> Section 14 specifies the syntactic absence decision and its checked
> derivative-zero law; its isolated D0 status is stated in §14.

## 1. Polynomial expressions over natural coefficients

### 1.1 Carrier and interpretation

`Algorithm.SymbolicAlgebra.NatPolynomial` exports two ordinary
inductive carriers. `Expr` has natural constants, variables, binary
addition and multiplication. Variables are `Nat` indices, and an
environment is a **total** `Nat → Nat` function: evaluation cannot
fail on an absent variable. This section does not require a `Fin n`
variable or a `Vec Nat n` environment.

```ken
pub data Expr = EConst Nat | EVar Nat | EAdd Expr Expr | EMul Expr Expr
export EConst, EVar, EAdd, EMul

pub data Monomial = Mono Nat (List Nat)
export Mono

pub fn eval (env : Nat → Nat) (e : Expr) : Nat
pub fn eval_monomial (env : Nat → Nat) (m : Monomial) : Nat
pub fn eval_monomials (env : Nat → Nat) (ms : List Monomial) : Nat
```

`eval env (EConst c) = c`, `eval env (EVar v) = env v`, and the
`EAdd` and `EMul` branches apply the existing checked `Nat` `add`
and `mul` to the evaluated operands. `Mono k vs` has a **positive
coefficient** `Suc k` and an ordered, possibly empty list of variable
indices `vs`. `eval_monomial` multiplies that coefficient by the
product of `env v` over `vs`, in list order; the empty product is
`Suc Zero`. A positive coefficient does not guarantee a nonzero
value under an environment assigning zero to a variable.
`eval_monomials` sums these values in list order, starting at `Zero`.
Repetitions and unsorted variable indices are allowed: `vs` is not
a set or a map. The explicit constructor exports are required for
clients to build closed expressions and monomials: publishing a
`data` type alone leaves its constructors private (`33 §4.1`).
Architect's checked D0 used the constructors inside its defining
module; adding only those five exports and loading a client was
separately checked without changing a proof body.

### 1.2 Distribution, reification, and normalization

```ken
pub fn monomials (e : Expr) : List Monomial
pub fn reify (ms : List Monomial) : Expr
pub fn normalize (e : Expr) : Expr
```

`monomials` maps `EConst Zero` to the empty list, a positive constant
`EConst (Suc k)` to `[Mono k []]`, and `EVar v` to
`[Mono Zero [v]]`. Addition appends the two monomial lists in source
order. Multiplication distributes: for each left monomial in order,
produce its products with **every** right monomial in order, then
append those batches. A product concatenates the variable lists in
left-then-right order. For predecessor coefficients `a` and `b`,
the product coefficient is `add b (mul (Suc b) a)`, which denotes
`(Suc a)·(Suc b)` after adding one. The checked D0 uses that
spelling to make multiplication by a unit-variable monomial reduce
to the original predecessor and to prove `monomials_reify` exactly.
All of the product, scaling, and append helpers may remain private;
they are not additional public operations.

`reify []` is `EConst Zero`. For `Mono k vs` followed by a tail,
`reify` builds an `EAdd` of the monomial expression and the reified
tail. The monomial expression multiplies the ordered variables by
`EConst (Suc k)` and has only the constant at empty `vs`.
`normalize e = reify (monomials e)`. Thus `monomials e` is an
**ordered distributed list**, and `normalize e` is its reified
`Expr`. This form distributes products without sorting variables,
sorting summands, or merging equal terms. It is idempotent, but
**not canonical for semantic equality**.

### 1.3 Five checked-law obligations

The module must export **checked proof bodies**, not assumptions or
open obligations, for exactly the following five laws. These are
generic in the expression or monomial list and, where present, the
environment; a closed example does not discharge their quantifiers.
`Equal Nat` states evaluation equality; `Eq` over `Expr` or
`List Monomial` states structural equality of these inductive
carriers. In particular, `monomials_reify` preserves the exact list,
not merely its evaluation or a sorted quotient.

```ken
pub theorem normalize_sound (env : Nat → Nat) (e : Expr) :
  Equal Nat (eval env (normalize e)) (eval env e)

pub theorem normalize_idempotent (e : Expr) :
  Eq Expr (normalize (normalize e)) (normalize e)

pub theorem monomials_sound (env : Nat → Nat) (e : Expr) :
  Equal Nat (eval_monomials env (monomials e)) (eval env e)

pub theorem reify_sound (env : Nat → Nat) (ms : List Monomial) :
  Equal Nat (eval env (reify ms)) (eval_monomials env ms)

pub theorem monomials_reify (ms : List Monomial) :
  Eq (List Monomial) (monomials (reify ms)) ms
```

The monomial-evaluation laws use existing checked natural addition,
multiplication, distributivity, and `list_append`, with private
structural proofs for append, variable products, and multiplication.
`normalize_sound` composes `reify_sound` with `monomials_sound`;
`normalize_idempotent` follows from `monomials_reify`. These are
checked *proofs*, not numerical tests. They do not imply that
semantic equality is decided by comparing normal forms: `x₀+x₀`
and `2·x₀` evaluate equally under every environment by natural
arithmetic but have different ordered monomial lists. A separate
private scratch lemma checked the evaluation equality for an
arbitrary environment using the existing `mul_add_distrib_l` and
unit-multiplication law; it is not a sixth catalog law. Equivalence
of evaluations follows from identical lists; its converse is
**not** claimed. The conformance seed includes a positive semantic
fixture and the unequal-list refusal on the same pair.

### 1.4 Trust and deferrals

The D0 development at base `bc092bdd5` checked all five generic
proofs together, rc=0, without `Axiom`, postulate, or admit in the
authored source. It did **not** measure `trusted_base()` before and
after loading; no quantified zero-delta trust claim follows from a
source scan. The section requires no new kernel form, syntax, or
primitive, and the future catalog implementation must not replace
a proved law with an assumption. A scratch check and a source-shaped
seed check are separate from catalog publication, execution of a
shipped seed, Cargo tests, and CI.

Subtraction and signed coefficients, division, factoring, and any
field-dependent operation are deferred. Section 1's distributed list
is not a canonical form or an equality decision: §2 supplies a
separate Horner representation and decision, now landed, while
sorted-list canonicalization remains deferred. Dimension-indexed
environments remain outside §§1–5. Formal differentiation is specified
in §5; it does not make this ordered-list normalizer canonical.
Substitution and its composition are specified separately in §§3–4;
neither is silently supplied by the `Nat` distributive normalizer in §1.

## 2. Canonical polynomial form and semantic equality

> **Section 2 status: DRAFT v0 (SPEC-SYMBOLIC-ALGEBRA-CANONICAL-EQUALITY).**
> Architect D0 checked five additional generic laws. The §2 catalog
> code and authored seed have since landed; this historical D0 alone
> does not establish shipped seed-harness execution or CI.

### 2.1 Recursive canonical carrier

`Algorithm.SymbolicAlgebra.NatPolynomial` extends its §1 `Expr` and
`Monomial` interface with the following public carrier and operations:

```ken
pub data Poly = PConst Nat | PHorner Poly Poly
export PConst, PHorner

pub fn eval_poly (env : Nat → Nat) (p : Poly) : Nat
pub fn canonicalize (e : Expr) : Poly
pub fn poly_eq (e1 : Expr) (e2 : Expr) : Bool
```

`PConst c` denotes the constant `c`. `PHorner p q` denotes the value
of `p` with every variable index shifted up by one, plus the value of
`q` multiplied by variable `Zero`. Equivalently, the head `p` is
interpreted under `v ↦ env (Suc v)`, while `q` and variable `Zero`
use `env` itself. Thus the head cannot depend on variable `Zero`.
This interpretation is over the same **total** `Nat → Nat`
environments and natural-number arithmetic as §1.

A **canonical** `Poly` has canonical children and contains no node
`PHorner (PConst c) (PConst Zero)`: that node represents merely the
constant `c` and is collapsed to `PConst c`. This prohibition does
**not** eliminate `PHorner (PConst Zero) q`, which can represent
variable `Zero` multiplied by `q`, or a zero second child when the
first child is itself a `PHorner`, which shifts a nonconstant
polynomial to higher variable indices. The public constructors can
also build noncanonical `Poly` values; it is `canonicalize` that
produces the canonical shape.

Monomial order in this carrier is **structural**, not a sorted list
comparison. Variable `Zero` is outermost; the repeated second-child
Horner spine represents its powers in ascending order; coefficients
are recursively polynomials in higher-index variables. Like terms
occupy the same coefficient position and merge there by natural
addition. With `Nat` coefficients there is no cancellation requiring
signed arithmetic. `canonicalize` starts from §1's distributed
`monomials e`, collects their coefficients into this Horner shape,
and collapses the redundant constant-headed zero tails. It does
not change §1's `normalize : Expr → Expr`, whose ordered distributed
lists remain noncanonical for semantic equality.

`poly_eq` compares the **canonical** results for two expressions,
returning `True` for equal forms and `False` for unequal forms.
Coefficient equality is decidable using both directions of the
existing natural-number `leq_nat`, not a new kernel equality rule.
Structural comparison and canonicity helpers are private; no
`DecEq Expr` or public theorem about arbitrary noncanonical `Poly`
values is added.

### 2.2 Exactly five checked-law obligations

The module must export checked proof bodies, not postulates or open
goals, for exactly these five new laws. `Equal Poly` compares the
resulting canonical forms; `IsTrue` is the proposition that the
Boolean answer is `True`. Equal evaluation is quantified over
**every** total environment, not merely a finite test set.

```ken
pub theorem canonicalize_sound (env : Nat → Nat) (e : Expr)
  : Equal Nat (eval_poly env (canonicalize e)) (eval env e)

pub theorem canonicalize_complete (e1 : Expr) (e2 : Expr)
    (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
  : Equal Poly (canonicalize e1) (canonicalize e2)

pub theorem poly_eq_sound (e1 : Expr) (e2 : Expr)
    (h : IsTrue (poly_eq e1 e2)) (env : Nat → Nat)
  : Equal Nat (eval env e1) (eval env e2)

pub theorem poly_eq_complete (e1 : Expr) (e2 : Expr)
    (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
  : IsTrue (poly_eq e1 e2)

pub theorem poly_eq_false_refutes (e1 : Expr) (e2 : Expr)
    (hf : Equal Bool (poly_eq e1 e2) False)
    (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
  : Bottom
```

`canonicalize_sound` preserves evaluation. The converse here is
about **two expressions**: if their evaluations agree at every
environment, `canonicalize_complete` identifies their canonical
`Poly` values. The decision's `True` answer therefore entails
agreement at every environment (`poly_eq_sound`), and universal
agreement forces `True` (`poly_eq_complete`). A `False` answer is
incompatible with such a universal proof
(`poly_eq_false_refutes`); this law does not supply a particular
environment witnessing inequality. The stronger intermediate fact
used in D0 about positive environments is **private** and is not a
sixth public law.

For example, `x₀+x₀` and `2·x₀` have distinct §1 ordered monomial
lists, but both yield `PHorner (PConst Zero) (PConst 2)` and
`poly_eq` returns `True`. In contrast, `x₀` and
`x₁` differ when variable `Zero` is assigned `1` and variable `1`
is assigned `0`, so `poly_eq` returns `False`; an `IsTrue` claim for
that pair must be refused. These distinct observations rule out
both syntactic-expression comparison as the decision and a constant
Boolean answer. The §2 seed is present on main; these observations
do not establish its shipped harness execution or CI.

### 2.3 Evidence, trust, and remaining boundary

On base `bc711b1e0`, Architect D0 reported `ken check` rc 0 for the
in-module Horner development and all five generic laws. Architect
also measured five new checked transparent theorem bodies, zero
`Axiom`/postulate/admit in that development, and a scratch
`trusted_base()` comparison of **114 before and 114 after** loading
the module on its five providers. Closed positive examples checked;
a false equality claim on `x₀` and `x₁` was kernel-rejected. Those
are **Architect-reported scratch measurements**. The §2 catalog
extension and seed are now present on main; those D0 measurements
do not establish shipped seed-harness execution, CI, or a measured
landed trust delta.

The completeness proof in D0 distinguishes canonical heads using
positivity of `Nat` coefficients and cancellation, then recurses on
the Horner children. It does not establish a sorted-monomial-list
route, which was not attempted. No new kernel form, surface form,
primitive, or funext assumption is required. §1's ordered-list
`normalize` remains only a sound, idempotent distributor; this §2
carrier supplies a separate canonical representation and equality
decision. Sorted-list canonicalization, subtraction and signed
coefficients, division, factoring, field-dependent operations,
dimension-indexed environments remain outside §§1–5. Section 5
specifies formal differentiation, but `canonicalize_complete` alone
does not prove that differentiation respects semantic equality.
Sections 3–4 specify substitution and its composition without
changing §2's canonical carrier or decision.

## 3. Substitution and evaluation under a composed environment

An expression substitution is a total function `s : Nat → Expr`.
`substitute s e` replaces each variable of the **original** `Expr`
by its image under `s`; it preserves the constant, addition, and
multiplication constructors and their operand order. An inserted
`s v` is not recursively substituted a second time. This is a
single simultaneous substitution, not composition of two
substitutions. Both operations below are public:

```ken
pub fn compose_env (env : Nat → Nat) (s : Nat → Expr) (v : Nat) : Nat =
  eval env (s v)

pub fn substitute (s : Nat → Expr) (e : Expr) : Expr =
  match e {
    EConst c ↦ EConst c;
    EVar v ↦ s v;
    EAdd a b ↦ EAdd (substitute s a) (substitute s b);
    EMul a b ↦ EMul (substitute s a) (substitute s b)
  }
```

`compose_env env s` is a total **natural-valued environment**:
it evaluates each replacement expression under `env` before the
original expression looks up that variable. It is not an
`Expr`-valued composition of substitutions. Ken's theorem types
cannot use an inline lambda as a function argument here, so the
named public builder is required by the evaluation law's type.

The module must provide checked proof bodies for exactly two new
public laws. Evaluation under the substitution is evaluation of
the original expression under the composed environment, for every
environment, substitution and expression:

```ken
pub theorem eval_substitute
  (env : Nat → Nat) (s : Nat → Expr) (e : Expr) :
  Equal Nat (eval env (substitute s e)) (eval (compose_env env s) e)
```

A `True` answer from §2's canonical `poly_eq` remains `True` after
the same substitution is applied to both expressions. This law
uses `IsTrue` in the **forward direction only**:

```ken
pub theorem poly_eq_substitute
  (s : Nat → Expr) (e1 : Expr) (e2 : Expr)
  (h : IsTrue (poly_eq e1 e2)) :
  IsTrue (poly_eq (substitute s e1) (substitute s e2))
```

There is no converse. Before substitution, `poly_eq (EVar Zero)
(EVar (Suc Zero))` is `False`; if `s v = EConst Zero` for every
variable, the substituted pair is equal and `poly_eq` is `True`.
Thus substitution may identify expressions that were distinct under
some environments. The forward proof uses `poly_eq_sound` under
the named composed environment, the evaluation law in both
directions, and `poly_eq_complete`. It requires no function
extensionality or assumption about a particular environment.
The existing `add_cong` and new `mul_cong` are private proof steps,
not further public laws or trusted premises.

For a closed illustration, let `env v = Suc v`, let `s Zero` be
`EAdd (EVar Zero) (EConst (Suc Zero))`, and let `s (Suc v)` be
`EMul (EVar (Suc Zero)) (EVar Zero)`. Evaluating the substituted
`EAdd (EVar Zero) (EVar (Suc Zero))` gives `4`; evaluating that
original expression under the uncomposed `env` gives `3`. The
latter is **not** a valid replacement for `compose_env env s`.
These finite values illustrate the law and its refusal boundary;
they are not a proof of either universally quantified theorem.

The Architect's D0 on base `de3dc65b8` checked both generic law
bodies, generic clients, and the closed discrimination above, with
no `Axiom` and identical `trusted_base()` sets of 114 entries before
and after loading the edited package. The §3 catalog extension and
seed have since landed; that earlier scratch measurement does not
establish shipped seed-harness execution, CI, or a measured landed
trust delta. No subtraction, signed coefficient, division, new
primitive, kernel rule, surface feature, or expansion of the
catalog's ambient-name census is required. Section 4 specifies
composition of substitutions without changing §3's one-pass rule.

## 4. Composition and identity of expression substitutions

Substitutions remain total maps `Nat → Expr` with the single-pass
meaning fixed in §3. To apply `t` first and then `s`, compose their
images by substituting `s` into each `t v`. The builder is public:

```ken
pub fn compose_subst (s : Nat → Expr) (t : Nat → Expr) (v : Nat) : Expr =
  substitute s (t v)
```

`compose_subst` is `Expr`-valued, unlike §3's `Nat`-valued
`compose_env`. Naming it lets the following law state its function
argument without an inline lambda. Applying `s` to each inserted
`t v` is intentional: `substitute t e` itself is still one pass,
and the **second** substitution then visits the result. The module
must export checked proof bodies, not postulates or open goals, for
exactly two new public laws:

```ken
pub theorem substitute_compose
  (s : Nat → Expr) (t : Nat → Expr) (e : Expr) :
  Equal Expr (substitute s (substitute t e))
    (substitute (compose_subst s t) e)

pub theorem substitute_var (e : Expr) :
  Equal Expr (substitute EVar e) e
```

The first equality is **structural `Equal Expr`** for all `s`, `t`,
and `e`, not merely equal evaluation under a chosen environment.
The second uses the exported variable constructor `EVar` as the
identity map and needs no named identity builder. A client-local
named `identity_sub` can pass closed identity controls, but for an
open `e` it does not generically convert to `EVar`; the public
`substitute_var` law applies to the constructor, not every
extensionally equivalent function. Pointwise, `compose_subst s EVar v`
reduces to `s v`, and `compose_subst EVar t v` equals `t v` by
`substitute_var (t v)`. These are consequences, not two more exports
or an equality between functions requiring function extensionality.

The composition proof is by induction on `e`. Constants and
variables reduce directly; sums and products use the respective
induction hypotheses through private `expr_add_cong` and
`expr_mul_cong`. There is no `DecEq Expr`, normalization, new
primitive, kernel form, surface form, or new ambient import. Applying
`eval_substitute` and congruence to the composition law also gives
pointwise evaluation under `compose_env env (compose_subst s t)`;
applying `eval_substitute` twice gives evaluation under
`compose_env (compose_env env s) t`. Neither evaluation consequence
is an additional public law.

A closed order discriminator can substitute a variable into an
expression and then replace that inserted variable: with
`e = EAdd (EVar Zero) (EConst one)`, `t Zero = EVar one`, and
`s one = EConst two`, choose `t (Suc v) = EVar (Suc v)` and
`s Zero = EVar Zero` while `s (Suc v) = EConst two`. Both
`substitute s (substitute t e)` and
`substitute (compose_subst s t) e` are
`EAdd (EConst two) (EConst one)`. Reversing the composition yields
`EAdd (EVar one) (EConst one)`, which is structurally different.
This illustrates why the law fixes an order; the closed fixture is
not a proof of the generic theorem.

On landed base `fcd05e7eb`, Architect D0 checked the generic law
bodies, closed clients and reversed-order refusal in scratch: rc 0,
no `Axiom`, and identical `trusted_base()` identity sets of 114
entries before and after loading its edited package. The §4 catalog
extension and authored seed are now present; the D0 measurements alone
do not establish shipped seed-harness execution, CI, publication, or a
measured landed trust delta. Section 5 specifies formal derivatives;
it does not add a differentiation/substitution commutation law.
Sorted-list canonicalization, dimension-indexed environments,
subtraction and signed/field operations remain deferred.

## 5. Formal derivatives preserve polynomial functions

A formal partial derivative of an `Expr` with respect to a `Nat`
variable is another `Expr`. It is a structural transformation,
not a finite-difference operator or a new primitive. The existing
private `nat_same v w` compares variable indices using the checked
natural order. The private Boolean helper `var_deriv` returns
`EConst (Suc Zero)` for a matching variable and `EConst Zero`
otherwise. The operation has these defining equations:

```ken
fn var_deriv (b : Bool) : Expr =
  match b {
    True ↦ EConst (Suc Zero);
    False ↦ EConst Zero
  }

pub fn deriv (v : Nat) (e : Expr) : Expr =
  match e {
    EConst c ↦ EConst Zero;
    EVar w ↦ var_deriv (nat_same v w);
    EAdd a b ↦ EAdd (deriv v a) (deriv v b);
    EMul a b ↦ EAdd (EMul (deriv v a) b) (EMul a (deriv v b))
  }
```

The product rule is the `EAdd` of two `EMul` terms in that order:
first differentiate the left operand, then the right. It is not
an `Expr` quotient law or a claim that arbitrary expressions with
the same evaluation have identical derivative syntax. The four
structural equations are definitional consequences of `deriv`,
not separate exported theorem names.

### 5.1 Checked semantic laws

The package must export checked proof bodies, not postulates or
open goals, for these two laws. The headline premise quantifies
over every total `Nat → Nat` environment. The result is pointwise
`Equal Nat` under every such environment, not structural equality
of derivative expressions or function extensionality.

```ken
pub theorem deriv_respects_eval
  (v : Nat) (e1 : Expr) (e2 : Expr)
  (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
  (env : Nat → Nat) :
  Equal Nat (eval env (deriv v e1)) (eval env (deriv v e2))

pub theorem poly_eq_deriv
  (v : Nat) (e1 : Expr) (e2 : Expr)
  (h : IsTrue (poly_eq e1 e2)) :
  IsTrue (poly_eq (deriv v e1) (deriv v e2))
```

`poly_eq_deriv` preserves a `True` answer in the forward direction
only. Its proof applies §2's `poly_eq_sound`, the headline law, and
`poly_eq_complete`. It does not preserve `False`: distinct constants
both differentiate to `EConst Zero`.

### 5.2 Derivation and extraction boundary

The checked D0 derives the headline without assuming that §2's
`canonicalize` commutes with differentiation. It therefore does
**not** use `canonicalize_complete` to obtain a derivative theorem.
A private `bump_env v t env` raises only variable `v` by `t`.
Structural induction on `e` proves the private Taylor identity

```ken
theorem deriv_taylor
  (v : Nat) (t : Nat) (env : Nat → Nat) (e : Expr) :
  Equal Nat (eval (bump_env v t env) e)
    (add (eval env e)
      (mul t (add (eval env (deriv v e))
        (mul t (taylor_rem v t env e)))))
```

where `taylor_rem` is a private natural-valued structural remainder.
The sum and product branches use checked arithmetic identities
via §2's `poly_eq_sound` on arithmetic expression pairs interpreted
under a private seven-slot `cons_env` environment. The variable branch
splits on the Boolean comparison that both `var_deriv` and `bump_env` use;
it does not rely on a match of a delta-unfolded neutral expression.

For any `e1` and `e2` satisfying the headline premise, apply that
premise at `env` and at the bumped environment. Cancel the equal
base values with private `add_cancel_left`, then cancel the positive
bump factor with private `mul_cancel_positive`. Choose
`t = Suc (add d1 d2)`, where `d1` and `d2` are the two derivative
values at `env`; both are strictly below `t`. Private
`remainder_unique` then extracts `Equal Nat d1 d2`, despite the
unknown higher-order remainders. The route reuses §2's private
cancellation and remainder-uniqueness helpers and the checked
natural-order bounds; none is a new public law, decision procedure,
primitive or trusted assumption. No subtraction or signed coefficient is needed.

### 5.3 Evidence and limits

On landed base `80682b3f7`, Architect D0 checked the base package
and the derivative extension separately with `ken check` rc 0.
The D0 trust test passed with identical five-provider
`trusted_base()` identity sets, 114 before and 114 after loading.
There was no new `Axiom`, postulate, admit or import. Removing the
right-hand product-rule term made the D0 checker reject the proof
with K0004; restoring it checked again. The base-only trust harness
reported the same 114 → 114 measurement but failed its subsequent
new-export lookup, as those exports were not on the base; it was not
a passing base-harness run.

Those were scratch development measurements, not evidence of
catalog delivery, shipped conformance-seed execution, CI or a landed
trust measurement. The §5 conformance seed is authored at
`conformance/stdlib/symbolic-algebra/seed-nat-polynomial-derivative.md`;
§5 catalog exports and seed are now present on main. Their presence
alone does not establish official seed execution or landed trust.
No `DecEq Expr`, function equality, unrestricted
derivative/substitution commutation, differentiation of signed or field
coefficients, or analytic limit is claimed. Section 8 specifies the
conditional pointwise derivative/substitution law; Section 6 instead
specifies semantic commutation of two derivatives. Neither gives
structural `Equal Expr`.

## 6. Partial derivatives commute under evaluation

`Algorithm.SymbolicAlgebra.NatPolynomial` must export **one public
Transparent theorem**, with a checked proof body and this exact type:

```ken
pub theorem deriv_commute (v : Nat) (w : Nat) (e : Expr) (env : Nat → Nat)
  : Equal Nat (eval env (deriv v (deriv w e))) (eval env (deriv w (deriv v e)))
```

For every expression and **every** total `Nat → Nat` environment,
the two orders of differentiation evaluate to the same natural
number. The arguments are variables `v`, `w`, then expression `e`,
then environment `env`. The law is pointwise `Equal Nat` of evaluated
results, **not** structural `Equal Expr` of the two derivative trees,
function equality or a restriction to one closed environment.
It requires no ordering or distinctness premise on `v` and `w`.
Neither the §5 definition of `deriv` nor any §1–5 operation or law
changes.

The checked proof proceeds by structural induction on `e`. Constants
reduce to zero. A variable's first derivative is `var_deriv` of the
private Boolean `nat_same`; differentiating either of its two
constant branches evaluates to zero. The new **private** helper
`deriv_var_deriv_eval` proves that fact by matching its Boolean
*argument*, rather than matching a computed `nat_same` whose
refinement would not carry through delta-unfolding. Sums use the
existing private `add_cong`. For products, applying the fixed §5
product rule twice gives four evaluated summands. The two orders
swap the middle two summands; the existing private
`add_interchange` performs that swap and the induction hypotheses,
transported by `cong` and joined by `trans`, relate the outer
summands. There is no new public proof helper, `Axiom`, primitive,
or syntax form. The single new helper belongs beside the existing
private `var_deriv`, and remains unimportable by clients.

No `poly_eq` corollary is exported. A client that needs its `True`
decision may apply §2's existing `poly_eq_complete` directly:

```ken
poly_eq_complete (deriv v (deriv w e)) (deriv w (deriv v e))
  (λenv. deriv_commute v w e env)
```

That consequence has no hypothesis to transport. In contrast,
§5.1's `poly_eq_deriv` transports a prior `True` answer to the
derivatives. A consequence already expressible by one existing
law application does not need a second public theorem.

A closed discriminator uses `x = EVar Zero`, `y = EVar (Suc Zero)`
and `xy = EMul x y`. Applying `deriv_commute Zero (Suc Zero) xy`
to an arbitrary environment proves equality of evaluated second
derivatives. At `env23 v = Suc (Suc v)`, each side independently
evaluates to `Suc Zero`. The fixed-order §5 product rule nevertheless
places the middle summands of the two resulting `Expr` trees in
different positions: a structural `Equal Expr` claim between them
must be refused. Reflexivity on the **same** left-hand derivative
tree is an accepted `Equal Expr` control. Neither the closed values
nor that refusal proves the generic theorem in isolation.

On landed base `2f78d45b8`, Architect's isolated D0 checked the
generic proof and its public Transparent owner, `ken check` and
`ken fmt --check` rc 0, two probe tests passed, no new `Axiom`,
and unchanged exact `trusted_base()` identities 114 → 114. Its
client accepted the generic `xy` application, both computed-one
controls and same-tree structural reflexivity; it refused the false
cross-order structural equality. The §6 seed is authored at
`conformance/stdlib/symbolic-algebra/seed-derivative-commutation.md`.
The §6 catalog export and package-owned seed test are now on main. That
package test checks an arbitrary-argument client of the full public type,
checks the accepted seed including both closed values and same-tree `Refl`,
and rejects the seed's false cross-order `Equal Expr` theorem at its own
`Refl`. The test measures identical exact `trusted_base()` identities
before and after loading (114 → 114) and refuses selective import of the
private helper. This is package-test execution on the candidate, **not**
official conformance-runner execution, CI, publication, landing or a
landed trust measurement. No result for signed coefficients, fields,
analytic limits, or derivative/substitution commutation follows from §6;
§8 separately states the conditional pointwise substitution law.

## 7. A derivative in a semantically unused variable is zero

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent theorem with a checked body and the following exact
name, argument order and type:

```ken
pub theorem deriv_independent
      (v : Nat)
      (e : Expr)
      (env : Nat → Nat)
      (h : (env2 : Nat → Nat)
        → ((w : Nat) → (Equal Nat v w → Bottom) → Equal Nat (env2 w) (env w))
        → Equal
        Nat
        (eval env2 e)
        (eval env e))
    : Equal Nat (eval env (deriv v e)) Zero
```

The premise says that **every** environment `env2` agreeing with
`env` at all indices other than `v` leaves `e`'s value unchanged.
The conclusion is pointwise at the supplied `env`; applying the
same theorem at each environment yields an every-environment
consequence, not a second export. Both the premise and result use
only public `Equal`, `Bottom`, `eval`, `deriv` and function types.
The negation `Equal Nat v w → Bottom` rules out the distinguished
index without an exported bump operation. Neither the premise
nor the conclusion equates `Expr` trees structurally.

Independence is **semantic**, not absence of `EVar v` in the syntax.
For instance, variable `Suc Zero` occurs in
`EAdd (EVar Zero) (EMul (EVar (Suc Zero)) (EConst Zero))`, but that
product contributes zero under every environment. Its value still
depends on variable `Zero`, whose derivative evaluates to one.
This same expression separates a valid unused-variable application
from the false claim that the used-variable derivative is zero.
A closed seed discharges the premise through the public agreement
at index `Zero` and checks a true value for each derivative before
refusing the false zero claim. Those closed checks do not establish
the theorem's quantifiers.

The checked proof reuses the private `deriv_taylor` identity and
`deriv_extract` of §5.2. Let `d = eval env (deriv v e)` and choose
the positive bump `t = Suc d`. The bumped environment agrees with
`env` away from `v`, so `h` equates the bumped evaluation with
`eval env e`. Taylor expansion then expresses that same value as
`eval env e + t·(d + t·r)`. Extraction with the second derivative
and remainder set to zero gives `d = Zero`; the bounds close by
natural-order reflexivity. This uses no new public operation,
postulate, kernel form or surface rule. The new helpers
`nat_same_sound`, `bump_at_off` and `bump_env_off` stay private;
`bump_at_off` matches an arbitrary Boolean before its application
to the computed `nat_same v w`. All §1–6 operations and laws keep
their prior signatures and bodies.

Architect's isolated D0 on `9e1d6e9cd` checked this generic proof
with `ken check` and `ken fmt --check` rc 0, no new `Axiom`, owner-local
Transparent status, three private import refusals, two probe tests
passing and exact scratch `trusted_base()` identity sets 114 → 114.
The checked catalog proof and authored seed are now on main. Their
prior candidate-local checks do not establish official conformance-runner
execution or a landed trust measurement. No law for
syntactic occurrence, structural derivative equality, signed
coefficients or analytic differentiation follows from §7. Section 8
states a separate conditional derivative/substitution law, not a
syntactic-occurrence test or a consequence of independence alone.

## 8. Derivative evaluation after expression substitution

> **Section 8 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-SUBSTITUTION).** Architect's
> isolated D0 on landed base
> `97caadd38871b23c7796b219681d0c054b092dec` checked the
> owner-local generic Transparent proof, an arbitrary-argument client,
> and the premise counterexamples with no new `Axiom`, `ken check`
> and `ken fmt --check` rc 0, and equal scratch `trusted_base()` sets
> (114 → 114). The §8 checked proof, seed and package-owned test are
> present on this turn's base. Historical scratch D0 and candidate-local
> checks are not official conformance-runner execution, CI,
> publication, landing or landed trust.

### 8.1 Public checked law

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent theorem immediately after `deriv_independent` and before
private `expr_add_cong`, with exactly this name, binder order and type:

```ken
pub theorem deriv_substitute
      (v : Nat)
      (s : Nat → Expr)
      (e : Expr)
      (env : Nat → Nat)
      (hv : Equal Nat (eval env (deriv v (s v))) (Suc Zero))
      (hw : (w : Nat) → (Equal Nat v w → Bottom) → Equal Nat (eval env (deriv v (s w))) Zero)
    : Equal Nat (eval env (deriv v (substitute s e))) (eval (compose_env env s) (deriv v e))
```

The first premise requires the derivative of the replacement for the
distinguished index `v` to evaluate to one at the supplied `env`.
The second requires each replacement at an index `w` **distinct from**
`v` to have derivative zero **at that same environment**. The
negative equality `Equal Nat v w → Bottom` excludes only the
index `v`; no premise requires `s v` to be syntactically `EVar v`
or every other replacement to omit `EVar v` syntactically. The
result equates evaluated `Nat` values at `env` and at the composed
environment, not `Expr` trees or functions. It adds neither an
all-environments premise nor a public environment-update or bump
operation. This conditional law does not imply an unrestricted
chain rule for arbitrary substitutions: both derivative-value
premises are necessary.

Architect's D0 checks two separate closed refutations of the law
with one premise removed, each with the other premise accepted.
For `v=Zero`, `env23 w = Suc (Suc w)` and `e=EVar Zero`, a
substitution `all_const w = EConst Zero` satisfies `hw` but not
`hv`; the proposed equation would compare zero with one. For
`e=EVar (Suc Zero)`, a substitution `merge_one` that maps both
`Zero` and `Suc Zero` to `EVar Zero` satisfies `hv` but not `hw`;
the proposed equation would compare one with zero. Neither
counterexample invalidates the law with both premises in place.
Their accepted refutation proofs establish the premise boundary;
the finite values do not establish the generic conditional theorem.

### 8.2 Derivation and evidence boundary

The checked proof inducts on `e`. The constant case reduces
directly. The variable case passes the computed `nat_same v w`
to the private `deriv_substitute_var`, which matches an **arbitrary
Boolean argument** rather than directly matching a computed
expression. The existing private `nat_same_sound` identifies the
distinguished index when the comparison is true; the new private
`nat_same_complete` relates index equality back to the comparison
for the false branch. These transport `hv` or `hw` to the proper
variable result. Sum and product cases use existing `add_cong`
and `mul_cong`; the product case uses §3's public
`eval_substitute` on the two underived factors alongside the
induction hypotheses. Exactly two new helpers,
`nat_same_complete` and `deriv_substitute_var`, stay private after
`bump_env_off` and before `deriv_taylor`, near `nat_same_sound`.
No §1–§7 operation or law changes. There is no new import,
postulate, primitive, kernel rule or surface feature.

In the D0 closed fixture, `xy = EMul (EVar Zero)
(EVar (Suc Zero))` and `v=Zero`. `shift_off` keeps the image
at `Zero` as `EVar Zero` and maps each successor index to an
expression adding one to that index's variable, which is
independent of `Zero` under differentiation. The pointwise
premises hold at `env23`, and both sides of the law independently
evaluate to four. A separate `merge_off` sends the successor
index to `EVar Zero`; for that same `xy` the resulting two sides
compute to four and two, with the comparison `four ≤ two`
computing `False`. A true claim with the same proof shape for
`shift_off` accepts, while the false `merge_off` claim is refused
at its own proof term after a fresh accepted prefix. The seed also
checks `all_const`'s universal zero-elsewhere premise while its
derivative at `Zero` evaluates to zero. On `EVar Zero`, the two sides
compute to zero and one; a same-shaped `shift_off` equality accepts,
while the separate `all_const` claim refuses at its own proof term.
These finite calculations and refusals isolate each missing premise;
they are not generic proofs. The checked proof and its package-owned
test are present on main. The package test reads the seed, checks
owner/Transparent status, private import refusals, exact trusted
identities, and accepted/refused
premise-drop clients. The base package has **nineteen** public
checked theorems through §8; its trust prose and contract reference
include §§1–8. Candidate-local evidence remains distinct from CI,
official conformance and landed trust.

## 9. Normalization is transparent to canonical equality

> **Section 9 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-NORMALIZE-TRANSPARENT).** Architect's
> isolated D0 on main `757b2bd12fdaeba5c7ed5da3ca5b5a0d7c588232`
> checked the three generic proofs and a client with no new `Axiom`
> and equal scratch trusted GlobalId sets 114 → 114. The assembled
> candidate adds the three checked exports, the closed seed and a
> package-owned test of the complete seed and its isolated refusal.
> Neither the scratch D0 nor those candidate-local checks are official
> conformance, CI, publication or landed trust.

### 9.1 Three public checked laws

`Algorithm.SymbolicAlgebra.NatPolynomial` must export the following
three public Transparent theorems in this order, immediately after
`deriv_substitute` and before private `expr_add_cong`. Their bodies
compose existing public proofs; there is no new private helper or
import. Each holds for every `Expr` and, respectively, every `Nat`
derivative index or total substitution `Nat → Expr`, without a
premise about shape, order, or the environment:

```ken
pub theorem normalize_poly_eq (e : Expr) : IsTrue (poly_eq (normalize e) e) =
  poly_eq_complete (normalize e) e (λenv. normalize_sound env e)

pub theorem deriv_normalize
      (v : Nat) (e : Expr)
    : IsTrue (poly_eq (deriv v (normalize e)) (deriv v e)) =
  poly_eq_deriv v (normalize e) e (normalize_poly_eq e)

pub theorem substitute_normalize
      (s : Nat → Expr) (e : Expr)
    : IsTrue (poly_eq (substitute s (normalize e)) (substitute s e)) =
  poly_eq_substitute s (normalize e) e (normalize_poly_eq e)
```

`normalize_poly_eq` subsumes the semantic input needed by either
operation: §1's `normalize_sound` equates evaluated natural values
under every total environment, and §2's `poly_eq_complete` turns
that universal equality into a `True` answer. Sections 5 and 3
respectively transport that answer through derivative and one-pass
substitution. These are `IsTrue` claims about §2's canonical
comparison, **not structural `Equal Expr` claims** about the
noncanonical §1 normal form or about derivative/substitution output
syntax. The value-level equalities at an arbitrary environment follow
from `poly_eq_sound` applied to either new law; they are not further
public names. No §1–8 operation or law type changes, new premise,
postulate, primitive, kernel rule or surface feature is required.
With these three laws the package has twenty-two public checked
theorems; nineteen cover §§1–8.

### 9.2 Closed discrimination and evidence boundary

The assigned closed seed under `conformance/stdlib/symbolic-algebra/`
uses `e = (x₀ + 1) · x₁`, represented by `EMul (EAdd (EVar Zero)
(EConst (Suc Zero))) (EVar (Suc Zero))`. Write `one = Suc Zero`.
The Architect's D0 accepted the following **positive structural**
normal-form control for this closed `e`:

```ken
Equal Expr (normalize e)
  (EAdd
    (EMul (EVar Zero) (EMul (EVar one) (EConst one)))
    (EAdd (EMul (EVar one) (EConst one)) (EConst Zero))) = Refl
```

The original expression and that normal form have different syntax.
The seed applies each public law, independently checks the
corresponding `poly_eq` answers with `Proved`, and
includes both `deriv Zero` and `deriv (Suc Zero)` controls and a
substitution that swaps the two variables. It must not use an
`Equal Expr (normalize e) e = Refl` refusal: the Architect's D0
observed an elaborator-level non-`Eq`-shaped-goal refusal rather than
a kernel rejection for that probe.

The false moved-variable claim compares `deriv Zero (normalize e)`
with `deriv (Suc Zero) e`: at the all-zero environment their
values are respectively zero and one. A separately accepted
same-shape `deriv Zero` control, an independent `False` result
for the moved-variable `poly_eq`, and the distinct natural values
isolate the false claim. Append each refusal to a **fresh fully
accepted prefix** so its rejection occurs at that claim, not at a
prior fixture or unrelated proof. These closed observations do not
prove the generic theorems: those rest on the checked bodies above,
whose catalog export and package-owned seed test are present on
this base.

## 10. Canonical equality under expression constructors

> **Section 10 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-POLY-EQ-CONGRUENCE).** Architect's isolated
> AC-0 on `b557bac0a` checked both generic proof bodies with no new
> `Axiom` and equal scratch trusted identity sets 114 → 114. This
> assembled candidate contains both checked §10 catalog theorems, the
> package-owned test and CV's closed seed. Foundation's named package
> test passed 2/2 at implementation parent `b5cd7a0`, with equal
> candidate-local trusted GlobalId identity sets 114 → 114 and three
> red/restored fixture mutations. QA separately ran the named test
> 2/2, measured equal trusted identity sets 114 → 114, and reddened
> and restored three refusal-control mutations on exact assembled tip
> `073725e`. The catalog-prose-only `dd6f1` child did not rerun them.
> The authored seed has not been Ken-checked or run through official
> conformance. Isolated AC-0 scratch and these package checks establish
> no CI, publication, landing or landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export two public
Transparent checked theorems. Their arguments are the four expressions
in operand-pair order, then exactly the two canonical-equality facts:

```ken
pub theorem poly_eq_add
    (a1 : Expr) (a2 : Expr) (b1 : Expr) (b2 : Expr)
    (ha : IsTrue (poly_eq a1 a2))
    (hb : IsTrue (poly_eq b1 b2))
  : IsTrue (poly_eq (EAdd a1 b1) (EAdd a2 b2))

pub theorem poly_eq_mul
    (a1 : Expr) (a2 : Expr) (b1 : Expr) (b2 : Expr)
    (ha : IsTrue (poly_eq a1 a2))
    (hb : IsTrue (poly_eq b1 b2))
  : IsTrue (poly_eq (EMul a1 b1) (EMul a2 b2))
```

These laws concern §2's Boolean canonical comparison, not structural
`Equal Expr` or equality of §1's ordered monomial lists. For either
constructor, §2's `poly_eq_sound` turns each premise into equality of
evaluations at every total environment; congruence of the existing
checked Nat `add` or `mul` combines those equalities, and §2's
`poly_eq_complete` returns the claimed `IsTrue`. The Nat congruence
proofs and the existing expression-structural congruence proofs remain
private; the latter prove a different relation. No new helper, axiom,
premise, Nat law, kernel or surface change, or §1–§9 operation or law
type is required. Clients could already compose the public soundness
and completeness laws with Nat congruence; the two exports state those
direct contracts rather than enabling an otherwise unavailable result.

The assigned closed seed applies both laws to `x0_sum` and
`two_times_x0` as the first pair and `x1` twice as the second pair,
with both premises true. A refused claim compares
`EMul x0_sum x1` with `EAdd two_times_x0 x1`: at the all-ones
environment their values are two and three, while both operand-pair
premises remain true. The refused block must start from a fresh
accepted prefix so the outer-constructor mismatch, not an earlier
fixture or a false premise, causes rejection. Symmetry, transitivity
and reflexivity of `poly_eq` are relational laws, not the constructor
preservation laws specified here; §10 exports none of them, and §11
states all three.

## 11. Canonical polynomial equality is an equivalence

> **Section 11 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-POLY-EQ-EQUIVALENCE).** Architect's AC-0 on
> `166d74d86` checked the three proposed bodies in scratch with no new
> `Axiom` and identical trusted identity sets (114 → 114). This
> assembled candidate contains the three checked §11 catalog theorems,
> the package-owned test and CV's authored seed. Foundation's named
> package test reported 2/2 with equal trusted GlobalId identity sets
> 114 → 114. CV authored the seed but did not Ken-check or officially
> conformance-run it. Scratch and candidate-local checks are not an
> official conformance run, CI, publication, landing or a measurement
> of landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export three public
Transparent theorems with checked bodies, in this order, immediately
after `poly_eq_false_refutes` and before `poly_eq_add`. Their public
types have expressions before facts; reflexivity needs no premise,
symmetry takes one `poly_eq` fact, and transitivity takes two:

```ken
pub theorem poly_eq_refl (e : Expr) : IsTrue (poly_eq e e)

pub theorem poly_eq_sym
    (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
  : IsTrue (poly_eq e2 e1)

pub theorem poly_eq_trans
    (e1 : Expr) (e2 : Expr) (e3 : Expr)
    (h12 : IsTrue (poly_eq e1 e2))
    (h23 : IsTrue (poly_eq e2 e3))
  : IsTrue (poly_eq e1 e3)
```

Reflexivity uses the existing private `poly_same_refl` on the
canonical form of `e`: `poly_eq e e` unfolds to the comparison of
`canonicalize e` with itself. For symmetry, §2's `poly_eq_sound`
gives `Equal Nat` of the two evaluations at every total environment;
`Core.Logic.Transport`'s `sym` reverses that equality at `Nat`, and
`poly_eq_complete` returns the reversed `IsTrue` decision. For
transitivity, `poly_eq_sound` supplies both evaluation equalities at
every environment; `trans` at `Nat` chains them before
`poly_eq_complete` returns the endpoint decision. The private
reflexivity helper stays private. These are relational laws of the
Boolean canonical decision, not structural `Equal Expr` laws or
function equalities. No further premise, new helper, postulate,
primitive, kernel or surface change, or alteration to any §1–§10
operation or law type is required.

## 12. Differentiation through a constant left factor

> **Section 12 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-DERIV-CONSTANT-FACTOR).** Architect AC-0
> on landed base `bddc92ad3` checked the proposed generic body with
> `ken check` and `ken fmt --check` rc 0, no `Axiom`, identical scratch
> `trusted_base()` GlobalId identity sets 114 → 114, and a scratch
> probe test 2/2. The historical Spec-only child `a45b84e43`
> stated the law type without the §12 catalog theorem, package test or
> CV seed. Foundation reports in `evt_62fdfyzp5r2nn` that its assembled
> working tree includes all three. `ken fmt --check` and `ken check`
> returned rc 0; `cat_symbolic_algebra_deriv_constant_factor` passed
> 2/2 against the actual CV seed's accepted and isolated refused fences.
> The full trusted GlobalId set after provider preload was unchanged
> at 114 → 114 on loading NatPolynomial; the owner-local Transparent
> assertion and selective-import generic client passed. These reported
> working-tree checks are separate from Architect's scratch results and
> do not establish an exact committed-tip gate, official conformance-
> runner execution, CI, publication, landing or measured landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent theorem, immediately after `deriv_substitute` and before
`normalize_poly_eq`. Its argument order is derivative variable `v`,
constant coefficient `k`, then expression `e`. It has no premise:

```ken
pub theorem deriv_const_factor
      (v : Nat) (k : Nat) (e : Expr)
    : IsTrue (poly_eq (deriv v (EMul (EConst k) e)) (EMul (EConst k) (deriv v e)))
```

The result is canonical **semantic** equality as observed by `poly_eq`,
not structural `Equal Expr` between the product-rule syntax and the
factored expression. It holds for every variable, natural constant
and expression, including ones whose derivative is zero, with no
environment or nonzero premise. The product rule (§5) leaves the
left-hand summand `EMul (EConst Zero) e`. At a generic environment,
that summand evaluates to `mul Zero (eval env e)` inside
`add (mul Zero (eval env e)) (mul k (eval env (deriv v e)))`.
Nat `mul` and `add` recurse on their **second** arguments, so the
zero-left multiplication and subsequent `add Zero _` do not reduce
for arbitrary `e`. Its checked body is §25's
`deriv_absent_factor v (EConst k) e Proved`: `occurs v (EConst k)` computes
to `False`, and §25's proof shows the two evaluations equal at every
environment with `(proof zero_l for mul)` under `cong` and
`(proof zero_l for add)` under `trans`, returning the decision through
public `poly_eq_complete`. No new private helper, import, axiom, kernel
rule or surface form is needed; all §§1–11 operations and law types
remain unchanged.

**Right-factor corollary, not an export.** The analogous expression
`deriv v (EMul e (EConst k))` is canonically equal to
`EMul (deriv v e) (EConst k)`, but this form needs no separate public
theorem. Its zero summand evaluates to `mul (eval env e) Zero` under
`add _ Zero`; both reduce by the existing definitions. A client can
therefore apply public `poly_eq_complete` once with `(λenv. Refl)`
to prove the right-factor `IsTrue (poly_eq …)` result. This is **not**
a consequence of treating `poly_eq_mul` as commutativity:
`poly_eq_mul` supplies congruence of a fixed multiplication order,
not a swap, and no factor-reordering theorem is introduced.
Section 26 states the law for a general absent right factor.

The CV-owned closed seed can apply `deriv_const_factor Zero two`
where `two = Suc (Suc Zero)` to `EVar Zero` and to
`EMul (EVar Zero) (EVar (Suc Zero))`. Its accepted same-form
`Proved` control states that `deriv Zero (EMul (EConst two)
(EVar Zero))` is canonically equal to
`EMul (EConst two) (deriv Zero (EVar Zero))`. The isolated false
claim keeps that left side but replaces the right with
`EMul (EConst two) (EVar Zero)`, dropping the derivative. Architect
AC-0 measured `KernelRejected TypeMismatch` on the false `Proved`
row while the control accepts. A structural `Equal Expr` with `Refl`
was refused for its proof form in scratch and cannot discriminate the
false canonical-equality claim. These finite rows distinguish the
missing derivative but do not replace the generic checked proof or
establish official conformance-runner execution.

## 13. Canonical equality under pointwise-equal substitutions

> **Section 13 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTION-POINTWISE-CONGRUENCE).**
> Architect AC-0 on landed base `5f070eb32` confirmed the law in a
> detached scratch D0. The initial closed-input harness stopped on
> an ambiguous `IsTrue` import; the corrected harness accepted the
> closed client and same-form control, and rejected both false
> claims. The generic law, selective-import client and ten existing
> symbolic-algebra targets checked; `ken check` and `ken fmt --check`
> returned rc 0. The scratch trusted GlobalId sets were identical
> before and after the new export (114 → 114); `Axiom` remained 1 → 1
> and function-extensionality references 0 → 0. These are Architect's
> D0 findings from Foundation's scratch run, not an assembled
> candidate gate, official conformance execution, CI, publication,
> landing or a measured landed trust result. The catalog theorem,
> named package test and CV seed are included in the co-turned
> candidate; this scratch result does not assess that candidate.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent theorem immediately after `poly_eq_substitute` and before
`compose_subst`. It takes two total substitutions, one expression and
one pointwise canonical-equality premise, in that order:

```ken
pub theorem poly_eq_substitute_pointwise
      (s : Nat → Expr)
      (t : Nat → Expr)
      (e : Expr)
      (h : (v : Nat) → IsTrue (poly_eq (s v) (t v)))
    : IsTrue (poly_eq (substitute s e) (substitute t e))
```

The premise compares each pair of replacement expressions by the
canonical `poly_eq` decision; it does not identify `s` and `t` as
functions or ask for structural `Equal Expr` of their images. The
conclusion likewise concerns the canonical equality of the resulting
expressions, for every `e`. It does not require the original expression
to be normalized, the images to have the same syntax, or the result
to be equal as an `Expr`. In particular, §3's `poly_eq_substitute`
keeps one substitution fixed and varies two expressions; this theorem
keeps the source expression fixed and varies the substitutions. Both
are forward congruences, and neither requires a converse. No existing
§§1–12 operation or law type changes.

The checked proof descends directly on `e`: `EConst` uses public
`poly_eq_refl`, `EVar v` uses `h v`, and `EAdd` and `EMul` use the
respective public `poly_eq_add` and `poly_eq_mul` laws on the two
recursive results. This makes the congruence independent of any
environment-agreement lemma; neither a public nor a private such
helper is introduced. No evaluation transport, function
extensionality, `Axiom`, kernel rule or surface form is required.

A closed seed can replace variable 0 in `EMul (EVar Zero) (EVar Zero)`
with either `EAdd (EVar Zero) (EVar (Suc Zero))` or its summand-swapped
form. The replacements agree canonically at variable 0 and are
identical at every successor variable. An accepted client supplies
`images_agree`, proved by a split on the variable, to the public law;
a same-form `Proved` control claims the resulting canonical equality
directly. A separate refused claim uses `Proved` on the same source
expression and first substitution, but maps variable 0 of the second
substitution to `EVar (Suc Zero)` alone. That discards the left
summand: the images and their substituted results are not canonically
equal. Architect's corrected scratch D0 rejected this `Proved` claim
at its own declaration while accepting the control; a false
pointwise-image claim was separately refused. These observations
select the distinguishing form but neither replace the generic proof
nor establish official conformance execution.

## 14. A derivative in an absent variable is zero

> **Section 14 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-ABSENT-VARIABLE).** Architect AC-0
> `evt_3qykdakw6g7gj` ruled D0-CLEAN on isolated scratch at
> `145405e2f1d4d4ee078eccf3ff88aef8c4ecf0c0` after correcting an
> `IsTrue` import in the client fixture only. The generic harness
> passed 2/2; 13/13 named regressions completed; before/after scratch
> `trusted_base()` identity sets were equal (114 → 114), and the
> `Axiom` grep stayed 1 → 1 (prose only). These are scratch design
> observations, not a Spec-child or assembled-candidate test,
> official conformance execution, CI, publication, landing or
> measured landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
operation and one public Transparent checked theorem, with these exact
names, argument orders and types:

```ken
pub fn occurs (v : Nat) (e : Expr) : Bool

pub theorem deriv_absent
      (v : Nat) (e : Expr) (env : Nat → Nat)
    : Equal Bool (occurs v e) False → Equal Nat (eval env (deriv v e)) Zero
```

`occurs` decides **syntactic** occurrence of `EVar v` in `e`. It
returns `False` for `EConst`, compares indices with `nat_same` for
`EVar`, and combines recursive decisions for `EAdd` and `EMul`
using imported `bool_or` from `Core.Classes.LawfulClasses`. It is
not a test of whether an expression's value depends on `v`. When
`occurs v e` is `False`, the theorem says that `deriv v e` evaluates
to zero for the supplied total `env`, regardless of its values;
clients may apply it at every environment. The result is `Equal Nat`
of evaluations, not structural equality of derivative expressions or
an additional exported `poly_eq` law. A client can derive the
canonical `IsTrue (poly_eq (deriv v e) (EConst Zero))` form using
public `poly_eq_complete`, without a second export.

The relationship to §7's `deriv_independent` is one-way. Syntactic
absence supplies §7's semantic environment-agreement premise, but
semantic independence need not imply syntactic absence. In §7's
example `e1 = EAdd (EVar Zero) (EMul (EVar (Suc Zero))
(EConst Zero))`, the variable `Suc Zero` occurs, yet its product
contributes zero at every environment. Section 7 can prove the
`Suc Zero` derivative zero; `deriv_absent` cannot be applied there.
The scratch discriminator refused the `Suc Zero` absent-variable
claim with K0004, while a same-form claim at `Suc (Suc Zero)`
accepted. A claim at `Zero`, which also occurs, was separately
refused. All three rows used `Proved`; `Refl` also refused the true
control with E0038 and does not discriminate the property. This
section does not amend §7's contract or its statement that no
syntactic-occurrence law follows **from §7 alone**.

The checked body descends on `e`. In the variable case it uses the
absence premise to transport through `var_deriv`; in sums it
restricts a false `bool_or` result to both operands, applies the
inductive results and combines them with `add_cong`. Products use
the same two restrictions, `cong`, `trans`, and the public
`(proof zero_l for mul)` to discharge the zero-left factor. Two new
private helpers, `bool_or_false_left` and `bool_or_false_right`,
perform the Boolean restrictions. The operation and law go in §2
Definition immediately after `deriv_independent` and before
`deriv_substitute`; the helpers go after private
`deriv_var_deriv_eval` and before `bump_at`. The public type needs
no environment-agreement premise and changes no §§1–13 operation
or law type. No new `Axiom`, kernel form or surface rule is needed.

## 15. Normalization preserves canonical polynomial equality

> **Section 15 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-NORMALIZE-CONGRUENCE).** Architect AC-0
> `evt_7bpe5xpqbpsxd` ruled the generic law FEASIBLE from a detached
> scratch D0 at `065bc9e1b`: the named test passed 1/1, the two
> `trusted_base()` identity sets were equal (114 → 114), and no new
> `Axiom` appeared. The scratch closed client accepted the commuted-sum
> application and rejected a false premise at its own theorem. These
> are design observations, not a committed package or assembled-tip
> test, official conformance execution, CI, publication, landing or
> measured landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent checked theorem, immediately after `substitute_normalize`
and before private `expr_add_cong`. It takes two expressions and exactly
one canonical-equality premise, in that order:

```ken
pub theorem poly_eq_normalize
      (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq (normalize e1) (normalize e2))
```

This is congruence of §2's Boolean canonical `poly_eq` decision under
§1's `normalize`, for any expressions `e1` and `e2`. It is not
structural `Equal Expr` of their normal forms, nor a claim that the
normal forms are definitionally identical. It asks for no environment,
expression-shape, syntactic-equality, or second `poly_eq` premise. A
checked body composes the existing public `normalize_poly_eq e1`
with the given premise by `poly_eq_trans`, then composes the result
with the `poly_eq_sym` reversal of `normalize_poly_eq e2`. The body
uses existing checked laws only: no new helper, `Axiom`, kernel rule,
surface feature or change to any §§1–14 operation or law type.

A closed client can apply the law to `EAdd (EVar Zero)
(EVar (Suc Zero))` and its summand-swapped counterpart with `Proved`
as the premise: their canonical `poly_eq` holds. A same-form
application to `EVar Zero` and `EVar (Suc Zero)` has a false
`poly_eq` premise and refuses at its own proof term when appended to
a fresh fully accepted prefix. Both probes distinguish the premise
rather than an `Equal Expr` assertion (§9.2); they are finite clients,
not the generic proof or official conformance evidence.

## 16. Expression powers and their canonical laws

> **Section 16 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-EXPR-POWER).** Architect's isolated D0 on
> landed base `8c39d80a0` checked the proposed generic bodies in a
> scratch package: the 13 named package targets passed 35/35, no new
> `Axiom` appeared, and the `trusted_base()` GlobalId identity sets
> were equal before and after loading (114 → 114). These observations
> establish feasibility, not an implementation candidate, official
> conformance execution, CI, publication, landing or measured landed
> trust. This section states the contract for a separately authored
> implementation and seed; neither is in this `/spec` child.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export the following
pure operation. Its `Zero` case is the multiplicative unit, represented
by `EConst (Suc Zero)`; each successor step appends one copy of `e`
on the **right** of the previous power. Thus the equations are
`expr_pow e Zero = EConst (Suc Zero)` and
`expr_pow e (Suc k) = EMul (expr_pow e k) e`. The second equation fixes
the expression-tree order, not merely its evaluated value.

```ken
pub fn expr_pow (e : Expr) (n : Nat) : Expr =
  match n {
    Zero ↦ EConst (Suc Zero);
    Suc k ↦ EMul (expr_pow e k) e
  }
```

The module must export checked proof bodies for exactly these two new
public laws, with the displayed names, binder order and result types:

```ken
pub theorem deriv_expr_pow
      (v : Nat) (e : Expr) (n : Nat)
    : IsTrue (poly_eq (deriv v (expr_pow e (Suc n))) (EMul (EMul (EConst (Suc n)) (expr_pow e n)) (deriv v e)))

pub theorem expr_pow_add
      (e : Expr) (m : Nat) (n : Nat)
    : IsTrue (poly_eq (expr_pow e (add m n)) (EMul (expr_pow e m) (expr_pow e n)))
```

The first law is the power rule for every derivative index `v`,
expression `e` and exponent `n`: differentiating the successor
power agrees canonically with the coefficient `Suc n`, the previous
power, then `deriv v e`, in that multiplication order. The second
law identifies a power of the sum of exponents with the product
of the two powers. Both conclusions use §2's Boolean canonical
`poly_eq` decision, **not** structural `Equal Expr` or definitional
equality of the resulting trees. Neither law adds an environment,
positivity, nonzero, or syntactic-shape premise. `expr_pow` is an
ordinary recursive builder over `Nat`, not a new `Expr` constructor,
kernel primitive, or general exponentiation operation on arbitrary
coefficient domains.

The checked proof route establishes evaluation equality for every
total `Nat → Nat` environment by induction on the exponent, then
uses the existing `poly_eq_complete`. The successor step for the
addition law uses the existing `(proof assoc for mul)`; its zero
step uses `(proof one_r for mul)`. The derivative law uses §5's
product rule, the existing zero-left laws for `mul` and `add`, and
a private reflected natural-arithmetic identity. Its coefficient
is `Suc n`, not `n`: for `e = EVar Zero` and `n = Suc Zero`, at an
environment sending `Zero` to one the derivative of `e²` evaluates
to two, whereas replacing `Suc n` with `n` on the right evaluates
to one. A same-form `Proved` positive control and false-coefficient
refusal belong in the separate closed seed; finite values do not
replace either generic checked body.

No previously specified §§1–15 operation or law changes. In
particular, §1's ordered-list `normalize` remains noncanonical,
§2's `poly_eq` remains the canonical decision, and §5's `deriv`
keeps its fixed-order product rule. The arithmetic associativity
and unit facts are existing class proofs, not new Nat exports.
No `Axiom`, signed coefficient, division, factoring, analytic
differentiation, kernel rule or surface extension is implied.
Architect's D0 refusals after dropping the successor factor,
replacing the unit base by zero, or falsifying the reflected
identity were scratch observations only; they are not tests of
this `/spec` child or of a future assembled candidate.

## 17. Multiplicative expression-power laws

> **Section 17 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-EXPR-POWER-MUL).** Architect AC-0
> `evt_7kqnzf87649ep` ruled both bodies feasible on landed base
> `b4049048f`: the scratch package and accepted client checked, the
> fourteen named symbolic-algebra test binaries passed 37/37, no new
> `Axiom` appeared, and disjoint-root trusted-base identity sets were
> equal (114 = 114). These are D0 observations, not a committed catalog
> child, official conformance run, assembled-tip result, CI, landing,
> or measured landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export two public
checked laws with these exact names, arguments, and conclusions:

```ken
pub theorem expr_pow_mul
      (e : Expr) (m : Nat) (n : Nat)
    : IsTrue (poly_eq (expr_pow e (mul m n)) (expr_pow (expr_pow e m) n))

pub theorem expr_pow_emul
      (a : Expr) (b : Expr) (n : Nat)
    : IsTrue (poly_eq (expr_pow (EMul a b) n) (EMul (expr_pow a n) (expr_pow b n)))
```

The first law says that raising an expression to the product of two
natural exponents agrees canonically with raising its `m`th power to
`n`. The second distributes a natural power over expression
multiplication, retaining both powered factors. The conclusions use
§2's Boolean `poly_eq` through `IsTrue`, not structural `Equal Expr`
or definitional equality of expression trees. Both laws apply to all
listed arguments, without nonzero, positivity, syntactic-shape or
environment premises; neither changes §16's `expr_pow` equations or
its two existing public laws.

The checked proof route inducts on `n` in both laws. The
power-of-a-power successor step uses `expr_pow_add` and `poly_eq_mul`:
`mul m (Suc n)` reduces to `add (mul m n) m`, so the induction
hypothesis compares the prior powers before the final factor is
appended. The power-of-a-product proof uses `poly_eq_mul` and one
`poly_eq_complete` application over the existing private
`mul_interchange`. These are routes through checked expressions and
existing laws, not extra public contracts. No new Nat law, private
helper, `Axiom`, kernel rule, or surface form is required.

A closed client can apply `expr_pow_mul` to a variable at `m = 2` and
`n = 3`, and `expr_pow_emul` to two distinct variables at `n = 2`.
With the same accepted prefix and claim form, replacing `mul m n` by
`add m n` gives powers five versus six; leaving the second factor
unpowered in the product law gives degree one rather than two for
that variable. Those finite discriminators belong to the separate
seed; their D0 refusals and the statement-mutant checks do not
replace the generic checked bodies or establish an assembled-tip
result.

## 18. Congruence and substitution of expression powers

> **Section 18 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-EXPR-POWER-CONGRUENCE).** Architect's
> AC-0 `evt_73y2qrvf62r8v` ruled a detached D0 on base
> `fd523a842465c0bc185140167143ad457d51bc37`. Foundation
> Implementer checked both generic bodies after the pre-registered
> F-ZERO-S repair: the substitution zero arm uses `Proved`, not
> `Refl`. The provider-first trusted GlobalId identity sets were
> equal (114 → 114), NatPolynomial-owned declarations rose
> 146 → 148, the two new declarations were Transparent, and no
> `Axiom` was added. These are scratch observations, not a check
> of this `/spec` child, the CV-owned seed, an assembled candidate,
> official conformance, CI, publication, landing or measured
> landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export two public
Transparent checked laws immediately after `expr_pow_emul` and before
the private `expr_add_cong`, in the displayed order and with exactly
these public types:

```ken
pub theorem poly_eq_expr_pow
      (n : Nat) (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq (expr_pow e1 n) (expr_pow e2 n))

pub theorem substitute_expr_pow
      (s : Nat → Expr) (e : Expr) (n : Nat)
    : Equal Expr (substitute s (expr_pow e n)) (expr_pow (substitute s e) n)
```

The first law preserves §2's canonical Boolean `poly_eq` under the
same natural power. Its premise relates the bases; it cannot be
omitted for positive exponents. At `n = 2`, `EVar Zero` and
`EVar (Suc Zero)` have canonically distinct squares (X-BASE), so a
premise-free congruence claim is false. At `n = 0`, both powers reduce
to `EConst (Suc Zero)` and the conclusion needs no premise for that
instance; the exported theorem nevertheless keeps the single uniform
premise for every `n`. Canonically equivalent but structurally
distinct bases, such as `EAdd x0 x1` and `EAdd x1 x0` for distinct
variables `x0` and `x1`, also have structurally distinct squares
(X-STRUCT). Consequently `poly_eq_expr_pow` must not claim
`Equal Expr` of the powers.

The second law makes a stronger, **structural** `Equal Expr` claim:
substituting through a power gives the same expression tree as
powering the substituted base, not merely a `poly_eq`-equivalent
expression. It has no premise and no weaker public `poly_eq`
companion. The substitution is not optional: let `s` replace
`x0 = EVar Zero` by `EAdd x1 (EConst 2)` while fixing every other
variable. Write `r = EAdd x1 (EConst 2)`. At `n = 2`,
substitution on the left yields `EMul (EMul (EConst 1) r) r`,
whereas unsubstituted `expr_pow x0 2` retains `x0` in both
factors (X-DROP-SUB). This counterexample
distinguishes the law from a mistaken identity-substitution claim.

Both generic proofs induct directly on `n`. At zero, congruence
computes to the true canonical comparison of two `EConst 1`
expressions and substitution computes to equality of the same
`EConst 1` tree; both D0 proof terminals are `Proved`. At `Suc k`,
`poly_eq_mul` combines the induction hypothesis on the previous
powers with the supplied base premise. The substitution step uses
`cong` on the induction hypothesis with
`λx. EMul x (substitute s e)`; since `substitute` maps `EMul`
componentwise, this is the precise structural goal. Neither proof
uses `poly_eq_complete`, adds a helper or import, or changes a
§§1–17 operation or law type. The three CV-owned closed refusal
rows and their accepted controls discriminate specific false
claims; they do not replace the generic checked proofs.

## 19. Evaluation ignores an absent variable

> **Section 19 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-EVAL-ABSENT-VARIABLE).** Architect's AC-0
> `evt_426n9zzc3j3nw` checked the generic theorem on a scratch catalog
> copy at base `fa440cc7128c13fb5af6502ac905f8ca8e726948` with
> `ken check` and `ken fmt --check` rc 0, no new helper or `Axiom`,
> and two proof-body mutations refused inside the theorem. The probe
> binary's source matched `970f9a491`; the intervening change to
> `fa440cc71` was a `#[cfg(test)]`-only line excluded from that binary.
> The scratch open client applied the law and discharged §7's premise;
> its closed fixture accepted three evaluations and refused the false
> absence application at the premise. Architect did **not** measure
> `trusted_base()` identity sets; the separate package test owes that
> gate. These are scratch findings, not checks of this Spec child, a
> catalog or seed child, assembled candidate, official conformance, CI,
> publication, landing or measured landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent checked theorem immediately after `deriv_absent` and before
`deriv_substitute`, with the following exact public type:

```ken
pub theorem eval_absent
      (v : Nat) (e : Expr) (env : Nat → Nat)
    : Equal Bool (occurs v e) False
      → (env2 : Nat → Nat)
      → ((w : Nat) → (Equal Nat v w → Bottom) → Equal Nat (env2 w) (env w))
      → Equal Nat (eval env2 e) (eval env e)
```

The first premise decides that `v` does not occur syntactically in `e`.
The final premise says `env2` agrees with `env` at every index other
than `v`; it imposes no condition at `v`. The conclusion is structural
`Equal Nat` of the two evaluations for arbitrary total environments,
not equality of environment functions or expression trees. The binder
order `(v, e, env)`, absence, `env2`, agreement makes
`eval_absent v e env absent` exactly the `h` premise of §7's
`deriv_independent v e env h`. Thus a client can obtain that premise
from the `occurs` decision by partial application without adding a
second export or an eta-expanded wrapper.

The checked proof descends on the written `e` and takes `absent`,
`env2` and `agree` in each constructor case. For `EConst c`, both
values reduce to `c`, so `Refl` closes the case even at an open
`env2`. For `EVar w`, an equality `v = w` would imply
`nat_same v w = True` by `nat_same_complete`; composing it with the
reversal of the `False` absence decision by `trans` and `sym` yields
`Equal Bool False True`, hence `Bottom`. Applying `agree w` to this
refutation equates the variable's values. This does not match on a
computed `nat_same`. For `EAdd` and `EMul`, the existing private
`bool_or_false_left` and `bool_or_false_right` restrict absence to
both operands; the recursive equalities combine with the existing
private `add_cong` and `mul_cong`, respectively. No new helper,
import, `Axiom`, kernel rule or surface form is needed, and no
§§1–18 operation or law type changes.

For the closed expression `EAdd (EVar 0) (EMul (EConst 2) (EVar 1))`,
let `env` map every variable to 1. Its evaluation is **3**. Changing
only variable 2 to 7 leaves the value **3** and satisfies the absence
premise for `v = 2`; changing variable 1 to 5 yields **11**. The
same-form application of `eval_absent` at `v = 1`, with agreement
away from 1, must refuse at its false absence argument; the value-only
claim `11 = 3` is not a test of this law. As §14 explains, syntactic
absence is **sufficient, not necessary** for semantic independence:
§7's expression `e1` contains variable `Suc Zero` multiplied by zero,
so its value ignores that variable although `occurs (Suc Zero) e1` is
`True`. The new theorem does not apply to `e1` at that variable and
claims no converse to its absence premise.

## 20. Substitution preserves an expression without the variable

> **Section 20 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-ABSENT-VARIABLE).** Architect's
> D0 at base `4d1cbe1ca` checked a scratch NatPolynomial package with
> the generic theorem and a separate accepted client at rc 0 after
> formatting. No `Axiom`, postulate, primitive or foreign declaration
> was added; an altered `EVar` proof and an incorrect `EAdd` absence
> projection both refused in the new proof before restoration. The
> same-form false closed claim refused at its own `Refl` with elaborator
> `TypeMismatch`. The scratch binary's source was not identified, and
> the exact trusted `GlobalId` identity set was **not measured** in
> D0; the Foundation package test owes that gate. These scratch
> observations do not check this Spec child or the separate catalog
> or CV seed children, an assembled candidate, official conformance,
> CI, publication, landing or a measured landed-trust result.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent checked theorem directly after `eval_absent` and before
`deriv_substitute`. Its exact name, binder order and public type are:

```ken
pub theorem substitute_absent
      (v : Nat) (s : Nat → Expr) (e : Expr)
    : Equal Bool (occurs v e) False
      → ((w : Nat) → (Equal Nat v w → Bottom) → Equal Expr (s w) (EVar w))
      → Equal Expr (substitute s e) e
```

The first premise is **syntactic non-occurrence** of the target
variable `v` in the stored expression `e`. The second says that the
substitution function is structurally the identity at every index
`w` that can be proved different from `v`. It requires no equality
at `v`; it is not a claim that `s` is pointwise identity everywhere.
Together the two premises conclude structural `Equal Expr` of the
substituted and original trees, not merely equality of their
values under one environment. There is no ordering, normalization
or evaluation premise. The binder order `(v, s, e)` matches the
absence family at `v` and the operation's `substitute s e` order;
the two premises follow `e`, so the proof can match on the written
expression before introducing them.

The generic proof is structural induction on `e`. At `EConst c`,
substitution preserves the constructor and `Refl` closes. At
`EVar w`, the `occurs` decision is `nat_same v w = False`.
An assumed `Equal Nat v w` would give `nat_same v w = True` via
private `nat_same_complete`; `sym` of the false decision followed
by `trans` yields `Equal Bool False True`, hence `Bottom`.
The off-`v` premise at `w` then gives `Equal Expr (s w) (EVar w)`.
There is no dependent match on an unbound computed `nat_same`.
At `EAdd a b` and `EMul a b`, private
`bool_or_false_left` and `bool_or_false_right` project the false
`occurs` decision to both children. The recursive equalities
combine with the existing private `expr_add_cong` and
`expr_mul_cong`, respectively. No new helper, import, `Axiom`,
postulate, kernel rule or surface form is required, and no
§§1–19 operation or law type changes. The package test must
independently establish exact trusted-base identity-set equality,
public Transparent ownership and the open-law application.

In the CV-owned closed fixture, let `v = 1` and let `s1` send 1 to
`EConst 7` while mapping all other variables to their original
`EVar` constructors. Both `EAdd (EVar 0) (EConst 2)` and
`EMul (EVar 0) (EVar 2)` satisfy the two premises and are unchanged
as stored expressions by substitution. In contrast,
`EAdd (EVar 1) (EConst 2)` contains `v` and substitutes to
`EAdd (EConst 7) (EConst 2)`. The closed structural claim that
this is the substitution result checks by `Refl`; the same-form
claim that the present-variable expression is unchanged must
refuse at its own false `Refl`, not at an import or type of `s1`.
Closed `Equal Expr` goals here use `Refl`, not `Proved`, as checked
by D0. These examples distinguish the two premises' boundary;
they cannot prove the generic theorem or replace the CV seed.

Syntactic absence is **sufficient, not necessary**, for this
structural conclusion: a substitution that also maps `v` to
`EVar v` can leave an expression containing `v` unchanged. This
law asserts no converse and no structural result for an expression
containing `v` under an arbitrary replacement; equal evaluations
at one environment do not imply this structural conclusion.

## 21. Evaluation agrees when environments agree on occurring variables

> **Section 21 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-EVAL-COINCIDENCE).** Architect's AC-0 on
> `69458aa89` root-loaded the modified package in detached scratch:
> four probe rows passed, no `Axiom` was introduced, and the exact
> trusted `GlobalId` identity sets matched (114 → 114). A changed
> Boolean projection refused inside the new theorem before the file
> was restored. These observations do not check this Spec child, the
> separate catalog or CV seed children, assembled AC-T, official
> conformance, CI, publication, landing or measured landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent checked theorem directly after `substitute_absent` and
before `deriv_substitute`. Its exact name, binder order and type are:

```ken
pub theorem eval_coincidence
      (e : Expr) (env1 : Nat → Nat) (env2 : Nat → Nat)
    : ((w : Nat) → Equal Bool (occurs w e) True → Equal Nat (env1 w) (env2 w))
      → Equal Nat (eval env1 e) (eval env2 e)
```

The premise asks for structural equality of the two environments'
**values** at every index where `occurs w e` answers `True`; they may
differ at any number of other indices. The result is `Equal Nat` of
evaluations in the displayed `env1`-then-`env2` direction, not
function equality of the environments or structural equality of
expressions. The agreement premise follows the colon so the proof
can match on the **written** `e` before introducing that premise;
matching on a computed occurrence would not refine it in the same
way. Its occurrence test is spelled `Equal Bool (occurs w e) True`,
not `IsTrue`: the forms are convertible, but this spelling matches
the public `or_left`/`or_right` premises and §19's explicit Bool
equation without requiring a source import of `IsTrue` merely to
state a client's agreement.

The generic proof inducts on `e`. A constant ignores both environments,
so `Refl` closes. For `EVar v`, private `nat_same_complete v v Refl`
shows that `v` occurs, letting the agreement premise supply equality
of its evaluations. For `EAdd a b` and `EMul a b`, the public
`or_left` and `or_right` of `Core.Classes.LawfulClasses` lift an
occurrence in either child to an occurrence in the whole expression.
The induction hypotheses then supply the two child equalities, and
private `add_cong` or `mul_cong` combines them. No new helper,
`Axiom`, kernel rule or surface form is needed. This adds one public
theorem, bringing the package's public checked-theorem roster from
thirty-nine to **forty**, with its fifteen operations and §§1–20
operation and law types unchanged.

The §19 `eval_absent` law follows from `eval_coincidence`: if `v` is
absent, any index occurring in `e` cannot equal `v`, so §19's
agreement away from `v` supplies this law's premise. `eval_absent`
retains its separate public export and checked proof; this section
does not replace or reprove it. The occurrence premise is sufficient,
not necessary for equal evaluations. In §7's
`EAdd (EVar Zero) (EMul (EVar (Suc Zero)) (EConst Zero))`, variable
`Suc Zero` occurs but its product contributes zero. Environments
that differ there can evaluate identically even though this law
cannot be applied: they disagree at an occurring variable. No
converse from evaluation equality to agreement is claimed.

The separately owned seed uses
`EAdd (EVar 0) (EMul (EConst 2) (EVar 1))` and two environments that
differ at indices 2 and 3 but agree at the occurring indices 0 and
1. Both evaluations are 3, and a single `eval_absent` application
cannot discharge both differences. The refused client changes only
`EVar 0` to `EVar 2`, holding the environment pair and agreement
proof form fixed. Index 2 then occurs and the attempted agreement proof must
refuse in its index-2 arm; the evaluations are independently 9
and 3. These finite checks test the boundary, not the generic
quantifier or its trust delta; the assembled package test owes
unchanged exact trusted-base identities as AC-T before a Decision.

## 22. Substitution agrees when replacements agree on occurring variables

> **Section 22 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-COINCIDENCE).** Architect's AC-0 on
> `9716dd74f` checked the generic theorem, its open client and the
> derivation of `substitute_absent` in scratch. It added no `Axiom` and
> preserved the exact trusted `GlobalId` set (114 → 114). These scratch
> results do not establish assembled AC-T, official conformance, CI,
> publication, landing or measured landed trust.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export one public
Transparent checked theorem directly after `eval_coincidence` and
before `deriv_substitute`. Its exact public type is:

```ken
pub theorem substitute_coincidence
      (e : Expr) (s : Nat → Expr) (t : Nat → Expr)
    : ((w : Nat) → Equal Bool (occurs w e) True → Equal Expr (s w) (t w))
      → Equal Expr (substitute s e) (substitute t e)
```

The sole premise requires structural equality of the replacement
expressions at every variable that occurs syntactically in `e`. The
substitutions may disagree at any number of other indices. The result
is structural `Equal Expr`, not equal evaluation under some environment
or equality of the substitution functions. No converse is asserted.
The premise follows the colon so induction on the written `e` refines
it; its occurrence test is spelled `Equal Bool (occurs w e) True`.

Constants are unchanged under both substitutions; at `EVar v` the
agreement premise supplies the result because `v` occurs. In sums and
products, an occurrence in either operand is an occurrence in the whole
expression, so agreement restricts to each operand. The two recursive
equalities then combine by the existing constructor congruence proofs.
No new helper, import or trusted assumption is required. The roster grows
from forty to **forty-one** checked public theorems; the fifteen public
operations and all §§1–21 operation and law types stay unchanged.

Section 20's `substitute_absent` follows by taking `t = EVar`: when `v`
is absent, every occurring `w` differs from `v`, so agreement off `v`
supplies the premise. Section 4's `substitute_var` then closes
`substitute EVar e = e`. The existing `substitute_absent` export and its
own checked proof are retained.

The separate seed uses substitutions that differ at indices 1 and 2
but agree at index 0. For `EAdd (EVar 0) (EConst 2)`, agreement suffices.
Changing only the variable to index 1 makes the same attempted agreement
proof refuse: one substitution gives `EAdd (EConst 7) (EConst 2)` and the
other leaves `EAdd (EVar 1) (EConst 2)`. These closed cases test the
premise's boundary; they do not replace the generic proof or assembled
AC-T.

## 23. Substitution preserves freshness of a variable

> **Section 23 status: DRAFT v0 (SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-FRESH).**
> Architect AC-0 `evt_6x7mbs8q441fb` on `f14bb6479` checked the generic
> theorem and open clients in scratch. It reports no added `Axiom`,
> postulate or foreign declaration and equal exact trusted `GlobalId`
> identity sets (114 → 114). These results do not establish assembled
> AC-T, official conformance, CI or landing.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent checked theorem directly after `substitute_coincidence`
and before `deriv_substitute`:

```ken
pub theorem substitute_fresh
      (v : Nat) (s : Nat → Expr) (e : Expr)
    : ((w : Nat) → Equal Bool (occurs w e) True → Equal Bool (occurs v (s w)) False)
      → Equal Bool (occurs v (substitute s e)) False
```

For every variable `w` that occurs syntactically in `e`, the sole
premise requires that `v` not occur in `s w`. Nothing is required of
replacements at unused indices, and `v` need not be absent from `e`
itself. The conclusion is syntactic absence from the substituted
expression, not equality with `e` as in §20. The result can supply
`deriv_absent` (§14) or `eval_absent` (§19) with their absence premise
on `substitute s e`; their remaining arguments and premises are unchanged.

The premise follows the colon so a match on the written `e` refines it.
The constant case closes with `Proved`; the variable case applies the
premise to the variable's self-occurrence proof. For each sum or product,
`or_left` and `or_right` lift occurrence evidence from the respective
operand to the whole expression, so each induction hypothesis can use the
premise. Congruence with the left result and transitivity with the right
result show that the combined occurrence is `False`. No new helper or
import is needed. The §22 roster grows from forty-one to **forty-two**
public checked theorems; the fifteen public operations and all §§1–22
operation and law types stay unchanged.

The closed discriminator uses `EAdd (EVar 0) (EVar 1)` with replacements
`EVar 2` at index 0 and `EConst 3` at index 1. Variable 1 occurs in the
input but is absent from the result, so the law applies. Changing only
the tested variable to 2 makes the freshness premise fail at index 0:
its replacement introduces variable 2. D0 observed refusal at the
client's premise declaration, before the theorem application.

## 24. Differentiation preserves freshness of a variable

> **Section 24 status: DRAFT v0 (SPEC-SYMBOLIC-ALGEBRA-DERIV-FRESH).**
> Architect AC-0 `evt_vb7pp34f71n6` on `4337872ee` reports that the law
> and its open client checked in scratch, with no added `Axiom` and
> identical exact trusted `GlobalId` sets (114 → 114). This is not
> assembled AC-T, official conformance, CI or landing.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent checked theorem immediately after `substitute_fresh` and
before `deriv_substitute`:

```ken
pub theorem deriv_fresh
      (u : Nat) (v : Nat) (e : Expr)
    : Equal Bool (occurs u e) False → Equal Bool (occurs u (deriv v e)) False
```

The sole premise is syntactic absence of `u` from `e`. Differentiating
with respect to any `v` preserves that absence; no distinctness premise
on `u` and `v` is needed. The law has no converse: `EVar 1` contains
variable 1, but its derivative with respect to 0 is a constant and does
not contain variable 1.

Induction on `e` establishes the implication without adding any trusted
assumption. Constants and variable derivatives contain no variables. In
a sum, absence passes to both operands and their derivatives. In a
product, the product rule retains original operands alongside their
derivatives; the original absence facts and the induction hypotheses
cover both kinds of operand. The two helpers, `var_deriv_fresh` and
`bool_or_false_both`, are private.

A client can use the result as the absence premise of `deriv_absent`
(§14) to show that a second derivative with respect to the absent
variable evaluates to zero. The following is a client example, not a
separate public law:

```ken
theorem second_deriv_absent
      (u : Nat) (v : Nat) (e : Expr) (env : Nat → Nat)
      (absent : Equal Bool (occurs u e) False)
    : Equal Nat (eval env (deriv u (deriv v e))) Zero =
  deriv_absent u (deriv v e) env (deriv_fresh u v e absent)
```

For `EMul (EVar 0) (EVar 1)` differentiated with respect to 0, the
closed client proves absence of variable 2 in the input with `Proved`
and applies the law. Changing only the queried variable to 1 makes the
premise refuse, before the theorem application. The direct conclusion
for variable 1 also refuses: the derivative still contains that variable.
These closed cases distinguish the queried variables, not the generic
contract.

Section 24 raises the public theorem count from forty-two to forty-three.
The fifteen public operations and all §§1–23 operation and law types
are unchanged.

## 25. A factor without the variable leaves the derivative

> **Section 25 status: DRAFT v0 (SPEC-SYMBOLIC-ALGEBRA-DERIV-ABSENT-FACTOR).**
> Architect AC-0 `evt_35sf9zt19dpsm` on `e71c0c52a` checked the law in
> scratch with no added `Axiom` and unchanged exact trusted `GlobalId`
> sets (114 → 114). This is not assembled AC-T, official conformance,
> CI or landing.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent theorem immediately after `deriv_const_factor` and before
`normalize_poly_eq`:

```ken
pub theorem deriv_absent_factor
      (v : Nat) (c : Expr) (e : Expr) (absent : Equal Bool (occurs v c) False)
    : IsTrue (poly_eq (deriv v (EMul c e)) (EMul c (deriv v e)))
```

The sole premise is syntactic absence of `v` from the left factor `c`.
The factor need not be a literal and may contain other variables. There
is no occurrence restriction on `e` and no nonzero premise. The result
is equality as decided by `poly_eq`, not structural `Equal Expr`.

The proof applies `poly_eq_complete` to equality of evaluations at every
environment. In the product rule's first summand, `deriv_absent` under
`cong` takes the evaluation of `deriv v c` to `Zero`. Then
`(proof zero_l for mul)` eliminates the zero-left product and
`(proof zero_l for add)` removes the zero summand. No new helper, import,
`Axiom`, kernel rule or surface form is needed. Section 12's
`deriv_const_factor` is the literal case, with its type unchanged:
`occurs v (EConst k)` computes to `False`, so the premise is `Proved`.

The [absent-factor seed][absent-factor-seed] applies the law at `v = Zero`
and `c = EVar (Suc Zero)` with `e` open, supplying `Proved` for absence.
On a fresh accepted prefix, the same form with `c = EVar Zero` must
refuse at its absence argument with `KernelRejected(TypeMismatch)`.
A separate accepted row sets `e = EConst (Suc Zero)` in the twin and
checks `Equal Bool (poly_eq …) False` by `Proved`, showing that the
conclusion is false in that case. This closed row computes without the
law; the open application is the witness. These authored seed rows do
not claim official runner execution.

[absent-factor-seed]: ../../conformance/stdlib/symbolic-algebra/seed-derivative-absent-factor.md

Section 25 raises the public theorem count from forty-three to forty-four.
The fifteen public operations and all §§1–24 operation and law types are
unchanged.

## 26. A right factor without the variable leaves the derivative

> **Section 26 status: DRAFT v0
> (SPEC-SYMBOLIC-ALGEBRA-DERIV-ABSENT-FACTOR-RIGHT).**
> Architect AC-0 on `bdf5caa40` checked the law in scratch with no added
> `Axiom` and unchanged exact trusted `GlobalId` sets (114 → 114). This
> is not assembled AC-T, official runner execution, CI or landing.

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent theorem immediately after `deriv_absent_factor` and before
`normalize_poly_eq`:

```ken
pub theorem deriv_absent_factor_right
      (v : Nat) (c : Expr) (e : Expr) (absent : Equal Bool (occurs v c) False)
    : IsTrue (poly_eq (deriv v (EMul e c)) (EMul (deriv v e) c))
```

The sole premise is syntactic absence of `v` from the right factor `c`.
There is no occurrence restriction on `e`, no nonzero premise, and no
requirement that `c` be a literal. The law preserves the factor order
and gives equality as decided by `poly_eq`, not structural `Equal Expr`.

The proof applies `poly_eq_complete` to equality of evaluations in
an arbitrary environment. In the product rule's second summand, `cong`
uses §14's `deriv_absent` to replace the evaluation of `deriv v c` with
`Zero`. Nat multiplication and addition recurse on their second
arguments: `add (mul d c') (mul e' Zero)` reduces first to
`add (mul d c') Zero`, then to `mul d c'`, where `d`, `c'` and `e'` are
the evaluations of `deriv v e`, `c` and `e`. Unlike §25's left-factor
proof, these right-zero steps need no separate proof terms. Unlike
§12's literal corollary, an open `c` leaves `eval env (deriv v c)`
neutral, so `(λenv. Refl)` alone does not give the general proof.
The export names a composition of existing public laws for symmetry
and convenience; it needs no helper, import, export outside this
package, kernel rule or surface change.

In Architect's scratch check, the open client at `v = Zero` and
`c = EVar (Suc Zero)` supplies `Proved` for absence and cites the law.
Neither `Proved` alone nor the left-factor law closes that statement.
With the same form on a fresh accepted prefix, `c = EVar Zero` makes
its absence premise unsatisfiable; the twin refuses with
`KernelRejected(TypeMismatch)` within its own declaration. The separate
closed control with `e = EConst (Suc Zero)` shows why the unguarded
conclusion is false: the derivative of `1·x` is `1`, but `0·x` is `0`.
That control computes without the new law.

The fifteen public operations and all §§1–25 operation and law types
are unchanged. Section 26 raises the public theorem count from
forty-four to forty-five.

## 27. Normalization preserves absence of a variable

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent checked theorem immediately after `deriv_fresh` and before
`deriv_substitute`:

```ken
pub theorem normalize_fresh
      (v : Nat) (e : Expr)
    : Equal Bool (occurs v e) False → Equal Bool (occurs v (normalize e)) False
```

The only premise is syntactic absence of `v` from `e`. Normalization
introduces no variable: each monomial index comes from an `EVar` in `e`,
and `reify` rebuilds an expression from just those indices and constants.
The converse is false. `EMul (EConst Zero) (EVar Zero)` contains the
variable `Zero`, but the zero coefficient drops that product from the
monomial list, so normalization yields `EConst Zero`.

The proof inducts on `e` with the invariant
`Equal Bool (occurs v (reify ms)) False` on the reified monomial list
`ms`. Constants contribute no indices, and a variable contributes
only its own index. For sums, `list_append` joins the lists without
introducing an index. For products, `monomials_product` appends the
lists produced by `scale_monomials`; each product monomial appends
the index lists of its factors. Changing a coefficient does not affect
`occurs`, since it does not read the coefficient. Applying the invariant
to `monomials e` gives the conclusion by unfolding `normalize`.

The six helpers stay private. In order, `monomials_fresh`,
`reify_append_fresh`, `monomials_product_fresh`, `scale_monomials_fresh`,
`monomial_expr_append_fresh` and `monomial_expr_coefficient_fresh` go
immediately after `bool_or_false_right` and before `fn bump_at`. No new
function, import, export outside NatPolynomial or `Axiom` is added.

As in §24, a client can pass the result as the absence premise of
`deriv_absent` (§14) or `substitute_absent` (§20), now on `normalize e`.
`substitute_absent` still requires its replacement-agreement premise.

Architect AC-0 (`evt_4p4tm7231evxb`) checked the law in scratch on
`5990af398`, with exact trusted `GlobalId` sets unchanged (114 → 114).
In the open client, neither `Refl`, `Proved` nor the bare absence premise
closes the goal. The converse twin refuses; separately, the closed
zero-factor controls and a checked refutation show that the converse
is false, not just a different type. These are scratch results, not
assembled AC-T, official seed execution, CI or landing evidence.

The fifteen public operations and all §§1–26 operation and law types
are unchanged. Section 27 raises the public theorem count from
forty-five to forty-six.

## 28. Powers preserve absence of a variable

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent checked theorem in the §2 fence, immediately after
`normalize_fresh` and before `deriv_substitute`:

```ken
pub theorem expr_pow_fresh
      (v : Nat) (e : Expr) (n : Nat)
    : Equal Bool (occurs v e) False → Equal Bool (occurs v (expr_pow e n)) False
```

The only premise is syntactic absence of `v` from `e`. The conclusion
is absence from `expr_pow e n` for every exponent, including zero.
The proof inducts on `n`. At `Zero`, `expr_pow e Zero` reduces to
`EConst (Suc Zero)` and `occurs` returns `False`, so `Proved` closes the
result. At `Suc k`, the power is `EMul (expr_pow e k) e`. Occurrence in
the product is the Boolean disjunction of occurrence in its factors.
The existing private `bool_or_false_both` combines the induction
hypothesis for the first factor with the absence premise for the second.
No helper, import, export outside NatPolynomial or `Axiom` is added.

The converse fails at `v = Zero`, `e = EVar Zero`, `n = Zero`: the base
contains `Zero`, but its zeroth power is the constant one and has no
variable. The square of the same base still contains `Zero`.

Architect AC-0 (`evt_2nd9c9p56nhns`) checked the law in scratch on
`803c21e67`, with exact trusted `GlobalId` sets unchanged (114 → 114).
The open client cites the NatPolynomial-owned Transparent law. Bare
`Refl`, `Proved` and the absence premise each refuse on that goal.
The closed converse twin refuses with `KernelRejected(TypeMismatch)`
in its own declaration. The four closed controls and the separate
`converse_refuted` proof check without citing the law. A selective
import of `bool_or_false_both` refuses with `UnboundName`. These are
scratch results, not assembled AC-T, official seed execution, CI or
landing evidence.

The fifteen public operations and all §§1–27 operation and law types
are unchanged. Section 28 raises the public theorem count from
forty-six to forty-seven.

## 29. Substitution propagates an occurrence

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent checked theorem in the §2 fence, immediately after
`substitute_fresh` and before `deriv_fresh`:

```ken
pub theorem substitute_occurs
      (u : Nat) (w : Nat) (s : Nat → Expr) (e : Expr)
    : Equal Bool (occurs w e) True
      → Equal Bool (occurs u (s w)) True
      → Equal Bool (occurs u (substitute s e)) True
```

Section 23's `substitute_fresh` gives the absence direction: if every
replacement used by `e` lacks a variable, the substituted expression
lacks it as well. This law gives the occurrence direction. The first
premise says index `w` occurs in `e`; the second says `u` occurs in the
replacement `s w`. Then `u` occurs in `substitute s e`, regardless of
what the other replacements contain. This is syntactic occurrence, not
an assertion about evaluation or normalization.

The proof recurses structurally on `e`:

- At `EConst`, the first premise reduces to `Equal Bool False True`,
  so `absurd` closes the goal.
- At `EVar x`, private `nat_same_sound` turns the first premise into
  `Equal Nat w x`. Reverse it with `sym`, lift the resulting equality
  with `cong` under `λy. occurs u (s y)`, then compose with the second
  premise by `trans`. Substitution at this variable returns `s x`.
- At `EAdd a b` or `EMul a b`, use `or_cases` on the first premise
  with the rebuilt Boolean equality as its goal. In each branch,
  recurse on the operand where `w` occurs with the same replacement
  premise. Lift the result to the rebuilt disjunction with `or_left`
  for the left operand or `or_right` for the right.

The existing named import from `Core.Classes.LawfulClasses` gains
`or_cases` immediately before `or_left`; the two introductions are
already imported. `nat_same_sound` stays private. No helper, export
outside NatPolynomial or `Axiom` is added.

Architect AC-0 (`evt_5jc0f2f36s6xg`) checked the law in scratch on
`dd59481cf` (`arch_d0_occurs`, 1/1, rc 0). With Transport, LawfulClasses,
Nat Arithmetic, Nat Order and Derived preloaded, the exact trusted
`GlobalId` sets before and after loading NatPolynomial were equal
(114 → 114), with no NatPolynomial-owned trusted identity. The law
was NatPolynomial-owned and Transparent and cited itself and
LawfulClasses' `or_cases`. In D0 the generic client cited the law;
`Refl`, `Proved` and the bare second premise each refused when used
in place of the proof after introducing both premises. These probes
are scratch observations, not extra seed rows.

The [seed](../../conformance/stdlib/symbolic-algebra/seed-substitute-occurs.md)
uses `substitute_occurs_open` with all four binders open, and
`occurs_in_sum` applies the law to `EAdd (EVar one) (EVar Zero)` with
`Proved` for both premises. Its replacement sends index zero to
`EVar two` and every successor index to `EConst three`. Independent
closed `Proved` controls compute both substituted expressions and show
that the result contains variable two at `EVar Zero` but not at
`EVar one`.

The same-form control and the fresh-prefix twin keep the true premise
that variable two occurs in the replacement for zero. The control
starts from `EVar Zero`; the twin starts from `EVar one`, where index
zero does not occur. The twin's `λhu. Proved` is rejected by the kernel
with `TypeMismatch` inside its declaration. Assuming the false first
premise instead would make the implication vacuously true; trying to
supply a proof of that premise to the law would test premise refusal,
not the false conclusion. Neither is a seed row. These are scratch
results, not assembled AC-T, official seed execution, CI or landing
evidence.

The fifteen public operations and all §§1–28 operation and law types
are unchanged. Section 29 raises the public theorem count from
forty-seven to forty-eight.

## 30. Positive powers preserve occurrence of a variable

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent checked theorem in the §2 fence, immediately after
`expr_pow_fresh` and before `deriv_substitute`:

```ken
pub theorem expr_pow_occurs
      (v : Nat) (e : Expr) (k : Nat)
    : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True
```

If `v` occurs in `e`, it occurs in every positive power of `e`. The
exponent in the conclusion is `Suc k`, not an arbitrary exponent with a
separate order premise. This is a statement about the expression tree,
not about dependence of its evaluated or normalized value on `v`.
Section 28's absence law still applies to every exponent, including zero.

At `Suc k`, `expr_pow` returns `EMul (expr_pow e k) e`. Its occurrence
test unfolds to `bool_or (occurs v (expr_pow e k)) (occurs v e)`, so the
premise proves the right operand true. The already imported
`Core.Classes.LawfulClasses.or_right` proves the disjunction true without
needing to decide the left operand. No induction, new helper, import,
export outside NatPolynomial or `Axiom` is needed.

At `Zero`, `expr_pow e Zero` is `EConst (Suc Zero)`, so it contains no
variable even if `e` does. The
[seed](../../conformance/stdlib/symbolic-algebra/seed-expr-pow-occurs.md)
applies the law with `v`, `e` and `k` open, and at exponent two with
`v = Zero` and `e = EVar Zero`. Separate closed `Proved` controls show
occurrence in the base and at exponent two, and absence at exponent zero.
The fresh-prefix twin uses the same `Proved` form to claim occurrence at
zero and is rejected with `KernelRejected(TypeMismatch)` in its own
declaration. That claim is directly false; it does not try to supply a
false premise to the law.

Architect AC-0 (`evt_46khknxvbv29d`) checked the law in scratch on
`5d4b5c2f8`. The package check returned exit 0; replacing `or_right` by
`or_left` was kernel-rejected. The scratch test passed 1/1 with equal
exact trusted `GlobalId` sets (114 → 114) and no NatPolynomial-owned
trusted identity. On the open goal, `Refl` refused on nonconvertibility,
and both `Proved` and a direct return of the premise were kernel-rejected.
These are scratch results, not assembled AC-T, official seed execution,
CI or landing evidence.

The fifteen public operations and all §§1–29 operation and law types
are unchanged. Section 30 raises the public theorem count from
forty-eight to forty-nine.

## 31. Repeated differentiation of a variable power

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent function and these two public Transparent checked theorems,
in this order, after `substitute_expr_pow` and before the private
`expr_add_cong` in the §2 definition fence:

```ken
pub fn deriv_iter (v : Nat) (n : Nat) (e : Expr) : Expr

pub theorem deriv_iter_var_pow
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v n (expr_pow (EVar v) n)) (EConst (factorial n)))

pub theorem deriv_iter_var_pow_vanishes
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v (Suc n) (expr_pow (EVar v) n)) (EConst Zero))
```

`deriv_iter v Zero e` returns `e`. At `Suc k` it applies `deriv v` to
`e` first and then calls `deriv_iter v k` on that expression. The two
laws are premise-free: differentiating the power of `EVar v` exactly
`n` times in `v` yields the constant `n!` up to `poly_eq`, and one more
derivative yields zero up to `poly_eq`. Neither law requires structural
`Equal Expr` to a constant or a positive exponent. At exponent zero,
the power already represents one and its first derivative represents zero.

`Data.Numeric.Nat.Arithmetic` must export the public Transparent function:

```ken
pub fn factorial (n : Nat) : Nat
```

It follows `add_cancel_r` and precedes private `suc_injective`.
`factorial Zero` reduces to `Suc Zero`; `factorial (Suc k)` reduces to
`mul (Suc k) (factorial k)`. These are defining equations, not new
exported laws. NatPolynomial adds `factorial` to its selective Arithmetic
import. Clients stating the open factorial law import that same function
from Arithmetic; a separate client-side definition is not convertible
at open `n`.

For the factorial law, induct on `n`. At `Zero`, the comparison reduces
to `True`. At `Suc k`, use §16's `deriv_expr_pow` and the derivative of
`EVar v` in `v` to obtain `(k+1) · v^k` up to `poly_eq`. The proof uses
`nat_same_complete` and `mul::one_r` to remove the unit factor. Carry
this equality through the remaining `k` derivatives using §5's
`poly_eq_deriv`, then pull the constant factor through the iterate using
§12's `deriv_const_factor`. With `poly_eq_mul`, the induction hypothesis
replaces the remaining iterate by `EConst (factorial k)`. Finally,
`poly_eq_complete` identifies the constant product with
`EConst (factorial (Suc k))` by reduction. This needs no general formula
for derivatives of orders below the exponent.

The vanishing law uses the private outer-step equation to take one
derivative of the `n`-th derivative. Applying `poly_eq_deriv` to the
factorial law makes this equivalent to differentiating the constant
`EConst (factorial n)`, which reduces to `EConst Zero`. The five helpers,
in order before `var_deriv`, are `deriv_iter_outer`, `poly_eq_deriv_iter`,
`deriv_iter_const_factor`, `deriv_var_pow_succ`, and
`deriv_iter_var_pow_step`. All stay private. No `Axiom`, kernel or surface
change, or export outside NatPolynomial and Nat.Arithmetic is required.

The AC-2 client applies each law with `v` and `n` open. On a fresh
accepted prefix, the same-form twin uses the factorial law to claim
`EConst n` instead of `EConst (factorial n)`. In Architect AC-0
(`evt_1r4v2c9ezybg3`), this refused with `KernelRejected(TypeMismatch)`.
Closed `Proved` controls check that the third derivative of the cube is
equivalent to six and the fourth is equivalent to zero. The claims of
three and six, respectively, refuse. At exponent two, `2! = 2`, so the
twin's claim is sometimes true. Bare `Refl` and `Proved` refused on the
true open goals in D0; these proof-form observations do not add refusal
promises to the laws.

The Architect's scratch check on `b3b298915` used the public Arithmetic
`factorial` and a checked ten-declaration prefix. With the five providers
preloaded, loading NatPolynomial left the exact trusted `GlobalId` set
unchanged (114 → 114). This is D0 evidence, not assembled AC-T, official
conformance execution, CI or landing evidence.

Section 31 raises NatPolynomial's public operation count from fifteen
to sixteen and its public theorem count from forty-nine to fifty-one.
It adds one Nat.Arithmetic public name and leaves all §§1–30 operation
and law types unchanged.

## 32. Repeated differentiation distributes over a sum

`Algorithm.SymbolicAlgebra.NatPolynomial` must export this public
Transparent checked theorem immediately after
`deriv_iter_var_pow_vanishes` and before private `expr_add_cong`, at the
end of the public `deriv_iter` block in the §2 definition fence:

```ken
pub theorem deriv_iter_add
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr (deriv_iter v n (EAdd a b)) (EAdd (deriv_iter v n a) (deriv_iter v n b)) =
  match n {
    Zero ↦ Refl;
    Suc k ↦ deriv_iter_add v k (deriv v a) (deriv v b)
  }
```

This is a structural `Equal Expr`, not a comparison by `poly_eq`.
It applies without a premise to any variable index, iteration count and
pair of summands. Clients apply `deriv_iter_add v n a b` directly.

The proof inducts on `n` with both summands general. At `Zero`, both
sides reduce to `EAdd a b`, so `Refl` closes the goal. At `Suc k`, unfold
`deriv_iter` on both sides. One reduction of the `EAdd` arm of `deriv`
turns the left argument to the remaining `k` iterations into
`EAdd (deriv v a) (deriv v b)`. The right side also iterates `k` times
on those derivatives, separately. The recursive call on `k` at the two
derivatives therefore has the required type by conversion. No helper,
import, `Axiom`, kernel rule or surface feature is added.

For `v = 0`, `n = 1` and `a = b = EVar Zero`, both sides reduce to
`EAdd (EConst (Suc Zero)) (EConst (Suc Zero))`. Differentiating only the
left summand instead leaves `EVar Zero` in the second position, a
structurally different result. At zero iterations the two routes agree.
Architect D0 accepted the true closed controls by `Refl` and refused the
false closed twin with that same terminal. `Proved` refused the true
closed controls too, so its refusal would not distinguish these claims.

The open client applies the law with all four arguments open. An open
twin that leaves `b` unchanged but cites the law was rejected in D0 with
`KernelRejected(TypeMismatch)`. Each refused case must have its own
fresh accepted prefix with only the false declaration appended; D0 ran
the refusals cumulatively and did not establish that isolation. Bare
open `Refl` and `Proved` outcomes are not refusal requirements.

Architect AC-0 (`evt_4p4dz3f6ndv9g`) measured identical exact trusted
`GlobalId` sets (114 → 114) across the NatPolynomial load and after the
accepted client prefix in scratch on `cf6b68584`. This is not evidence
of assembled AC-T or official conformance execution.

Section 32 raises NatPolynomial's public theorem count from fifty-one
to fifty-two. It adds no operation (sixteen in total) and no public name
outside NatPolynomial, and leaves all §§1–31 operation and law types
unchanged.
