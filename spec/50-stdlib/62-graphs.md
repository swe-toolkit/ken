# Finite directed graphs and dependency order

> **Status: DRAFT v0 (SPEC-GRAPHS-DEPENDENCY-CONTRACT §1;
> SPEC-GRAPHS-CYCLE-REFUTES-ORDER §2;
> SPEC-GRAPHS-WALK-COMPOSITION-ORDER §3;
> SPEC-GRAPHS-WALK-APPEND-UNIT-ASSOC §4;
> SPEC-GRAPHS-REACHABILITY-ALONG-WALK §5;
> SPEC-GRAPHS-REACHABILITY-TARGET-MONOTONE §6;
> SPEC-GRAPHS-REACHABILITY-GRAPH-MONOTONE §7;
> SPEC-GRAPHS-REVERSE-REACHABILITY §8;
> SPEC-GRAPHS-WALK-REVERSE-APPEND §9;
> SPEC-GRAPHS-REVERSE-INVOLUTION §10;
> SPEC-GRAPHS-REACHABILITY-TRANS §11;
> SPEC-GRAPHS-REACHABILITY-ANTISYMMETRIC §12;
> SPEC-GRAPHS-ORDER-EDGE-ANTITONE §13;
> SPEC-GRAPHS-SUCCESSOR-LIST-ADAPTOR §14;
> SPEC-GRAPHS-UNION §15;
> SPEC-GRAPHS-UNION-REACHABLE-COMM §16;
> SPEC-GRAPHS-UNION-REACHABLE-ASSOC §17;
> SPEC-GRAPHS-REACHABLE-REVERSE-SWAP §18;
> SPEC-GRAPHS-UNION-REACHABLE-ABSORB §19;
> SPEC-GRAPHS-SUCCESSOR-APPEND-UNION §20;
> SPEC-GRAPHS-TOPO-ORDER-REVERSE §21;
> SPEC-GRAPHS-TOPO-ORDER-UNION §22;
> SPEC-GRAPHS-REACHABILITY-EDGELESS §23;
> SPEC-GRAPHS-REACHABILITY-EDGE-EQUIV §24).** Section 1 binds finite graphs,
> checked reachability, and a topological-order-or-real-cycle result in
> `Algorithm.Graphs.Dependency`; its catalog package is present on the
> base. Section 2 adds three checked generic laws and has an authored
> §2 conformance seed. Section 3's walk-composition operation and
> first-edge order law now have checked catalog exports; the four §3 seed
> fences are exercised in a package-owned test. Section 4's left-unit and
> associativity laws now have checked catalog exports, and the closed §4
> seed is exercised by a package-owned test. These package tests are not
> official conformance-runner execution or CI. Section 5's public
> reachability law, checked catalog proof and package-owned seed test
> are now on main; the test is not official conformance or landed trust.
> Section 6 specifies one generic target-monotonicity law. Architect's
> isolated D0 was scratch evidence. The separate Foundation candidate
> exports the checked law and its package-owned test runs the complete
> accepted seed and isolated refusal; that is not official conformance-
> runner execution, CI, publication, landing or landed trust. Section 7
> specifies one public graph-monotonicity law; its checked catalog
> proof, seed and package-owned test are now on main. Architect's D0 was
> isolated scratch evidence, and earlier candidate-local checks were
> not official conformance-runner execution or landed trust. No kernel,
> trust or surface-syntax change or revision to §61 §2 is required.
> Section 8's four checked reverse-graph and reachability forms, authored
> seed and package-owned test are now on main. The named test previously
> passed 2/2 with reported candidate-local trusted identities 114 → 114;
> that result is not an official conformance run or a landed trust
> measurement. CV statically checked the seed but did not run it as Ken
> or through the official runner. The separate `cat_graphs_dependency`
> run timed out without a verdict. Section 9 states one premise-free
> walk-reversal law. Architect AC-0's 114 → 114 identity check was
> scratch-only. The historical spec-only child added no §9 catalog
> export, package test or CV seed; this assembled candidate contains
> the checked catalog law, package-owned test and CV-authored seed.
> The seed is authored but not Ken-checked or run through the official
> conformance runner. Candidate-local tests establish no official
> conformance, CI, publication, landing or measured landed trust.
> Section 10 states two public reversal-involution laws. Architect's
> AC-0 checked the proposed bodies in scratch on `b46d344f0` with no
> `Axiom` and equal trusted identity sets 114 → 114. The historical
> Spec-only child `f08893523` stated the laws without catalog exports,
> a package test or a CV seed. This assembled candidate includes the two
> checked catalog laws, three private helpers, corrected CV seed and
> package-owned test. Foundation QA reports the exact-tip named package
> test passed 3/3 with candidate-local trusted identities 114 → 114.
> Neither scratch nor package-test evidence establishes official
> conformance-runner execution; none is claimed here. No CI,
> publication, landing or measured landed trust is claimed. Section 15
> specifies the graph-union operation and six public declarations.
> Architect's isolated AC-0 checked them with unchanged scratch
> trusted-base identity sets 114 → 114; that D0 is not an official
> conformance run or a measured landed-trust result.

## 1. Graphs, walks, and dependency order

A graph's vertex carrier can be any `q : Type`; its directed edge relation
is a Boolean function, not an intrinsically finite set or a list of
successors. Finiteness is explicit evidence **supplied to operations**,
not stored in the graph. A Boolean adjacency collapses parallel edges;
it permits loops and imposes no symmetry. All signatures in this section
are for level-zero `q : Type` and checked `Omega` propositions at level
zero. The single catalog package is `Algorithm.Graphs.Dependency`; the
module path is not a second graph representation.

### 1.1 Vertices and genuine paths

The public carrier and edge observation have these exact types:

```ken
pub data Graph (q : Type) : Type where {
  MkGraph : (q → q → Bool) → Graph q
}
export MkGraph

pub fn edge (q : Type) (g : Graph q) (s : q) (t : q) : Bool
```

`edge q (MkGraph adjacency) s t` evaluates to `adjacency s t`.
`True` means the directed edge `s → t` exists; `False` means it does
not. The graph does not require `Finite q` or `DecEq q` at construction.
The following public, proof-carrying data define actual walks and
cycles, rather than treating a word of proposed vertices as edges:

```ken
pub data Walk (q : Type) (g : Graph q) (s : q) : q → Type where {
  WalkHere : Walk q g s s;
  WalkStep : (u : q) → (v : q) →
    Equal Bool (edge q g u v) True →
    Walk q g s u → Walk q g s v
}
export WalkHere, WalkStep

pub data Cycle (q : Type) (g : Graph q) : Type where {
  MkCycle : (s : q) → (next : q) →
    Equal Bool (edge q g s next) True →
    Walk q g next s → Cycle q g
}
export MkCycle

pub data ReachWitness
  (q : Type) (g : Graph q) (s : q) (target : q → Bool) : Type where {
  MkReach : (t : q) → Equal Bool (target t) True → Walk q g s t →
    ReachWitness q g s target
}
export MkReach
```

`WalkHere` supplies the **zero-edge** walk, so every vertex reaches
itself. `WalkStep` extends a walk at its destination only after a
checked proof of the new edge. A `Cycle` contains a real first edge
and a return walk to its start: even a self-loop has at least one
edge, while a zero-edge `WalkHere` alone is **not** a cycle. The
cycle may revisit vertices; simplicity, shortestness, and a chosen
start are not promised. A reach witness carries both a target hit
and a genuine walk to that vertex. `Walk`, `Cycle`, and
`ReachWitness` are `Type`-sorted evidence; their `Equal Bool` fields
are checked `Omega` propositions, not permission to invent an edge.

### 1.2 Deciding reachability without a second fixed point

The graph reuses `Data.Finite.Finite` and the **landed**
`Algorithm.FormalLanguages.Reachability` decision from §61 §2. The
following are its public operations and checked laws:

```ken
pub fn graph_reachable
  (q : Type) (fq : Finite q) (g : Graph q) (s : q)
  (target : q → Bool) : Bool

pub fn graph_find_walk
  (q : Type) (fq : Finite q) (g : Graph q) (s : q)
  (target : q → Bool) : Option (ReachWitness q g s target)

pub theorem graph_reachable_complete
  (q : Type) (fq : Finite q) (g : Graph q) (s : q) (t : q)
  (target : q → Bool) (walk : Walk q g s t) :
  Equal Bool (target t) True →
  Equal Bool (graph_reachable q fq g s target) True

pub theorem graph_find_walk_some
  (q : Type) (fq : Finite q) (g : Graph q) (s : q)
  (target : q → Bool) :
  Equal Bool (graph_reachable q fq g s target) True →
  Equal Bool
    (is_some (ReachWitness q g s target)
      (graph_find_walk q fq g s target))
    True
```

The decision is **reflexive-transitive**: a target hit at `s` succeeds
by `WalkHere`, and a sequence of true edges extends it. `True` means a
finite walk from `s` ends at some `t` where `target t = True`;
`False` means no such walk exists. `is_some` is the public
`Data.Sums.Combinators` operation; it does not define a new graph
presence test. `graph_find_walk` returns `Some` with precisely that
checked endpoint-and-walk evidence when the
Boolean decision is `True`; a `Some` gives a real path, never just a
Boolean claim or an unchecked word. `None` means no target walk. The
first law supplies completeness from **any** such walk, regardless of
length. The second ensures an affirmative decision produces a `Some`;
construction of `ReachWitness` supplies soundness of its payload.
Neither operation asks for `DecEq q`: a caller's `target : q → Bool`
determines what a target means. A query for a particular vertex uses
a separately supplied `DecEq q` to construct such a predicate.

The CAT implementation **must reuse** the §61 §2 fixed point, not
copy it. Its private DFA encoding has state and alphabet `q`, initial
state `s`, and a transition that moves from `u` to letter `v` when
`edge g u v` is `True`, otherwise stays at `u`. The same `fq` certifies
states and letters, and `graph_reachable` is exactly the landed
`reachable q q fq fq` on that encoding and caller's target. A word
returned by the underlying `find_word` may include letters that
**stutter on absent edges**. It is not a public graph-path witness:
the implementation constructs a `Walk`, discarding those stutters,
and checks the target before forming `MkReach`. Both the walk and the
order/cycle development checked at Architect D0 without an `Axiom`;
that feasibility evidence does not mean the CAT package or this
conformance seed has been executed. No new fixed-point search,
second semantic notion of reachability, or §61 §2 law change belongs
in this contract.

### 1.3 Complete dependency order or a real cycle

The public `Core.Classes.LawfulClasses.DecEq q` dictionary is required
**here** for comparing vertices in a list and deduplicating a
`Finite q` certificate that may repeat them. It is
not retroactively required by the graph, walks, or predicate
reachability. These five public predicates fix the meaning of the
ordered-vertex certificate:

```ken
pub fn contains (q : Type) (d : DecEq q) (x : q) (xs : List q) : Bool
pub fn before
  (q : Type) (d : DecEq q) (x : q) (y : q) (xs : List q) : Bool
pub fn no_duplicates (q : Type) (d : DecEq q) (xs : List q) : Bool
pub fn all_vertices (q : Type) (d : DecEq q) (xs : List q) : Omega
pub fn all_edges_forward
  (q : Type) (d : DecEq q) (g : Graph q) (xs : List q) : Omega
```

`contains d x xs` scans `xs` with `d.eq x` and is `True` exactly when
some list entry is equal to `x`. `before d x y xs` scans for the first
entry equal to **either** `x` or `y`: it returns `True` exactly when
that entry equals `x` but not `y` and some entry equal to `y` occurs
later in the list. It returns `False` if `y` occurs first, either
vertex is absent, or `x = y`, even if a later occurrence of `y`
follows `x`. For `q = Bool`, `d = DecEq_instance_Bool` gives
`before d True False [False, True, False] = False`; an earlier
`False` is not erased by a later one.
`no_duplicates d xs` rejects any repeated vertex according to
`d.eq`. These are ordinary transparent Boolean list scans, not a
new primitive. The two proposition-valued predicates are fixed by:

```ken
all_vertices q d xs =
  (x : q) → Equal Bool (contains q d x xs) True

all_edges_forward q d g xs =
  (x : q) → (y : q) →
    Equal Bool (edge q g x y) True →
    Equal Bool (before q d x y xs) True
```

In particular, `all_vertices` quantifies over **every vertex**,
including one missed by an enumeration in a faulty implementation.
The certificate forbids duplicates and requires every edge to point
forward in the list:

```ken
pub data TopoOrder (q : Type) (d : DecEq q) (g : Graph q) : Type where {
  MkTopoOrder : (xs : List q) →
    Equal Bool (no_duplicates q d xs) True →
    all_vertices q d xs →
    all_edges_forward q d g xs →
    TopoOrder q d g
}
export MkTopoOrder

pub fn ordered_vertices
  (q : Type) (d : DecEq q) (g : Graph q)
  (order : TopoOrder q d g) : List q

pub theorem ordered_complete
  (q : Type) (d : DecEq q) (g : Graph q)
  (order : TopoOrder q d g) :
  all_vertices q d (ordered_vertices q d g order)

pub theorem ordered_unique
  (q : Type) (d : DecEq q) (g : Graph q)
  (order : TopoOrder q d g) :
  Equal Bool (no_duplicates q d (ordered_vertices q d g order)) True

pub theorem ordered_forward
  (q : Type) (d : DecEq q) (g : Graph q)
  (order : TopoOrder q d g) :
  all_edges_forward q d g (ordered_vertices q d g order)
```

`ordered_vertices` projects `xs`; the three theorems project the
checked fields, rather than inferring coverage from a count or an
absence of duplicate entries. A complete order of an empty carrier
is `Nil` and has no cycle. No declaration prescribes the ordering of
unrelated vertices or a canonical representative for duplicate
finite-certificate entries.

