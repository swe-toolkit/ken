# The standard-package catalog

> Status: **DRAFT v0**. Reframed by ES1 from "the stdlib (L8)" into the
> **standard-package tier** of the surface taxonomy (`../30-surface/30 §5`).
> This is the third tier: **ordinary Ken, optional, explicitly imported, out of
> `trusted_base()`** — not the always-present prelude (`30 §4`) and not the
> built-in surface TCB (`30 §3`). The monolithic **L8 dissolves** into this
> catalog; `docs/program/wp/L8-stdlib-core.md` is superseded. Each entry is
> ordinary Ken **with its derivation path from the built-ins stated** — a
> catalog entry with no path is a **hidden built-in** (a spec bug caught with
> CV's derivation-path table, `../../conformance/surface/taxonomy/`). ES4 builds
> these as in-repo packages under `catalog/packages/`.

This file is the spec/index side of the catalog. The source-style and
refinement contract for realized packages lives in
`../../docs/program/07-catalog-style-guide.md`.

The standard packages are **ordinary Ken** (they self-host atop the kernel and
the built-ins), with one discipline that distinguishes them from a typical
standard library: **their core abstractions carry their laws as propositions**
(`../20-verification/`), **proved, not postulated**, so the verification layer
can use them. A `Monoid` is not just `(append, empty)` — it is that plus
*proofs* of associativity and the unit laws.

## 1. What is NOT in this catalog (the line to `30`)

The everyday minimum that is **always in scope** is not a package — it is the
two lower tiers of the surface taxonomy (`../30-surface/30`):

- **Built-in (the surface TCB, `30 §3`)** — primitive types + literals
  (`Int`/`Float`/`String`/`Bytes`, `../30-surface/35`, `37`), the audited
  primitive ops (`../10-kernel/14 §5`), the effect/FFI boundary
  (`../30-surface/38`), and the base elaborator syntax.
- **Prelude (Ken-defined, always-present, `30 §4`)** — the **closed** union of
  the checked type/signature arm (`Auth`, `Bool`, `List`, `Option`,
  `ResourceKind`, `Result`, `Utf8Error`), the checked transparent
  subset-Σ definition `Char` (`18a §5.9.1`), and the internal-provision
  arm (`Nat`, kernel origin; `Pair`, compiler-bootstrap origin; `Equal`, `Prop`,
  `Proved`, `Top`, `Bottom`, keyed by kernel machinery). Its exact fifteen-name
  floor is `{Auth, Bool, Bottom, Char, Equal, List, Nat, Option, Pair, Prop,
  Proved, ResourceKind, Result, Top, Utf8Error}`. `Proved : Top` is a checked
  proof term, not a type former. Constructors enter only through exact recorded
  parentage; Pair's separate exact companion inventory is
  `{mk_pair, pair_fst, pair_snd}`. `Ordering` is **not** prelude — no primitive
  returns it and it has no internal-provision witness, so it is a package
  (`30 §4`). Kernel `Ω` and native `Eq`/`J` remain kernel vocabulary, not
  duplicate prelude postulates. `Equal` is the checked prelude floor definition
  whose body is that native `Eq` (`30 §4`, `§6`).

The ordinary Ken entries below are **packages**: imported, derivable,
re-checked. The tooling-facing `ken` command's diagnostic-code contract
in §5 is the stated exception: a process interface, not an importable
standard package. Core data `Unit`/`Empty`/`Either` plus the core
combinators (`id`, `∘`, `const`, `flip`) are packages — Ken `data`/defs
over the built-ins, not prelude. `Nat`, `Option`,
`Pair`, and `Result` are deliberate exceptions among core data carriers: source
must reach their canonical compiler-installed identities because the
internal-provision contract or public primitive signatures name them; a fresh
source declaration cannot recreate those identities.

The compiler-origin floor `Pair` derives transparently from the existing
dependent Σ former: `Pair A B ≡ (x : A) × B`, with checked transparent
introduction and projection helpers and definitional fst/snd β plus
reconstruction η (`../30-surface/34 §"Canonical non-dependent pair floor
family"`). It needs no primitive, postulate, package identity, or trust entry.
The type floor contains `Pair`; its separate companion inventory contains
`mk_pair`, `pair_fst`, and `pair_snd`. The floor realization is landed: current
catalog contracts use those four compiler-installed identities under Strict.
No catalog import, alias, or fallback supplies them.

The sole canonical `instance Ord Nat` remains defined by the class-owning
`Core.Classes.LawfulClasses`; `Data.Numeric.Nat.Order` may import/re-export only
that dictionary. The former Pair-floor proof deferrals are also discharged:
`pair_compare_eq_sound` and `pair_compare_lt_asym` are ordinary theorems, and
`proof eq_true_of_or for bool_or` is the exact public selector. The prior Pair
floor gate on the `Order → LawfulClasses → Compare → Pair` dependency is
therefore closed; these are landed identities and proofs, not permissions for a
second package-owned Pair.

## 2. Lawful classes (the verification-aware core) — packages

A curated set of **classes with laws** (`../30-surface/33 §5`), each a package
whose derivation bottoms out in the built-ins (the class + instances are Ken;
the `Int` instance of `Num`/`Ord` wraps the audited primitive op, `30 §6` F2).
The **first tranche** — `Eq`/`DecEq`/`Ord`, the pattern-setter — is pinned in
**`51-lawful-classes.md`** (ES4-classes), with the `catalog/packages/` layout
established at `../../catalog/packages/README.md`.
Section 51.9 adds public `bool_eq_from_iff` (SPEC-CORE-BOOL-EQ-FROM-IFF-PUBLIC).

| Class | Operations | Laws (propositions) |
|---|---|---|
| `Eq`/`DecEq` | `eq` | reflexive, symmetric, transitive (decidable equality) |
| `Ord` | `cmp`, `≤` | total order |
| `Semigroup`/`Monoid` | `<>`, `empty` | associativity, unit |
| `Functor`/`Applicative`/`Monad` | `map`, `pure`, `>>=` | functor/monad laws |
| `Foldable`/`Traversable` | `fold`, `traverse` | the fold/naturality laws |
| `Num`/`Integral`/`Fractional` | arithmetic | ring/field-ish laws (per type) |

Instances for the built-in/prelude types are provided **with their law proofs**,
so `fold` over a `Monoid` can be reasoned about, and a generic verified
algorithm may *assume the laws hold* (they are **proved, not postulated** — the
discipline that carries into every package build).

The **constructor-class tranche** — `Semigroup`/`Monoid` (value-level algebra)
and `Functor`/`Foldable` (the first classes over a type constructor
`f : Type → Type`) — is pinned in **`55-lawful-functors.md`** (CAT-1,
`catalog/packages/Core/Classes/`), the reusable template the **effectful
tranche** —
`Applicative`/`Monad`/`Traversable` — extends in **`56-effectful-classes.md`**
(CAT-2, same package): the deep chain **wires** superclass fields (`56 §2`), and
`Traversable.traverse` is the first effect-row-polymorphic `proc` (SURF-1,
`../30-surface/36 §1.5`).

## 3. Collections — packages over built-in/prelude carriers

`List`, `Option`, and `Result` are **prelude** types (named by primitive
signatures, `30 §4`); their combinators are packages. In particular,
`List`'s `map`/`filter`/`fold`/`range` operations remain imported package
content even though its canonical family and constructors are always present.
`Array` is a **built-in audited runtime type** (`../30-surface/37 §3.2`,
`30 §6`: `declare_primitive` OpaqueType, item-2 audited); its internal
persistent-tree, copying, and sharing strategy is private (`41 §2`).
**`Map`/`Set`, by contrast, are proved package trees over `Ord k` — out of
`trusted_base()`, not primitives** (`52-map.md`; OQ-A retires the earlier
opaque `Map`/`Set` primitive, `30 §6`). This catalog provides `Array`'s
combinators and hosts the proved `Map` module (`52-map.md`). The **verified
building blocks** — a `sort` with the explicit-comparator refinement of
`../30-surface/37 §6`, the proved `Map` — are the canonical
demonstrations of the thesis; the sort's predicates
`is_sorted`/`Perm` are **definitions** the prover unfolds (`../30-surface/37 §6`,
ES1), never postulates.

The **collection laws** (length/membership/decomposition + the verified `sort`
above) and the agent-facing **view** abstraction — the Layer-1 unit for
looking at data a different way (projection/lens, refinement, representation,
indexed, quotient-respecting, obligation-producing) — are pinned in
**`57-collections-and-views.md`** (CAT-3). `Perm` is `Ω`-native
**count/multiset-equality**, not a raw inductive (the `Ord.total` soundness
move, `57 §3.1`); the view is a plain `Σ`-record (concrete flavors ship now,
the polymorphic family gated on a bounded multi-param-`class` extension). The
family is named **`view`** (operator's call) — SURF-1's retirement of the `view`
keyword frees the word, and `view` is the standard term for a read projection.

The **Layer-2 keyed-collection laws** — `delete`,
`union`/`intersection`/`difference` (a **combining-function** `union`,
subsuming both biases), `keys`/`values` coherence — plus the **set algebra**
(`∪`/`∩`/`∖`, stated **membership-extensionally**, never `Equal (Set K)`:
same-key-set trees
differ in shape) and the **relations frontier** (composition, converse, the
reflexive/symmetric/transitive predicates, transitive closure) are pinned in
**`58-maps-sets-relations.md`** (CAT-4). `delete` is **rebuild-via-`from_list`**
(reusing the landed `preserves_ordered`); a relation is `Map K (Set K)`
adjacency; and the transitive closure is **bounded-reachability `IsTrue`** —
`reachable_plus` wraps `reachable_within` at fuel `size (dom r)`. Under the
lawful-order and well-formed-adjacency premises in `58 §7`, it denotes positive
`R⁺`, never reflexive `R*` or a raw proof-relevant inductive. The `Axiom`-free
D0 `leq_nat` floor, D1–D2 general proofs, D3 projection/ascending proofs, and
D4 relation-operation and predicate definitions are landed. D4's general
membership proofs and concrete predicate discriminators are not. The public
`size`/`dom`/`reachable_within`/`reachable_plus` computation is landed and
executing; the general relation-law tranche, including compose/converse
membership, concrete predicate discriminators, and closure
faithfulness/saturation, remains separately deferred.

The **persistent priority queue** is pinned in the dedicated
**`58a-priority-queues.md`** contract. It exposes exactly one abstract,
comparator-bound carrier plus `empty`/`insert`/`find_min`/`pop_min`/`merge`,
with `Ord k` applying only to priorities and no order or equality requirement
on payloads. Entry multiplicity, optional minimum extraction, persistence,
non-stable equal-priority ties, abstract recursive validity, and a structural
right-spine cost account are normative. `CAT-PRIORITY-QUEUE` is the named
complete computational build; its general validity, conservation, and
extract-min proofs remain separately deferred to
`CAT-PRIORITY-QUEUE-LAWS`. This dedicated chapter deliberately does not inherit
chapter 57's all-laws-land-together posture and freezes no private leftist node
layout.

The **`Membership` provider class behind `∈`** is pinned in the dedicated
**`58b-membership.md`** contract. It is a unary structure class over the
container with the query type as an associated field, so it lands one universe
up at `Type ℓ → Type (suc ℓ)` — the class former of `33 §5.2` operating, not a
new kind of declaration. Because instance resolution is canonical per outermost
head, the standard providers are **nominal, witness-bound views** rather than
raw heads, and installing `Membership Tree` is forbidden: key, set and
relation-edge membership are three meanings over one head. The comparator
travels in the view value, so an implicit resolver choosing a fresh `Ord` at the
use site is non-conforming. `Bool` is primary and the `Ω` view is read off it,
never eliminated from. The shared observational relation `same_members` is a
**definition**, not a law — a standalone over a dictionary, not a class field,
carrying no obligation and discharged by nothing. The whole of
the nonvacuous content is the per-provider adapter-fidelity obligation, so the
chapter records that the class's shared law layer is **empty** rather than
manufacturing content for it. The standard `∈`
binding, its fixity and the use-site completion policy are fixed with the
standard operator bindings, not here.

The **Layer-3 parsing/syntax/diagnostics contract** — source artifacts as byte
identity, half-open byte spans, total parser result values, small package-owned
grammars, parser/printer and formatter laws, and diagnostic primary/secondary
span validity — is pinned in **`59-parsing-syntax-diagnostics.md`** (CAT-5).
It is an ordinary `catalog/packages/Capability/Parsing/` catalog package: no compiler parser
rewrite, no compiler-internal AST as public API, no full Ken syntax reflection,
and no `.ken.md` implementation work. A derived input such as a blanked
`.ken.md` compiled view is only an offset-preserving view of the original
source artifact; the original artifact owns diagnostic identity.

The **length-indexed vector** `Vec (A : Type) : Nat → Type` — a **fresh
dependent inductive family** (not a built-in/prelude carrier), the canonical
dependent-types totality showcase — is pinned in
**`60-length-indexed-vectors.md`** (DS-5). The length index rules the empty case
out *at the type level*, so `head : Vec A (Suc n) → A` is total with no
`Option`; the family, `vnil`/`vcons`, and `head` are landed (the acceptance
suite `explicit_data_elaboration.rs`). `tail`, `zip`, `lookup`, and
bounded `Fin` use now check in the catalog Vector module from CAT-VEC
(`665059cfd`). DS-5b landed; the former DS-5c gate is retired because
the catalog capability is present, not because a DS-5c package landed.
`Vector.ken.md` contains no `Axiom`; `Vec` is an ordinary inductive
with a real eliminator, not a new trusted-base entry.

The **formal-languages contract** is pinned in
**`61-formal-languages.md`**. Section 1 specifies an ordinary `Dfa q a`
with a total transition, a start state, and Boolean acceptance over any
state carrier or alphabet. Its `run`/`accepts`, complement, general
Boolean-combining product and intersection/union obey seven checked laws.
Section 2 specifies `Finite q` as an explicit Ω-membership certificate
and `Algorithm.FormalLanguages.Reachability` as a complete finite-state
decision with four checked laws. Section 3 specifies a relation-valued
`Nfa q a`, Ω path acceptance, finite-mask determinization with checked
language equality in both directions, and decidable emptiness through
section 2. The ordinary `Core.Logic.And` and `unit_finite`/`bool_finite`
values are generic catalog dependencies, not new trusted rules. Neither
`DecEq q` nor `DecEq a` is needed in sections 1–3; no complexity promise
is made for sections 1–3. Section 4 defines class-valued `Regex c`, an
independent Ω denotation, and bounded-state whole-word matching and infix
search with an explicit class membership test. Four checked laws connect
the decisions to that denotation. The package uses shared list and Boolean
operations; it does not convert expressions to automata. Section 5 specifies Dfa
language equivalence via a finite disagreement product and minimisation
by canonical representatives **within `q`**, with eight checked laws.
Neither decision requires `DecEq q`; only the named-state reachability
and stronger state-count constructions remain deferred. Section 6 adds a
bounded cursor element list and a streaming DFA runner in
`Capability.Parsing.Lexer`. Its two bridge laws compare the runner with
`run` over `cursor_elements` for arbitrary `CursorOps`; unfolding a
successful peek needs `CursorLaws` and uses its advance-progress law.
The byte-argument cursor supplies a lawful instance, but no cross-instance
location relation or generic byte-concatenation theorem is claimed.
Specifying §§5–6 does not claim their catalog builds have landed.

The **Layer-3 graphs and dependency contract** is pinned in
**`62-graphs.md`** §1 (SPEC-GRAPHS-DEPENDENCY-CONTRACT), §2
(SPEC-GRAPHS-CYCLE-REFUTES-ORDER), §3
(SPEC-GRAPHS-WALK-COMPOSITION-ORDER), and §4
(SPEC-GRAPHS-WALK-APPEND-UNIT-ASSOC), §5
(SPEC-GRAPHS-REACHABILITY-ALONG-WALK), §6
(SPEC-GRAPHS-REACHABILITY-TARGET-MONOTONE), §7
(SPEC-GRAPHS-REACHABILITY-GRAPH-MONOTONE), and §8
(SPEC-GRAPHS-REVERSE-REACHABILITY). A graph has Boolean directed adjacency
over any carrier; explicit `Finite q` permits decidable predicate
reachability through §61 §2's existing Dfa fixed point, with a checked
`Walk` rather than a stuttering raw word. `DecEq q` enters for a complete,
duplicate-free topological list or a genuine cycle; the §1 catalog
package is present on the base. §2 adds three checked generic laws:
`before` is irreflexive and transitive for any list, and a cycle refutes
every topological order by its forward-edge field alone. Section 3
specifies `walk_append` by recursion on the second walk and the checked
`ordered_walk_forward` law for a walk with a first edge; the private
`walk_before` remains unexported. The §2 seed's blocks were exercised
only as scratch clients. Section 3's catalog exports and package-owned
seed test are present, but this candidate does not execute them.
Section 4 specifies generic left-unit and associativity laws for
`walk_append`. Its catalog exports and package-owned seed test are on
main; the latter is not official conformance execution or landed
trust. Section 5 specifies a checked `graph_reachable_along_walk`
law: reachability at a walk's endpoint carries back to its start.
The Architect's isolated D0 checked the generic proof on `454adf947`
with no new `Axiom` and identical scratch trusted GlobalIds
(114 → 114). The §5 checked export and package-owned seed test are
now on main; neither establishes official conformance or landed trust.
Section 6 specifies `graph_reachable_target_monotone`: a pointwise
inclusion `target v = True → wider v = True` carries affirmative
reachability at `s` from `target` to `wider`, not conversely. The
public Transparent law reuses private `require_some` without a new
helper or change to §1–5. Architect D0 on `abafe3963` checked the
generic proof with no new `Axiom` and equal scratch trusted identities
(114 → 114). Its §6 catalog export is present on the pinned base;
D0 and the separately owned closed seed do not establish shipped §6
execution, official conformance, CI, publication, landing or landed
trust. Section 7
specifies `graph_reachable_graph_monotone`: pointwise inclusion of
every true edge of `g` in `h` preserves affirmative reachability of
the same target from the same start under the same `Finite q`; the
converse fails when `h` adds a needed edge. Its witness walk is lifted
edge by edge through a private `walk_lift`. Architect's D0 on
`944cabd38344c9118f50692b510ac57da7ec8bf8` checked the generic
proof with no `Axiom` and equal scratch trust identities 114 → 114.
The §7 seed is assigned at
`conformance/stdlib/graphs/seed-reachability-graph-monotone.md`;
this assembled candidate adds that seed, the catalog export and a
package-owned test. Scratch D0 and spec authorship do not establish
official conformance, CI, publication, landing or landed trust. No second
fixed point is added. Section 8 specifies `graph_reverse`, its public
edge-flip law, `walk_reverse` and `graph_reachable_reverse`. A checked
walk from `s` to `t` with `target s = True` makes `s` reachable from
`t` in the reversed graph, not necessarily in the original graph.
Architect's isolated AC-0 on `77d13c94b` checked the four generic
forms without an `Axiom` and with equal scratch trusted identities
114 → 114. This assembled candidate has all four checked catalog
exports, a package-owned test and the authored
`conformance/stdlib/graphs/seed-reachability-reverse.md`. The named
`cat_graphs_reverse_reachability` target passed 2/2 with reported
candidate-local trusted identities 114 → 114. CV performed static checks
of the new seed, not a Ken or official conformance run;
`cat_graphs_dependency` timed out without a verdict. Neither D0 nor
candidate-local checks establish official conformance, CI, publication,
landing or landed trust.

The **exact finite-support statistics contract** is pinned in
**`63-statistics.md`** §§1–4 (SPEC-STATISTICS-EXACT-DISTRIBUTION-CONTRACT;
SPEC-STATISTICS-EMPIRICAL-SAMPLE-CONTRACT;
SPEC-STATISTICS-RATIONAL-VALUES-CONTRACT;
SPEC-STATISTICS-EVENT-MASS-INCLUSION-EXCLUSION). `Algorithm.Statistics.Exact`
stores natural-weight atoms with checked positive total, without
`Finite q` or `DecEq q`; its nine §1 laws govern natural numerators.
`Algorithm.Statistics.Empirical` reads an existing `NonEmpty q`, keeping
repeated observations as distinct unit-weight entries under seven §2
laws. Section 3 adds value-typed probability, expectation, and
empirical mean to those same modules, with twelve further checked-law
obligations and no §3 CAT delivery claim. Section 4 adds a public
intersection event and three proved natural-weight laws for overlapping
events, event implication, and ordered scores; no §4 seed or CI result
is claimed at the AC-1 stage. `pure`/`bind`, uniform enumeration,
approximate statistics, and `Float` results remain deferred.

The separate **non-negative exact rational contract** is pinned in
**`64-rational.md`** (SPEC-NUMERIC-RATIONAL-CONTRACT).
`Data.Numeric.Rational` stores a natural numerator and the predecessor
of a positive denominator, with cross-product value equivalence and
Boolean order. Its checked arithmetic, relation/respect laws, and
positive-factor Nat prerequisites add no quotient, gcd import,
primitive, or trusted-base entry. Equivalent fractions may have
different carrier spellings. The carrier's catalog package is
landed; its contract does **not** itself supply the §63 §3 adapters.

The **dimension-safe exact linear-algebra contract** is pinned in
**`65-linear-algebra.md`** §§1–9
(SPEC-LINEAR-ALGEBRA-DIMENSION-SAFE-CONTRACT;
SPEC-LINEAR-ALGEBRA-PRODUCT-LAWS;
SPEC-LINEAR-ALGEBRA-PRODUCT-COMPATIBILITY;
SPEC-LINEAR-ALGEBRA-MATRIX-SUM-DISTRIBUTIVITY;
SPEC-LINEAR-ALGEBRA-SUM-COMM-ASSOC;
SPEC-LINEAR-ALGEBRA-MATRIX-VECTOR-LINEARITY;
SPEC-LINEAR-ALGEBRA-TRANSPOSE-ADJOINT;
SPEC-LINEAR-ALGEBRA-IDENTITY-SYMMETRIC;
SPEC-LINEAR-ALGEBRA-VECTOR-SCALE-ACTION).
`Algorithm.LinearAlgebra.NatMatrix` reuses `Data.Vector.Vector.Vec`
with row-major `Vec (Vec Nat n) m` matrices. Its seven initial natural
operations and all ten §1–3 checked laws are landed; neither §2 law
awaits `LANG-NESTED-INDEX-MATCH-PROPOSITION-GOAL`. The existing seed
includes closed §3 compatibility cases, with a catalog acceptance
source target. Section 4 specifies row-wise public `matrix_add`,
left and right matrix-product distribution, matrix-vector distribution
in the matrix argument, and transposition of a sum. Its four generic laws and
operation are catalog exports with checked bodies and a package-owned
seed test; Architect's historical scratch D0 had no census verdict
and did not establish shipped execution. Section 5 specifies public
commutativity and associativity of both sums for every dimension.
Architect D0 checked four generic proofs, lifting the matrix laws
row-wise from vector laws, with no new `Axiom` and unchanged scratch
trust identities (114 → 114). The §5 exports and package-owned seed
test are now on main; that test is not official conformance execution
or landed trust. Section 6 adds premise-free vector-argument
additivity and homogeneity for `matrix_vector`, including zero
dimensions. Architect D0 checked both generic proofs with no new
`Axiom` and unchanged scratch trust identities (109 → 109). The §6
catalog exports and package-owned seed test are on main; neither
establishes official conformance or landed trust. Section 7 states
one premise-free Transparent `transpose_adjoint m n a x y` law: the
natural dot of the matrix-vector image with `y` equals the dot of
`x` with the transposed image of `y`, including zero dimensions.
`dot_zero_columns` and `transpose_cons_image` stay private. Architect
checked the generic proof in isolated D0 on `54f68d3cc` with no new
`Axiom` and equal scratch trust identities (109 → 109). The §7 checked
catalog export, closed seed and package-owned test are now on main;
the earlier D0 and candidate-local tests do not establish official
conformance or landed trust. Section 8 promotes
the existing checked `transpose_identity n` to a public Transparent
law without a wrapper: the transpose of `identity n` is structurally
`Equal (Vec (Vec Nat n) n)` to `identity n`, including at zero. Its
four direct helpers remain private; no §1–§7 public type changes.
Architect's D0 on `18e269f32` checked the visibility promotion at
unchanged scratch trusted identities 109 → 109, with no new `Axiom`.
The §8 checked export, seed and package-owned test are on main;
neither historical D0 nor the package test establishes official
conformance-runner execution or landed trust. Section 9 specifies
four public Transparent scaling theorems over the existing `Vec Nat n`:
vector-argument distribution, factor-sum distribution, factor
composition and the one action. A single new `vector_cons_eq` helper
stays private. Architect's isolated AC-0 on `524ea2cfd` checked all
four generic proofs with rc 0, no new `Axiom` or premise, and equal
scratch trusted GlobalId sets 114 → 114. This spec-only child has no
§9 catalog exports or closed seed; D0 is not official conformance,
CI, publication, landing or landed trust. No rational or `Float`
tier is claimed.

The **natural-coefficient symbolic-algebra contract** is pinned in
**`66-symbolic-algebra.md`**. Its first fourteen sections cover
SPEC-SYMBOLIC-ALGEBRA-CONTRACT;
SPEC-SYMBOLIC-ALGEBRA-CANONICAL-EQUALITY;
SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTION;
SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTION-COMPOSITION;
SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE;
SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-COMMUTATION;
SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-INDEPENDENT-VARIABLE;
SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-SUBSTITUTION;
SPEC-SYMBOLIC-ALGEBRA-NORMALIZE-TRANSPARENT;
SPEC-SYMBOLIC-ALGEBRA-POLY-EQ-CONGRUENCE §10;
SPEC-SYMBOLIC-ALGEBRA-POLY-EQ-EQUIVALENCE §11;
SPEC-SYMBOLIC-ALGEBRA-DERIV-CONSTANT-FACTOR §12;
SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTION-POINTWISE-CONGRUENCE §13;
SPEC-SYMBOLIC-ALGEBRA-DERIVATIVE-ABSENT-VARIABLE §14. The §1
`Algorithm.SymbolicAlgebra.NatPolynomial` catalog package and seed
are landed: `Expr` has natural constants, `Nat`-indexed variables,
addition and multiplication under a total environment. Ordered
distributed `Monomial` lists support reification and normalization
with five checked laws but are not canonical for semantic equality.
§2 specifies a separate recursive Horner `Poly` with collapsed
constant-headed zero tails, `canonicalize`, and the Boolean `poly_eq`
decision. Five additional generic checked laws give canonicalization
soundness/completeness and both directions of the decision, including
refusal of a `False` answer under universally equal evaluation. The
§2 catalog extension and seed are present on main; D0 trust evidence
alone does not establish shipped seed-harness execution or CI. Section
3 specifies public `compose_env`, one-pass `substitute`, evaluation
under the composed environment, and forward-only `poly_eq`
preservation. Its catalog exports and seed are present on main; the
D0 alone does not establish shipped seed-harness execution or CI.
Section 4 specifies public `compose_subst` with the order `t` then
`s`, structural `Equal Expr` composition, and constructor-identity
substitution. Both laws checked in Architect scratch D0 with trust
identity sets 114→114; §4 catalog exports and seed are present on main.
That D0 alone does not establish shipped seed execution, CI or landed
trust. Section 5
specifies structural `deriv` and two generic checked laws: universal
evaluation equality preserves derivative evaluation, and a `True`
`poly_eq` result remains `True` after differentiation. The Architect's
§5 D0 checked the Taylor-bump and remainder-extraction proof route
with no new `Axiom` and trust identities 114→114. The §5 seed is at
`conformance/stdlib/symbolic-algebra/seed-nat-polynomial-derivative.md`;
§5 catalog exports and authored seed are now present on main;
earlier D0 and seed authorship alone do not establish their official
conformance execution, CI or landed trust. Section 6 specifies one
public Transparent checked law, `deriv_commute v w e env`, relating
the **evaluations** of the two derivative orders at every total
environment, not their `Expr` structure. `poly_eq_complete` gives a
`True` decision as a client consequence without a new exported
corollary. The only new proof helper remains private. Architect D0
checked the generic proof with no new `Axiom` and unchanged scratch
trusted identities 114 → 114. The §6 export and package-owned seed
test are on main; neither establishes official conformance or landed
trust. Section 7 specifies the public `deriv_independent` law: if
changing every variable except `v` leaves the value of `e` unchanged,
its derivative in `v` evaluates to zero at the given environment.
The premise is semantic, even when `v` occurs in a zero-valued product.
Architect D0 checked the generic proof on `9e1d6e9cd` with no new
`Axiom` and unchanged scratch trusted identities 114 → 114. The §7
checked catalog export and closed seed are now on main; their earlier
candidate-local checks are not official conformance or landed trust.
Section 8 states public `deriv_substitute v s e env hv hw`: the
replacement at `v` has derivative value one, while all distinct
indices' replacements have derivative value zero, both at `env`.
Under those necessary premises, differentiating the substituted
expression at `env` equals evaluation of the original derivative
under `compose_env env s`. This is pointwise `Equal Nat`, not
structural expression equality or an unrestricted chain rule. Two
new helpers stay private. Architect's D0 on `97caadd38` checked the
generic proof without a new `Axiom` and with equal scratch trusted
identities 114 → 114. The §8 checked proof, seed and package-owned
test are present on this base; earlier candidate-local checks are not
official conformance,
CI or landed trust. Section 9 specifies three premise-free public
`IsTrue (poly_eq _ _)` laws: normalization agrees canonically with its
source, and differentiation and substitution each preserve that
agreement. No structural `Equal Expr` or new value-level law is
exported. Architect's D0 on `757b2bd12` checked all three generic
bodies with no new `Axiom` and equal scratch trusted identities
114 → 114; the §9 catalog exports, seed and package-owned test are
present on this base, not evidence of official conformance or landed
trust. Section 10 states two direct public checked congruence contracts
for canonical `poly_eq` under `EAdd` and `EMul`, each with exactly two
`IsTrue (poly_eq _ _)` premises. These are derivable from the already
public soundness/completeness laws and Nat congruence; they do not add
symmetry, transitivity, reflexivity or a new logical capability.
Architect's isolated AC-0 on `b557bac0a` checked both generic bodies
with no new `Axiom` and equal scratch trusted identity sets 114 → 114.
The §10 checked exports, seed and package-owned test are present on
this base. Historical candidate-local tests at `b5cd7a0` and
`073725e` and Architect's scratch AC-0 remain distinct from official
conformance and landed-trust measurements. Sections 11–13 state
canonical-equality equivalence, a constant-factor derivative law,
and substitution congruence under pointwise canonical agreement;
their checked exports, seeds and package-owned tests are present on
this base. Section 14 adds the syntactic `occurs v e` decision and
the checked `deriv_absent v e env` law, giving zero derivative value
when `v` is absent without §7's semantic agreement premise. In the
isolated D0 at `145405e2f1d4d4ee078eccf3ff88aef8c4ecf0c0`,
Architect ruled the generic law D0-CLEAN after a fixture-only import
correction; scratch trusted identity sets remained equal at 114.
The §14 checked exports, seed and package-owned test are present on
this base; candidate-local tests do not establish official
conformance, CI or measured landed trust. Section 23
(SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-FRESH) specifies `substitute_fresh`:
if a variable is absent from every replacement used by the expression,
it is absent from the substituted expression. Section 24
(SPEC-SYMBOLIC-ALGEBRA-DERIV-FRESH) specifies `deriv_fresh`: syntactic
absence of a variable is preserved by differentiation in any variable.
Section 25 (SPEC-SYMBOLIC-ALGEBRA-DERIV-ABSENT-FACTOR) specifies
`deriv_absent_factor`: a left factor in which the variable does not occur
leaves the derivative, up to `poly_eq`; `deriv_const_factor` becomes its
literal case. Section 26 (SPEC-SYMBOLIC-ALGEBRA-DERIV-ABSENT-FACTOR-RIGHT)
specifies `deriv_absent_factor_right`, the mirror for a right factor in
which the variable does not occur. Section 27
(SPEC-SYMBOLIC-ALGEBRA-NORMALIZE-FRESH) specifies `normalize_fresh`:
normalization preserves syntactic absence of a variable; the converse
fails because a zero coefficient drops its variables. Section 28
(SPEC-SYMBOLIC-ALGEBRA-EXPR-POW-FRESH) specifies `expr_pow_fresh`:
syntactic absence of a variable is preserved by every natural power.
Section 29 (SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-OCCURS) specifies
`substitute_occurs`: a variable in the replacement for an occurring
index occurs in the substituted expression. Section 30
(SPEC-SYMBOLIC-ALGEBRA-EXPR-POW-OCCURS) specifies `expr_pow_occurs`:
a variable occurring in the base occurs in every positive power;
the zeroth power is the constant one.
The second-derivative zero result is a client composition, not another
public law. A sorted-list normal form and signed/field arithmetic remain
deferred.

The **exact natural-geometry contract** is pinned in
**`67-geometry.md`** §§1–9 (SPEC-GEOMETRY-EXACT-CONTRACT;
SPEC-GEOMETRY-MANHATTAN-METRIC; SPEC-GEOMETRY-BOX-CONTAINMENT;
SPEC-GEOMETRY-BOX-AREA; SPEC-GEOMETRY-BOX-INSIDE-ORDER;
SPEC-GEOMETRY-BOX-INTERSECT-HULL-COMMUTATIVITY;
SPEC-GEOMETRY-BOX-INTERSECT-HULL-ASSOCIATIVITY;
SPEC-GEOMETRY-BOX-INTERSECT-HULL-ABSORPTION;
SPEC-GEOMETRY-BOX-INTERSECT-HULL-DISTRIBUTIVITY).
The §1 `Algorithm.Geometry.NatBox` module, closed seed and required
public Nat Order bounds have landed. Two-coordinate `Nat` points and closed
axis-aligned boxes (including inverted-corner empty boxes) have
point membership, intersection, hull and Manhattan distance with
six §1 checked laws. §2's two additional generic metric laws,
their catalog code and seed are present on main. The zero-distance
law combines with §1's `manhattan_self` without a further public
converse. §3 specifies a corner-wise Boolean `inside` test and seven
checked D0 laws: soundness, reflexivity, intersection and hull bounds,
and a converse requiring a point witness. The §3 conformance seed is
authored and present at
`conformance/stdlib/geometry/seed-box-containment.md`. The §3
`inside` and seven law exports are present in `NatBox` on main since
`e3e0cda6c`. Exact-seed shipped-harness execution and CI are
unmeasured. The 114 → 114 trust result and zero-residual census
are D0 scratch measurements; they do not establish a landed trust
measurement.
Section 4 specifies public `area` as the product of two inclusive
natural-coordinate spans, with zero area when either axis is inverted.
Three generic laws state containment monotonicity without an outer-
validity premise and zero area for each inverted axis. Intersection
area bounds follow from monotonicity and the public §3.2 corner
laws; no extra area-intersection theorem is exported. The §4 catalog
exports and seed are now present on main, with a package-owned test
executing its seed fences and measuring unchanged trust; Architect's
older scratch D0 was not itself shipped-seed execution. Section 5
adds unconditional public transitivity, greatest-intersection and
least-hull laws for corner-wise `inside`, including inverted boxes.
Architect checked them in scratch with unchanged 114 → 114 trusted
identities; §5 exports, seed and package-owned test are now on main.
The package test does not establish official conformance execution or
landed trust. The per-axis order helpers stay private. Section 6 adds
public `comm for min` and `comm for max` selectors in Nat Order and
structural `intersect_comm` and `hull_comm` in NatBox, including
inverted boxes. Unlike rational interval endpoint swaps, Nat corners
support structural `Equal Box`. Architect D0 checked all four generic
proofs without a new `Axiom`, at equal scratch trust identities
114 → 114. The §6 catalog exports and package-owned seed test are present on
main; the test does not establish official conformance or landed trust.
Section 7 specifies public `assoc for min` and `assoc for max` selectors
and unconditional structural `intersect_assoc` and `hull_assoc` laws.
Architect's isolated D0 checked the four generic proofs on `372a6a1a6`
with no new `Axiom` and unchanged scratch trust identities 114 → 114.
The §7 catalog exports, closed seed and package-owned test are now on
main; the earlier D0 and candidate-local checks are not official
conformance or landed trust. Section 8 specifies the public Nat
Order selectors `absorb for min` and `absorb for max` and the
unconditional structural `intersect_hull_absorb` and
`hull_intersect_absorb` box equalities, including inverted boxes.
The common operand `a` stays on the left; neither law equates
arbitrary boxes sharing a point set. The existing box-congruence
helpers remain private. Architect's D0 on `439fa7bb7` checked all
four generic proofs without a new `Axiom` and with equal scratch
trusted identities 114 → 114. The §8 catalog exports, seed and
package-owned test are present on main; neither scratch D0 nor the
package test establishes official
conformance-runner execution or landed trust. Section 9 specifies
public Nat Order `distrib for min` and `distrib for max` selectors
and unconditional structural `intersect_hull_distrib` and
`hull_intersect_distrib` box equalities, including inverted boxes.
Architect checked all four generic laws on `db6d0fee4` with rc 0,
no new `Axiom`, and unchanged scratch trust identity sets
114 → 114 → 114. This assembled candidate includes the §9 Nat Order
and NatBox checked exports, AC-2 seed and package-owned test. Scratch
D0 and candidate-local checks are not official conformance-runner
execution, CI, publication, landing or landed trust.
Section 30 (SPEC-GEOMETRY-MANHATTAN-BETWEEN-ADDITIVE) specifies
`manhattan_between_additive`: a waypoint inside the inclusive bounding
box of two endpoints splits their Manhattan distance exactly, even
when the endpoints have opposite order on the two axes. This is the
sixth metric law in NatBox's definition block.
Section 31 (SPEC-GEOMETRY-AREA-TRANSLATE) specifies `area::translate`:
translating both corners by the same offset preserves area without an
ordering premise. It brings NatBox to fifty public checked laws.
Section 32 (SPEC-GEOMETRY-CONTAINS-TRANSLATE) specifies `contains::translate`:
translating a box and a point by the same offsets leaves membership
unchanged without an ordering premise. It brings NatBox to fifty-one
public checked laws.
Signed-coordinate geometry, Euclidean and floating-point distance,
other dimensions, canonical empty boxes and point-set equality remain
outside scope.

The **exact rational-interval contract** is pinned in
**`68-numerical.md`** §§1–26 (DRAFT v0;
SPEC-NUMERICAL-RATIONAL-INTERVAL-CONTRACT;
SPEC-NUMERICAL-INTERVAL-HULL;
SPEC-NUMERICAL-INCLUSION-ISOTONICITY;
SPEC-NUMERICAL-INTERVAL-DISTRIBUTIVITY;
SPEC-NUMERICAL-INTERVAL-INSIDE-ORDER;
SPEC-NUMERICAL-INTERVAL-ASSOCIATIVITY-INSIDE §6;
SPEC-NUMERICAL-INTERVAL-HULL-INTERSECT-BOUNDS §7;
SPEC-NUMERICAL-INTERVAL-HULL-INTERSECT-ABSORPTION §8;
SPEC-NUMERICAL-INTERVAL-HULL-INTERSECT-ASSOCIATIVITY §9;
SPEC-NUMERICAL-INTERVAL-POINT-UNITS §10;
SPEC-NUMERICAL-INTERVAL-POINT-ZERO-ABSORPTION §11;
SPEC-NUMERICAL-INTERVAL-CONTAINS-RESPECT §12;
SPEC-NUMERICAL-INTERVAL-INVERTED-EMPTY §13;
SPEC-NUMERICAL-INTERVAL-INSIDE-ANTISYMMETRY §14;
SPEC-NUMERICAL-INTERVAL-WIDTH §15;
SPEC-NUMERICAL-INTERVAL-WIDTH-INSIDE-MONO §16;
SPEC-NUMERICAL-INTERVAL-WIDTH-MUL §17;
SPEC-NUMERICAL-INTERVAL-WIDTH-BOUNDS-DISTANCE §18;
SPEC-NUMERICAL-INTERVAL-HULL-INTERSECT-IDEMPOTENT §19;
SPEC-NUMERICAL-INTERVAL-WIDTH-ZERO-MEMBERS-EQUIV §20;
SPEC-NUMERICAL-INTERVAL-SPLIT-COVERS §21;
SPEC-NUMERICAL-INTERVAL-SPLIT-WIDTH-SUM §22;
SPEC-NUMERICAL-INTERVAL-SPLIT-HULL §23;
SPEC-NUMERICAL-INTERVAL-ADD-POINT-EXACT §24;
SPEC-NUMERICAL-INTERVAL-MUL-POINT-EXACT §25;
SPEC-NUMERICAL-INTERVAL-ADD-POINT-WIDTH §26). The
`Algorithm.Numeric.RationalInterval` operations and ten checked laws
of §§1–2, their seeds, and the required Rational monotonicity/min-max
exports are present on main. Non-negative `Rational` endpoints admit
inclusive membership and inverted-bounds empty intervals. Point,
addition and multiplication use corresponding endpoints, while hull
and intersection use exact min/max bounds. Section 3 specifies public
endpoint-wise `interval_inside`, soundness, reflexivity,
addition/multiplication isotonicity, four
hull/intersection inclusions, and a converse only with a member
witness. Its nine generic laws and the Boolean operation are present in the
catalog package with checked bodies. The authored seed at
`conformance/stdlib/numerical/seed-interval-inclusion.md` runs in targeted
package acceptance, including its two refused clients. The §3 candidate's
targeted test measured equal exact trusted-base identity sets (114 → 114).
Neither that test nor the earlier scratch D0 establishes official runner
execution, CI or a landed trust measurement. Inverted empty intervals need not
pass the endpoint test despite vacuous member-set inclusion. Section 4
specifies four checked inclusions: each side of the
left- and right-oriented distributivity pair lies inside the other
by endpoint value, without structural `Equal Interval` or interval
commutativity. The §4 exports and seed are now present on main,
with a targeted package test; this is not official conformance
execution or a landed trust measurement. Section 5 adds five
generic obligations: transitivity of endpoint-wise inclusion and
swapped-operand inclusion for addition, multiplication, hull and
intersection. Their converses follow by swapping the theorem's
arguments, without structural `Equal Interval` or extra public
laws. Architect checked five generic proofs in scratch with no
new `Axiom` and unchanged scratch trust identities (114 → 114).
The §5 catalog exports and a package-owned seed test are on main;
that test is not official conformance execution, CI or landed trust.
Section 6 specifies four premise-free laws for mutual endpoint-value
inclusion under both addition and multiplication regroupings, in
either nesting direction, even for inverted intervals. Closed
regroupings coincide structurally by `Refl`; open regroupings are
not definitionally convertible, and generic structural equality
would need an out-of-scope Rational export. Architect's isolated
D0 checked the four generic proofs without a new `Axiom` and with
scratch trusted identities unchanged (114 → 114). The §6 checked
exports and package-owned seed test are on main; they do not establish
official conformance or landed trust. Section 7 adds two public
premise-bearing endpoint-inclusion laws: `interval_hull_least i j k`
combines inclusion of both operands in `k`, while
`interval_intersect_greatest k i j` combines inclusion of `k` in
both operands. Both cover inverted intervals without claiming
structural equality. Architect's isolated D0 on `1363b09b4` checked
both generic proofs with no new `Axiom` and equal scratch trusted
identities (114 → 114). Both §7 checked exports and a package-owned
seed test are present on this base. The test checks the complete
accepted client and isolated false hull claim; it is not official
conformance-runner execution, CI, publication, landing or landed
trust. Section 8 specifies absorption by mutual endpoint-value
inclusion, including inverted intervals: two new compositional laws
and two existing-law instances, without structural `Equal Interval`.
Architect's isolated D0 on `fd2f57557` checked the two generic bodies
with no new `Axiom` and equal scratch trust identities (114 → 114).
Both §8 checked catalog exports, the corrected CV seed and the
package-owned test are present on main. Architect's D0 remains
scratch evidence; reported candidate-local tests and mutations are not
official conformance-runner execution, CI, publication, landing or
landed trust. Section 9 specifies four premise-free public laws for
mutual endpoint-value inclusion of hull and intersection regroupings,
including inverted intervals, without structural `Equal Interval`.
The proofs need only existing public interval laws, with no new helper
or Rational export. Architect's isolated AC-0 on `903b06068` checked
all four generic proofs without an `Axiom` and with equal scratch
trusted identities 114 → 114. Main carries the four §9 checked
catalog exports, a package-owned test and the authored
`conformance/stdlib/numerical/seed-interval-hull-intersect-associativity.md`.
The named `cat_numeric_interval_hull_intersect_associativity` target
passed 2/2 with reported candidate-local trusted identity sets
114 → 114. CV statically checked the seed but did not run it as Ken or
through the official conformance runner. D0 remains scratch evidence;
neither D0 nor candidate-local checks establish official conformance,
CI, publication, landing or landed trust. Section 10's four
point-zero and point-one left-unit laws and §11's two left-point-zero
absorption laws are endpoint-value inclusions, including inverted
intervals. Their checked catalog exports, CV seeds and package-owned
tests are on the assigned base. Historical scratch and package tests
are not official conformance-runner execution or a landed trust
measurement. Section 12 specifies one public membership-respect law:
`rational_equiv x y` and membership of `x` in `i` imply membership of
`y` in `i`. The converse of `interval_point_sound` composes the new
law with `interval_point_contains`; it is not a second public export.
Architect's detached scratch D0 checked the generic law without a new
`Axiom` and with unchanged trusted identity sets 114 → 114.
The §12 catalog export, seed and targeted package test are present on
main. The historical checks do not establish official conformance-runner
execution or measured landed trust.
Section 13 remains DRAFT v0 in the Spec: inverted intervals have no
members, and each endpoint of an ordered interval is a member. All
three checked laws and their seed are present on main. Section 14
recovers rational equivalence of corresponding endpoints from mutual
inclusion. Section 15 defines width by truncated rational subtraction;
§16 gives monotonicity under inclusion, §17 gives the width formula for
products of ordered intervals, and §18 bounds directed, truncated
subtraction of two members by the width. Section 19 gives structural
idempotence for hull and intersection, not structural equality for
general regroupings. Section 20 gives equivalence of any two members when the
width is zero. Section 21 covers each member by one of the two halves
of a split; §22 divides the width at an in-range split; §23 relates
reassembly by hull and the original interval through endpoint inclusion.
The §§13–23 catalog laws, conformance seeds and package-test sources
are present on main. Their historical D0 and candidate-local checks
are separate from official conformance execution and landed trust
measurements.
Section 24 specifies `interval_add_point_exact`: shifting the interval
by a point and shifting the tested value by the same amount leaves the
membership Boolean unchanged. Architect AC-0 checked the theorem in
scratch with identical trusted `GlobalId` sets (114 → 114). The §24
catalog export, its package test and the authored seed
`conformance/stdlib/numerical/seed-interval-add-point-exact.md`
accompany this section.
Scratch D0 does not establish assembled AC-T, official conformance, CI
or landing. Signed arithmetic, division, `Float` and
rounding remain deferred.

The **finite event-trace contract** is pinned in
**`69-time-and-events.md`** §§1–26 (SPEC-TIME-EVENT-TRACE-CONTRACT;
SPEC-TIME-WINDOW-MEMBERSHIP; SPEC-TIME-WINDOW-MERGE-DISTRIBUTION;
SPEC-TIME-MERGE-MEMBERSHIP; SPEC-TIME-WINDOW-COMPOSITION;
SPEC-TIME-MERGE-ASSOCIATIVITY; SPEC-TIME-WINDOW-ADJACENT-SPLIT;
SPEC-TIME-WINDOW-APPEND-DISTRIBUTION §8;
SPEC-TIME-INVERTED-WINDOW-EMPTY §9;
SPEC-TIME-WINDOW-ALL-IDENTITY §10;
SPEC-TIME-WINDOW-COMMUTATION §11;
SPEC-TIME-WINDOW-LENGTH-BOUND §12;
SPEC-TIME-MERGE-SEPARATED-APPEND §13;
SPEC-TIME-WINDOW-NONE-EMPTY §14;
SPEC-TIME-TRACE-MERGE-ALL §15;
SPEC-TIME-TRACE-MERGE-ALL-COUNT §16;
SPEC-TIME-WINDOW-MERGE-ALL §17;
SPEC-TIME-MERGE-ALL-APPEND §18;
SPEC-TIME-MERGE-LENGTH §19;
SPEC-TIME-MERGE-DISTINCT-TIMES-COMMUTE §20;
SPEC-TIME-MERGE-SINGLETONS-SORT §21;
SPEC-TIME-MERGE-ORDERED-SORT-APPEND §22;
SPEC-TIME-MERGE-ALL-ORDERED-SORT-CONCAT §23;
SPEC-TIME-WINDOW-SORT-COMMUTE §24;
SPEC-TIME-SORT-IDEMPOTENT §25;
SPEC-TIME-MERGE-SORTED-SORT-APPEND §26;
SPEC-TIME-MERGE-ALL-SORTED-SORT-CONCAT §27).
`Data.Time.EventTrace` uses ordinary `Event p` values in plain
`List (Event p)` traces, non-decreasing `Nat` times, half-open
windows and left-biased merging at ties. Its five §1–2 checked laws,
two generic filter prerequisites and two existing seeds are present
on main. Section 3 specifies the D0-checked `trace_window_merge`
structural list equality **when both inputs are time-ordered**; one
ordered input does not suffice. The count corollary under those same
premises adds no public law. The checked §3 catalog export is present in
`Data.Time.EventTrace`; package acceptance runs the authored seed at
`conformance/stdlib/time-and-events/seed-window-merge-distribution.md`.
CI and a landed trust measurement are not established by this status.
Section 4 specifies three checked, premise-free `list_elem` laws:
merge-member soundness and separate left/right member preservation.
Their catalog exports and conformance seed are now present on main;
a targeted package test checks the corrected seed, not official
conformance or a landed trust measurement. A private one-way
window-of-merge membership consequence adds no public law.
Section 5 specifies one unconditional structural equality for nested
windows at intersected `max`/`min` bounds and two empty-merge unit
laws. The catalog promotes §3's original private
`trace_merge_nil_right` proof without duplicating it. Seven new
window-composition proof tools stay private. Architect's isolated
D0 checked the three public proofs with unchanged scratch trusted
identities 114 → 114; §5 catalog exports and a targeted package-owned
seed test are now present on main. This does not establish official
conformance, CI or a landed trust measurement. Section 6
specifies premise-free structural associativity of `trace_merge` on
arbitrary lists, including unordered inputs. Its catalog export,
seven private helpers and closed seed are now on main; Architect's
prior D0 checked the generic proof with no new `Axiom` and equal
scratch trusted identities (114 → 114). Section 7 specifies one
Transparent structural split law: a time-ordered trace window
`[lo,hi)` equals the appended `[lo,mid)` and `[mid,hi)` windows,
provided `lo ≤ mid ≤ hi`. Each of its three premises is necessary;
without any one, a closed counterexample refutes the equality.
The bound equalities use `leq_nat`, and the result uses the existing
`list_append` on EventTrace's named Derived import. Architect's isolated
D0 on `d94af9ee5` checked the generic proof with no new `Axiom` and
unchanged scratch trusted identities 114 → 114. The §7 checked export,
seed and package-owned test are present on this base. Historical
candidate-local checks are not official conformance-runner execution,
CI, publication, landing or landed trust. Section 8 states premise-free
`trace_window_append` distribution over arbitrary traces and bounds;
its catalog export, seed and package test are present on this base.
Section 9 specifies `trace_window_inverted_empty p lo hi tr`: under
`Equal Bool (leq_nat hi lo) True`, even an unordered trace yields
`Nil (Event p)`, including equal bounds. The proof uses one new
private `event_in_window_inverted` helper and the existing private
`event_in_window_past` and `window_keep`; no ordering premise enters.
Architect's isolated AC-0 on `f97544426` checked the generic proof
without an `Axiom` and with equal scratch trusted GlobalId sets
114 → 114. Its checked catalog export, seed and package-owned test are
present on this base; historical scratch and package checks do not
establish official conformance-runner execution or landed trust.
Sections 10–12 specify a covering-window identity, window commutation
and a window-length bound; their checked exports, seeds and package-owned
tests are present on this base, without official conformance or
landed-trust claims.
Section 13 specifies public `trace_merge_separated p xs ys`: when every
left member precedes or ties every right member by `event_before`,
merge is structurally equal to append without requiring ordered traces.
Architect's isolated D0 on `a3f9b487b2abdf3768214e88c3d548545ce74a13`
checked the generic proof with identical 114-element trusted identity
sets. The §13 catalog export, seed and package test are present on main.
Section 14 gives the empty result when every event misses the window.
Sections 15–18 specify finite batch merging and its multiplicity,
ordered-window and append laws. Section 19 gives merge lengths; §20
allows swapping merge operands when cross-input times are distinct.
Sections 21–23 relate stable time sort to merging singletons, two
ordered traces or a batch of ordered traces. The §§14–23 catalog
exports, authored seeds and package-test sources are present on main.
Artifact presence and historical checks do not establish official
conformance execution or a landed trust measurement.
Section 24 specifies `trace_window_sort`: a half-open window and stable
time sort commute as structural list equality on any finite trace.
The §24 catalog export, package test and authored seed accompany this
section. Architect AC-0 checked the law in scratch with identical
trusted `GlobalId` sets (114 → 114); that is not assembled AC-T,
official conformance or CI evidence.
Section 25 specifies `trace_sort_idempotent`: sorting twice gives the
same list as sorting once, and the promoted `trace_ordered_sort_fixed`
law identifies the sort of a time-ordered trace with the trace itself.
Clock effects, durations, causality, infinite streams and premise-free
structural window/merge distribution remain deferred.

The **finite candidate-selection contract** is pinned in
**`72-optimization.md`** §1 (SPEC-OPTIMIZATION-SEARCH-CONTRACT;
SPEC-OPTIMIZATION-ARGMIN-OPTION §1.4;
SPEC-OPTIMIZATION-ARGMIN-COST-ORDER-INVARIANCE §1.5;
SPEC-OPTIMIZATION-ARGMIN-APPEND-SPLIT §1.6) and §3
(SPEC-OPTIMIZATION-ARGMAX; SPEC-OPTIMIZATION-ARGMAX-OPTION §3.4;
SPEC-OPTIMIZATION-ARGMAX-COST-ORDER-INVARIANCE §3.5;
SPEC-OPTIMIZATION-ARGMIN-ARGMAX-REVERSED-COST §3.10), with
SPEC-OPTIMIZATION-ARGMIN-MAP in §§1.9 and 3.9.
The landed `Algorithm.Optimization.Argmin` exports `argmin` for the
earliest minimum and `argmax` for the earliest greatest `Nat`-cost
member of `NonEmpty a` with no `DecEq a`; the seven `argmin` and
seven `argmax` laws and both seeds are present on main. Section 1.4's
`argmin_option` and four laws are also landed. Section 1.5 specifies
the public `argmin_cost_order_invariant`:
a transform preserving and reflecting every strict `Nat` cost
comparison leaves the selected candidate unchanged, ties included.
Architect's isolated D0 checked its generic proof with no new
`Axiom` and equal scratch trusted identities 114 → 114. The §1.5
checked catalog export, seed and package-owned test are now on main;
the earlier candidate-local checks are not official conformance or
landed trust. Section 1.6 specifies two public checked laws for
`argmin` over `nonempty_append`: choose the right part only when its
minimum is strictly cheaper, and keep the left part on a tie.
Architect's isolated D0 on `c99b3e998` checked the generic proofs
with no new `Axiom` and equal scratch trusted identities 114 → 114.
This assembled candidate includes its two checked catalog exports,
the CV seed and a package-owned test of the complete accepted client
and isolated later-tie refusal. Scratch D0 and candidate-local checks
are not official conformance-runner execution, CI, publication,
landing or landed trust.
Section 3.4 specifies `argmax_option` on a possibly empty `List a`:
`Nil` yields `None`, and `Cons` yields `Some` of `argmax` over
`nonempty_cons`. Four laws give the two equations and direct-to-`List`
membership and greatest-cost consequences for an observed `Some`.
Architect's D0 checked these laws at 114→114 trusted identities. The
§3.4 catalog exports, seed and package-owned seed test are now on
main; its checks are distinct from official conformance execution.
Section 3.5 states `argmax_cost_order_invariant` with the same
public `same_order` premise as §1.5: preserving and reflecting
strict Nat cost comparisons leaves the earliest tied maximum
unchanged after composing the cost with `f`. The checked D0 on
`6e778c2d5` reused generalized private selector helpers and
measured no new `Axiom` and equal scratch trusted identities
114 → 114. §1.5's public type and proof boundary remain unchanged.
The §3.5 checked catalog law, seed and package-owned test are present
on main; earlier candidate-local checks are not official conformance,
CI, publication, landing or landed trust. Earlier D0 alone established
no CI or landed trust measurement. Sections 1.9 and 3.9 specify
`argmin_map` and `argmax_map`: selecting over mapped `NonEmpty`
candidates equals mapping the choice made under `cost ∘ f`, including
for non-injective `f`. No Option-form theorem is exported by that
extension. Section 3.10 specifies `argmin_reversed_cost_argmax`: a cost
that reverses the original strict comparisons pointwise makes `argmin`
select the same candidate as `argmax` under the original cost, with the
same earliest-tie rule.
Section 4.9 (SPEC-OPTIMIZATION-ARGMIN-OPTION-MAP) specifies
`argmin_option_map` and `argmax_option_map` for lists, preserving `None`
and mapping the chosen value in `Some` under the composed cost.
Section 4.10 (SPEC-OPTIMIZATION-LEAST-K-SHORTLIST) specifies
`least_k_shortlist`: selecting the least `k` from the least `k + m`
gives the same stable prefix as direct selection, using Derived's public
`sort::sorted_fixed` law.
Section 4.11 (SPEC-OPTIMIZATION-LEAST-K-SORTED-INPUT) specifies
`least_k_sorted_input`: on input already sorted by cost, `least_k`
returns the first `k` candidates, using Derived's public
`sort::sorted_fixed` law.
Section 5 (SPEC-OPTIMIZATION-GREATEST-K) specifies `cost_ge`, `greatest_k`,
and eight base laws in §5.1. Stable sort under the reversed comparator
followed by `take k` keeps earlier candidates at equal cost. At `k = 1` it
agrees with the single-result maximum selector, with `Nil` on empty input.
Section 5.3 adds `greatest_k_cost_order_invariant`: a transform preserving
and reflecting strict cost comparisons leaves the selected list unchanged.
Section 5.4 adds `greatest_k_prefix`: the narrower greatest-cost shortlist
is the first `k` of the wider one.
Section 5.5 adds `greatest_k_saturated`: when the bound covers the input,
the greatest-cost shortlist is the full stable descending-cost sort.
Architect's checked §5 development is scratch evidence, not assembled
AC-T or official conformance. Continuous or implicit search, heuristics,
approximation, arbitrary-order or multi-objective costs, and complexity
claims remain deferred. The LEAST-K candidate delivers `least_k` and
eight checked laws.

The **finite bounded-search contract** is pinned in
**`72-optimization.md`** §2 (SPEC-OPTIMIZATION-BOUNDED-SEARCH;
SPEC-OPTIMIZATION-BOUNDED-SEARCH-BOUND-STABILITY §2.4).
`Algorithm.Optimization.BoundedSearch.find_below` takes a Boolean
predicate over `Nat` and a finite bound, returning `Some` with the
least satisfying index below it or `None` when none exists. Three
Architect-D0-checked generic laws give soundness, leastness and
completeness. No search direction, predicate-call count, recursion
shape or complexity guarantee is normative. The §2 catalog module
and seed are present on main; its D0 scratch checks alone establish
neither shipped-seed execution, CI nor a landed trust measurement.
Section 2.4 adds one public `find_below_stable` law: if the result is
`Some n` and `leq_nat bound larger = True`, that **same** `Some n`
remains at the larger bound. `leq_suc_not_leq_same` stays private;
there is no upward `None`-stability law, since a larger range can contain
a first hit. §2.9 adds the downward law, `find_below_none_shrink`: `None`
below a larger bound gives `None` below a smaller one. §2.10 adds
`find_below_witness_rebound`: a `Some n` result below any bound is the
result below every bound above `n`. Architect's D0
checked the §2.4 generic proof with no new `Axiom` and equal scratch
trusted identities 114 → 114. The §2.4
catalog export, seed and package-owned test are now on main; the
test and earlier D0 do not establish official conformance or a
landed trust measurement. The `List`-input Option
selector is specified in §1.4, not §2.

## 4. I/O, effects, serialization

- Effect interfaces (`../30-surface/36`):
  `IO`/`FS`/`Net`/`Clock`/`Console`/`Rand` — the **boundary primitive** is
  built-in (`30 §3`); the typed effect surface over it is package Ken.
- [Serialization](71-serialization.md): §1 specifies the landed
  `Data.Serialization.JsonCodec` over the existing `Json` carrier with
  opaque `String` and `Int` leaves. §2 specifies the separate integral
  `Data.Serialization.JsonText` codec over octet leaves. Both preserve
  array and member order and duplicate keys. The text reader returns a
  value and exact remainder or a typed refusal. Its completion laws
  require checked catalog bodies; AC-0 checked only a reduced witness.
  UTF-8 validation, fractional and exponent numbers, and a bridge to
  `Json` are deferred.
- Protocol encoding: [§73](73-protocol-encoding.md) specifies
  `Protocol.Encoding.Varint`, a pure unsigned base-128 codec over
  structural octets. Its completion laws cover round trip with an exact
  remainder, canonical spelling and incomplete strict prefixes. All three
  laws are checked in the catalog package. Section 2 specifies the
  separate `Protocol.Encoding.Frame` package for the
  `kv_service` record log: exact payload and remainder, canonical frames,
  and incomplete strict prefixes. Its laws do not cover the host-byte
  adapter or bound resource use.
- [Mirror verification](74-mirror-verification.md) specifies a chunkable
  checksum fold and a manifest line codec for `tree_verify`. The codec's
  decimal-field premise is supplied by
  [Numeric's rendering law](59-parsing-syntax-diagnostics.md#10-decimal-rendering).
  No path-text round-trip law is exported. `display_path` and
  `unescape_path` are specified only by their behavior.
- [HTTP/1.1 framing and routing](75-http1-message-framing.md) specifies
  `Protocol.Http1.Message` over structural octets for `kv_service`.
  Its completion laws cover exact request remainders, strict prefixes
  with sufficient allowance, early allowance refusal, and the length
  declared in a serialized response. There is no transfer coding or
  connection policy in this package. `Protocol.Http1.Route` specifies
  first-match lookup and the exact methods reported for a known prefix;
  path checks and status policy stay in the applications.
- [Application stream-service lifecycle](76-application-stream-service-lifecycle.md)
  specifies `Application.Service.Connection` for pure per-peer framing and
  ordered replies, and `Application.Service.Lifecycle` for readiness, peer
  closure and shutdown. Both compose existing framing and HostIO operations;
  neither needs a built-in. The completion laws do not establish chunking
  independence for arbitrary HTTP inputs.
- [A pure model of host answers](99-host-model.md) specifies
  `Capability.System.HostModel`: one-way descriptions of private requests,
  a pure world for files and streams, and proofs conditional on a host
  agreeing with the model. It does not establish that Linux agrees.
- [Byte lines and words](77-text-lines.md) — LF-delimited records, ASCII
  word counts, and chunked counting and head over the structural byte view.
- [Byte translation, deletion and squeezing](78-byte-translation.md) —
  `Data.Text.Translate` specifies ordered byte translation, deletion and
  squeezing across chunks with at most one carried byte.
- [Folding lines at a byte width](79-byte-folding.md) — `Data.Text.Fold`
  specifies byte-mode folding with optional breaks at blanks and bounded
  pending state across chunks.
- [Visible rendering of bytes](85-visible-bytes.md) — `Data.Text.Visible`
  specifies caret and high-byte forms, tab and end markers, and the CR
  held across chunks and files for `cat -E` without `-v`.
- [Duration text](86-duration-text.md) — exact decimal duration parsing.
- [Diagnostic operand quoting](86-operand-quoting.md) — render raw bytes
  for diagnostics in the C locale.
- [Shell-escape operand quoting](87-shell-escape-quoting.md) — render raw
  bytes in GNU's `shell-escape` style.
- [Signal operand](88-signal-operand.md) — resolve a signal number or name.
- [Human-readable size scaling](89-human-size.md) — SI and IEC size text
  with upward rounding.
- [Binary natural numbers](90-binary-naturals.md) — structural binary
  arithmetic and its relation to `Nat`.
- [Apparent disk usage](91-apparent-usage.md) — aggregate a supplied walk
  with optional identity-based deduplication.
- [Backslash escapes](96-backslash-escape.md) — decode bytes for `echo -e`
  and two `printf` dialects, with explicit stopping and errors.
- [Printf formats](97-printf-format.md) — read directives and integer
  operands, then render resolved fields at the requested width.
- [Basic regular expressions](98-basic-regex.md) — parse C-locale byte
  patterns and decide line matches or return the leftmost-longest byte
  span, including zero-width edge tests.
- A `Stream`/`Iterator` type for lazy iteration (productivity per
  OQ-coinduction) — a package.

## 5. Tooling-facing (T-stream)

The **`ken` command's stable diagnostic-code contract** is pinned in
**`70-diagnostic-codes.md`** §1 (SPEC-DIAGNOSTIC-CODE-CONTRACT).
It governs controlled batch CLI failures rather than a Ken catalog package:
codes have exact ASCII grammar and carrier-selected C/E/K/X/N/H domains;
the one append-only ledger owns their assignments; §1.2 pins seven
native cause-family meanings. Each coded failure emits a code-bearing
line to stderr and exits 1; an admitted `ken run` program's outcome
has no tool code. Multiple one-code lines are possible. CLI JSON,
warnings, and elaboration-recovery ordering remain deferred; this
contract does not claim the renderer or black-box seed has landed.

The catalog also seeds the tooling Ken needs to be usable (strategy WS-T): a
test/property framework (`../30-surface/` doc-tests + property tests, T3), and
the pedagogy/reference corpus (T4) — important because a new language has
near-zero training priors, so honest, runnable docs *are* the seed corpus.

## 6. Optional / research packages (not core)

Off to the side, never required by the core language: the **Leech/Golay/Co₀**
facilities in their three separate roles (`../40-runtime/44 §4`, OQ-6); the
**coalgebraic** layer (Store-comonad cells, process coalgebras, profunctor wires
— strategy WS-R); linear/affine types; delimited continuations. These are
harvested back as ordinary packages only if they earn it.

## 7. What WS-L must deliver here — the dissolved L8, as packages

The standard-package catalog (this file) delivered as **in-repo packages under
`catalog/packages/`** (ES4): the lawful classes (with **proved** laws), the
collection combinators + verified building blocks, the effect/IO/serialization
interfaces,
and the test/doc tooling seed — **each with its built-in-derivation path
stated** (the ES1 discipline; a missing path is a hidden-built-in spec bug).
Acceptance contributes to **G6** (a realistic verified component uses the
packages) and **G7** (the agent loop has enough library to work with).
Conformance: `../../conformance/stdlib/` — law proofs for the instances and the
verified `sort`/`Map` building blocks; and the derivation-path table
(`../../conformance/surface/taxonomy/`, ES1) that proves each entry is genuinely
package, not a hidden built-in.