The result is an ordinary **Type-level tagged choice**, not
`Core.Logic.Or`: that `Or` accepts `Omega` parameters, whereas
`TopoOrder` and `Cycle` carry relevant `Type` data. The landed
`Data.Sums.Combinators` source defines `Either` without `pub`, so it
is not an importable public sum. The one package-local result has
exactly these two public constructors:

```ken
pub data OrderOrCycle (q : Type) (d : DecEq q) (g : Graph q) : Type where {
  HasOrder : TopoOrder q d g → OrderOrCycle q d g;
  HasCycle : Cycle q g → OrderOrCycle q d g
}
export HasOrder, HasCycle

pub fn dependency_order_or_cycle
  (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) :
  OrderOrCycle q d g
```

The total operation returns either an order satisfying all three
certificate fields or a cycle whose first edge and return walk are
real. On a cycle hit, the result is `HasCycle`; with no hit, it returns
`HasOrder`. A finite search considers certified vertex pairs for an
edge `v → u` with a walk `u →* v`. Its no-cycle branch supplies a
checked condition on **all** pairs via `Finite.covers`, including
entries omitted by a faulty enumeration. In that branch, every edge
strictly increases the number of vertices able to reach its
destination. Deduplicate `elements fq`, rank each vertex by that
ancestor count, and use the landed `Data.Collections.Derived.sort`
with the total Nat comparator. The checked sort-permutation law
carries complete and unique coverage to the result; its sorted law
and strict rank inequality force each edge forward. Duplicate
entries in `Finite q` neither duplicate output vertices nor weaken
the argument. This is the checked D0 derivation, not a shortest-path
algorithm and not a requirement to freeze which equally ranked
vertices appear first. No second reachability fixed point or
unproved `Ord q` instance is introduced.

Two more public **proved** laws connect the Boolean membership scan
to the generic Ω membership in `Data.Collections.Derived`:

```ken
pub theorem contains_sound
  (q : Type) (d : DecEq q) (x : q) (xs : List q) :
  Equal Bool (contains q d x xs) True → list_elem q x xs

pub theorem contains_complete
  (q : Type) (d : DecEq q) (x : q) (xs : List q) :
  list_elem q x xs → Equal Bool (contains q d x xs) True
```

The proof of `contains_sound` uses `d.sound`; the other direction uses
`d.complete` and eliminates truncated `list_elem` only into an
`Omega` proposition. No `Eq`-by-spelling or assumption about
certificate uniqueness enters either law.

### 1.4 Trust and limits

For `q : Type` at level zero, `Graph q`, `Walk`, `Cycle`,
`ReachWitness`, `TopoOrder`, and `OrderOrCycle` are ordinary `Type`
data. `Equal Bool`, `list_elem`, and the two universally quantified
order predicates are `Omega_0`: the Π over a level-zero vertex takes
the predicative maximum with its `Omega_0` codomain. The genuine
edge, walk, coverage, and order claims are checked proof arguments;
calling a Boolean predicate is not itself a proof. Every public
`theorem` in this section requires a kernel-checked proof body;
`Axiom`, a postulate, an open obligation, a new primitive, or a new
`trusted_base()` entry cannot substitute for one. The inductive
constructors carry the cycle and order guarantees in their types.
The D0 scratch checked with rc=0 and both relevant wrong-branch
mutations kernel-rejected; these are feasibility measurements, not
CAT-delivery, acceptance-test, or CI results.

Strongly connected components, shortest paths, weighted edges, a
successor-list adaptor, and maximal or lexicographically least
orders remain outside §1. The two `OrderOrCycle` outcomes are
**exclusive**: §2 proves that a `Cycle q g` refutes every `TopoOrder q d g`.
The refutation uses only the order's `all_edges_forward` field, not its
coverage or uniqueness fields. The result still never presents a
missing edge as a cycle witness or a non-covering list as a topological
order. These exclusions do not change the existing `Data.Finite.Finite`,
Dfa, or formal-languages reachability contracts.

## 2. A cycle refutes every dependency order

The following three public laws add checked proof bodies to
`Algorithm.Graphs.Dependency`; they are not axioms. `before` is the
§1.3 Boolean scan. Its irreflexivity and transitivity hold for every
list and any `d : DecEq q`, with **no** premise of list uniqueness,
vertex coverage or `d.sound`/`d.complete`:

```ken
pub theorem before_irreflexive
  (q : Type) (d : DecEq q) (x : q) (xs : List q) :
  Equal Bool (before q d x x xs) False

pub theorem before_transitive
  (q : Type) (d : DecEq q) (x : q) (y : q) (z : q)
  (xs : List q) :
  Equal Bool (before q d x y xs) True →
  Equal Bool (before q d y z xs) True →
  Equal Bool (before q d x z xs) True
```

These laws are about the scan's ordering decisions, not a claim that
`d.eq` decides equality correctly without its dictionary laws. Each
occurrence of a query is compared through the same `d.eq` function.
With an order's forward-edge field, the first edge of a cycle puts its
start before the next vertex; transitivity carries this fact along
the return walk and would put the start before itself. Irreflexivity
makes that impossible. Even a self-loop has a first edge, so its
return walk may be `WalkHere` without weakening the refutation:

```ken
pub theorem cycle_refutes_order
  (q : Type) (d : DecEq q) (g : Graph q) :
  TopoOrder q d g → Cycle q g → Bottom
```

The `Bottom` here is the existing empty type used by §1's private
order proofs. A client with both evidence values eliminates their
contradiction with `cycle_refutes_order`; `HasCycle` thus excludes an
order for that same graph and `d`. This is stronger than merely
reporting whichever constructor the total operation chose. The
proof needs only `all_edges_forward`, even though a `TopoOrder` also
carries checked coverage and uniqueness. The private `walk_before`,
`before_contains_later`, and Boolean step lemmas support the public
proofs without adding further public laws. Their Boolean case splits
reuse the catalog's existing private `before_step` helper; no second
scan helper is introduced.

The Architect's generic D0 client on base `55d1ab578` checked with
rc 0 and no new `Axiom`. Five independent mutations, including a
false reflexive order claim and an invalid cycle-edge proof, were
kernel-rejected. The §2 seed is authored in this WP; its positive
and refused blocks were exercised separately as scratch clients, not
by a shipped harness or CI. Those checks do not establish a measured
landed `trusted_base()` delta. Reachability, finite enumeration, and §1's
choice behavior remain unchanged; the deferred graph operations in
§1.4 remain outside this section.

## 3. Walk composition and order along a walk

The same `Algorithm.Graphs.Dependency` package gains a public operation
for joining genuine walks. It introduces neither a new graph carrier nor
an adjacency decision. Its arguments name the start `s`, shared endpoint
`t`, and final endpoint `u` in path order, followed by the two walks in
that same order:

```ken
pub fn walk_append
  (q : Type) (g : Graph q) (s : q) (t : q) (u : q)
  (first : Walk q g s t) (second : Walk q g t u) :
  Walk q g s u
```

`walk_append` recurses on the **second** walk, which was built by
appending edges at its destination. If `second` is `WalkHere`, the
result is `first`. If it is `WalkStep prev end e prefix`, the result
is `WalkStep q g s prev end e` applied to
`walk_append q g s t prev first prefix`. In particular, the last
checked edge of the second walk remains the last checked edge of the
result; no list of proposed vertices is passed off as edge evidence.
Right `WalkHere` identity holds by computation, even for an open
`first : Walk q g s t`:
`walk_append q g s t t first (WalkHere q g t)` reduces to `first`.
Left `WalkHere` identity does **not** hold by computation on an open
second walk. Section 4 states a checked left-unit law and an
associativity law; neither is supplied by reduction on open walks.
No public right-unit theorem is added for an equality already supplied
by reduction.

A topological order places the start of every walk with a **first
edge** before its end. The nonempty shape is explicit rather than a
new predicate: `first` checks `s → next`, and `rest` walks from
`next` to `t`. The public checked law has exactly this type:

```ken
pub theorem ordered_walk_forward
  (q : Type) (d : DecEq q) (g : Graph q)
  (order : TopoOrder q d g)
  (s : q) (next : q) (t : q)
  (first : Equal Bool (edge q g s next) True)
  (rest : Walk q g next t) :
  Equal Bool
    (before q d s t (ordered_vertices q d g order)) True
```

The order's `all_edges_forward` field puts `s` before `next`;
transitivity of `before` carries this direction along `rest`. If
`rest` is `WalkHere`, this is the one-edge case, not a claim that a
zero-edge walk puts a vertex before itself. The proof reuses §2's
private `walk_before` as a transport lemma over the projected order
and its forward-edge field. It does **not** export `walk_before`,
change §2's `cycle_refutes_order`, require a separate list-coverage or
uniqueness premise, or add a new equality or graph primitive. Every
public theorem here must have a checked body without `Axiom`, a
postulate, or a new `trusted_base()` entry.

The Architect's AC-0 development on base `10b1ec623` checked the
`walk_append` definition and `ordered_walk_forward` proof with rc 0
and no `Axiom`. Its closed three-vertex chain clients accepted the
composed two-edge walk and forward order, while a reversed-order
claim on the same walk was refused; a false first-edge claim and a
client import of private `walk_before` were also refused. Those were
scratch checks. The catalog now exports both §3 names with checked
bodies; a package-owned test root-loads them, checks both positive
seed cases and the same-input forward-order control, and refuses the
isolated reversed-order proposition. It measures exact trusted-base
identities before and after loading the package. The unchanged census
row passes the targeted strict-resolution suite with zero D0 residuals.
These are package-test measurements, not official conformance-runner
execution, CI, publication, landing, or a landed trust measurement.
Section 1's reachability and finite certificates, §2's three laws,
and the deferred scope in §1.4 are unchanged.

## 4. Left unit and associativity of walk composition

The same `Algorithm.Graphs.Dependency` package proves that a zero-edge
walk at the start is a **left unit** of `walk_append` for every walk:

```ken
pub theorem walk_append_here_left
      (q : Type) (g : Graph q) (s : q) (u : q) (walk : Walk q g s u)
    : Equal (Walk q g s u) (walk_append q g s s u (WalkHere q g s) walk) walk
```

The equality is between walks, not only their endpoints. The law is
unconditional: it has no `Finite q`, `DecEq q`, or order premise. It
requires induction on `walk`, since `walk_append` recurses on its
second argument. In the `WalkHere` case, reduction closes the goal (`Proved` in the
checked D0); in a `WalkStep` case, the induction hypothesis is carried
through the same checked edge and prefix by congruence. A generic law body checks
this open-walk property; a closed example alone would not establish it.

The operation also **associates** without changing edge order. The
left side groups `first` and `second` before appending `third`; the
right side groups `second` and `third` before appending to `first`:

```ken
pub theorem walk_append_assoc
      (q : Type)
      (g : Graph q)
      (s : q)
      (t : q)
      (u : q)
      (v : q)
      (first : Walk q g s t)
      (second : Walk q g t u)
      (third : Walk q g u v)
    : Equal
        (Walk q g s v)
        (walk_append q g s u v (walk_append q g s t u first second) third)
        (walk_append q g s t v first (walk_append q g t u v second third))
```

Induction on `third` establishes this equality at every start and
intermediate endpoint. A `WalkHere` third operand leaves a reflexive
equality of stuck walk terms (`Refl` in the checked D0); in a
`WalkStep` case, congruence through the final `WalkStep` transports
the induction hypothesis without deleting or permuting an edge. No
new public helper or private proof helper is required. Neither theorem
changes the definition of `Walk`,
`walk_append`, or the existing §1–3 laws. In particular, right
`WalkHere` remains an **unexported reduction**, not a third public
unit law. These statements use level-zero `Walk` data in `Type` and
its checked `Equal` proposition at `Omega_0`; they do not introduce
an equality primitive or a new source of trust.

The Architect's isolated AC-0 development on landed base `d4f2b202c`
checked the two generic bodies and a separate generic client with rc 0,
no `Axiom`, Transparent package-owned theorems and unchanged exact
`trusted_base()` identities (114 → 114). On open inputs, `Refl` was
refused for both laws: the claims are not mere definitional equality.
The corresponding closed §4 seed uses a four-vertex diamond, exercises
`WalkHere` in each of the three associativity positions, and contrasts
two genuinely different routes with a same-input accepted route. That
D0 measurement predates the package delivery. The catalog now exports
both checked laws, its public-law count is thirteen, and a package-owned
test root-loads both names and exercises the §4 seed's accepted client
and isolated refused route. This is a targeted package-test observation,
not official conformance-runner execution, CI, publication, landing, or
a landed trust measurement.

## 5. Reachability carries back along a walk

> **Section 5 status: DRAFT v0
> (SPEC-GRAPHS-REACHABILITY-ALONG-WALK).** The Architect's isolated D0
> checked the generic proof on `454adf947` without a new `Axiom` or
> trusted GlobalId. The checked catalog export and targeted package
> test are now on main. That test root-loads the generic client and
> accepted §5 seed, rejects the isolated false claim, and measures no
> local trust delta; it is not official conformance or landed trust.

`Algorithm.Graphs.Dependency` must export this Transparent checked law,
with its public name, argument order and result type exactly as follows:

```ken
pub theorem graph_reachable_along_walk
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (t : q)
      (target : q → Bool)
      (walk : Walk q g s t)
    : Equal Bool (graph_reachable q fq g t target) True
      → Equal Bool (graph_reachable q fq g s target) True
```

The `walk` is a **data argument**, not a second premise. The single
premise says that `t` reaches a vertex satisfying `target`; the result
says the same of `s`. For `walk = WalkHere`, `s` and `t` coincide, so
the law is the identity on that premise. For a nonempty walk the
conclusion holds regardless of its length or how the graph's finite
vertex certificate enumerates vertices. This law complements §1.2's
`graph_reachable_complete`: that theorem consumes a walk from the
start to an already-targeted endpoint and a checked target hit;
this theorem consumes a walk to a vertex **from which** some target
is reachable. Neither reverses the direction of graph edges.

The converse is false. A walk from `s` to `t` and reachability from
`s` need not imply reachability from `t`. For instance, on the
one-way chain `V0 → V1 → V2`, take `s = V0`, `t = V2`, the composed
two-edge walk, and the target predicate "is `V0`": `V0` reaches
itself by `WalkHere`, but `V2` cannot get back to `V0`. The seed's
independent closed value checks confirm this asymmetry, and its
isolated false claim refuses reachability from `V2` to `V0`.
Neither a closed instance nor the false-converse refusal proves
the generic forward law.

The checked proof reuses the **existing private** `require_some` to
extract a `ReachWitness q g t target` from §1.2's
`graph_find_walk_some` result. The witness carries a walk from `t`
to a target vertex `u`; §3's `walk_append` joins it to `walk`, then
§1.2's `graph_reachable_complete` gives the result at `s`. This
adds **no new private helper** and exports none of the existing
private `require_some`, `walk_reachable`, or `edge_reach_trans`.
All §1–§4 operations and laws remain unchanged. There is no new
search, graph carrier, axiom, primitive, kernel rule, surface form,
or trust entry.

The Architect's D0 additionally checked the generic client including
the `WalkHere` case and a three-vertex seed with independent closed
`Proved` value controls. The sole proposed seed refusal, an end-to-start
reachability claim on that chain, was kernel-rejected with
`TypeMismatch` after the whole accepted client; an accepted
same-shape `Proved` control and a checked `False` result isolate the
false conclusion. Those earlier checks used an isolated proposed implementation. The
landed catalog's package test checks the §5 seed against its export;
neither observation is official conformance or landed trust.

## 6. Reachability is monotone in the target predicate

> **Section 6 status: DRAFT v0
> (SPEC-GRAPHS-REACHABILITY-TARGET-MONOTONE).** Architect's isolated
> D0 on `abafe3963` checked the generic proof and an independent client,
> with no new `Axiom`, `ken check` and `ken fmt --check` rc 0, and equal
> scratch `trusted_base()` GlobalId sets (114 → 114). The earlier
> spec-and-seed candidate did not deliver the §6 catalog export. The
> separate Foundation candidate exports the checked law, root-loads it,
> checks the complete accepted seed and refuses its isolated converse
> in a package-owned test. Those are candidate-local checks, not official
> conformance-runner execution, CI, publication, landing or landed trust.

`Algorithm.Graphs.Dependency` must export this public Transparent law
immediately after `graph_reachable_along_walk`. The pointwise
`included` proof is the **sole** premise: every vertex satisfying
`target` also satisfies `wider`. Its conclusion takes affirmative
reachability for `target` at `s` to affirmative reachability for
`wider` at the same `s`, `g`, and `fq`.

```ken
pub theorem graph_reachable_target_monotone
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (target : q → Bool)
      (wider : q → Bool)
      (included : (v : q) → Equal Bool (target v) True → Equal Bool (wider v) True)
    : Equal Bool (graph_reachable q fq g s target) True
      → Equal Bool (graph_reachable q fq g s wider) True
```

The input order is `q`, `fq`, `g`, `s`, `target`, `wider`,
`included`, then the reachability hypothesis as an arrow. The
pointwise proof uses only public names and the same checked
`Equal Bool (target v) True` hit form carried by `ReachWitness`.
No `DecEq q`, nonempty-walk premise, strict-inclusion premise, or
extra graph assumption is needed. The law holds when the two targets
are equal, when the start itself satisfies the target, and when a
nonempty walk reaches it. It does **not** state the converse:
reachability of a wider target need not imply reachability of its
narrower subset.

The proof reuses §1.2's `graph_find_walk_some` and private
`require_some` to obtain a `ReachWitness` for the narrower target.
Its checked target hit is transported through `included` at the
witness endpoint; §1.2's `graph_reachable_complete` then establishes
the wider result along the same genuine walk. No new helper, search,
operation, graph carrier, kernel rule, surface feature, axiom, or
trust entry is required. `require_some`, `walk_reachable`, and
`find_walk_selected` remain private. All §1–§5 operations and laws
are unchanged.

Architect's D0 accepted both an independent generic client and a
closed three-vertex one-way-chain client. The narrower predicate
selects `V1`; the wider one selects `V1` and `V2`. From `V0`, both
reachability decisions check as `True`, and the law applies across a
real edge. From `V2`, the wider predicate is `True` while the narrower
predicate is `False`; an isolated false-converse claim is rejected
after the same accepted prefix. These finite controls discriminate
the direction but do not prove the quantified law. The D0's checked
proof and seed client were scratch evidence, not a §6 catalog delivery
or official conformance result. The separate Foundation candidate now
exports the checked law; its package-owned test checks the complete
accepted seed and isolated false converse. Neither candidate-local
checking nor the earlier D0 establishes official conformance-runner
execution, CI, publication, landing or landed trust.

## 7. Reachability is monotone under edge inclusion

> **Section 7 status: DRAFT v0
> (SPEC-GRAPHS-REACHABILITY-GRAPH-MONOTONE).** Architect's isolated D0
> on `944cabd38344c9118f50692b510ac57da7ec8bf8` checked the generic
> proof and independent client with `ken check` and `ken fmt --check` rc 0,
> no `Axiom`, and equal scratch `trusted_base()` identity sets (114 → 114).
> This assembled candidate adds the catalog export, the conformance seed and
> a package-owned test; it does not establish official conformance execution,
> CI, publication, landing, or landed trust.

`Algorithm.Graphs.Dependency` must export the following public Transparent law
immediately after `graph_reachable_target_monotone`. The pointwise `included`
proof is the sole premise on the graphs: each true edge of `g` is also a true
edge of `h`. The final arrow takes affirmative reachability from `s` to the
same `target` in `g` and yields affirmative reachability in `h` at the same
`fq`, `s`, and `target`.

```ken
pub theorem graph_reachable_graph_monotone
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (s : q)
      (target : q → Bool)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q g u v)
        True
        → Equal
        Bool
        (edge q h u v)
        True)
    : Equal Bool (graph_reachable q fq g s target) True
      → Equal Bool (graph_reachable q fq h s target) True
```

The inputs occur in the order `q`, `fq`, `g`, `h`, `s`, `target`,
`included`, then the reachability hypothesis. No `DecEq q`, strict
inclusion, new search, target inclusion, or separate finite certificate
for `h` is required. In particular, the result includes the same-graph
case. It does not state the converse: an edge added to `h` may make a
previously unreachable target reachable.

The proof uses §1.2's `graph_find_walk_some` and private `require_some` to
extract a `ReachWitness` in `g`. A new **private** `walk_lift` recursively
rebuilds that witness walk in `h`: `WalkHere` stays at the same vertex,
and each `WalkStep` gets its checked `h` edge from `included` applied to
the corresponding checked `g` edge. The target-hit proof is unchanged;
§1.2's `graph_reachable_complete` applies to the lifted walk. `walk_lift`
is not a public operation, and `require_some` and `walk_reachable` remain
private. All §1–§6 operation and law types are unchanged. No new graph
carrier, axiom, kernel or surface rule, or trusted-base entry is needed.

The fixed §7 conformance seed path is
`conformance/stdlib/graphs/seed-reachability-graph-monotone.md`. Its
three-vertex `chain` has the genuine two-edge walk V0 → V1 → V2;
`looped` adds only V2 → V0. From V0, both graphs reach target V2.
Independent closed `Proved` controls check both reachability values,
the missing and added edge, and that V0 is not already a target. A
separate law application transports affirmative reachability in `chain`
to `looped` using pointwise edge inclusion. From V2, `looped` reaches
V0 but `chain` does not; an isolated `seed_neg` claiming the converse
is refused at its own `Proved` after the complete accepted prefix.
The inclusion proof uses `λe. Proved` for true-edge arms and
`λe. absurd e` for false-edge arms. The Architect measured that all
seven closed Bool rows refuse `Refl`; their proof form is `Proved`.
These finite cases discriminate direction but do not prove the generic
law. The D0's checked development is scratch evidence, not catalog
delivery, official conformance, CI, publication, landing, or landed trust.

## 8. Reverse a directed graph and its walks

> **Section 8 status: DRAFT v0
> (SPEC-GRAPHS-REVERSE-REACHABILITY).** Architect's isolated AC-0 on
> `77d13c94b22f7b9f7886edf610d8a7c3b6db31b9` checked the four
> generic forms and seed controls with rc 0, no `Axiom`, and unchanged
> scratch `trusted_base()` identities (114 → 114). All four checked
> catalog forms, the package-owned test and the authored
> `conformance/stdlib/graphs/seed-reachability-reverse.md` are now on
> main. The named test previously passed 2/2 with reported
> candidate-local trusted identities 114 → 114; CV statically checked
> the seed but did not run it as Ken or through the official runner.
> `cat_graphs_dependency` timed out without a verdict. Neither D0 nor
> those earlier candidate-local results establish official conformance
> execution or a measured landed trust result.

`Algorithm.Graphs.Dependency` must export the following four public
Transparent forms, in this order, immediately after
`graph_reachable_graph_monotone` and before `contains`. Their checked
signatures are:

```ken
pub fn graph_reverse (q : Type) (g : Graph q) : Graph q

pub theorem graph_reverse_edge
      (q : Type) (g : Graph q) (s : q) (t : q)
    : Equal Bool (edge q (graph_reverse q g) s t) (edge q g t s)

pub fn walk_reverse
      (q : Type) (g : Graph q) (s : q) (t : q) (walk : Walk q g s t)
    : Walk q (graph_reverse q g) t s

pub theorem graph_reachable_reverse
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (t : q)
      (target : q → Bool)
      (walk : Walk q g s t)
    : Equal Bool (target s) True
      → Equal Bool (graph_reachable q fq (graph_reverse q g) t target) True
```

`graph_reverse q g` flips the directed adjacency without changing the
carrier: its edge from `s` to `t` is `edge q g t s`. The public
`graph_reverse_edge` law states this equation as `Equal Bool`, closed by
`Refl`; callers need not inspect the reversed graph's representation.
Neither construction nor the edge law requires `Finite q` or `DecEq q`.

`walk_reverse` is a public **function returning `Walk` data**, not a
proposition about a walk. A `WalkHere` reverses to `WalkHere`; a
`WalkStep` from `prev` to `end` uses its edge proof as the first edge
from `end` to `prev` in the reversed graph, prepended to the recursively
reversed prefix. The existing `walk_prepend` helper stays private;
the same definitional edge flip that closes `graph_reverse_edge` by
`Refl` lets the existing checked edge proof serve the reversed step.
No new helper or alternative graph carrier is introduced.

`graph_reachable_reverse` consumes the supplied walk from `s` to `t`;
its **only** remaining premise is `Equal Bool (target s) True`. The
reversed walk starts at `t` and ends at `s`, so §1.2's existing public
`graph_reachable_complete` yields affirmative reachability from `t` in
`graph_reverse q g`, under the same `fq` and `target`. A walk is an
argument, not an additional propositional premise. There is no claim
that `s` is reachable from `t` in the original directed graph; reversing
only the walk or only the target would not establish this result. All
§§1–7 operation and law types remain unchanged, and no `Axiom`, kernel,
surface change or second fixed-point search is needed.

The authored §8 seed is
`conformance/stdlib/graphs/seed-reachability-reverse.md`. Its accepted
client constructs a two-edge walk V0 → V1 → V2 and states that its
reverse makes V2 reach target V0 in the reversed graph. An accepted
reversed-graph value control accompanies the isolated refusal of the
same reachability claim on the forward chain, where no edge leaves V2.
CV statically checked the seed but did not run it as Ken or through the
official conformance runner. Seed authorship and static checks are not
candidate QA or a conformance-execution result.

## 9. Reversal of a composed walk

> **Section 9 status: DRAFT v0
> (SPEC-GRAPHS-WALK-REVERSE-APPEND).** Architect AC-0 on exact base
> `29511b74f` checked the generic theorem and private helper with
> `ken check` and `ken fmt --check` rc 0, no added `Axiom`, and equal
> scratch `trusted_base()` identity sets 114 → 114. This is isolated
> design evidence, not a candidate catalog check or landed trust
> result. The historical spec-only child added no §9 catalog law,
> package test or CV seed. This assembled candidate contains the
> checked catalog law, package-owned test and CV-authored seed. The
> seed remains authored but not Ken-checked or run through the official
> conformance runner. Neither scratch AC-0 nor candidate-local tests
> establish an official conformance run, CI, publication, landing or a measured
> landed-trust result.

`Algorithm.Graphs.Dependency` must export one public Transparent law
immediately after `graph_reachable_reverse` and before `contains`.
Its arguments follow §3's `walk_append`: a graph, start `s`, joining
vertex `t`, end `u`, and the two walks in forward order. Its checked
public type has no additional premise:

```ken
pub theorem walk_reverse_append
      (q : Type)
      (g : Graph q)
      (s : q)
      (t : q)
      (u : q)
      (first : Walk q g s t)
      (second : Walk q g t u)
    : Equal
        (Walk q (graph_reverse q g) u s)
        (walk_reverse q g s u (walk_append q g s t u first second))
        (walk_append q (graph_reverse q g) u t s
          (walk_reverse q g t u second)
          (walk_reverse q g s t first))
```

Both sides are **walk data** in the reversed graph from `u` to `s`:
reversal of a joined forward walk equals the join of its reversed
parts in the **opposite** order. Equality here is between the walks,
not merely their endpoints or their reachability results. The law
holds for arbitrary `q`, `g` and walks, including a zero-edge part;
it needs neither `Finite q`, `DecEq q` nor an edge proposition beyond
the checked edges already carried by `first` and `second`.

The generic proof inducts on the written `second` walk, as §3's
`walk_append` does. In the `WalkHere` case, the symmetric direction
of §4's public `walk_append_here_left` in the **reversed** graph
closes the goal. In a `WalkStep` case, §8's `walk_reverse` prepends
the reversed final edge. `cong` lifts the induction hypothesis under
the existing private `walk_prepend`; `trans` then uses a new private
`walk_prepend_append` lemma to commute that prepend across the
reversed append. The helper itself inducts on its written back walk;
it belongs immediately after `walk_prepend` and before
`walk_step_selected`. Neither helper is exported. The original edge
proof converts to the reversed-edge requirement by §8's definitional
flip; no new edge lemma, premise, kernel form, surface rule or source
of trust is required. All §1–§8 public operation and law types stay
unchanged.

The CV-authored seed in this assembled candidate uses a three-vertex
chain **with a V0 → V2 shortcut**, not the chain alone: the reversed
graph then has two distinct walks from V2 to V0, one through V1 and
one direct. On the composed V0 → V1 → V2 walk, the accepted law and
a closed equality of its reversed result with the route through V1
form the positive control. An isolated equality with the direct shortcut walk must be
refused at its own `Refl`, paired with an accepted same-form `Refl`
claim for the route through V1. `Proved` is refused even for a true
closed `Walk` equality, so it cannot discriminate this false walk
claim; edge proofs inside `WalkStep` instead use `Proved` for their
`Equal Bool` claims. A well-typed direct walk does not become equal to a different
same-endpoint walk by this law. These closed observations delimit the
contract but do not replace its generic checked proof. The historical
spec-only child authored no seed; the assembled candidate contains the
CV-authored seed, which remains unexecuted.

## 10. Reversing a graph and its walks twice

> **Section 10 status: DRAFT v0
> (SPEC-GRAPHS-REVERSE-INVOLUTION).** Architect AC-0 on landed base
> `b46d344f0` checked both proposed public proofs and their three
> private lemmas in scratch with no `Axiom` and equal `trusted_base()`
> identity sets 114 → 114. The historical Spec-only child `f08893523`
> stated the public types but did not add catalog laws, a package test
> or a CV seed. This assembled candidate includes both checked public
> laws, three private helpers, a corrected CV-authored seed and a
> package-owned test. Foundation QA reports that the named §10 test
> passed 3/3 at exact candidate `b17ea8ec` with candidate-local trusted
> identities 114 → 114; its checks include the accepted seed source
> blocks and the isolated false `Refl` refusal. Those package-test
> checks do not establish official conformance-runner execution, and
> none is claimed here. Neither scratch AC-0 nor candidate-local tests
> establish CI, publication, landing or measured landed trust.

### 10.1 Two public checked laws

`Algorithm.Graphs.Dependency` must export these two Transparent
checked theorems, in this order, immediately after
`walk_reverse_append` and before `contains`. Their public types are:

```ken
pub theorem graph_reverse_involutive
      (q : Type) (g : Graph q)
    : Equal (Graph q) (graph_reverse q (graph_reverse q g)) g

pub theorem walk_reverse_involutive
      (q : Type) (step : q → q → Bool) (s : q) (t : q) (walk : Walk q (MkGraph q step) s t)
    : Equal
        (Walk q (MkGraph q step) s t)
        (walk_reverse
          q
          (graph_reverse q (MkGraph q step))
          t
          s
          (walk_reverse q (MkGraph q step) s t walk))
        walk
```

The graph law holds for an arbitrary, including open, `g : Graph q`:
reversing its adjacency twice gives the original graph as a **proved**
`Equal (Graph q)`, not as a definitional equality for an open `g`.
The kernel has function and pair η, but no general η for `Graph`
data. At a written `MkGraph q step`, the twice-reversed graph is
definitionally equal to that graph by function η. The walk law is
therefore stated at **that matched representation**. Its conclusion
is equality of indexed `Walk` data, not merely equality of endpoints
or reachability, and requires no `Finite q`, `DecEq q`, nonempty-walk
condition or additional edge premise. Stating the result directly
at an open `g` without transport is ill-typed: its twice-reversed
walk belongs to `Walk q (graph_reverse q (graph_reverse q g)) s t`,
not `Walk q g s t` by conversion. Neither public law changes any
§1–§9 operation or law type.

### 10.2 Private proof boundary and client transport

The graph law matches on `g` and dispatches to the **private**
`graph_reverse_involutive_at q step`, whose `MkGraph` goal closes by
`Refl` using function η. A direct `Refl` in the elaborator's
`MkGraph` match arm does not supply that checked proof; the applied
private lemma does. The walk law matches on its written `walk`.
The `WalkHere` case uses private `walk_reverse_involutive_here`,
closed by `Proved` in the checked development rather than `Refl` for
that open goal. The `WalkStep` case uses private `walk_reverse_prepend` to commute
reversal across the unchanged private `walk_prepend`, then lifts the
induction hypothesis under `WalkStep` with `cong` and composes the
steps with `trans`.
These three new lemmas and the existing `walk_prepend` remain private;
the module gains no import, axiom, kernel or surface requirement.

A client needing an open-`g` walk result may match `g` to obtain
`MkGraph step`, apply `walk_reverse_involutive q step` in that arm,
and use `graph_reverse_involutive q g` to transport through a
**client-named** family mapping a graph `h` to `Walk q h s t`.
The transport form is derivable, not a third public theorem. The
family must be a named function: this parser refuses an inline `λ`
in a type position. A closed graph applies the public walk law with
`edge q g` as its `step`; the checked three-vertex chain client
applies it to its two-edge walk. No helper becomes public merely
because a client can perform this transport.

### 10.3 Closed discriminator and evidence limit

For a directed chain `V0 → V1 → V2` with no edge `V1 → V0`,
`graph_reverse Vertex3 chain` cannot equal `chain`: its edge between
`V0` and `V1` has the opposite direction. After a fresh accepted
client applying both laws to `chain` and its two-edge `chain_walk`,
the isolated one-reversal claim
`Equal (Graph Vertex3) (graph_reverse Vertex3 chain) chain` with
`Refl` must refuse at its own proof span. The same-form control
`Equal (Graph Vertex3)
  (graph_reverse Vertex3 (graph_reverse Vertex3 chain)) chain`
with `Refl` accepts on the same fixture. Architect's D0 measured
that `Proved` refuses both, so it cannot discriminate the false
claim. The closed twice-reversed `chain_walk` equality accepts
`Refl` while refusing `Proved`. These finite checks distinguish
one reversal from two; they do not replace the generic proofs or
establish official conformance-runner execution.

## 11. Reachability is transitive

> **Section 11 status: DRAFT v0
> (SPEC-GRAPHS-REACHABILITY-TRANS).** Architect AC-0
> `evt_bvjs9ftn3aw` checked the generic proof and client in isolated
> scratch on `84b15bb0984e7ba7218da33adf50118b07a7a271`:
> `ken check` and `ken fmt --check` rc 0, no added `Axiom`, and equal
> `trusted_base()` identity sets 114 → 114 across the ten-provider
> closure and `Dependency`. The relevant graph catalog, spec and
> conformance paths are unchanged at this Spec child's base
> `395b9cf3128d70a04bbbc3874b735d7b0f2a34c5`. Scratch results
> do not establish checks on this Spec-only child or an assembled
> candidate. They establish no official conformance-runner execution,
> CI, publication, landing or measured landed trust. CV owns the
> separate seed; Foundation owns the catalog export and package test.

`Algorithm.Graphs.Dependency` must export one public Transparent
checked theorem immediately after `graph_reachable_graph_monotone`
(§7) and before `graph_reverse`. Its public type is exactly:

```ken
pub theorem graph_reachable_trans
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq g s (d.eq t)) True
      → Equal Bool (graph_reachable q fq g t target) True
      → Equal Bool (graph_reachable q fq g s target) True
```

The first premise decides whether `s` reaches the particular vertex
`t`; the second decides whether `t` reaches `target`. The conclusion
carries the latter result back to `s`. The vertex predicate `d.eq t`
is the §1.2 query built from the supplied `DecEq q`, with `t` fixed
as its first argument. It requires no third premise, exported
`named` helper, new import or change in surface syntax. An inline
`λv. d.eq v t` in this theorem's type position is not parseable;
Architect's D0 measured `ParseError` for that form and checked
`d.eq t` instead. The orientation is material: the first leg's hit
at `u` is `d.eq t u = True`, which `d.sound t u` turns into
`Equal q t u`, then `sym` reverses for endpoint transport.

The generic proof extracts the first reachability witness with
`graph_find_walk_some` and the existing private `require_some`.
After the checked hit identifies its endpoint with `t`, the private
`walk_transport_end` moves that walk's endpoint to `t`. Section 5's
public `graph_reachable_along_walk` then carries the second premise
back along the walk. The witness is bound before its dependent match;
no helper, axiom, kernel form or surface rule is added. The existing
`require_some`, `walk_transport_end`, `named`,
`graph_reachable_refl` and `edge_reach_trans` stay private, and
`edge_reach_trans` is unchanged. No §1–§10 operation or law type
changes.

Reflexivity is derivable from the existing public API, not a second
export in this candidate: apply `graph_reachable_complete q fq g s s
(d.eq s)` to `WalkHere q g s` and `d.complete s s Refl` to obtain
`Equal Bool (graph_reachable q fq g s (d.eq s)) True`. Together with
`graph_reachable_trans`, this makes reachability to a vertex a
preorder. A client can use this derived reflexive base as the first
leg at `s` and compose it with any reachability from `s` to a target.

The separate CV seed is specified to use a one-way
`V0 → V1 → V2` chain: accepted first and second legs compose to
`V0` reaching “is `V2`”. The same-form `Proved` control accepts that
forward claim; the isolated `Proved` refusal claims `V2` reaches
“is `V0`” on the same chain. Architect's D0 measured the accepted
control and refused reverse claim; `Refl` refused both `Equal Bool`
forms, so it cannot distinguish these values. These closed rows do
not replace the generic checked proof or establish that the separate
seed was authored, run as Ken or executed through the official
conformance runner.

## 12. Reachability is antisymmetric under a dependency order

> **Section 12 status: DRAFT v0
> (SPEC-GRAPHS-REACHABILITY-ANTISYMMETRIC).** Architect AC-0
> `evt_5q2nv0x3cp63w` ruled from Foundation's isolated scratch D0
> on base `d39f2c2a7163a7a3c52f6cc79e5f31d5e88e37b6`. The
> scratch harness passed 2/2, with identical 114-element trusted
> `GlobalId` sets before and after, one existing `Axiom` before and
> after, and the prescribed named regressions green. These checks
> establish feasibility on the patched scratch tree, not a check
> of this Spec-only child or an assembled candidate. They establish
> no official conformance-runner execution, CI, publication, landing
> or measured landed trust. CV owns the separate seed; Foundation
> owns the catalog export and package test.

`Algorithm.Graphs.Dependency` must export one public Transparent
checked theorem after `ordered_walk_forward` (§3) and before
`OrderOrCycle` (§1.3). Its public type is exactly:

```ken
pub theorem graph_reachable_antisymmetric
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (order : TopoOrder q d g)
      (s : q)
      (t : q)
    : Equal Bool (graph_reachable q fq g s (d.eq t)) True
      → Equal Bool (graph_reachable q fq g t (d.eq s)) True
      → Equal q s t
```

The `TopoOrder q d g` and both reachability legs refer to the same
`g`. Each leg is a checked Boolean decision that its starting vertex
reaches the vertex named by the partially applied `d.eq`; neither
leg alone proves equality. With the order and both legs, the
endpoints coincide. No nonzero-path premise, new graph representation,
first-edge recovery operation or additional public law is required.
In particular, this law joins §11's reachability preorder with §1.3's
order certificate without treating reachability on an arbitrary
cyclic graph as antisymmetric.

The checked generic proof extracts the two reachability witnesses
with the existing `graph_find_walk_some` and private `require_some`,
then transports each witness endpoint through `d.sound` using private
`walk_transport_end`. The private `walks_antisymmetric` handles the
resulting walks: `WalkHere` gives equality directly; for a forward
`WalkStep`, append the return walk to the forward prefix to close a
`Cycle`, then apply the existing public `cycle_refutes_order` to the
supplied order. This uses the last-step shape of `Walk` without
recovering its first edge or invoking `ordered_walk_forward`. The
helper stays private, placed after `walk_transport_end` and before
`walk_lift`; no §1–§11 operation or law type, `Axiom`, kernel rule,
surface form or trusted assumption changes.

The separate closed seed builds a `TopoOrder` on a one-way chain
`V0 → V1 → V2`, using `Proved` for its order obligations and
`λe. absurd e` for impossible edges. It supplies the forward leg to
the public law and refutes a putative backward leg from `V1` to `V0`:
together those legs would equate the distinct vertices `V0` and `V1`.
An order-only refusal on the two-cycle `V0 ⇄ V1` sits next to the
law-row refusal on that same graph:
without the order-only row, the law-row refusal cannot be attributed
to the unconstructible order rather than to the law. The accepted
chain client is the same-form control. Architect's scratch D0 accepted
the chain with `Proved` and refused its `Refl` variant; `Refl` is not
a discriminator for these `Equal Bool` obligations. The two-cycle
refusals pin only refusal and the `KernelRejected` error class, never
the diagnostic string, which was truncated in the scratch log. Closed
rows do not replace the checked generic proof or establish that the
separate CV seed ran as Ken or through the official conformance runner.

## 13. An order survives removal of edges

> **Section 13 status: DRAFT v0
> (SPEC-GRAPHS-ORDER-EDGE-ANTITONE).** Architect AC-0
> `evt_55fe7ahz18pqb` ruled from a disposable D0 on exact base
> `766dd3df357117546130098e8c06d6ca033c2882`. The generic
> application, open same-list `Refl` control, package checks and four
> named suites passed in scratch; the checked Ken fences added no
> `Axiom`, and the 114 trusted `GlobalId` identities were unchanged.
> The initial seed's last list-equality proof used `Proved` and
> refused; the corrected form uses `Refl`. These are scratch
> observations, not tests of this Spec child, the separate catalog
> or seed children, an assembled candidate, official conformance,
> CI, publication, landing or measured landed trust.

`Algorithm.Graphs.Dependency` must export the following public
Transparent checked function immediately after `ordered_forward`
(§1.3) and before `before_irreflexive`:

```ken
pub fn topo_order_edge_antitone
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (h : Graph q)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q h u v)
        True
        → Equal
        Bool
        (edge q g u v)
        True)
    : TopoOrder q d g → TopoOrder q d h
```

The pointwise `included` premise says every true edge of `h` is also
an edge of `g`. Thus any order certified for `g` also orders `h`,
including when the two graphs coincide. The direction is opposite
to §7's reachability monotonicity: removing edges preserves an
existing order, whereas adding edges can introduce a backward edge.
No `Finite q`, strict-inclusion premise, new graph carrier, axiom,
kernel rule or surface form is needed; §§1–12 retain their public
operation and law types.

The checked function rebuilds the `TopoOrder q d h` from the input
order's public projections. Its vertex list, uniqueness proof and
coverage proof are unchanged. For the forward-edge field, it first
uses `included` to obtain a checked `g` edge from a checked `h`
edge, then applies `ordered_forward` for `g`. Because the result is
constructed from `ordered_vertices q d g order` rather than by
matching on an open `order`, the same-list consequence holds by
**definitional conversion** for every input order:

```ken
Equal (List q)
  (ordered_vertices q d h
    (topo_order_edge_antitone q d g h included order))
  (ordered_vertices q d g order)
```

`Refl` inhabits this equality with `order` still open. It needs no
second public law; `Proved` is not a substitute for `Refl` on this
list-equality goal. A match-form reconstruction need not reduce on
an open `order` and is not the specified implementation shape.

The separate CV-owned closed seed uses `tri` with edges
`V0 → V1`, `V1 → V2` and `V0 → V2`, ordered as `[V0, V1, V2]`.
It removes `V0 → V2` to form `chain`, supplies the pointwise
inclusion of `chain` in `tri`, and applies the law to obtain an
order of `chain` with the same list by `Refl`. Its isolated refusal
tries to add `V2 → V0` to `tri` while reusing the same order; the
required inclusion proof fails on that backward edge. The accepted
edge-removal application is the same-form control. Neither closed
case replaces the generic checked law or establishes that a separate
CV seed was authored, run as Ken or executed by the official runner.

## 14. Constructing a graph from successor lists

> **Section 14 status: DRAFT v0
> (SPEC-GRAPHS-SUCCESSOR-LIST-ADAPTOR).** Architect's AC-0 on exact
> base `ec8ff0f30` checked the generic adaptor and both proof bodies
> in scratch, with no added `Axiom`, equal `trusted_base()` identity
> sets of 114 `GlobalId`s, and exactly three added public names.
> Both constant-edge mutations rejected the fixed proof bodies.
> These are scratch measurements, not tests of this Spec child, the
> separate catalog or CV seed children, an assembled candidate,
> official conformance, CI, publication, landing or a landed-trust
> measurement. The mutations pin proof dependence on the list, not
> the closed listed/unlisted edge observations.

`Algorithm.Graphs.Dependency` must export one public checked operation
and two public Transparent checked laws, after `contains_complete` at
the end of its public block. Their public types are:

```ken
pub fn graph_from_successors
      (q : Type) (d : DecEq q) (successors : q → List q) : Graph q

pub theorem graph_from_successors_sound
      (q : Type) (d : DecEq q) (successors : q → List q) (s : q) (t : q)
    : Equal Bool (edge q (graph_from_successors q d successors) s t) True
      → list_elem q t (successors s)

pub theorem graph_from_successors_complete
      (q : Type) (d : DecEq q) (successors : q → List q) (s : q) (t : q)
    : list_elem q t (successors s)
      → Equal Bool (edge q (graph_from_successors q d successors) s t) True
```

The operation builds a `Graph q` whose edge from `s` to `t` is
`contains q d t (successors s)`. The sound law turns a checked true
edge into membership of `t` in `successors s`; the complete law turns
that membership into a checked true edge. The two directions are
premise-matched, with no `Finite q` argument, no distinctness or
ordering requirement on each list, and no premise about the total
number of vertices. As in §1, duplicate listed successors become
one Boolean edge, and a listed self-loop remains an edge. The
`Data.Collections.Map` adjacency tree is not adapted here; a
Map-to-Graph bridge belongs to Map, which owns that tree's
invariants. The §1.4 exclusion concerns §1 only; this adaptor is
specified here in §14.

The checked proof bodies reuse the existing public `contains_sound`
and `contains_complete`: reducing `edge` of this `Graph` to
`contains q d t (successors s)` makes each body's type convertible
to its corresponding membership law. The operation and laws add no
axiom, kernel or surface rule, second graph representation, or
change to any §1–§13 operation or law type. CV separately owns a
three-vertex accepted client checking listed edges through both
laws and a same-form refused unlisted edge; these closed cases do
not replace the generic checked proofs. The scratch D0 is not a
claim that the CV seed or official runner has executed.

## 15. The union of two graphs

> **Section 15 status: DRAFT v0 (SPEC-GRAPHS-UNION).** Architect's
> isolated AC-0 on `c565e0cf3` checked the operation, all six public
> declarations and the private helper with no added `Axiom`. Base and
> scratch trusted-base identity sets each contain 114 entries with no
> difference. Its 36 closed mutant cells and pointwise determination
> lemmas are scratch observations, not a candidate package check,
> official conformance run, CI or measured landed-trust delta.

### 15.1 Operation and six public declarations

`Algorithm.Graphs.Dependency` exports `graph_union` immediately after
`walk_reverse_involutive` and before `contains`, followed in one block
by the six declarations below. The operation uses the same vertex
carrier as its operands: the edge from `s` to `t` is the Boolean
`bool_or` of the two input edges. Its two inclusions and two
reachability laws follow left-then-right order; argument order is
`q`, `fq` where required, `g`, `h`, then the endpoints or target.
No `Finite q` or `DecEq q` is required to construct the union.

```ken
pub fn graph_union (q : Type) (g : Graph q) (h : Graph q) : Graph q

pub theorem graph_union_edge
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q (graph_union q g h) s t)
        (bool_or (edge q g s t) (edge q h s t))

pub theorem graph_union_edge_left
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q g s t) True
      → Equal Bool (edge q (graph_union q g h) s t) True

pub theorem graph_union_edge_right
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q h s t) True
      → Equal Bool (edge q (graph_union q g h) s t) True

pub fn graph_union_edge_cases
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q (graph_union q g h) s t) True
      → Or (Equal Bool (edge q g s t) True)
          (Equal Bool (edge q h s t) True)

pub theorem graph_union_reachable_left
      (q : Type) (fq : Finite q) (g : Graph q) (h : Graph q)
      (s : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq g s target) True
      → Equal Bool
          (graph_reachable q fq (graph_union q g h) s target) True

pub theorem graph_union_reachable_right
      (q : Type) (fq : Finite q) (g : Graph q) (h : Graph q)
      (s : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq h s target) True
      → Equal Bool
          (graph_reachable q fq (graph_union q g h) s target) True
```

The edge law states the exact Boolean observation, not equality of
`Graph q` values. The inclusion laws use a checked true edge from one
input to obtain a checked true edge of the union. The case function
returns a surviving left-or-right witness; it is a public `fn`, not a
`theorem`, because `Or` has sort `Type` rather than `Omega`. The
reachability laws take `Finite q` as §7 already does, but no
additional edge, distinctness or order premise. All six public
results are checked, and §§1–14 retain their operation and law types.

### 15.2 Proof boundary and pointwise determination

The edge law closes by reduction: unfolding `graph_union`, then
observing `edge` on `MkGraph`, yields the displayed `bool_or`. The
inclusions use the existing `or_left` and `or_right` at those two
edge terms. The case function calls the new **private**
`bool_or_true_cases`: it matches the first bare `Bool`, returning an
`Inl` when true and an `Inr` when false; its proof of a true `bool_or`
feeds the selected branch. The existing `or_cases` cannot fill this
role: it eliminates only into an `Omega` goal, not the Type-sorted
`Or` witness. This helper belongs after private `walk_lift` and
before `named`; neither it nor `walk_lift` becomes public. The two
reachability proofs apply §7's `graph_reachable_graph_monotone` with
the relevant inclusion as its `included` argument. There is no new
import, axiom, trusted assumption, kernel rule or surface form.
The public roster grows from **15 functions and 25 theorems** to
**17 functions and 30 theorems**: `graph_union` and
`graph_union_edge_cases` are functions, and the other five new names
are theorems.

The isolated D0 separately checked that the left and right
inclusions together with the case split determine an arbitrary
candidate union's edges pointwise. For each `s` and `t`, if both
input true-edge implications and the union true-edge case split
hold for a graph `k`, their conclusion is the Boolean equality:

```text
Equal Bool (edge q k s t)
  (bool_or (edge q g s t) (edge q h s t))
```

The proof splits on the two input Booleans and the candidate Boolean;
these scratch lemmas are **not** public declarations. Do not replace
this observation with `Equal (Graph q)`: `Graph` has no η, as §10.1
explains. Nor does reachability split across union. On the closed
three-vertex chain, `g_only` has only V0 → V1 and `h_only` only
V1 → V2. The union reaches V2 from V0, whereas neither input does
so alone. The two reachability laws preserve each input's existing
reachability but make no converse or decomposition claim.

### 15.3 Closed discriminator and evidence limit

The isolated D0 checked the correct operation and three operation-only
alternatives on the same closed three-vertex fixture, with the six
original generic proof bodies removed from the mutant copies:
`M-LEFT` ignores `h`, `M-AND` uses `bool_and` of the two edges, and
`M-TRUE` assigns `True` to every edge. Two same-form false twins
separate the intended operation: T1 says that the union's edge from
V1 to V2 is `False`; it refuses for the correct union but accepts
under `M-LEFT` and `M-AND`. T2 says that V2 → V0 is an edge; it
refuses for the correct union but accepts under `M-TRUE`. Each twin
is paired with an independently accepted same-form true claim on a
fresh prefix. The two closed sites of `graph_union_edge` suffice to
refuse all three mutants: its V1 → V2 instance refuses `M-LEFT` and
`M-AND`, and its V2 → V0 instance refuses `M-TRUE`.

The measured 4-by-9 table covers closed instances only; it does not
constitute a checked generic mutant proof. A changed operation that
breaks the original generic proof body does not by itself falsify the
law statement. The independently checked generic proofs and the
private-import refusal belong to the isolated D0. The separate CV
seed, catalog package test, assembled-tip review, official
conformance runner, CI and landed-trust measurement have their own
gates; none is established by this spec text or by scratch D0.

## 16. Reachability is invariant under union operand order

> **Section 16 status: DRAFT v0
> (SPEC-GRAPHS-UNION-REACHABLE-COMM).** The Architect ruled AC-0
> clean on a D0 run by Foundation implementer in detached scratch on
> landed base `a931dcb40`: the generic law and importing client
> checked, without a new `Axiom` or change to the trusted-base
> identity set. The six accepted client rows checked; the isolated
> false claim refused at its own proof term. These are scratch
> observations, not a check of this Spec child, the separate catalog
> or CV seed children, an assembled candidate, official conformance,
> CI, publication, landing or a landed-trust measurement.

`Algorithm.Graphs.Dependency` must export one public Transparent
checked theorem immediately after `graph_union_reachable_right` and
before `contains`, at the end of the §15 union block. Its exact
public name, argument order and type are:

```ken
pub theorem graph_union_reachable_comm
      (q : Type) (fq : Finite q) (g : Graph q) (h : Graph q) (s : q) (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q g h) s target)
        (graph_reachable q fq (graph_union q h g) s target)
```

For any finite vertex carrier, graphs `g` and `h`, start `s` and
Boolean target, reachability over `union g h` equals reachability over
`union h g` as a Boolean observation. The type has no distinctness,
ordering or edge-equality premise beyond its `Finite q` argument.
The orientation places `union g h` on the left and `union h g` on the
right. It does not claim that reachability splits into either input's
reachability: the §15 three-vertex chain needs an edge from each
operand to reach V2 from V0.

The checked route uses one new **private** Dependency helper,
`graph_union_edge_swap`, after the private `bool_or_true_cases` and before
`named`.
`graph_union_edge_swap q g h u v` turns a checked true edge of
`union g h` into a checked true edge of `union h g`. It eliminates
§15's public `graph_union_edge_cases`: the left witness enters the
swapped union through `graph_union_edge_right q h g`, and the right
witness through `graph_union_edge_left q h g`. Applying §7's
`graph_reachable_graph_monotone` with that inclusion gives the
true-reachability implication in one direction; applying it with
`graph_union_edge_swap q h g` gives the converse. LawfulClasses' public
`bool_eq_from_iff` (51 §9) splits the two result Booleans and uses these
two implications to construct `Equal Bool` for the displayed law.
`graph_union_edge_swap` stays private in Dependency, which imports
`bool_eq_from_iff` rather than exporting it. Neither proof adds an assumption.

**Edge-level commutation is not public here.** The edge equation
reduces under §15's `graph_union_edge` to commutation of `bool_or` on
Booleans, a Core fact not yet public as a named law. Moreover,
`Equal (Graph q)` cannot be inferred from pointwise edge equations:
`Graph` has no η (§10.1 and §15.2). The reachability proof needs
only the private true-edge inclusion, not public edge equality. A
client seeking edge-level commutation must currently split the
Booleans using §15's `graph_union_edge_left`, `_right` and `_cases`.
`SPEC-CORE-BOOL-EQ-FROM-IFF-PUBLIC` (51 §9) publishes `bool_eq_from_iff`
from `Core.Classes.LawfulClasses`; Dependency and Rational import it
and keep no private copy. A `bool_or` commutation law remains a separate
Core node.

The §15.2 roster of **17 functions and 30 theorems** is historical:
it counts public names through §15 and remains unchanged. §16 adds
one public theorem and no function, giving **17 functions and 31
theorems** through §16. No §§1–15 operation or law type changes.

The separately owned CV seed uses §15's `Vertex3` chain:
`g_only` has only V0 → V1, and `h_only` only V1 → V2.
Its accepted clients check both operand orders reach V2 from V0,
apply the new law to both orders and accept their equal result. On
a fresh accepted prefix, the same-form false claim that
`union g_only h_only` reaches V2 exactly when `g_only` alone does
must refuse at its own `Proved`; `g_only` alone cannot reach V2.
Foundation's detached D0 checked this refusal and paired it with
an accepted same-form row. Three mutation checks that changed
only the new declaration sites also refused, but breaking the
original proof under a change does not by itself falsify an
alternative law. Those scratch checks do not replace the generic
checked proof, the separate seed, exact-tip gates or official
conformance.

## 17. Reachability is invariant under union grouping

> **Section 17 status: DRAFT v0
> (SPEC-GRAPHS-UNION-REACHABLE-ASSOC).** The Foundation-run D0 on
> `b99258223` was detached scratch development, not a check of a
> landed §17 package. Its checked catalog patch added no `Axiom` or
> postulate; trusted `GlobalId` sets were unchanged at 114 → 114.
> Four existing graph test binaries passed 21 tests. The accepted
> client checked; the false `drop_k_claim` refused with
> `KernelRejected { TypeMismatch }` at its own UTF-8 byte span
> `6176..6491`. Changing only the new law's conclusion to the
> wrong inner operand order also refused, and the patch was restored.
> These observations do not check this Spec child, the separate
> catalog or CV seed children, an assembled candidate, official
> conformance, CI, publication, landing or landed trust.

`Algorithm.Graphs.Dependency` must export one public Transparent
checked theorem immediately after `graph_union_reachable_comm` and
before `contains`. Its exact name, binder order and result type are:

```ken
pub theorem graph_union_reachable_assoc
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (k : Graph q)
      (s : q)
      (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q (graph_union q g h) k) s target)
        (graph_reachable q fq (graph_union q g (graph_union q h k)) s target)
```

The left side groups `g` and `h` first; the right side groups `h`
and `k` first. This is equality of Boolean reachability results,
not structural `Equal (Graph q)` or a decomposition of reachability
into the three inputs. There is no additional premise beyond the
`Finite q` argument. The §15.2 roster of 17 public functions and
30 public theorems remains historical, as does §16's roster of
17 functions and 31 theorems. §17 adds one public theorem and no
operation: through §17 the roster is **17 functions and 32 theorems**.
No operation or law type from §§1–16 changes.

The proof uses two **private** edge-inclusion theorems in
Dependency, `graph_union_edge_regroup_right` and
`graph_union_edge_regroup_left`, directly after `graph_union_edge_swap`.
The right helper transports a checked true edge from `(g ∪ h) ∪ k` into
`g ∪ (h ∪ k)`; the left helper transports it back. Each applies
`graph_union_edge_cases` first to the outer union and then to the
inner union where necessary, rebuilding the chosen true edge with
`graph_union_edge_left` and `graph_union_edge_right`. Each premise
is an implication on `Equal Bool (edge …) True`, the form required
by §7's `graph_reachable_graph_monotone`; neither helper needs an
open-edge Boolean case split. Two applications of that monotonicity
law, one per direction, feed LawfulClasses' public `bool_eq_from_iff`
(51 §9) to close the displayed Boolean equality. The edge helpers remain
private like §16's `graph_union_edge_swap`: the public inclusion
and case laws already let a client derive either direction.
Publishing an edge regrouping law here would duplicate a
`bool_or` associativity fact whose canonical public home, if
needed, is Core, not a second Graphs spelling. No new import,
assumption, kernel or surface rule is required.

For the separately owned closed discriminator, `Vertex4` has
vertices V0, V1, V2 and V3. Graphs `g_only`, `h_only` and `k_only`
each have one distinct edge, respectively V0 → V1, V1 → V2 and
V2 → V3. With start V0 and target `is_v3`, **both** three-way
unions reach V3, while `graph_union Vertex4 g_only h_only`
does not. The walk V0 → V1 → V2 → V3 uses one edge from each
graph. The accepted client applies the law at open arguments,
checks each full grouping reaches V3, checks the two-graph union
misses V3, and accepts the closed law and a same-form equality
control. On a fresh accepted prefix, the following isolated claim
must refuse within its own theorem span because it drops `k_only`:

```ken
theorem drop_k_claim
    : Equal Bool
        (graph_reachable
          Vertex4
          vertex4_finite
          (graph_union Vertex4 (graph_union Vertex4 g_only h_only) k_only)
          V0
          is_v3)
        (graph_reachable Vertex4 vertex4_finite (graph_union Vertex4 g_only h_only) V0 is_v3) =
  Proved
```

The closed refusal is not a proof of the open law. Its accepted
full-union and two-graph controls establish why this exact false
claim is discriminating; the generic proof and its trust boundary
are separately checked. The CV seed, catalog test and assembled
candidate retain their own independent gates.

## 18. Reachability is preserved by reversing the graph and swapping the endpoints

> **Section 18 status: DRAFT v0
> (SPEC-GRAPHS-REACHABLE-REVERSE-SWAP).** The Foundation-run AC-0 D0
> was disposable scratch development on `5fc1929a1`, not a check of a
> subsequently landed §18 package. The ruled generic proof and formatter
> checked there without an added `Axiom` or postulate; root-loading the
> patched dependency preserved the exact trusted `GlobalId` set
> (114 → 114). Four named existing graph test binaries passed 21/21.
> The closed accepted client checked, the no-reversal claim refused at
> its own theorem span, and a changed-conclusion mutant refused within
> the new law before byte-identical restoration. These observations
> establish neither this Spec child nor a separate catalog or CV seed
> child, assembled-tip approval, official conformance, CI, publication,
> landing or a measured landed trust result.

`Algorithm.Graphs.Dependency` must export one public Transparent checked
law after `walk_reverse_involutive` and before `graph_union`. Its exact
name, binder order and result type are:

```ken
pub theorem graph_reachable_reverse_swap
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool
        (graph_reachable q fq g s (d.eq t))
        (graph_reachable q fq (graph_reverse q g) t (d.eq s))
```

For every finite decidable carrier and directed graph, the Boolean
reachability decision from `s` to target `t` equals the decision from
`t` to target `s` in the **reversed** graph. The forward graph is on
the left. No true-reachability, walk, edge symmetry or endpoint-order
premise is needed beyond the `Finite q` and `DecEq q` arguments.
This is equality of Boolean decisions, not structural graph equality
or reachability with endpoints swapped in the original graph. The
§15.2, §16 and §17 rosters remain historical; §18 adds one public
theorem and no function, giving **17 public functions and 33 public
theorems** through §18. No §§1–17 operation or law type changes.

One new private helper, `graph_reachable_reverse_swap_true`, placed
after `walk_transport_end` and before `walks_antisymmetric`, derives
the reversed decision's truth from the forward decision's truth. As in
§11's transitivity proof, `graph_find_walk_some` and `require_some`
extract a `MkReach u hit walk` witness from the true forward result.
The `d.sound t u hit` equality is symmetrized to transport the walk's
end from `u` to `t` with `walk_transport_end`. The public
`graph_reachable_reverse` then uses the reversed walk from `t` to `s`
and the target hit `d.complete s s Refl` to prove the reversed result
true. Its reversal is §8's `walk_reverse`, not an independent second
reachability search. For the converse, apply the same helper at
`graph_reverse q g` with `s` and `t` exchanged. Use `cong` over the
reachability decision and `graph_reverse_involutive` to transport the
result from the twice-reversed graph back to `g`; `bool_eq_from_iff`
closes the displayed Boolean equality from both directions. The
helper stays private: a client can obtain the true-result implication
by rewriting with the public Boolean equality, so exporting it would
duplicate one fact under two names. No other helper, import, assumption
or kernel rule is required.

The closed discriminator reuses §8's directed `Vertex3` chain
V0 → V1 → V2 and a checked `DecEq Vertex3` instance. At `(s, t) =
(V0, V2)`, reachability is `True` in both the original forward chain
and the reversed chain with endpoints exchanged. At `(V2, V0)`, it is
`False` on both sides: neither graph supplies the corresponding walk.
The accepted client also applies the law at open `s` and `t` and checks
these closed cases independently. On a fresh accepted prefix, the
same-form claim that swaps the endpoints **without reversing the graph**
must refuse at its own `Proved`: the original chain reaches V2 from V0
(`True`) but does not reach V0 from V2 (`False`). The accepted
with-reversal equality is its control. This closed refusal is not a
proof of the generic law; the checked proof, separately owned CV seed
and package test, and assembled-tip gates remain distinct.

## 19. A union with an included graph adds no reachability

> **Section 19 status: DRAFT v0
> (SPEC-GRAPHS-UNION-REACHABLE-ABSORB).** Architect's AC-0 on
> `15e57bf39` checked both generic laws and accepted clients in a
> detached scratch worktree (rc 0), with no new `Axiom` and equal
> trusted `GlobalId` identity sets (114 → 114). An altered private
> helper refused with `KernelRejected TypeMismatch` before restoration.
> Those observations do not check this Spec child or establish the
> catalog export, CV seed, assembled AC-T, official conformance, CI,
> publication, landing or landed trust.

`Algorithm.Graphs.Dependency` must export two public Transparent checked
laws after `graph_union_reachable_assoc`. Their exact binder orders and
types are:

```ken
pub theorem graph_union_reachable_absorb
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (s : q)
      (target : q → Bool)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q h u v)
        True
        → Equal
        Bool
        (edge q g u v)
        True)
    : Equal Bool
        (graph_reachable q fq (graph_union q g h) s target)
        (graph_reachable q fq g s target)

pub theorem graph_union_reachable_idem
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q g g) s target)
        (graph_reachable q fq g s target)
```

`included` has exactly §7's graph-monotonicity edge-inclusion
shape, read from `h` to `g`: it is the sole premise beyond the
explicit `Finite q` argument. The union result is on the **left** and
`g`'s result on the right, for every finite graph and Boolean target.
This is an equality of Boolean reachability decisions, not equality
of graph values, pointwise edge equality, or a split of union
reachability into reachability over its separate operands. The
premise-free idempotence law instantiates absorption at `h := g` with
identity inclusion `λu. λv. λpresent. present`. There is no separately
exported right-operand absorption form: §16's
`graph_union_reachable_comm` already transports it for clients. The
§15–§18 rosters are historical; §19 adds two public theorems and no
function, giving **17 public functions and 35 public theorems**
through §19. No operation or law type from §§1–18 changes.

The checked proof combines §15's `graph_union_reachable_left` with
§7's `graph_reachable_graph_monotone` from `graph_union q g h` back to
`g`. The private `graph_union_edge_absorb` splits a checked union edge
with `graph_union_edge_cases`: a `g` edge stays unchanged, while an
`h` edge passes through `included`. LawfulClasses' public
`bool_eq_from_iff` (51 §9) joins the forward and reverse truth implications
into the public `Equal Bool` result. The edge helper stays private; the
public union case and inclusion laws already give clients its effect.
No public edge-level law, new assumption, kernel or surface rule is
specified.

The separately owned seed uses a three-vertex graph `g_base` with
edges V0 → V1 and V2 → V0, so V0 does **not** reach V2. The
included `h_sub` has only V0 → V1; its union with `g_base` has the
same reachability as `g_base`, and the idempotence case uses `g_base`
twice. A contrasting `h_adds` has V1 → V2, which completes a new
V0 → V1 → V2 walk in the union. The refused client changes only
`h_sub` to `h_adds`, keeping the same inclusion proof term: it must
refuse at its own law-application declaration because the h-to-g
edge-inclusion premise fails, not because the conclusion can be
assumed unconditionally. The accepted general-client checks and
closed value controls are separate from this premise refusal. This
finite witness does not decompose union reachability, and neither
its own acceptance nor its refusal establishes the generic theorem.
The assembled package test owes the exact trusted-base identity-set
AC-T gate before a Decision.

## 20. Appended successor lists give the union's edges

> **Section 20 status: DRAFT v0
> (SPEC-GRAPHS-SUCCESSOR-APPEND-UNION).** Architect's AC-0
> `evt_7b0ghzv1kwss6` root-loaded the generic proof on detached
> scratch at `ccfc01de1c0d`: no `Axiom` was added and exact trusted
> `GlobalId` identity sets agreed (114 → 114). Both new owners were
> Transparent, both private helpers refused import, and a regrouping
> mutation refused at load before restoration. These are scratch
> measurements, not a check of this Spec child, the separate catalog/
> test or CV seed children, assembled AC-T, official conformance, CI,
> publication, landing or measured landed trust. The §1a chain
> remains at zero: D0 preceded this text and was not a hard stop.

`Algorithm.Graphs.Dependency` must export one public Transparent
function and one public Transparent checked theorem, directly after
`graph_from_successors_complete` in its §2 public block. Their
exact public declarations and the function's defining equation are:

```ken
pub fn successors_append (q : Type) (f : q → List q) (g : q → List q) (v : q) : List q =
  list_append q (f v) (g v)

pub theorem graph_from_successors_append
      (q : Type) (d : DecEq q) (f : q → List q) (g : q → List q) (s : q) (t : q)
    : Equal Bool
        (edge q (graph_from_successors q d (successors_append q f g)) s t)
        (edge
          q
          (graph_union q (graph_from_successors q d f) (graph_from_successors q d g))
          s
          t) =
  contains_append q d t (f s) (g s)
```

`successors_append q f g` lists `f v` before `g v` for each `v`;
it neither removes duplicate list entries nor imposes an order on
vertices. The frame's anonymous function
`λv. list_append q (f v) (g v)` is the **defining term** here;
unfolding the named function makes that lambda convertible to
`successors_append q f g`. The type grammar does not admit a
lambda where this theorem must state its graph argument; naming
the function in the public type lets clients state the same law
without changing surface grammar. This adds exactly one public
operation, no new import, axiom, kernel or surface rule.

The theorem is an equality of **Boolean edge decisions** at the
written `(s,t)`, without a `Finite q` or caller premise. Unfolding
the adaptor and union reduces it to the private `contains_append`
equation: membership by `contains` in `list_append q (f s) (g s)`
is `bool_or` of membership in the two separate lists. The private
proof inducts on the **written** first list; `Nil` closes by
`Refl`, while `Cons` transports the induction hypothesis with
`cong` and regroups `bool_or` with private `bool_or_regroup`.
The True regrouping arm uses `Proved` because the equality reduces
past the Eq shape; the False arm and the Nil case use `Refl`.
Neither helper becomes a Derived law: `contains` is owned by
Dependency and Derived does not export a Boolean-membership
operation. No §§1–19 operation or law type changes.

Pointwise edge equality lets clients derive a reachability
consequence from §7's `graph_reachable_graph_monotone` in both
directions, using LawfulClasses' public `bool_eq_from_iff` (51 §9).
That consequence is **not** a second public reachability-equality
export. It would specialize the more general graph principle that
pointwise equal edges have equal reachability; this §20 exports
only the edge law, not graph structural equality or a decomposition
of union reachability into operand reachabilities.

For a finite discriminator, take `q = Bool`, let `f` list nothing,
and let `g` list `False` at `True` and nothing at `False`.
The edge from `True` to `False` is `True` in the appended adaptor
and the union, but `False` in the `f` adaptor alone. A same-form
claim replacing the right-hand union with `f` alone must refuse
at its own declaration. In this fixture, `g` alone **does** agree
with the appended edge, so it cannot test dropping the first
operand. Swap the input functions: now the right-hand union still
agrees, while the `g = none_out` operand in second position has a
`False` edge and a same-form right-only claim must refuse. Each
refusal needs a fresh accepted prefix; Architect's D0 measured
whole-declaration `KernelRejected TypeMismatch`, not an
expression-exact span. These controls separate the union from
either input alone without asserting an untested graph equality.

Through §20 the roster is **18 public functions and 36 public
theorems**. Section 19's 17-function, 35-theorem count remains
the historical §19 step, not a current total. The closed controls
and scratch D0 do not replace the independently owned seed or the
assembled package test's exact trust-identity gate.

## 21. A reversed order orders the reversed graph

> **Section 21 status: DRAFT v0 (SPEC-GRAPHS-TOPO-ORDER-REVERSE).**

`Algorithm.Graphs.Dependency` exports the following Transparent declarations,
in this order, immediately after `topo_order_edge_antitone`:

```ken
pub fn topo_order_reverse
      (q : Type) (d : DecEq q) (g : Graph q)
    : TopoOrder q d g → TopoOrder q d (graph_reverse q g)

pub theorem topo_order_reverse_vertices
      (q : Type) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : Equal
        (List q)
        (ordered_vertices q d (graph_reverse q g) (topo_order_reverse q d g order))
        (DC.reverse q (ordered_vertices q d g order))
```

`DC` is `Data.Collections.Derived`. The transfer takes only the existing
order, with no finite enumeration or extra premise. It rebuilds `MkTopoOrder`
on the reversed graph and the reversed list, without running the order
search. The vertex projection gives the stated equality by conversion,
even for an open `order`.

Derived exports one additional public proof, immediately after
`reverse::involutive`:

```ken
pub proof perm for reverse
      (a : Type) (eqf : a → a → Bool) (xs : List a)
    : Perm a eqf xs (reverse a xs)
```

The permutation proof preserves every count, with no laws required of `eqf`.
Dependency uses it to transport distinctness and coverage through private
`nodup_perm` and `contains_perm`. The private `before_reverse_flip` uses
list distinctness to reverse precedence. For an edge `x → y` of the reversed
graph, the original order supplies `before y x` using the same edge proof
at the flipped endpoints. Distinctness matters: `[True, False, True]` has
`before True False`, but its reversal does not have `before False True`.
No precedence helper is exported.

On the one-edge Boolean graph `True → False`, the declared original order
`[True, False]` transfers to `[False, True]`. The seed uses the public vertex
law in both claims; only the final list differs. The unreversed claim must
refuse at its closing reflexivity proof after an accepted prefix. This finite
pair does not replace checking the generic types or the exact trust identities.

The current Dependency roster is **19 public functions and 37 public
theorems**. The §§1–20 types and the historical §20 roster are unchanged.

## 22. Ordering a union with one order

> **Section 22 status: DRAFT v0 (SPEC-GRAPHS-TOPO-ORDER-UNION).**
> Architect AC-0 `evt_20ymjsn275ey6` on `d7d99f1ba` reports successful
> scratch checking and formatting, accepted open clients, and unchanged
> exact trusted `GlobalId` identities (114 → 114) in the existing
> reverse-order package test. No `Axiom` or primitive was added. These
> scratch results do not establish assembled AC-T, official conformance,
> CI or landing.

`Algorithm.Graphs.Dependency` must export these Transparent checked
public declarations in the order shown, immediately after
`topo_order_reverse_vertices` and before `before_irreflexive`:

```ken
pub fn topo_order_union
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (h : Graph q)
      (order : TopoOrder q d g)
      (forward_h : all_edges_forward q d h (ordered_vertices q d g order))
    : TopoOrder q d (graph_union q g h)

pub theorem topo_order_union_vertices
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (h : Graph q)
      (order : TopoOrder q d g)
      (forward_h : all_edges_forward q d h (ordered_vertices q d g order))
    : Equal
        (List q)
        (ordered_vertices q d (graph_union q g h) (topo_order_union q d g h order forward_h))
        (ordered_vertices q d g order)
```

The extra argument supplies forwardness for `h` on the exact list from
`order`, not on another list or on the union. The transfer keeps that
list and reuses its uniqueness and completeness evidence, which depend
on the carrier and list, not on the edges. For each union edge,
`graph_union_edge_cases` gives either an edge of `g`, handled by
`ordered_forward`, or an edge of `h`, handled by `forward_h`. The transfer
does not rerun the order search, and the list equality follows by
conversion even with an open `order`. No new helper, import, kernel rule
or surface form is needed, and §§1–21 operation and law types are unchanged.

The two-order form is client-derived by transporting the second order's
`ordered_forward` along equality of the two lists and applying
`topo_order_union`; it is not a separate export.

With list `[V0,V1,V2]`, the edge `V0 → V1` in `g` and `V1 → V2` in `h`
are both forward. The accepted fixture reads off both edges and the
unchanged list from the union order. Reversing only `h`'s edge makes
`before V2 V1` false on that list, so the `forward_h` declaration
refuses before the transfer is used. That refusal tests the premise,
not the transfer itself; the open client distinguishes the stated type
from one that wrongly asks for forwardness over the whole union.

## 23. In an edgeless graph only the start is reachable

`Algorithm.Graphs.Dependency` must export these Transparent checked
public declarations in the order shown, immediately after
`graph_union_reachable_idem` and before `contains`:

```ken
pub const graph_edgeless (q : Type) : Graph q = MkGraph q (λs. λt. False)

pub theorem graph_reachable_edgeless
      (q : Type) (fq : Finite q) (s : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq (graph_edgeless q) s target) (target s)
```

Beyond the explicit `Finite q` evidence, the law has no premise. It
equates two Boolean decisions: reachability from `s` in the edgeless
graph on the left, and the target test `target s` on the right. The
carrier is still `q`; an edgeless graph need not have an empty vertex
type. `graph_edgeless q` is the bottom of §7's graph-inclusion order:
every graph on `q` vacuously includes every edge of `graph_edgeless q`.

As in §20, the surface grammar does not admit the inline lambda in the
law's type. The named constant supplies the graph argument there. A
client using `MkGraph q (λu. λv. False)` in a term, or a constant defined
by that term, can use the law by conversion. No edge-level theorem is
exported: `edge q (graph_edgeless q) s t` reduces to `False`, even for
open vertices.

From affirmative reachability, `graph_find_walk_some` and the private
`require_some` extract a witness. The private `edgeless_walk_start`
matches on its walk. A `WalkStep` requires `Equal Bool False True` after
reduction, so `absurd` eliminates it without induction. In the `WalkHere`
arm the endpoint is `s`, and the target evidence is already evidence for
`target s`. The target-hit implication stays in the match result type so
that arm refines it.
`graph_reachable_complete` at `WalkHere` gives the converse, and
LawfulClasses' public `bool_eq_from_iff` (51 §9) joins the two directions.

The roster through §23 is twenty public functions, thirty-nine public
theorems and one public constant. No §§1–22 operation or law type changes.

Architect AC-0 (`evt_5ryk30k2kbm54`) checked the body on `0a53d387d` in
scratch with no new `Axiom` and unchanged exact trusted `GlobalId` sets
(114 → 114). For Bool vertices and target `is_true v = v`, the complete
graph reaches a hit from `False`, but the edgeless graph gives `False`.
The same edgeless law application claiming `True` refuses; starting at
`True` with a client-defined edgeless graph instead gives `True` by
conversion. These are scratch results, not assembled AC-T, official
conformance, CI or landing evidence.

## 24. Pointwise-equal edges give equal reachability

`Algorithm.Graphs.Dependency` must export this public Transparent checked
law immediately after `graph_reachable_graph_monotone` and before
`graph_reachable_trans`:

```ken
pub theorem graph_reachable_edge_equiv
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (s : q)
      (target : q → Bool)
      (same : (u : q) → (v : q) → Equal Bool (edge q g u v) (edge q h u v))
    : Equal Bool (graph_reachable q fq g s target) (graph_reachable q fq h s target)
```

For the same finite carrier, start and target, the pointwise edge equation
`same` gives equality of the two reachability Booleans. It does not give
`Equal (Graph q)`: `Graph` has no η (§10.1, §15.2 and §16). One-way edge
inclusion suffices for monotonicity, but not for this equality.

Apply `graph_reachable_graph_monotone` in both directions. Each inline
inclusion uses `trans` to carry a true-edge witness across `same u v`:
use `sym` of that equation to prove inclusion from `g` into `h`, and
use it directly for inclusion from `h` into `g`. LawfulClasses' public
`bool_eq_from_iff` (§51.9) closes the two truth implications. No helper
or import is added.

Architect AC-0 (`evt_553g793zejmhh`) checked the law and its open client in
scratch on `9720876d5`, with no added `Axiom` and identical exact trusted
`GlobalId` sets (114 → 114) after loading the eleven providers. The two
meet graphs in the accepted client are open in a Boolean parameter, and
the client is also open in the start and target. Neither `Proved` nor
`Refl` alone closes that row. The one-way-inclusion twin refuses at its
own declaration. Its claim is false: from `False`, an edgeless graph
cannot reach `True`, but a graph with the edge `False → True` can. These
are scratch results, not assembled AC-T, official seed execution, CI or
landing evidence.

The roster through §24 is twenty public functions, forty public theorems
and one public constant. No §§1–23 operation or law type changes.

## 25. The edgeless graph is a unit for union reachability

> **Section 25 status: DRAFT v0 (SPEC-GRAPHS-UNION-EDGELESS-UNIT).**
> Architect AC-0 (`evt_31sa5tp4e3wc2`) checked the law in scratch on
> `3282aad61` without adding `Axiom`, with identical exact trusted
> `GlobalId` sets (114 → 114) after loading the ten providers. This is
> not assembled AC-T, official seed execution, CI or landing evidence.

`Algorithm.Graphs.Dependency` must export this public Transparent
checked theorem in the §2 fence, immediately after
`graph_reachable_edgeless` and before `contains`:

```ken
pub theorem graph_union_reachable_edgeless
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q g (graph_edgeless q)) s target)
        (graph_reachable q fq g s target)
```

With `graph_edgeless q` on the left, union edges have the form
`bool_or False (edge q g u v)`. Since `bool_or` matches on its first
argument, this reduces to `edge q g u v`. Reachability reads the graph
only through `edge`, so that orientation holds by conversion: a client
can close it by `Refl`, or use the right-unit law after §16's
`graph_union_reachable_comm`. There is no separate left-unit export.

With `graph_edgeless q` on the right, the edges instead have the form
`bool_or (edge q g u v) False`, which does not reduce for open `g`.
The right-unit law applies §19's `graph_union_reachable_absorb` with
`h := graph_edgeless q`. Its inclusion premise asks for a true edge of
`g` given a true edge of the edgeless graph. That assumption reduces to
`Equal Bool False True`, so `absurd` closes the inclusion. No import or
helper is added.

In D0 the open right-unit client cites the law; neither `Refl` nor
`Proved` alone closes it. The open left-unit client closes by `Refl`.
The refused twin cannot replace the edgeless operand with an arbitrary
graph: a single edge from `V0` to `V1` makes the union reach `V1` from
`V0`, while the edgeless graph alone does not. The closed controls
compute those different Booleans without the new law.

The roster through §25 is twenty public functions, forty-one public
theorems and one public constant. No §§1–24 operation or law type
changes.

## 26. Reachability distributes over target disjunction

> **Section 26 status: DRAFT v0 (SPEC-GRAPHS-REACHABLE-TARGET-OR).**
> Architect AC-0 (`evt_32rn8c5bctcy6`) checked both declarations in
> detached D0 on `b582fc222` plus the catalog change. The named scratch
> test `arch_d0_graphs_or` passed (1/1, rc 0). After loading eleven
> providers, the exact trusted `GlobalId` sets were equal (114 → 114),
> with no added `Axiom`. This is not assembled AC-T, official seed
> execution, CI, publication or landing evidence.

`Algorithm.Graphs.Dependency` must export the Transparent function and
flat Transparent theorem below in its §2 fence. Place `target_or` and
then `graph_reachable_target_or` directly after
`graph_reachable_target_monotone` (§6) and before
`graph_reachable_graph_monotone` (§7). The pair now separates those laws;
§7's earlier adjacency statement records their historical placement.

```ken
pub fn target_or (q : Type) (p : q → Bool) (r : q → Bool) (v : q) : Bool = bool_or (p v) (r v)

pub theorem graph_reachable_target_or
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (p : q → Bool) (r : q → Bool)
    : Equal Bool
        (graph_reachable q fq g s (target_or q p r))
        (bool_or (graph_reachable q fq g s p) (graph_reachable q fq g s r))
```

For arbitrary targets `p` and `r`, reaching a vertex that satisfies their
pointwise disjunction is equivalent to reaching either target. The law
has no premise beyond the supplied inputs and finite-carrier evidence.

The theorem names `target_or` because an inline lambda in this position
in the type refuses with `ParseError` (`expected a type, found Lambda`)
in D0, as in §§20 and 23. The function stays in Dependency, rather than
importing Statistics or widening LawfulClasses. A client can still use
the law by conversion with the equivalent lambda written as a term or
with a definition of its own naming the same predicate. D0 checked both
a client function and a client constant with the lambda as its body.

For the forward implication, `graph_find_walk_some` and the existing
private `require_some` extract a witness with a walk to `t` and a proof
that `bool_or (p t) (r t)` is true. The public `or_cases` splits that
proof. In each branch, `graph_reachable_complete` uses the same walk to
prove reachability of that target, and `or_left` or `or_right` introduces
the corresponding disjunct. For the reverse implication, `or_cases`
splits the disjunction of reachability results. In either branch,
`graph_reachable_target_monotone` widens that target to `target_or q p r`
using pointwise disjunction introduction. The existing `bool_eq_from_iff`
combines the two truth implications into `Equal Bool`. No private helper,
import or export outside Dependency is added.

The [seed](../../conformance/stdlib/graphs/seed-reachability-target-or.md)
uses a client open in the graph and both targets. In D0 the client cites
the law; replacing its body by either `Proved` or `Refl` alone refuses.
The fresh-prefix conjunction twin also refuses. The closed controls
separate the claims: on the single edge `False → True`, starting from
`False`, the targets `is_true` and `is_false` are each reachable but no
vertex satisfies both. The conjunction of the two reachability results
is `True`, while reachability of the pointwise conjunction is `False`.
The checked `and_split_refuted` control turns equality of those results
into `Equal Bool False True`, independently of the twin's refusal.

The roster through §26 is twenty-one public functions, forty-two public
theorems and one public constant. No §§1–25 operation or law type changes.

## 27. Reachability of the never and always targets

> **Section 27 status: DRAFT v0 (SPEC-GRAPHS-REACHABILITY-CONSTANT-TARGETS).**
> Architect AC-0 (`evt_59zhb4myesavd`) checked all four declarations in
> detached D0 on `1f3452170` plus the catalog change. The scratch test
> target `arch_d0_reachconst` passed (2/2, rc 0). After loading eleven
> providers, the exact trusted `GlobalId` sets were equal (114 → 114),
> with no added `Axiom`. This is not assembled AC-T, official seed
> execution, CI, publication or landing evidence.

`Algorithm.Graphs.Dependency` must export the two Transparent functions
and the two flat Transparent theorems below, in this order, as one block
in its §2 fence directly after `graph_reachable_target_or` (§26) and
before `graph_reachable_graph_monotone` (§7).

```ken
pub fn target_never (q : Type) (v : q) : Bool = False

pub theorem graph_reachable_target_never
      (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_never q)) False

pub fn target_always (q : Type) (v : q) : Bool = True

pub theorem graph_reachable_target_always
      (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_always q)) True
```

For every carrier `q`, finite-carrier evidence `fq`, graph `g` and start
`s`, reachability of the never target is `False` and reachability of the
always target is `True`. Neither law has a premise. In particular, the
always target holds at the start itself, reached by the empty walk.

The laws name the targets because the type grammar does not admit an
inline lambda in this position, as in §26. A client can use a predicate
of its own definitionally equal to the corresponding constant-false or
constant-true function by conversion.

For the never law, assume the search returns `True`. Use
`graph_find_walk_some` and the existing private `require_some` to extract
its witness. The witness's `hit` at the reached vertex `t` has type
`Equal Bool (target_never q t) True`, which is `Equal Bool False True`
by conversion. This is the forward truth implication; `absurd` from
`Equal Bool False True` gives the reverse, and `bool_eq_from_iff`
combines them into the Boolean equality. The always law applies
`graph_reachable_complete` at `s` with `WalkHere q g s` and `Proved` for
the target hit. `require_some` stays private. No helper or import is
added, and no export is added outside Dependency.

The [seed](../../conformance/stdlib/graphs/seed-reachability-constant-targets.md)
has `never_open` and `always_open` open in `q`, `fq`, `g` and `s`, each
citing its law. The sole computation refusal, r1, replaces the body of
`never_open` with `Refl`: with `fq` open, the search is stuck on the
length of its element list, so the result is not convertible to `False`.
The always row happens to compute in D0 because the search tests the
start before inspecting its fuel. Neither that evaluation order nor a
proof-terminal outcome on the always row is part of the contract.
The swapped-constant twins r2 and r3 refuse on fresh accepted prefixes:
the closed one-vertex loop graph reaches the always target and misses
the never target, as the two controls show independently of the laws.

The roster through §27 is twenty-three public functions, forty-four
public theorems and one public constant. No §§1–26 operation or law type
changes.

## 28. Reachability is symmetric in the union with the reverse

> **Section 28 status: DRAFT v0 (SPEC-GRAPHS-SYMMETRIC-REACHABLE-SWAP).**
> Architect AC-0 (`evt_7kybj3rss3z30`) checked the law and client probes
> in D0 on `daf83e973`. With the ten providers preloaded, loading the
> patched Dependency preserved the exact `trusted_base()` identity set
> (114 → 114) and added no `Axiom`. This is scratch evidence, not assembled
> AC-T, official seed execution, CI, publication or landing evidence.

`Algorithm.Graphs.Dependency` must export the flat Transparent theorem
below in its §2 fence, directly after `graph_union_reachable_edgeless`
(§25) and before `contains`.

```ken
pub theorem graph_union_reachable_reverse_swap
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) s (d.eq t))
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) t (d.eq s))
```

In the union of `g` with its reverse, the Boolean reachability decision
from `s` to `t` equals the decision from `t` to `s`. Both queries use the
same union. The law adds no premise beyond the displayed inputs: it needs
neither a walk nor a proof that `g` has symmetric edges or that either
query returns `True`. It claims neither structural equality of graphs nor
symmetry of reachability on `g` itself.

Write `u` for `graph_union q g (graph_reverse q g)`. The proof composes
three equalities with `trans`:

1. `graph_reachable_reverse_swap` (§18), applied to `u`, swaps the start
   and target and moves the query to `graph_reverse q u`.
2. `graph_reachable_edge_equiv` (§24) moves the swapped query to
   `graph_union q (graph_reverse q g) g`. Both graphs' edges at `a`, `b`
   reduce to `bool_or (edge q g b a) (edge q g a b)`, so the pointwise
   equality is `λa. λb. Refl`.
3. `graph_union_reachable_comm` (§16), with `graph_reverse q g` first and
   `g` second, moves the swapped query back to `u`. The second step's
   `Refl` does not work directly against `u`: its `bool_or` operands
   occur in the opposite order and are not convertible in general.

The theorem adds no helper or import and is the only new public export.

The [§28 seed](
  ../../conformance/stdlib/graphs/seed-reachability-union-reverse-swap.md)
uses `undirected_swap_open` to apply the public law with all six arguments
open. In D0, a separate proof of the same open goal using only `Refl`
refuses because the endpoints are not convertible. This checks that the
open equality does not close by reflexivity; it does not refute the law.

The directed `Vertex3` chain `V0 → V1 → V2` separates the two claims.
With the graph held at the chain, the forward decision is `True` and the
backward decision is `False`. In the union with its reverse, both are
`True`. The closed union equality accepts both by application of the
law and, independently, by `Proved`. On a fresh copy of the accepted
prefix, `directed_swap_claim` uses the same `Proved` form and the same
endpoints but omits the union. It equates `True` and `False`, and is
refused with `KernelRejected(TypeMismatch)` within the appended
declaration; no finer span or diagnostic wording is required.

The roster through §28 is twenty-three public functions, forty-five
public theorems and one public constant. No §§1–27 operation or law
type changes.

## 29. Exactness of the order-or-cycle decision

> **Section 29 status: DRAFT v0 (SPEC-GRAPHS-ORDER-DECISION-EXACT).**
> Architect AC-0 (`evt_2cqz6hk77xwrw`) checked the three declarations in
> scratch on `d5a807141`. The exact `trusted_base()` identity set stayed
> unchanged (114 → 114) over eleven preloaded providers and after the
> accepted client prefix; Dependency owned no trusted identity. This is
> scratch evidence, not assembled AC-T or official conformance execution.

`Algorithm.Graphs.Dependency` must export these three Transparent
checked declarations, in this order in its §2 fence, immediately after
`dependency_order_or_cycle` and before `contains_sound`:

```ken
pub fn order_found (q : Type) (d : DecEq q) (g : Graph q) (answer : OrderOrCycle q d g) : Bool

pub theorem dependency_finds_order
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : Equal Bool (order_found q d g (dependency_order_or_cycle q fq d g)) True

pub theorem dependency_finds_cycle
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (cycle : Cycle q g)
    : Equal Bool (order_found q d g (dependency_order_or_cycle q fq d g)) False
```

`order_found` returns `True` on `HasOrder` and `False` on `HasCycle`,
without inspecting the witness. Given a topological order for `g`, the
first theorem guarantees the decision returns the order arm. Given a
cycle for `g`, the second guarantees the cycle arm. Each law needs
only its displayed witness; it makes no claim that the returned
witness equals the supplied one or that the search selects a particular
order or cycle.

Each proof matches the decision call exactly as written in the goal.
On the expected arm, the classifier reduces to the required Boolean
and `Proved` closes the equality. On the other arm, the supplied witness
and the returned witness contradict `cycle_refutes_order`; `absurd`
discharges the goal. This uses mutual exclusion, not any particular
search strategy or the private `graph_cycle_decision`. No helper,
import, `Axiom`, kernel rule, surface feature or export outside
Dependency is added.

The [seed](../../conformance/stdlib/graphs/seed-dependency-order-exact.md)
uses each law in an open client. Bare `Refl` and `Proved` did not close
`order_answers_order` in D0; those are observations about the probes,
not restrictions on valid proofs. On the worked-example graph with the
single edge `True → False`, the closed classifier result is `True`.
Adding the reverse edge gives a two-vertex cycle and result `False`,
so a constant classifier cannot satisfy both controls. On a fresh
accepted prefix the same-form twin keeps the first graph and claims
`False`. Its `Proved` refuses with `KernelRejected(TypeMismatch)` in
its own declaration because `True` is not `False`; no finer span or
message is required.

The roster through §29 is twenty-four public functions, forty-seven public
theorems and one public constant. No §§1–28 operation or law type changes.

## 30. The decision finds an order for an edgeless graph

> **Section 30 status: DRAFT v0 (SPEC-GRAPHS-EDGELESS-ORDER-FOUND).**
> Architect AC-0 (`evt_132ysxbrz39y6`) checked the law in scratch on
> `6693bb1d4`. This is scratch evidence, not an assembled AC-T run.

`Algorithm.Graphs.Dependency` must export this public Transparent checked
law in its §2 fence, immediately after `dependency_finds_cycle` and before
`contains_sound`. The three §29 declarations stay contiguous:

```ken
pub theorem dependency_finds_order_edgeless
      (q : Type) (fq : Finite q) (d : DecEq q)
    : Equal Bool
        (order_found q d (graph_edgeless q) (dependency_order_or_cycle q fq d (graph_edgeless q)))
        True
```

On `graph_edgeless q`, the actual decision returns `HasOrder`, so its
`order_found` projection is `True`. The client supplies only the displayed
finite-carrier and decidable-equality evidence, not a `TopoOrder` witness.
The law does not prescribe which order the decision returns.

The proof matches `dependency_order_or_cycle q fq d (graph_edgeless q)`
exactly as written in the goal. In `HasOrder`, the classifier reduces to
`True` and `Proved` closes the goal. In `HasCycle`, destructuring `MkCycle`
exposes the first edge's evidence, which reduces to `Equal Bool False True`
because the graph has no edges. `absurd` eliminates that evidence inline.
The proof uses neither `dependency_finds_order` nor the private
`edgeless_walk_start`, which stays private and unchanged. No helper,
import, `Axiom`, kernel rule, surface feature or export outside Dependency
is added.

The open client applies `dependency_finds_order_edgeless q fq d` with all
three binders open. In D0, bare `Refl` did not close that goal by conversion
and bare `Proved` was rejected by the kernel. Neither observation limits
which valid proofs a conforming implementation may accept.

For `Bool` with `bool_finite` and `DecEq_instance_Bool`, `order_found` on
the decision is `True` for the edgeless graph and `False` for a graph
whose only edge is `True → True`. Both closed controls accepted by `Proved`
in D0. On a fresh copy of the accepted prefix, the twin keeps the
self-loop graph and claims `True` by `Proved`. D0 reports
`KernelRejected(TypeMismatch)` in that declaration.
The twin fails because the classifier result differs, not because of the
proof form. No finer span or diagnostic wording is required.

Architect D0 measured unchanged exact trusted `GlobalId` sets (114 → 114)
across the Dependency load with the eleven §29 providers preloaded, and
after checking the accepted prefix. Dependency owned no trusted identity.
The selective import of `edgeless_walk_start` refused in scratch.

The roster through §30 is twenty-four public functions, forty-eight public
theorems and one public constant. No §§1–29 operation or law type changes.
