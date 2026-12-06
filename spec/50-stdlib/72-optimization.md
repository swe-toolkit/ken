# Finite candidate selection and bounded search

> **Status: DRAFT v0 (SPEC-OPTIMIZATION-SEARCH-CONTRACT §1;
> SPEC-OPTIMIZATION-ARGMIN-OPTION §1.4;
> SPEC-OPTIMIZATION-ARGMIN-COST-ORDER-INVARIANCE §1.5;
> SPEC-OPTIMIZATION-ARGMIN-APPEND-SPLIT §1.6;
> SPEC-OPTIMIZATION-ARGMIN-OPTION-COST-ORDER-INVARIANCE §1.7, §3.7;
> SPEC-OPTIMIZATION-ARGMIN-MAP §1.9, §3.9;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH §2;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-BOUND-STABILITY §2.4;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-REFUTED-RANGE §2.5;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-LEAST-HIT §2.6;
> SPEC-OPTIMIZATION-ARGMAX §3;
> SPEC-OPTIMIZATION-ARGMAX-OPTION §3.4;
> SPEC-OPTIMIZATION-ARGMAX-COST-ORDER-INVARIANCE §3.5;
> SPEC-OPTIMIZATION-ARGMAX-APPEND-SPLIT §3.6;
> SPEC-OPTIMIZATION-ARGMIN-ARGMAX-REVERSED-COST §3.10;
> SPEC-OPTIMIZATION-LEAST-K §4;
> SPEC-OPTIMIZATION-LEAST-K-COST-ORDER-INVARIANCE §4.4;
> SPEC-OPTIMIZATION-LEAST-K-PREFIX §4.5;
> SPEC-OPTIMIZATION-LEAST-K-SATURATED §4.6;
> SPEC-OPTIMIZATION-LEAST-K-APPEND-MERGE §4.7;
> SPEC-OPTIMIZATION-LEAST-K-MAP §4.8;
> SPEC-OPTIMIZATION-GREATEST-K §5).** Section 1 specifies
> the non-empty least-cost selector and seven initial laws; its catalog
> module and seed are present on main. Section 1.4's Option selector,
> four laws and seed are also present on main. Section 1.5's checked
> cost-order-invariance export and package-owned seed test are on main;
> prior candidate-local execution is not official conformance or a
> landed trust measurement. Section 1.6's two append-selection laws,
> catalog exports, CV seed and package-owned test are on this base;
> Architect's isolated D0 on `c99b3e998` checked the generic proofs
> with no new `Axiom` and equal scratch trusted identities 114 → 114.
> Earlier candidate-local checks are not official conformance or
> landed trust. Section 2's catalog module and seed are present on
> main. Section 3's greatest-cost selector and seven laws are landed;
> §3.4's Option extension and four laws, and §3.5's conditional
> cost-order-invariance law, have checked catalog exports, seeds and
> package tests on this base. Their earlier checks are not official
> conformance or landed trust. Section 3.6 specifies two public argmax
> append laws: False keeps left, including ties, and True takes right.
> Architect's isolated AC-0 on `1a3b2aa9f` checked both generic
> proofs with no `Axiom` and equal scratch trusted identities
> 114 → 114. This assembled candidate has both §3.6 catalog exports,
> a package-owned test and CV's authored seed. Foundation's two named
> targets passed 2/2 each on implementation tip `886f3557`, with equal
> trusted identity sets 114 → 114; two fixture controls reddened and
> were restored, while the raised keep-left mutation has no verdict
> after a build-lock timeout. The seed is unexecuted, and neither AC-0
> scratch nor parent tests are current-tip execution. No official
> conformance, CI, publication, landing or landed trust is claimed.
> The §2.4 law and package-owned seed test are on main; their local
> execution is not official conformance or landed trust. This candidate
> adds §2.5's public law, catalog theorem, package-owned test and
> CV-authored seed. On catalog tip `161b75d`, both named package tests
> passed 3/3 and the trusted identity set was 114 → 114; declaration
> order was corrected at `1cea32a`, where the bounded-search target
> passed 3/3. These are candidate-local results. On a tree byte-identical
> to prior candidate `aaf1759d6`, Architect extracted the seed's two Ken
> blocks. The accepted client checked successfully. A fresh client copy
> with the appended false claim was rejected at its theorem
> (`KernelRejected TypeMismatch`, span 1271..1377; 1/1, rc 0). This is
> candidate-local scratch evidence, not an official conformance run; no
> CI, publication, landing or landed-trust claim is made. Sections
> 1.7 and 3.7 state the public Option cost-order-invariance laws for
> argmin and argmax, respectively. Architect AC-0 on landed base
> `dd421ad35` checked both generic bodies and the closed discriminator
> in scratch: `ken check` and `ken fmt --check` rc 0, no new `Axiom`,
> unchanged trusted GlobalId identity sets 114 → 114 over the nine-
> provider closure and probe test 2/2. The historical Spec-only child
> `5998938f4` added neither catalog export, CV seed nor package test.
> Foundation's assembled tip `56b8864` contains both checked exports,
> CV's authored seed and the package-owned test. Foundation reports
> its exact-`56b8864` named test 2/2 and unchanged trusted GlobalId
> identity sets 114 → 114 (`evt_6ch2ekksk284x`). This does not attest
> the later status-respinned tip; neither these candidate-local checks
> nor AC-0 scratch establish official conformance-runner execution,
> CI, publication, landing or measured landed trust.
>
> On the `47ccd83b0` base, `argmin`, `argmax`, their Option selectors
> and §4.8's `least_k_map` are already present. Sections 1.9 and 3.9
> specify two new public theorems, not new selectors or Option laws.
> Architect AC-0 (`evt_1f2gafx118qj2`) checked both generic proofs and
> their open clients on that base in scratch, with no new `Axiom` and
> identical trusted `GlobalId` sets (114 → 114). This is not assembled
> AC-T, official conformance, CI or landing evidence for the new laws.
>
> Section 5 specifies stable greatest-cost selection under a `Nat` cost:
> `cost_ge`, `greatest_k`, and eight checked public laws. The §5 evidence
> is Architect AC-0 scratch evidence, not assembled AC-T or official
> conformance execution.

## 1. Least-cost candidate

### 1.1 Carrier, operation and tie rule

The catalog Section is `Algorithm.Optimization`. Its landed module
`Algorithm.Optimization.Argmin`, at
`catalog/packages/Algorithm/Optimization/Argmin.ken.md`, exports:

```ken
pub fn argmin (a : Type) (cost : a → Nat) (xs : NonEmpty a) : a
```

`xs` is the **existing** `Data.Collections.NonEmpty.NonEmpty a`. The
operation selects one of its values, with the **least `Nat` cost** among
all members; when several candidates share that cost, it returns the
**earliest occurrence** in the input. It is defined for every `a` and
`cost : a → Nat`: no equality decision or order on `a` is required.
This is an exact finite-list selection, not a general search engine.
There is no empty-input case because `NonEmpty a` cannot be empty.

The selection is equivalent to a right fold over the head and tail:
compare the best value of the tail against the head, retaining the
head unless the tail's cost is **strictly less** according to
`Data.Numeric.Nat.Order.lt_nat`. The strict comparison, not a
non-strict replacement, ensures that an earlier tied candidate wins.
The `Nat` order's `leq_nat` states the optimality law. This describes
functional behavior, not a proven time or space bound.

The package reuses `NonEmpty`, its public smart constructors and
projections, `Data.Collections.Derived.list_elem`, and the existing
`Nat` order. It introduces no replacement list, membership predicate,
order instance, or kernel feature. The `NonEmptyCons` constructor is
private: clients form values with `nonempty_cons` or
`nonempty_singleton`, use `nonempty_head` and `nonempty_tail`, and
reason about the full ordered input through `nonempty_to_list` and
`nonempty_to_list_shape`. The shape equality transports a proof about
the private head/tail representation to the exported list view.

`list_elem a y (nonempty_to_list a xs)` is the established
**Ω-valued, propositionally truncated membership** of `y` in that
list. It is neither Boolean equality testing on `a` nor a position
witness. Thus the membership and optimality laws do not assume
`DecEq a` and do not assert which index was selected. The earliest
occurrence is specified separately by the tie rule and the checked
recursion equations below, which distinguish equal-cost values even
when they are not equal as values of `a`.

### 1.2 Seven checked laws

The module must export checked proof bodies, not postulates or
unproved goals, for **exactly** the seven interfaces below. In the
signatures, `list_elem` is the existing membership proposition;
`IsTrue (leq_nat …)` uses the proved natural order. The three
selection equations state the exact behavior, including both results
of the strict comparison:

```ken
pub theorem argmin_member
    (a : Type) (cost : a → Nat) (xs : NonEmpty a) :
  list_elem a (argmin a cost xs) (nonempty_to_list a xs)

pub theorem argmin_least
    (a : Type) (cost : a → Nat) (xs : NonEmpty a) :
  (y : a) → list_elem a y (nonempty_to_list a xs)
    → IsTrue (leq_nat (cost (argmin a cost xs)) (cost y))

pub theorem argmin_no_cheaper
    (a : Type) (cost : a → Nat) (xs : NonEmpty a) (y : a) :
  list_elem a y (nonempty_to_list a xs)
    → Equal Bool (lt_nat (cost y) (cost (argmin a cost xs))) False

pub theorem argmin_head_on_tie
    (a : Type) (cost : a → Nat) (x : a) (rest : List a) :
  ((y : a) → list_elem a y rest
    → IsTrue (leq_nat (cost x) (cost y)))
    → Equal a (argmin a cost (nonempty_cons a x rest)) x

pub theorem argmin_singleton (a : Type) (cost : a → Nat) (x : a) :
  Equal a (argmin a cost (nonempty_singleton a x)) x

pub theorem argmin_keeps_head
    (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a) :
  Equal Bool
    (lt_nat (cost (argmin a cost (nonempty_cons a y ys))) (cost x))
    False
    → Equal a (argmin a cost (nonempty_cons a x (Cons a y ys))) x

pub theorem argmin_takes_tail
    (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a) :
  Equal Bool
    (lt_nat (cost (argmin a cost (nonempty_cons a y ys))) (cost x))
    True
    → Equal a
        (argmin a cost (nonempty_cons a x (Cons a y ys)))
        (argmin a cost (nonempty_cons a y ys))
```

`argmin_member` says the result came from the given input rather than
being a fabricated cheaper value. `argmin_least` compares it against
**every** member, conditional on that member's membership proof.
`argmin_no_cheaper` rules out each purported strict improvement by a
member. These cost laws alone do **not** choose among tied candidates:
a selector returning the latest minimum could satisfy all three.
`argmin_head_on_tie` preserves the head if its cost is no greater than
that of any member of `rest`, even if a later value has equal cost.
`argmin_singleton`, `argmin_keeps_head`, and `argmin_takes_tail` fix the
singleton and both branches of every non-singleton selection. A tie
makes the strict comparison `False`, so it takes the keep-head branch.
No extra public law is inferred from these seven interfaces.

For a discriminating finite instance, assign distinct candidates
`3, 2, 0, 1` costs `5, 1, 9, 1`. The output is `2`, **not** the later
minimum `1`. For `3, 0, 1` with those costs, the unique minimum is
`1`, **not** `3` or `0`. A claimed result of `3` in the first case is
beaten by member `2`; a claimed result of `1` in the first case gets
the minimum cost but violates the earliest-tie rule. These two
refusals have different grounds, so neither a cost-only test nor a
tie-only test replaces the generic proof bodies. The separately
owned conformance seed supplies the executable closed instances and
negative controls.

### 1.3 Proof boundary, dependencies and deferred work

Architect D0 on base `17bf5738e` reported a `ken check`-accepted
216-line development of the operation and all seven general laws,
with zero `Axiom`, `postulate`, or `primitive` declarations. The D0
positive seeds checked, four individually enabled false claims were
rejected, and three implementation mutations failed: selecting a
later tie, reversing the cost order, or always retaining the head.
The tie mutation reddened the earliest-tie seed; the order-reversing
and always-head mutations reddened the strict-minimum seed. This is
**Architect-reported scratch evidence**. The §1 catalog module and its
seed are now present on main; that fact does not turn D0's scratch
runs into shipped-seed execution, CI, or a measured landed
`trusted_base()` delta. The landed module carries checked proof bodies
without introducing a new package assumption.

D0's membership proof uses the canonical `NonEmpty` list-view shape
equality, rather than destructuring its inaccessible constructor in a
client. The least proof eliminates truncated `list_elem` only into an
Ω-valued proposition and uses the proved `Nat` order, not an equality
decision on candidates. The Boolean comparison branch is handled with
a bound Boolean and its defining equality in the goal; the branch
proof cannot assume that a match on a computed term refines an
indirectly convertible expression. These are proof-strategy constraints,
not extra public interfaces.

The landed `Data.Numeric.Nat.Order` supplies two generic attached
`lt_nat` bridges: `lt_nat m n = True` implies `leq_nat m n`, and
`leq_nat m n` implies `lt_nat n m = False`. Earlier D0 proved both as
private helpers before that package exported them; the landed
`Argmin` imports their public proofs instead of maintaining duplicate
local order facts. They remain Nat-order laws, not eighth or ninth
optimization laws.

Greatest-cost selection (`argmax`) on `NonEmpty a` under a `Nat` cost
is specified in §3, not deferred. Real-valued and continuous
optimization, infinite or implicit search spaces, heuristics and
approximation guarantees, costs into an arbitrary `Ord`,
multi-objective and lexicographic costs, and top-k over arbitrary
candidate orders remain deferred. Stable selection of multiple results
under a `Nat` cost is specified in §4 for least cost and §5 for greatest
cost; the Option-returning single selector over a
possibly empty `List` is specified in §1.4. The right-fold
description is not a machine-checked complexity result; all
asymptotic and resource claims remain deferred.

### 1.4 Option selector over a possibly empty list

The same `Algorithm.Optimization.Argmin` module extends §1 with a public
selector on the existing `List a`. It branches on the list's shape:
`Nil` returns `None a`; `Cons x rest` constructs the existing
`NonEmpty a` with `nonempty_cons` and returns `Some a` of `argmin` on
that input. No second selection algorithm, equality decision on `a`,
or order on `a` is needed. Its public definition and two checked
selection equations are:

```ken
pub fn argmin_option (a : Type) (cost : a → Nat) (xs : List a) : Option a =
  match xs {
    Nil ↦ None a;
    Cons x rest ↦ Some a (argmin a cost (nonempty_cons a x rest))
  }

pub theorem argmin_option_nil
  (a : Type) (cost : a → Nat) :
  Equal (Option a) (argmin_option a cost (Nil a)) (None a)

pub theorem argmin_option_cons
  (a : Type) (cost : a → Nat) (x : a) (rest : List a) :
  Equal (Option a)
    (argmin_option a cost (Cons a x rest))
    (Some a (argmin a cost (nonempty_cons a x rest)))
```

The `Cons` equality names the existing `argmin` result exactly, so it
inherits the earlier §1.2 earliest-tie behavior without restating its
head, singleton, or branch laws for `List`. `Nil` cannot yield a
`Some` result, and the `Cons` branch cannot yield `None`; this is a
constructor distinction, not a premise about the candidate type.

For a client holding only a list and an observed `Some y`, the module
also exports direct-to-`List` corollaries with checked bodies. The
first recovers truncated membership in the original input:

```ken
pub theorem argmin_option_member
  (a : Type) (cost : a → Nat) (xs : List a) (y : a) :
  Equal (Option a) (argmin_option a cost xs) (Some a y)
    → list_elem a y xs
```

Its private `option_member` predicate selects `Top` for `None` and
`list_elem` for `Some`. A private `argmin_option_member_base` splits
`xs` and uses the existing `argmin_member` in the `Cons` case; `J`
transports that proof along the observed result equality. The second
corollary bounds the selected cost against every input member:

```ken
pub theorem argmin_option_least
  (a : Type) (cost : a → Nat) (xs : List a) (y : a) :
  Equal (Option a) (argmin_option a cost xs) (Some a y)
    → (z : a) → list_elem a z xs
    → IsTrue (leq_nat (cost y) (cost z))
```

Its private `option_least` predicate likewise selects `Top` for
`None`; `argmin_option_least_base` uses the existing `argmin_least` in
the `Cons` case and `J` transports the result. These four helpers are
private proof steps, not additional public laws or trusted premises.
Membership is Ω-valued, not a Boolean equality test on `a`, and the
least-cost law quantifies only over members of the input list. The
other five §1.2 laws remain attached to `argmin`; the `Cons` equation
makes their behavior available without duplicating their interfaces.

Architect AC-0 checked this general development on base `1d82fd8ec`
at exact scratch tip `04f60997a494b12ca04ff91d3208f73a68e33fd5`:
`ken check` rc 0, with no `Axiom`, `Opaque` or `postulate` in the new
source. A scratch false claim of `Some` on `Nil` was refused with E0038.
These are scratch observations, separate from the §1.4 catalog extension.
The package test root-loads that extension, checks its five exports and
private helper boundary, and executes the positive and isolated refused
seed fences. It measures unchanged trusted-base identities on the
checked package; this source and test status claims neither official
conformance-runner execution nor CI, publication or landing. The extension
keeps the helpers private and adds no ambient name outside the existing
module imports.

### 1.5 Invariance under a strict-order-preserving cost transform

`Algorithm.Optimization.Argmin` must export one further public
Transparent theorem with a checked body, not a postulate, with the
following exact type and argument order:

```ken
pub theorem argmin_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : NonEmpty a)
    : Equal a (argmin a (comp a Nat Nat f cost) xs) (argmin a cost xs)
```

The premise says that `f` preserves **and reflects** every strict
comparison of natural costs. It is in public names only: `lt_nat`,
`Equal Bool` and the two natural inputs. In particular, when two
original costs tie, neither strict comparison becomes true after
`f`, so §1.1's earlier tied candidate remains selected. A strictly
increasing transformation may change the numeric costs and need
not be surjective; it cannot change the chosen input value. The
conclusion is structural `Equal a` on the selected candidate,
not equality of costs, a new optimization operation, or a claim
about runtime complexity. It applies to every candidate type,
nonempty input and total cost function without `DecEq a`.

`comp` is the existing public `Core.Function.Combinators.comp`;
`comp a Nat Nat f cost x` computes `f (cost x)`. A lambda used as
an argument inside this public theorem's type is not accepted by
Ken's type-position syntax. A public client may use `f` directly
and discharge `same_order` by any checked proof. For
`f c = add c three`, both sides of the order equality reduce to
the same Boolean, so `Refl` checks on open `i` and `j`. This is
an instance, not a second generic law.

Order equality fixes every Boolean comparison the existing
right-fold selector makes on a tail result and its current head.
The private `select_from_cost_order` inducts over the tail and
transports the induction hypothesis through the head choice;
`choose_cost_order` transports the Boolean comparison with `J`.
Both helpers remain private, and the seven §1.2 laws and the
§1.4 selector and laws retain their existing types and bodies.
This explains Architect's checked D0 route, not a prescribed
implementation strategy.

The premise cannot be omitted. On labelled candidates
`[0, 1, 2, 3]` with respective costs `[5, 2, 7, 2]`, both
`cost` and `add three ∘ cost` select label `1`, the earliest of
two minima away from the head. The constant transform
`f c = Zero` instead ties every candidate and selects head `0`;
claiming it selects the original minimum `1` is false. The
closed seed independently checks each accepted selection and
the flattened transform's actual head result before refusing
the false equality on the **same input**. These instances do
not prove the universally quantified theorem.

Architect's isolated AC-0 on `12e91c41b` checked the generic
proof with `ken check` rc 0, `ken fmt --check` rc 0, no new
`Axiom`, owner-local Transparent status, private helper import
refusals, and unchanged exact scratch `trusted_base()` identities
114 → 114. It also checked the four-label client and its false
flattened-cost claim. That historical D0 and the earlier
spec-and-seed candidate did not deliver the catalog export. The
checked public law, private helpers and package-owned test are now
present on main. The test root-loads
`Argmin`, consumes the full generic public type, checks the accepted
§1.5 client including both independently reduced selection values
and the constant-cost head result, then rejects the isolated false
flattened-cost claim. Its candidate-local trust comparison and seed
execution are not official conformance-runner execution or a landed
trust measurement. The public §1.5 type and its proof boundary remain
unchanged by §3.5 or the §1.6 extension below.

### 1.6 Selection over two appended non-empty parts

`Algorithm.Optimization.Argmin` must export checked, public Transparent
proof bodies for the following two laws in this order, after
`argmin_cost_order_invariant` and before `argmin_option`. Both
`xs` and `ys` use the existing `NonEmpty a`; their concatenation is
`Data.Collections.NonEmpty.nonempty_append`. The comparison asks
whether the best value of the **later** `ys` is strictly cheaper than
the best value of the **earlier** `xs`:

```ken
pub theorem argmin_append_keeps_left
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs))) False
      → Equal a (argmin a cost (nonempty_append a xs ys)) (argmin a cost xs)

pub theorem argmin_append_takes_right
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs))) True
      → Equal a (argmin a cost (nonempty_append a xs ys)) (argmin a cost ys)
```

On `False`, including an equal-cost tie between the two parts, the
append result is the left part's choice. On `True`, the right part is
strictly cheaper and its choice wins. Each part retains §1.1's own
earliest-tie rule, so a tied choice spanning the split is the
**earlier left** choice, even if the left and right values differ.
These are structural `Equal a` results about the selected candidate,
not mere equality of minimum costs. They quantify over every candidate
type and total natural cost function, without `DecEq a`, candidate
ordering, a non-strict cost premise, or exposure of a private helper.
Neither law asserts a function equality or a machine complexity bound.

The generic proof route composes the existing strict selector with
the public `nonempty_append` list-view equality and
`nonempty_to_list_shape`. The private list-fold combination uses
strict-order transitivity and the false-comparison order facts to
preserve the earliest tied result. `choose` remains private, as do
the shared append helpers `select`, `select_view`,
`select_via_view`, `select_append_choice`, `select_from_append` and
`choose_better_assoc`, their order-fact aliases
`holds_at` and `transitive_at`, and the `lt_nat_true_trans` and
`lt_nat_false_trans` facts that instantiate them for `argmin`; none is
an extra public law, trust assumption, or permitted premise in these
types. The proof does not require access to `NonEmptyCons`. Section
1.2's seven interfaces, §1.4's selector and four interfaces, §1.5's
law, and §§2–3 retain their existing operation and law types. The
argmax mirror is §3.6, not part of §1.6.

The assigned closed seed splits labels `0, 1 | 2, 3` with costs
`5, 2 | 2, 7`. Both parts have cost `2` as their minimum, but the
append selects left label `1`; it applies `argmin_append_keeps_left`
and checks the selected label independently with `Proved`. Lowering
label `2`'s cost to `1` instead exercises
`argmin_append_takes_right` and independently selects right label
`2`. A false claim that the original tied append selects the right
part's label `2` is refused at its **appended theorem** after a fresh,
fully accepted prefix. An independent accepted left result and
right result on the same split isolate the difference; these closed
instances do not prove either generic law. The seed and its
package-owned test are CV- and Foundation-owned turns, respectively.

Architect's isolated AC-0 on exact base
`c99b3e998b5993f87acdda57afeaf19a2d72ca8b` checked both generic
bodies, a generic public client, the closed tie and strict-right
instances, and isolated false claims with `ken check` rc 0 for the
accepted fixtures, no `Axiom`, and unchanged scratch `trusted_base()`
GlobalId sets 114 → 114. The private helpers refused import. This is
scratch design evidence, not itself catalog delivery. This assembled
candidate includes the two checked §1.6 catalog exports, the CV seed,
and a package-owned test of the complete accepted client and isolated
later-tie refusal. Candidate-local checks pass 2/2, and a true-neighbor
mutation reddens the isolated refusal at its behavioral assertion.
Neither the scratch D0 nor these candidate-local checks are official
conformance-runner execution, CI, publication, landing or landed trust.
No new primitive, kernel or surface feature is introduced.

### 1.7 Option selector under a strict-order-preserving cost transform

`Algorithm.Optimization.Argmin` must export the following public
Transparent checked theorem immediately after `argmin_option_least`
and before `argmax`. Its binder order is §1.5's, with `List a` in
place of `NonEmpty a`. This is the fifth public `argmin_option` law
alongside §1.4's four; it does not change any existing law or operation
signature:

```ken
pub theorem argmin_option_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : List a)
    : Equal (Option a) (argmin_option a (comp a Nat Nat f cost) xs) (argmin_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        a
        (Option a)
        (argmin a (comp a Nat Nat f cost) (nonempty_cons a x rest))
        (argmin a cost (nonempty_cons a x rest))
        (Some a)
        (argmin_cost_order_invariant a cost f same_order (nonempty_cons a x rest))
  }
```

The premise is §1.5's strict-order-preservation premise, unchanged.
The conclusion is structural `Equal (Option a)` of the selected
options, not equality of numeric costs. `Nil` reduces to two `None`
results; its proof uses `Proved`, not `Refl`, because the reduced goal
is not syntactically Eq-headed. On `Cons`, §1.5's checked `Equal a`
is lifted through `Some` with public `cong`. There is no extra
premise, new import or exported helper. Section 1.4's operation and
four public laws and §1.5's public type and proof body remain unchanged.

The shared closed seed at
`conformance/stdlib/optimization/seed-argmin-option-cost-order-invariance.md`
uses five labels with costs `[5, 2, 7, 2, 7]`: the original and
order-preservingly shifted selectors choose `Some 1`, the earlier of
the tied minima, whereas a flattened cost chooses head `Some 0`.
Its `Nil` application checks the empty case. The isolated false
flattened-cost equality is paired with the shifted-cost accepted
control on the **same list and `Proved` proof form**. A `Refl` body
refuses both and cannot discriminate the premise; the false claim
on `Nil` would instead be true. These closed rows distinguish the
behavior but do not prove this generic law.

Architect's AC-0 on landed base `dd421ad35` checked the generic
body, a closed accepted client and the isolated flattened-cost
refusal in scratch, with `ken check` and `ken fmt --check` rc 0, no
new `Axiom`, equal nine-provider trusted GlobalId sets 114 → 114
and probe test 2/2. The historical Spec-only child `5998938f4`
stated the law and proof form without the catalog export, CV seed or
package test. Foundation's assembled tip `56b8864` includes all
three; its named package test passed 2/2 with unchanged trusted
GlobalId identity sets 114 → 114 (`evt_6ch2ekksk284x`). These are
Foundation's exact-`56b8864` checks, not tests of the later status
respin or official conformance-runner execution, CI, publication,
landing or measured landed trust.

### 1.8 Option selection over two appended non-empty parts

`Algorithm.Optimization.Argmin` must export two public Transparent checked
laws immediately after `argmin_option_cost_order_invariant` and before
`argmax`. Both inputs are `Cons` lists; each law has exactly the
corresponding §1.6 `lt_nat` premise on their non-empty views:

```ken
pub theorem argmin_option_append_keeps_left
      (a : Type) (cost : a → Nat)
      (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmin a cost (nonempty_cons a y ys)))
          (cost (argmin a cost (nonempty_cons a x xs))))
        False
      → Equal (Option a)
          (argmin_option a cost
            (list_append a (Cons a x xs) (Cons a y ys)))
          (argmin_option a cost (Cons a x xs))

pub theorem argmin_option_append_takes_right
      (a : Type) (cost : a → Nat)
      (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmin a cost (nonempty_cons a y ys)))
          (cost (argmin a cost (nonempty_cons a x xs))))
        True
      → Equal (Option a)
          (argmin_option a cost
            (list_append a (Cons a x xs) (Cons a y ys)))
          (argmin_option a cost (Cons a y ys))
```

A `False` comparison keeps the left option, including a tie between
parts; `True` takes the strictly cheaper right option. These are
structural `Equal (Option a)` conclusions about selected values, not
cost equality. `list_append` on the first `Cons` and `nonempty_append`
on the first `nonempty_cons` give the same ordered input. Each proof
lifts its checked §1.6 sibling through `Some a` by `cong`; no extra
premise, `Axiom`, import or helper is needed. The two-`Cons` restriction
does not assert an append-split law when either input is `Nil`, and no
existing operation or law type changes. The Architect's AC-0 D0 is
scratch feasibility evidence, not official conformance, CI or landed
trust measurement; the generic laws require checked catalog bodies.

### 1.9 Selection of mapped candidates

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem directly after `argmin_append_takes_right` and before
`argmin_option`.

```ken
pub theorem argmin_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : NonEmpty a)
    : Equal b
        (argmin b cost (nonempty_map a b f xs))
        (f (argmin a (comp a b Nat cost f) xs))
```

Selecting the least-cost mapped candidate equals selecting from the
original candidates under `cost ∘ f` and then mapping the result.
The conclusion is equality of values in `b`, not just equality of
costs. Mapping preserves candidate order, and both routes compare the
same costs, so both retain the earliest minimum on a tie. There is
no premise on `f`: it may be non-injective. This is a map of candidates,
not the change of cost with fixed candidates in §1.5. Section 4.8 gives
the corresponding list law for `least_k`.

Import `nonempty_map` into the existing `Data.Collections.NonEmpty`
import list, bringing its attached `list_view` proof into scope. `comp`
is the existing import from `Core.Function.Combinators`. The proof
uses the public nonempty list views rather than matching on the private
`NonEmpty` constructor. The shared proof transports the list induction
through `list_view` for `nonempty_map` and `nonempty_to_list_shape`.
The selection step compares `cost (f y)` with `cost (f x)` in both
routes; applying `f` to the chosen branch then gives the same value.
`select_map`, `select_from_map` and `choose_map` remain private in the
selection block before `select`; §3.9 uses the same argument with the
arguments to `lt_nat` reversed.

Section 1.9 did not export an Option-form law. Clients could handle
`Nil` by computation (`None` on both sides) and lift the nonempty law
through `Some b` for `Cons`. The client below checked in the
Architect's §1.9 D0 and is not a package export. The public Option-form
laws for both selectors are in §4.9.

```ken
theorem option_client
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (x : a) (rest : List a)
    : Equal (Option b)
        (argmin_option b cost (map a b f (Cons a x rest)))
        (Some b (f (argmin a (comp a b Nat cost f) (nonempty_cons a x rest)))) =
  cong b (Option b)
    (argmin b cost (nonempty_map a b f (nonempty_cons a x rest)))
    (f (argmin a (comp a b Nat cost f) (nonempty_cons a x rest)))
    (Some b)
    (argmin_map a b f cost (nonempty_cons a x rest))
```

For the closed discriminator, use candidates `[0,1,2]`, identity cost,
and `f` mapping them to `[2,1,0]`. Both routes in the law select `0`.
Using the uncomposed identity cost on the right instead selects `0`
before mapping, yielding `2`. Architect AC-0 accepted the composed
law application and refused the uncomposed claim with
`KernelRejected(TypeMismatch)`. The closed `Equal Nat` value checks
use `Proved`, not `Refl`, because the true goals reduce to `Top`.

## 2. Least witness below a finite bound

> **Section 2 status: DRAFT v0 (SPEC-OPTIMIZATION-BOUNDED-SEARCH;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-BOUND-STABILITY §2.4;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-REFUTED-RANGE §2.5;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-LEAST-HIT §2.6;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-AGREE §2.7;
> SPEC-OPTIMIZATION-BOUNDED-SEARCH-OFFSET-SPLIT §2.8;
> SPEC-OPTIMIZATION-FIND-BELOW-NONE-SHRINK §2.9;
> SPEC-OPTIMIZATION-FIND-BELOW-WITNESS-REBOUND §2.10).** The
> original three general laws, catalog module and seed are present on
> main. Section 2.4's fourth law was checked in Architect D0; its
> catalog export and package-owned test are on main. The roots-loaded
> test checks the authored seed, the complete public type, and the
> rejected `None` counterpart. These local tests do not establish
> official conformance-runner execution, CI or landed trust. Section
> 2.5 adds the converse as the fifth public law. The candidate carries
> its catalog theorem, package-owned test and CV-authored seed. The
> seed's two Ken blocks received the focused scratch check recorded in
> the opening status. It has not been run by the official conformance
> runner. Candidate-local catalog tests and scratch checks are not
> official conformance, CI, publication, landing or a landed trust
> measurement. Architect's AC-0 scratch
> checked the law and its discriminator, not an assembled tip. No
> candidate-wide test, official conformance, CI, publication, landing
> or measured landed trust is inferred from that scratch evidence.
> Section 2.7 specifies the seventh public law, for predicates agreeing
> strictly below a bound. Architect AC-0 `evt_3y46rz605bx8m` ruled
> the isolated D0 on `aae4ffa6f1d884148d63cc437d777d2a72ff84e8`
> CLEAN: generic harness 2/2, equal 114-element scratch trusted
> GlobalId sets, no added `Axiom` or `postulate`, and the bound-ten
> false claim refused at its own theorem. This does not test the §2.7
> Spec child, an assembled candidate or official conformance, CI,
> publication, landing or measured landed trust.
> Section 2.8 specifies the eighth and ninth public laws. Architect's
> isolated AC-0 on `9286f8fec` checked both laws and their open clients
> without added `Axiom` or postulate, preserving the exact scratch
> trusted `GlobalId` set (114 → 114). This is not assembled AC-T,
> official conformance, CI, publication, landing or measured landed trust.
> Section 2.9 specifies the tenth public law. Architect's isolated AC-0 on
> `2d4cdc1b4` checked it and its seed clients without added `Axiom` or
> postulate, preserving the exact scratch trusted `GlobalId` set
> (114 → 114). This is not assembled AC-T, official conformance, CI,
> publication, landing or measured landed trust.
> Section 2.10 specifies the eleventh public law. Architect AC-0
> `evt_6kdspad1vw2xm` checked the law and its clients on an isolated D0
> from `3ac4e7e75`, with identical exact trusted `GlobalId` sets
> (114 → 114) and no new `Axiom`. This is not assembled AC-T, official
> conformance, CI, publication, landing or measured landed trust.

### 2.1 Carrier and result

The catalog Section remains `Algorithm.Optimization`. Its landed
module `Algorithm.Optimization.BoundedSearch`, at
`catalog/packages/Algorithm/Optimization/BoundedSearch.ken.md`, exports:

```ken
pub fn find_below (p : Nat → Bool) (bound : Nat) : Option Nat
```

The search domain is the **finite, explicitly bounded** range of natural
numbers `0 ≤ n < bound`. For a Boolean predicate `p`, `find_below`
returns `Some Nat n` for the **least** `n` in that range with
`p n = True`; if no such `n` exists, it returns `None Nat`. At bound
`Zero`, the range is empty and the result is `None Nat`. The carrier
`Option Nat` is the existing prelude sum with `None` and `Some`:
neither a new container nor an equality decision on predicates is
introduced. Unlike §1's `argmin`, the operation receives a finite
numeric bound and a predicate, not an already populated `NonEmpty a`.
This does not specify infinite or unconstrained implicit search.

The contract is **extensional**. In particular, it does not prescribe
search direction, recursion shape, early exit, a predicate-call count,
or an asymptotic or resource bound. Implementations satisfying the
three laws below may use different evaluation strategies.

### 2.2 Three checked laws

The module must export checked proof bodies, not postulates or unproved
goals, for the three generic theorem interfaces below, plus the
bound-stability law of §2.4. The result-equality premises connect each
claim to the actual `Option` result, and
`Data.Numeric.Nat.Order.lt_nat` supplies strict order:

```ken
pub theorem find_below_sound
      (p : Nat → Bool) (bound : Nat) (n : Nat)
    : Equal (Option Nat) (find_below p bound) (Some Nat n)
      → And (Equal Bool (lt_nat n bound) True) (Equal Bool (p n) True)

pub theorem find_below_least
      (p : Nat → Bool) (bound : Nat) (n : Nat)
    : Equal (Option Nat) (find_below p bound) (Some Nat n)
      → (m : Nat) → Equal Bool (lt_nat m n) True → Equal Bool (p m) False

pub theorem find_below_complete
      (p : Nat → Bool) (bound : Nat)
    : Equal (Option Nat) (find_below p bound) (None Nat)
      → (m : Nat) → Equal Bool (lt_nat m bound) True → Equal Bool (p m) False
```

`find_below_sound` establishes both the strict upper bound and the
predicate hit whenever a result is `Some n`. `find_below_least` rules
out any earlier hit: **every** `m < n` has `p m = False`.
`find_below_complete` rules out **every** hit within the bound when
the result is `None`. Together, these laws determine the returned
value or its absence; they do not add a witness for a result reported
as `None`, an unconstrained search domain, or a cost guarantee.

For a discriminating finite instance, take `p n` to mean `2 < n`.
Bound `10` returns `Some 3`, **not** `Some 5` even though `5` also
satisfies `p`: the smaller witness `3` beats it. `None` at bound `10`
is false because `3` is a hit. Bound `3` returns `None` because none
of `0, 1, 2` satisfies `p`, and bound `Zero` also returns `None`.
A claimed `Some 2` at bound `3` is false for a different reason:
`p 2 = False`. These are behavioral illustrations, not a claim that
the conformance seed has been run by the official conformance runner.

### 2.3 Proof evidence and boundary

Architect D0 on landed base `0cd98b0cd` reported `ken check` rc 0 for
a 167-line development of the operation and all three general laws,
with zero `Axiom`, `postulate`, `primitive`, or opaque declarations. The
D0 positive client seeds checked; three individually appended false
claims were refused at their own declarations. Mutating the
implementation to prefer a later witness, never report a witness, or
include the bound made the proof development fail, and restoring each
mutation restored rc 0. These are **Architect-reported scratch
results**. The §2 catalog module and seed are now present on main;
these earlier D0 results do not establish shipped-seed execution, CI,
or a landed trust-identity measurement.

The D0 proof route inducts over the finite bound with a private
outcome invariant: a missing result means no hit below the bound; a
found result carries proofs that its witness is below the bound,
satisfies the predicate, and has no earlier hit.
Transport along the result equality yields the three public laws
without requiring a new `Option` injectivity or discrimination law.
The proof of the missing case also uses the private Nat fact that
`m < Suc b` but not `m < b` forces `m = b`. Splitting on a
**separately bound `Bool` variable** rather than matching dependently
on an indirectly computed `p b` avoids assuming a refinement the
elaborator does not provide. These explain the D0 evidence; no
private helper is an additional public law or a mandated
implementation strategy. Section 2.4 introduces a fourth public law
with its own private `leq_suc_not_leq_same` proof helper.

Section 1.4 now specifies the `Option`-returning selector over a
possibly empty `List`: it wraps `argmin` after distinguishing `Nil`
from `Cons`, not a search over a numeric range. It adds no §2 law.
General implicit or infinite search, heuristics and approximations,
arbitrary candidate orders, and machine-checked performance guarantees
remain outside this bounded contract.

### 2.4 Bound stability for an observed witness

The existing `Algorithm.Optimization.BoundedSearch` module must export
one further **public Transparent theorem** with a checked proof body,
not a postulate. Its name, argument order and exact public type are:

```ken
pub theorem find_below_stable
      (p : Nat → Bool) (bound : Nat) (larger : Nat) (n : Nat)
    : Equal Bool (leq_nat bound larger) True
      → Equal (Option Nat) (find_below p bound) (Some Nat n)
      → Equal (Option Nat) (find_below p larger) (Some Nat n)
```

For every Boolean predicate and natural bounds with
`leq_nat bound larger = True`, an observed `Some n` below `bound`
remains **the same** `Some n` at `larger`. The observed result is the
second premise, as in the existing soundness and leastness laws. The
non-strict `leq_nat` premise covers an unchanged bound as well as a
strictly greater one; no distinctness or positive-extension premise
is required. The statement is not a promise about predicate calls,
search direction or computational cost.

The premise directly states the order relation a client ordinarily
knows. A client with an extension written `add bound extra` can apply
this same law using the existing public Nat-order fact
`leq_nat_add_left_bound bound extra`. The reverse choice—requiring an
additive decomposition rather than `leq_nat bound larger = True`—would
oblige such an order-only client to derive an additional decomposition
lemma that the current Nat-order interface does not export. No second
public bound-stability law is introduced for the additive spelling.

The Architect's checked proof inducts on `larger`. With `larger = Zero`,
the premises contradict either a nonzero `bound` or a `Some` result at
`bound = Zero`. At `Suc below`, it splits on the computed Boolean
`leq_nat bound below` **with its equation**. If true, the inductive
hypothesis finds the same `Some n` below `below`, which `find_next`
keeps at `Suc below`. Otherwise a new private Nat-order helper
`leq_suc_not_leq_same` shows `bound = Suc below`, and equality
transport reuses the observed result. The helper belongs directly
after the existing private `lt_suc_not_lt_same`; it is not a public
fifth law or a new assumption. The proof changes no §1–3 operation
or existing theorem, and uses only the existing private `find_next`,
congruence, symmetry and transitivity. Matching on a computed order
comparison supplies an explicit equation, not a refinement inferred
from an indirectly convertible expression.

There is **no corresponding `None`-stability law for growing bounds**.
For `above_two n = lt_nat two n`, `find_below above_two three` is `None`,
while `find_below above_two ten` is `Some three`. Growing a bound can
introduce a first hit; the accepted same-premise `Some` result and the
refused false `None` conclusion are paired in the closed seed at
`conformance/stdlib/optimization/seed-bounded-search-bound-stability.md`.
`None` does persist when the bound shrinks; §2.9 states that law.
The finite instance checks the boundary but does not prove the
generic theorem. Architect's isolated D0 at landed base `0bb872591`
checked the generic body (`ken check` and `ken fmt --check` rc 0), two
probe tests, no new `Axiom`, and identical scratch `trusted_base()`
GlobalId sets 114 → 114. The §2.4 catalog export and a roots-loaded
package test are now on main; that test checks its full generic
interface, the seed's accepted client, and refusal of the same-premise
false `None` claim. The test measures identical exact `trusted_base()`
GlobalId sets before and after loading (114 → 114), and refuses selective
import of the private helper. These local checks are **not** official
conformance-runner execution, CI, publication, landing or a landed trust
measurement.

### 2.5 A fully refuted range returns no witness

`Algorithm.Optimization.BoundedSearch` must export a public
Transparent theorem with a checked body, immediately after
`find_below_complete` and before `find_below_stable`. Its exact public
type takes the predicate and bound first, then a refutation for every
natural number strictly below that bound:

```ken
pub theorem find_below_refuted
      (p : Nat → Bool) (bound : Nat)
    : ((m : Nat) → Equal Bool (lt_nat m bound) True → Equal Bool (p m) False)
      → Equal (Option Nat) (find_below p bound) (None Nat)
```

This is the converse of §2.2's `find_below_complete`: a `None` result
refutes every in-range predicate hit, and a refuted range now entails
`None`. There is no premise about the predicate outside the bound,
no finite enumeration supplied by the client, and no promise of
`None` when the bound grows. The conclusion concerns the actual
`Option Nat` result, not a new search operation or a performance
bound.

The ruled proof route binds the computed `Option Nat` outcome and
carries its result equation through a private case analysis. In the
`Some n` case, `find_below_sound` yields both `lt_nat n bound = True`
and `p n = True`; the premise gives `p n = False` at that same `n`, a
contradiction. The `None` case establishes the result directly. The
private `refuted_outcome_none` helper is not imported or mentioned in
the public type, and no new assumption, primitive, kernel or surface
form is needed. Sections 1–3 retain their existing operation and law
types. Architect's exact-base AC-0 checked the generic law and helper
in scratch with no new `Axiom` and equal trusted identity sets
114 → 114. The assembled candidate adds the catalog theorem,
package-owned test and CV-authored seed. On a tree byte-identical to
prior candidate `aaf1759d6`, Architect extracted the seed's two Ken
blocks. The accepted client checked successfully; a fresh client copy
with the appended false claim was rejected at its theorem
(`KernelRejected TypeMismatch`, span 1271..1377; 1/1, rc 0). This
candidate-local scratch evidence is not an official conformance run.
Component-local checks and scratch evidence do not establish official
conformance-runner execution, CI, publication, landing or landed trust.

### 2.6 The least in-range hit is returned

`Algorithm.Optimization.BoundedSearch` must export a public Transparent
theorem with a checked body, immediately after `find_below_refuted`.
Its exact public type takes the predicate, bound and candidate `n`
first, then an in-range premise, a hit premise and a refutation of
every earlier hit, in that order:

```ken
pub theorem find_below_least_hit
      (p : Nat → Bool) (bound : Nat) (n : Nat)
    : Equal Bool (lt_nat n bound) True
      → Equal Bool (p n) True
      → ((m : Nat) → Equal Bool (lt_nat m n) True → Equal Bool (p m) False)
      → Equal (Option Nat) (find_below p bound) (Some Nat n)
```

The law complements §2.2's `find_below_sound` and
`find_below_least`: if `n` is within the bound, `p n` is `True`
and every `m < n` is refuted, the actual result is `Some n`. The
premises are sufficient without a supplied search outcome, a
positive bound beyond `n < bound`, or an order on arbitrary
predicates. A `None` result under these premises contradicts
`find_below_complete` at `n`; an observed `Some k` with `k < n`
contradicts the refuted prefix, and `n < k` contradicts
`find_below_least` using the hit at `n`. The remaining natural-number
order case yields `k = n`. The private `hit_outcome_some` case helper
carries the observed result equation; it is not a seventh public law.
No new Nat-order theorem, trichotomy helper, function extensionality,
`Axiom`, kernel rule or surface feature is required. Sections 1–3
retain all their prior operation and law types.

For a closed discriminator, let `above_two m` be true exactly when
`two < m`. At bound `ten`, its least hit is `three`; an accepted
client applies this law to an in-range hit and the refuted prefix,
then a same-form `Proved` control claims the result `Some four` for
`above_three` at bound `ten`. In a fresh copy of that accepted client,
the claim `find_below above_two ten = Some Nat four` by `Proved` is
refused: `three` is an earlier hit. `Refl` refuses both forms and is
not evidence of this distinction. Architect's exact-base AC-0 D0
reported a 2/2 scratch test, identical `trusted_base()` GlobalId sets
114 → 114, unchanged `Axiom` grep, two existing bounded-search
package targets 3/3 each, and strict census 1/1. Its false `Proved`
claim was rejected at its own theorem with `KernelRejected
TypeMismatch`, and its same-form control was accepted. This is
scratch evidence, not an assembled-candidate gate, official
conformance execution, CI, publication, landing or a measured landed
trust result.

### 2.7 Predicates agreeing below the bound search alike

`Algorithm.Optimization.BoundedSearch` must export one further public
Transparent theorem with a checked proof body, immediately after
`find_below_stable` and before the private `find_next`. Its exact
public name, argument order and type are:

```ken
pub theorem find_below_ext
      (p : Nat → Bool) (q : Nat → Bool) (bound : Nat)
    : ((m : Nat) → Equal Bool (lt_nat m bound) True → Equal Bool (p m) (q m))
      → Equal (Option Nat) (find_below p bound) (find_below q bound)
```

For every `m` strictly below `bound`, the premise equates the Boolean
results of `p m` and `q m`. That is sufficient for both searches to
return the same `Option Nat`, including `None` when neither finds a
hit. No equality of predicate functions, function extensionality,
pointwise premise at or above the bound, or new search operation is
required. This law compares two predicates; the preceding six public
laws each constrain a search for one predicate. It does not prescribe
search direction, evaluation count or runtime cost.

A checked proof inducts over `bound`. In the successor case, public
`lt_nat::trans` and `lt_nat::self_suc` restrict the pointwise premise
to the predecessor's range for the induction hypothesis. Congruence
transports the equal recursive results through `find_next`; a new
private `find_next_ext` compares that step when the two predicate
values at the predecessor agree. This helper goes immediately after
private `find_next_correct` and before `found_at_correct`, and does
not become an eighth public law. No `Axiom`, postulate, new kernel
form or surface rule is needed. The operation and the six earlier
public law types of §§1–3 remain unchanged; §2.7 adds only this
seventh bounded-search law.

The closed discriminator takes `above_two m` to mean `two < m` and
`never m` to be `False`. Both predicates agree below `three`, so the
bound-three equality follows by the law; the same-form `Proved`
control also checks. At bound `ten`, the predicates disagree at
`three`, so the same `Option Nat` equality claimed by `Proved` is
refused at its own theorem (`KernelRejected TypeMismatch`, span
1147..1273 in the appended D0 client). This refusal and its accepted
control differ only in the bound. Architect's isolated D0 reported
2/2 and identical before/after 114-element `trusted_base()` identity
sets with zero added `Axiom` or `postulate`; this is scratch design
evidence, not a Spec-child test, official conformance execution,
CI, publication, landing or measured landed trust.

### 2.8 Split a search after a refuted prefix

`Algorithm.Optimization.BoundedSearch` must export two public Transparent
checked theorems directly after `find_below_ext` and before the private
`find_next`, in the order below. `add` comes from
`Data.Numeric.Nat.Arithmetic`.

```ken
pub theorem find_below_offset
      (p : Nat → Bool) (q : Nat → Bool) (offset : Nat) (width : Nat) (n : Nat)
    : ((m : Nat) → Equal Bool (lt_nat m width) True → Equal Bool (q m) (p (add offset m)))
      → Equal (Option Nat) (find_below p offset) (None Nat)
      → Equal (Option Nat) (find_below q width) (Some Nat n)
      → Equal (Option Nat) (find_below p (add offset width)) (Some Nat (add offset n))

pub theorem find_below_offset_none
      (p : Nat → Bool) (q : Nat → Bool) (offset : Nat) (width : Nat)
    : ((m : Nat) → Equal Bool (lt_nat m width) True → Equal Bool (q m) (p (add offset m)))
      → Equal (Option Nat) (find_below p offset) (None Nat)
      → Equal (Option Nat) (find_below q width) (None Nat)
      → Equal (Option Nat) (find_below p (add offset width)) (None Nat)
```

The first premise relates `q m` to `p (add offset m)` only for indices
strictly below `width`. Neither law requires agreement at or above
`width`. The second premise rules out all hits below `offset`. Then the
last premise determines the full search result: a hit at `n` in the
shifted search gives a hit at `add offset n`; no hit in the shifted
search gives `None`. At `width = Zero`, the agreement premise is
vacuous and the full search is just the refuted prefix.

The None companion is not a None-stability law (§2.4). It requires
both parts to have no hit, not merely the first. If the first part
already has a hit, §2.4's `find_below_stable` keeps that earlier hit;
a later shifted hit cannot replace it. In the D0 controls with hits
at 5 and 7, splitting at 3 with width 4 gives the shifted hit 2 and
full hit 5. With the same offset and width 2, the full result is
`None` because the bound 5 excludes its endpoint. Splitting instead
at 6 with width 2 has shifted hit 1, but the first part already hits
at 5. The claimed `None` premise for that first part refuses; the
full search returns 5, not 7.

The proofs share induction on `width`, retaining `None` or translating
`Some` by adding the offset. That outcome translation stays private
and appears in neither public type. After §2.8 the module exports
`find_below` plus nine public laws; §2.9 adds a tenth. No §1–§2.7
operation or law type changes.

### 2.9 A refuted search stays refuted at a smaller bound

`Algorithm.Optimization.BoundedSearch` must export this public Transparent
theorem directly after `find_below_stable` and before `find_below_ext`:

```ken
pub theorem find_below_none_shrink
      (p : Nat → Bool) (bound : Nat) (larger : Nat)
    : Equal Bool (leq_nat bound larger) True
      → Equal (Option Nat) (find_below p larger) (None Nat)
      → Equal (Option Nat) (find_below p bound) (None Nat)
```

The only premises are that `bound ≤ larger` and that the search with
predicate `p` returns `None` below `larger`. The same predicate then
returns `None` below `bound`. This is the downward `None` companion to
§2.4, not an upward stability law: §2.4's `above_two` returns `None`
below `three` but `Some three` below `ten`.

For each `m < bound`, the inline order step uses `lt_nat.to_leq_suc`
to obtain `Suc m ≤ bound`, `leq_nat.trans` to obtain `Suc m ≤ larger`,
and `lt_nat.from_leq_suc` to obtain `m < larger`. At `larger`,
`find_below_complete` uses the observed `None` to prove
`Equal Bool (p m) False`. `find_below_refuted` at `bound` uses that
pointwise refutation to conclude `None` for the smaller search.
The proof adds no helper and changes no import.

The module exports `find_below` plus ten public laws, eleven public
names in all. No §1–§2.8 operation or law type changes.

### 2.10 A found witness remains the result at any bound above it

`Algorithm.Optimization.BoundedSearch` must export this public Transparent
law in its definition fence, directly after `find_below_none_shrink` and
before `find_below_ext`:

```ken
pub theorem find_below_witness_rebound
      (p : Nat → Bool) (bound : Nat) (other : Nat) (n : Nat)
    : Equal Bool (lt_nat n other) True
      → Equal (Option Nat) (find_below p bound) (Some Nat n)
      → Equal (Option Nat) (find_below p other) (Some Nat n) =
  λbelow.
    λfound.
      find_below_least_hit
        p
        other
        n
        below
        (and_snd
          (Equal Bool (lt_nat n bound) True)
          (Equal Bool (p n) True)
          (find_below_sound p bound n found))
        (find_below_least p bound n found)
```

The first premise places the witness strictly below `other`. The second
records that the search with the same predicate `p` found `n` below
`bound`. There is no order premise between `bound` and `other`. Unlike
§2.4, which carries a witness only to a larger or equal bound, this law
also works at a smaller bound that is still above the witness. Section
2.9 carries only an absence to a smaller or equal bound. Neither of
those laws is replaced.

`find_below_sound` at `bound` gives the conjunction of the witness bound
and the hit `p n = True`. The existing `and_snd` projects the hit;
`find_below_least` at `bound` refutes all `m < n`. At `other`,
`find_below_least_hit` combines `n < other`, the hit and the refuted
prefix to conclude `Some Nat n`. The proof does not use `n < bound`
as a separate premise. No helper, import, `Axiom` or export outside
`BoundedSearch` is added.

The seed is
[`seed-bounded-search-witness-rebound.md`](../../conformance/stdlib/optimization/seed-bounded-search-witness-rebound.md).
In Architect D0, `witness_rebound_open` applies the law with all four
parameters open. Substituting `Refl`, `Proved` or the observed result
as the conclusion proof did not close that goal. With the bounds fixed
at ten and four but `p` still open, the law application accepted and
`Proved` did not close the goal. These are scratch observations, not
refusal requirements for other ways to prove a valid goal.

With `above_two`, independent `Proved` controls compute `Some Nat three`
below ten and four, and `None Nat` below three. D0 checked the downward
law application from ten to four and, separately, an upward application
from four to ten. The same-form control retains only the true premise
that the search below ten found three, and proves `Some Nat three`
below four. The refused twin appends to a fresh copy of the accepted
prefix and changes only that target bound to three. Its `λfound. Proved`
was refused with `KernelRejected(TypeMismatch)` within the appended
declaration, whose conclusion is false. It neither tries to prove a
false order premise nor assumes one; adding that false premise makes
the implication vacuous, not a refusal case.

The Architect's scratch target `arch_d0_rebound` passed 1/1. With
Conjunction, Transport, LawfulClasses, Nat Order and Nat Arithmetic
preloaded, the trusted `GlobalId` sets were identical before and after
the BoundedSearch load (114 → 114). BoundedSearch owned no trusted
identity, and the accepted client added none. The scratch check does not
establish assembled AC-T, official seed execution, CI or landing.

The module exports `find_below` plus eleven public laws, twelve public
names in all. No §1–§2.9 operation or law type changes.

## 3. Greatest-cost candidate

> **Section 3 status: DRAFT v0 (SPEC-OPTIMIZATION-ARGMAX;
> SPEC-OPTIMIZATION-ARGMAX-OPTION §3.4;
> SPEC-OPTIMIZATION-ARGMAX-COST-ORDER-INVARIANCE §3.5;
> SPEC-OPTIMIZATION-ARGMAX-APPEND-SPLIT §3.6).** The §3.1–§3.2
> operation and seven laws, plus their seed, are present on main.
> Architect checked §3.4 on an isolated D0 from `914cfbda0`; the
> §3.4 exports, seed and package-owned test are now on main. Those
> package checks are not official conformance or landed trust.
> Section 3.5's catalog law, seed and package-owned test are on this
> base; its earlier isolated D0 on `6e778c2d5` does not establish
> official conformance or landed trust. Section 3.6 specifies two
> public argmax append laws; Architect's isolated AC-0 on `1a3b2aa9f`
> checked them with no new `Axiom` and equal scratch trusted identity
> sets 114 → 114. This assembled candidate includes both checked
> §3.6 catalog exports, the package-owned test and CV's authored seed.
> Foundation's named argmax and argmin targets each passed 2/2 with
> equal trusted identity sets 114 → 114 on implementation tip
> `886f3557`; two fixture-only controls reddened and were restored.
> The raised keep-left mutation has no verdict after a build-lock
> timeout. The seed has not been Ken-checked or officially run, and
> neither scratch AC-0 nor parent tests are current-tip execution.
> No CI, publication, landing or landed trust is claimed.

### 3.1 Carrier, operation and tie rule

The existing `Algorithm.Optimization.Argmin` module extends its
`NonEmpty a` selectors with:

```ken
pub fn argmax (a : Type) (cost : a → Nat) (xs : NonEmpty a) : a
```

For every candidate type `a` and total `cost : a → Nat`, `argmax`
returns a member of `xs` with the **greatest natural cost**. Among
candidates tied for that cost, it returns the **earliest occurrence**.
No `DecEq a` or order on candidates is required. An empty-input
case is excluded by `NonEmpty`; this operation neither returns an
`Option` nor changes `argmin_option`'s §1.4 contract.

At each non-empty head/tail decomposition, a candidate selected from
the tail replaces the head only if the head's cost is **strictly less**
than the tail candidate's cost under `lt_nat`. An equal-cost tail
candidate does not replace the earlier head. This is the observable
choice fixed by the branch laws below, not a requirement to expose a
particular fold or helper. Like §1, membership uses the existing
Ω-valued, propositionally truncated `list_elem` over
`nonempty_to_list`, and optimality uses the established `Nat` order.
No position witness, equality decision on `a`, new built-in, or
complexity guarantee is introduced.

### 3.2 Seven checked laws

The same module must export proof bodies for **exactly** these seven
new public theorem interfaces. The order predicates refer to the
actual cost of the selected input member; all quantification over
`y` in the greatest-cost law is conditioned on input membership:

```ken
pub theorem argmax_member (a : Type) (cost : a → Nat) (xs : NonEmpty a)
    : list_elem a (argmax a cost xs) (nonempty_to_list a xs)

pub theorem argmax_greatest (a : Type) (cost : a → Nat) (xs : NonEmpty a)
    : (y : a) → list_elem a y (nonempty_to_list a xs)
      → IsTrue (leq_nat (cost y) (cost (argmax a cost xs)))

pub theorem argmax_no_costlier (a : Type) (cost : a → Nat) (xs : NonEmpty a) (y : a)
    : list_elem a y (nonempty_to_list a xs)
      → Equal Bool (lt_nat (cost (argmax a cost xs)) (cost y)) False

pub theorem argmax_head_on_tie (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : ((y : a) → list_elem a y rest → IsTrue (leq_nat (cost y) (cost x)))
      → Equal a (argmax a cost (nonempty_cons a x rest)) x

pub theorem argmax_singleton (a : Type) (cost : a → Nat) (x : a)
    : Equal a (argmax a cost (nonempty_singleton a x)) x

pub theorem argmax_keeps_head (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a)
    : Equal Bool (lt_nat (cost x) (cost (argmax a cost (nonempty_cons a y ys)))) False
      → Equal a (argmax a cost (nonempty_cons a x (Cons a y ys))) x

pub theorem argmax_takes_tail (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a)
    : Equal Bool (lt_nat (cost x) (cost (argmax a cost (nonempty_cons a y ys)))) True
      → Equal a (argmax a cost (nonempty_cons a x (Cons a y ys)))
          (argmax a cost (nonempty_cons a y ys))
```

`argmax_member` excludes an invented greater-cost value;
`argmax_greatest` bounds every member by the selected cost; and
`argmax_no_costlier` excludes a strictly more expensive input member.
Those three laws alone do not choose among tied maxima. When every
member of `rest` costs at most the head, `argmax_head_on_tie` returns
the head even if another member costs the same. The singleton and
strict-comparison branch laws determine both outcomes for every
non-singleton input. A tie makes the comparison `False` and keeps
the earlier head. These seven are additional to, and do not change,
§1.2's seven `argmin` laws or §1.4's four Option laws.

For a finite discriminator, set costs `0 ↦ 9`, `1 ↦ 1`, `2 ↦ 1`,
and every value at least `3 ↦ 5`. On `[1, 3, 2, 4]`, `3` and `4`
tie for the greatest cost, so the result is `3`, **not** later `4`.
Replacing on a non-strict comparison would instead return `4` and
violate the earliest-tie rule while still meeting greatest-cost
optimality. On `[3, 0, 1]`, the strictly greater-cost `0` wins.
These are illustrative instances of the general laws, not shipped
conformance results; the closed seed is separately owned.

### 3.3 Proof boundary and deferred work

Architect's isolated D0 on `136f959ad` reported package `ken check`
and `ken fmt --check` rc 0, 114→114 identical `trusted_base()` GlobalId
sets, and no `Axiom`, `Opaque`, or `Primitive` among 41 package-owned
declarations. A generic client restating all eight `argmax` statements
checked. The closed earliest-tie control selected `3` and its
later-tie refusal `4` reached the kernel's `TypeMismatch`; a local
non-strict selector reversed those two observations. These are
Architect-reported D0 measurements for §3.1–§3.2; the separately
delivered §3.4 package test executes its authored seed.

The checked D0 shares a private selection fold and membership proof
between `argmin` and `argmax`, with a private greatest-cost proof and
order helpers for the new direction. The public declarations of
`argmin`, its seven laws, and `argmin_option` and its four laws stay
unchanged. Fold sharing is a package design choice, not another public
selector, law, dependency, or required execution strategy.

Option-returning maximization on a possibly empty input is specified
in §3.4, and append-split selection in §3.6; neither is deferred.
Arbitrary candidate orders or equality decisions, continuous
optimization, approximation guarantees and performance bounds remain
outside §3. Stable top-k selection under a `Nat` cost is specified
separately in §4 for least cost and §5 for greatest cost.

### 3.4 Greatest-cost Option selector over a possibly empty list

For a possibly empty `List a`, the same
`Algorithm.Optimization.Argmin` module extends §3 with:

```ken
pub fn argmax_option (a : Type) (cost : a → Nat) (xs : List a) : Option a =
  match xs {
    Nil ↦ None a;
    Cons x rest ↦ Some a (argmax a cost (nonempty_cons a x rest))
  }
```

The selected member has the greatest `Nat` cost and retains §3.1's
earliest-tie rule. This constructor split does not grant a public
position witness or require a new selector primitive. The four public
checked interfaces are exactly:

```ken
pub theorem argmax_option_nil
      (a : Type) (cost : a → Nat)
    : Equal (Option a) (argmax_option a cost (Nil a)) (None a)

pub theorem argmax_option_cons
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : Equal
        (Option a)
        (argmax_option a cost (Cons a x rest))
        (Some a (argmax a cost (nonempty_cons a x rest)))

pub theorem argmax_option_member
      (a : Type) (cost : a → Nat) (xs : List a) (y : a)
    : Equal (Option a) (argmax_option a cost xs) (Some a y) → list_elem a y xs

pub theorem argmax_option_greatest
      (a : Type) (cost : a → Nat) (xs : List a) (y : a)
    : Equal (Option a) (argmax_option a cost xs) (Some a y)
      → (z : a)
      → list_elem a z xs
      → IsTrue (leq_nat (cost z) (cost y))
```

The first law holds on `Nil`; the second exposes the `Cons` case
through public `nonempty_cons` and `argmax`. The remaining two are
direct-to-`List` corollaries conditioned on an observed `Some y`.
They do not assert that a result exists on `Nil` or require `DecEq a`,
an order on `a`, or function extensionality. The checked development
proves the `Nil` law with `Proved` and the `Cons` law with `Refl`.
Private `option_greatest`, `argmax_option_member_base`, and
`argmax_option_greatest_base` use the existing private
`option_member` predicate without changing it. The `Nil`/`Cons`
proof split and `J` follow §1.4, but the `_base` proofs remain
selector-specific: none of these helpers is a fifth public law.
The §1.2, §1.4 and §3.2 public types and proof bodies stay unchanged.

Architect's checked §3.4 D0 from `914cfbda0` reported `ken check` and
`ken fmt --check` rc 0 on the extended package, no new `Axiom`, and
114→114 identical `trusted_base()` identities over its eight
providers. The four new generic laws were consumed by a scratch
client; the `Nil`, singleton and tied-maximum controls and five
false-claim probes were checked separately in scratch. Those are
Architect-reported measurements. The landed §3.4 package test instead
loads its catalog exports and checks the seed's accepted client and
each isolated refused theorem. It checks the exact trusted-base
identities relative to the provider closure, without claiming a
landed trust measurement. No ambient name beyond the
package's current census row or change to existing selectors is
required. Option minimization remains §1.4. The `argmax_option`
contract adds no `argmax` law, generic Option search or runtime-cost
promise. Section 5 separately relates greatest-cost top-k at `k = 1`
to the single-result selector.

### 3.5 Invariance under a strict-order-preserving cost transform

`Algorithm.Optimization.Argmin` must export one more public Transparent
checked theorem immediately after `argmax_takes_tail` and before
`argmax_option`. Its exact name, binder order and type are:

```ken
pub theorem argmax_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : NonEmpty a)
    : Equal a (argmax a (comp a Nat Nat f cost) xs) (argmax a cost xs)
```

As in §1.5, `same_order` states equality of each strict Nat-order
comparison before and after the transform: it both preserves and
reflects strict order. The premise names only public `lt_nat`,
`Equal Bool`, and Nat indices. The result is structural `Equal a`
of the two selected **input values** for any type `a`, total cost
function and nonempty input. It is not equality of transformed
numeric costs, an operation on arbitrary orders, or a runtime-cost
claim. Equal original costs cannot become strictly ordered under
`f`; unchanged strict comparisons also preserve the earlier winner
when the maximum is tied away from the head. No `DecEq a` is needed.
`comp` is the existing public `Core.Function.Combinators.comp`,
not a new selector or a lambda in a public type position.

The §1.5 `argmin_cost_order_invariant` theorem keeps its exact public
type, including its sole `same_order` premise and `NonEmpty a` input.
No §1.2, §1.4, §3.2 or §3.4 public operation or law changes. The
existing private `select_from_cost_order` and `choose_cost_order`
can serve both laws by taking a private `better : Nat → Nat → Bool`
and a private equality premise for that comparison. For argmin,
`better` is `lt_nat` and its existing public `same_order` is used
unchanged. For argmax, `better` is the existing private `costlier`:
`costlier challenger incumbent` reduces to
`lt_nat incumbent challenger`, so `same_order j i` supplies the
reversed comparison without a second public premise. The old argmin
proof boundary remains one private selection lemma (whose private
choice step is likewise shared): its body passes `lt_nat` to the
generalized lemma, while its public type is byte-identical.
Generalizing those helpers does not export them or change the
theorem clients import. The helpers
and `costlier` remain private. This states the checked D0 route;
Foundation owns its catalog implementation, with no new import,
assumption, built-in, or trusted-base entry.

The premise is necessary. Label the four candidates `0, 1, 2, 3`,
with respective costs `5, 7, 2, 7`. For `f c = add c three`, the
strict-order comparisons agree on open costs and both selectors
independently return label `1`, the **earlier of the two tied maxima**
and not the head. A constant transform `flattened c = Zero` instead
turns every cost into a tie and returns head `0`; the original
selector still returns `1`. A refused claim equating those two
selections on the same input must be isolated after a fresh accepted
prefix. The seed checks the original result, shifted result and
flattened head independently before refusing the false equality at
its own proof term. Closed examples discriminate the premise; they
do not establish the generic checked law.

Architect's isolated AC-0 on exact landed base
`6e778c2d5288219287884de49eb53fb278ba98ea` checked the
generic proof and both public argmin/argmax types, `ken check` and
`ken fmt --check` rc 0, no new `Axiom`, package-owned Transparent
status, three private import refusals, and equal scratch
`trusted_base()` identity sets 114 → 114. Its accepted seed client
and separately refused flattened-cost claim also checked as expected;
the existing five named optimization package-test binaries passed
in that scratch overlay. Those are Architect D0 observations, not
shipped §3.5 execution. The catalog export was absent on the spec
author's base; this assembled candidate adds its checked proof and
a package-owned test that root-loads the complete accepted seed and
refuses the isolated false claim. The generalized helpers remain
private, and §1.5's public type is unchanged. Neither scratch D0 nor
these candidate-local checks establish official conformance-runner
execution, CI, publication, landing or a landed trust measurement.

### 3.6 Selection over two appended non-empty parts

> **Section 3.6 status: DRAFT v0
> (SPEC-OPTIMIZATION-ARGMAX-APPEND-SPLIT).** Architect's isolated
> AC-0 on `1a3b2aa9f` checked both generic proofs with no new
> `Axiom`, equal scratch trusted GlobalId identity sets 114 → 114,
> and a tie/strict-right client. This assembled candidate has both
> checked public exports, a package-owned test and CV's closed seed.
> On implementation tip `886f3557`, the named argmax and argmin
> targets each passed 2/2 and compared trusted GlobalId identity sets
> equal at 114 → 114. Two fixture-only refusal controls compiled, went
> red and were restored; `reject_keep_left_on_raised` has no verdict
> after a build-lock timeout. The seed is authored but has not been
> Ken-checked or officially conformance-run. AC-0 is isolated scratch
> evidence; the parent checks did not rerun on the current tip. No CI,
> publication, landing or landed trust is claimed.

`Algorithm.Optimization.Argmin` must export checked public Transparent
proof bodies for two laws, in the following order, immediately after
`argmax_cost_order_invariant` and before `argmax_option`. Both parts
are `NonEmpty a`, with `nonempty_append a xs ys` the existing append.
The public comparison asks whether the left part's selected cost is
strictly lower than the right part's selected cost:

```ken
pub theorem argmax_append_keeps_left
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmax a cost xs)) (cost (argmax a cost ys))) False
      → Equal a (argmax a cost (nonempty_append a xs ys)) (argmax a cost xs)

pub theorem argmax_append_takes_right
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmax a cost xs)) (cost (argmax a cost ys))) True
      → Equal a (argmax a cost (nonempty_append a xs ys)) (argmax a cost ys)
```

When the comparison is `False`, including a tied maximum across the
split, the appended selection equals the left part's choice. When it
is `True`, the right part is strictly costlier and its choice wins.
Each part retains §3.1's earliest-tie rule internally, so even when
the two parts select different equal-cost values, the combined choice
is the earlier left one. These are structural `Equal a` results about
selected input values, not merely equality of maximum costs. They
hold for every candidate type and total natural cost function,
without `DecEq a`, a candidate order, a non-strict cost premise, or a
private name in either public type. No function equality or runtime
complexity bound is asserted.

The proofs share §1.6's private append helpers generalized over the
strict comparator `better`, rather than duplicating the induction
for `argmax`. The `argmin` proof passes `lt_nat`; the `argmax` proof
passes the private `costlier`, which reduces to
`lt_nat incumbent challenger`. This makes each private choice
Boolean definitionally
equal to its public `lt_nat` premise. The generic induction uses the
True and False transitivity facts for the chosen comparator, but
neither is an additional public premise. `choose`, `costlier`,
`select`, `select_view`, `select_via_view`, `holds_at`,
`transitive_at`, `select_append_choice`, `select_from_append`,
`choose_better_assoc`, `lt_nat_true_trans`, `lt_nat_false_trans`,
`costlier_true_trans` and `costlier_false_trans` all stay private.
The two existing §1.6 public types and all other §1–§3.5 operation
and law types remain unchanged; no new `Axiom`, public Nat law,
primitive, kernel or surface feature is required.

The assigned closed seed uses labels `0, 1 | 2, 3` with costs
`2, 7 | 7, 1`: the maximum ties across parts, so the appended
selector returns left label `1`, independently checked by `Proved`
in addition to applying `argmax_append_keeps_left`. Raising label
`2`'s cost to `8` makes the comparison `True` and selects right
label `2` through `argmax_append_takes_right`, again checked
independently. A claim that the tied original append selects the
right part's label `2` must refuse after a fresh accepted prefix.
Separate positive selections of both parts isolate the tie: a
selector that takes right on ties would produce a different value.
These closed cases discriminate the branch rule; the generic laws
rest on checked proof bodies, not the closed instances.

### 3.7 Option selector under a strict-order-preserving cost transform

`Algorithm.Optimization.Argmin` must export the `argmax_option` twin
as a public Transparent checked theorem immediately after
`argmax_option_greatest` and before the private `argmin_from`. Its
binder order and premise are §3.5's, with `List a` in place of
`NonEmpty a`. This is the fifth public `argmax_option` law alongside
§3.4's four; existing operation and law types remain unchanged:

```ken
pub theorem argmax_option_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : List a)
    : Equal (Option a) (argmax_option a (comp a Nat Nat f cost) xs) (argmax_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        a
        (Option a)
        (argmax a (comp a Nat Nat f cost) (nonempty_cons a x rest))
        (argmax a cost (nonempty_cons a x rest))
        (Some a)
        (argmax_cost_order_invariant a cost f same_order (nonempty_cons a x rest))
  }
```

The same unchanged strict-order-preservation premise preserves and
reflects the comparisons used by §3.5. The result is structural
`Equal (Option a)` of selected input values, not equality of costs.
On `Nil`, both results reduce to `None`, so the proof is `Proved`;
`Refl` is refused on the reduced goal. On `Cons`, the public §3.5
law lifts through `Some` by `cong`. This does not change the types
or bodies of §3.4's four laws or §3.5's non-empty law.

The same CV seed names the five-label list with costs
`[5, 2, 7, 2, 7]`. The original and shifted selectors choose
`Some 2`, the earlier of the tied maxima; the flattened selector
chooses head `Some 0`. It applies this law on that list and on
`Nil`. An isolated false flattened-cost equality is refused at
its own claim and compared with the accepted shifted-cost control
on the same list, both using `Proved`. On `Nil`, flattening would
preserve the `None` result and is no counterexample. These are
closed behavioral discriminators, not the generic proof.

Architect AC-0 on `dd421ad35` checked this twin and the min law
with `ken check` and `ken fmt --check` rc 0, no new `Axiom`,
unchanged scratch trusted GlobalId identity sets 114 → 114 over
the nine-provider closure and probe test 2/2. The historical Spec-only
child `5998938f4` contained no §3.7 catalog export, CV seed or package
test. Foundation's assembled tip `56b8864` contains all three.
The corresponding package-owned test,
`crates/ken-elaborator/tests/cat_optimization_argmin_option_cost_order.rs`,
must check both laws as public Transparent exports, a selective-import
generic client, the actual CV seed and exact provider-preloaded trusted
identity-set equality.
Foundation reports this test passed 2/2 with unchanged trusted GlobalId
identity sets 114 → 114 on exact `56b8864` (`evt_6ch2ekksk284x`).
These candidate-local checks are distinct from AC-0 scratch and do not
attest the later status respin, official conformance-runner execution,
CI, publication, landing or measured landed trust.

### 3.8 Greatest-cost Option selection over two appended non-empty parts

`Algorithm.Optimization.Argmin` must export the two public Transparent
checked `argmax_option` twins immediately after
`argmax_option_cost_order_invariant` and before the private
`argmin_from`. Their single premises are §3.6's left-versus-right
strict comparison on the two non-empty views:

```ken
pub theorem argmax_option_append_keeps_left
      (a : Type) (cost : a → Nat)
      (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmax a cost (nonempty_cons a x xs)))
          (cost (argmax a cost (nonempty_cons a y ys))))
        False
      → Equal (Option a)
          (argmax_option a cost
            (list_append a (Cons a x xs) (Cons a y ys)))
          (argmax_option a cost (Cons a x xs))

pub theorem argmax_option_append_takes_right
      (a : Type) (cost : a → Nat)
      (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmax a cost (nonempty_cons a x xs)))
          (cost (argmax a cost (nonempty_cons a y ys))))
        True
      → Equal (Option a)
          (argmax_option a cost
            (list_append a (Cons a x xs) (Cons a y ys)))
          (argmax_option a cost (Cons a y ys))
```

`False` keeps the earlier left choice even when the two parts tie;
`True` takes the strictly costlier right choice. Both conclusions
are structural equalities of `Option a`, not of costs. The two-`Cons`
append reduces to the same input as §3.6's `nonempty_append` on the
corresponding `nonempty_cons` values, so each checked sibling lifts
through `Some a` with `cong`. No extra premise, `Axiom`, import or
helper is added. Neither law makes a claim for an empty input or
changes any existing §3 operation or law type. The Architect's D0
checks only scratch feasibility; official conformance, CI and landed
trust remain separate gates.

### 3.9 Selection of mapped candidates

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem directly after `argmax_append_takes_right` and before
`argmax_option`.

```ken
pub theorem argmax_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : NonEmpty a)
    : Equal b
        (argmax b cost (nonempty_map a b f xs))
        (f (argmax a (comp a b Nat cost f) xs))
```

Selecting the greatest-cost mapped candidate equals selecting under
`cost ∘ f` and then mapping the result. Both sides use the same strict
cost comparisons, keeping the earliest maximum when costs tie. As in
§1.9, the result is equality in `b` with no premise on `f`. The proof
reuses §1.9's private helpers. At §3.9, the Option form was a client
consequence by cases, not a public law. Section 4.9 specifies the
public Option form.

On §1.9's reversing fixture both sides of the law give `2`. The
uncomposed selection on the original candidates instead gives `2`
before mapping, yielding `0`. Architect AC-0 accepted the composed
claim and refused the uncomposed claim with `KernelRejected(TypeMismatch)`.

### 3.10 Minimum selection under a reversed cost

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem directly after `argmax_cost_order_invariant` and before
`argmax_append_keeps_left`:

```ken
pub theorem argmin_reversed_cost_argmax
      (a : Type)
      (cost : a → Nat)
      (reversed : a → Nat)
      (reverses : (x : a) → (y : a) → Equal Bool (lt_nat (reversed x) (reversed y)) (lt_nat (cost y) (cost x)))
      (xs : NonEmpty a)
    : Equal a (argmin a reversed xs) (argmax a cost xs)
```

The premise quantifies over every pair of values of `a`. It says that
`x` is strictly cheaper than `y` under `reversed` exactly when `x` is
strictly costlier than `y` under `cost`. The conclusion equates the
selected candidates, not their costs. If two candidates tie under `cost`,
neither strict comparison holds in either direction under `reversed`, so
they tie there as well. Both selectors keep the earliest tied candidate.
The theorem does not require a transform on all of `Nat` or a `DecEq a`.

Unfold the selectors to `select_from` on the same head and tail. The
private helper `select_from_order_agree`, placed directly before
`select_from_cost_order`, proves equality of choices when two pairs of
cost and comparison functions agree pointwise on candidates. On an
empty tail both return the head. In the Cons case, the induction
hypothesis aligns the two tail choices via `J`; pointwise agreement
then aligns the Boolean decision under `choose` via `cong`. The public
law uses the pairs `(reversed, lt_nat)` and `(cost, costlier)`.
`costlier (cost x) (cost y)` reduces to `lt_nat (cost y) (cost x)`, so
`reverses` supplies agreement as written, without swapping its arguments.
The existing `select_from_cost_order` is unchanged, `costlier` stays
private, and no import, `Axiom` or export outside Argmin is added.

The [seed](../../conformance/stdlib/optimization/seed-argmin-argmax-reversed-cost.md)
uses the open law and a closed instance on labels `[0, 1, 2]` with costs
`[1, 2, 2]` and reversed costs `[1, 0, 0]`. A separate proof establishes
reversal for all labels, not just those in the list. Both selectors return
label `1`, the earlier of the tied optima, in independent closed controls.
The fresh-prefix twin uses the same cost on both sides, with labels
`[0, 1]` at costs `[1, 2]`. Its `Proved` claim of equality is false:
separate `Proved` controls give `0` for the minimum and `1` for the maximum.
The twin does not try to pass a false reversal premise to the law.

Architect AC-0 (`evt_4s7twack1z03n`) checked the law and helper in
scratch on `57a74dc27`. The package check exited 0. The exact trusted
`GlobalId` sets were equal (114 → 114), with no Argmin-owned trusted
identity. The helper's selective import was refused. The open `Refl`
probe refused on nonconvertibility; bare `Proved` and passing
`λx. λy. reverses y x` were kernel-rejected with `TypeMismatch`. The
closed twin was kernel-rejected with `TypeMismatch` in its own
declaration. These are scratch observations, not assembled AC-T,
official seed execution, CI or landing evidence.

## 4. Stable selection of the k least-cost candidates

> **Section 4 status: DRAFT v0 (SPEC-OPTIMIZATION-LEAST-K).** Architect's
> isolated AC-0 on `20406f350` found the generic definition and eight
> public law types feasible: 15 named consumer test binaries passed
> 43/43 rows, no new `Axiom` appeared, and the exact 114-element scratch
> `trusted_base()` GlobalId sets agreed. Architect's subsequent B1–B8
> correction requires reusing `Data.Collections.Derived.take` instead of
> the D0's duplicate `list_take`. The D0 and ruling establish design
> feasibility; they do not test the corrected implementation or this
> spec child, a CV seed, an assembled tip, official conformance, CI,
> publication, landing or measured landed trust.

### 4.1 Carrier, operation and stable order

`Algorithm.Optimization.Argmin` must export `cost_le` and `least_k`
with these public types and defining equations. `cost_le` compares
only the natural costs of two candidates. `least_k` returns a prefix
of the stable, non-decreasing cost sort of the entire input:

```ken
pub fn cost_le (a : Type) (cost : a → Nat) (x : a) (y : a) : Bool =
  leq_nat (cost x) (cost y)

pub fn least_k (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) : List a =
  take a k (sort a (cost_le a cost) xs)
```

The list is the existing `List a`, and `take`, `sort`, `filter`,
`eq_from_ord`, `is_sorted` and `list_elem` belong to the existing
`Data.Collections.Derived` package. `take` already has the required
recursive body and is public on this base; this contract reuses
that **same** operation rather than adding `list_take`. On `Zero`
it returns `Nil a`; on a positive count and `Cons h t`, it retains
`h` and takes the remaining count from `t`; on `Nil`, it returns
`Nil a` for every count. `sort` uses `cost_le` so a cheaper value
precedes a costlier one. When costs tie, the earlier input occurrence
precedes the later one. This fixes the returned list's order, not
merely its length or collection of costs. It is an exact finite-list
selection, not a complexity or resource guarantee. The candidate
type `a` needs no `DecEq a`, order, or position witness.

### 4.2 Eight checked public laws

The module must export checked, public Transparent bodies for all
eight theorem interfaces below. They have the stated argument order
and types. In particular the two class laws quantify over **values**
and use `eq_from_ord` on natural-cost order, not an equality decision
on the candidate type.

```ken
pub theorem least_k_length
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Nat (length a (least_k a cost k xs)) (min k (length a xs))

pub theorem least_k_member
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a)
    : list_elem a y (least_k a cost k xs) → list_elem a y xs

pub theorem least_k_sorted
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : is_sorted a (cost_le a cost) (least_k a cost k xs)

pub theorem least_k_ties_earliest
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (w : a)
    : Equal
        (List a)
        (filter a (eq_from_ord a (cost_le a cost) w) (least_k a cost k xs))
        (take
          a
          (length a (filter a (eq_from_ord a (cost_le a cost) w) (least_k a cost k xs)))
          (filter a (eq_from_ord a (cost_le a cost) w) xs))

pub theorem least_k_cheaper_class_selected
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    : list_elem a y (least_k a cost k xs)
      → list_elem a z xs
      → Equal Bool (lt_nat (cost z) (cost y)) True
      → Equal
        (List a)
        (filter a (eq_from_ord a (cost_le a cost) z) (least_k a cost k xs))
        (filter a (eq_from_ord a (cost_le a cost) z) xs)

pub theorem least_k_separation
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    : list_elem a y (least_k a cost k xs)
      → list_elem a z xs
      → (list_elem a z (least_k a cost k xs) → Bottom)
      → IsTrue (leq_nat (cost y) (cost z))

pub theorem least_k_one_nil
      (a : Type) (cost : a → Nat)
    : Equal (List a) (least_k a cost (Suc Zero) (Nil a)) (Nil a)

pub theorem least_k_one_cons
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : Equal
        (List a)
        (least_k a cost (Suc Zero) (Cons a x rest))
        (Cons a (argmin a cost (nonempty_cons a x rest)) (Nil a))
```

`least_k_length` takes exactly the smaller of `k` and the input
length; `least_k_member` rules out invented selected values.
`list_elem` is the existing Ω-valued, propositionally truncated
membership, not an equality algorithm on `a` and not an occurrence
index. `least_k_sorted` constrains the adjacent cost order.
For a fixed `w`, `eq_from_ord` compares both cost directions, and
`filter` extracts the values in `w`'s cost class, retaining their
input order. `least_k_ties_earliest` says the selected class is an
**initial segment** of that input class, including repeated values;
a later tied occurrence cannot precede an earlier one. When any
selected `y` costs strictly more than an input `z`,
`least_k_cheaper_class_selected` says the **entire** cheaper class,
not just one value of that class, occurs in the result. The two
classes are compared without deciding equality of candidates.

`least_k_separation` bounds every selected cost by that of every
input value absent from the result. Its third premise is the
negation of value membership, not a claim about an unselected
occurrence of a value also present elsewhere in the result. This
law alone does not determine multiplicity or earliest-tie order;
length, sortedness and the class laws retain those obligations.
At `k = 1`, `least_k_one_nil` gives the empty list, corresponding
to `argmin_option`'s `None`, and `least_k_one_cons` gives the
singleton list of the existing `argmin` choice, corresponding to
`argmin_option`'s `Some`. The two constructor cases express unit
agreement without adding a ninth public law or a new Option/List
adapter. Every theorem requires a checked body, not an `Axiom`,
postulate, proof hole or assumption about candidate equality.

### 4.3 Finite discriminator, proof boundary and deferrals

On distinct labels `A, B, C, D` with respective costs `2, 1, 2, 3`,
`least_k` on `[A, B, C, D]` returns `[]` at `k = 0`, `[B, A]` at
`k = 2`, `[B, A, C]` at `k = 3`, and `[B, A, C, D]` at `k = 9`.
The result `[B, D]` at `k = 2` wrongly skips cheaper `A`; `[B, C]`
at `k = 2` wrongly prefers a later tied value to `A`. A closed
accepted client for `k = 0` uses `Proved`: the equality of empty
lists reduces to `Top`, where `Refl` refuses. The accepted `k = 2`,
`k = 3`, `k = 9` controls and both refused twins use `Refl` on their
respective list equalities. The twins are checked after fully
accepted same-form prefixes; their rejection at their own claim
must not be mistaken for an import or fixture failure. Architect's
D0 measured these forms in scratch. The CV-owned closed seed and
official conformance are separate evidence, not supplied by §4.

The corrected proof factoring publishes the existing `take` body
unchanged, with attached public `length`, `member`, `sorted` and
`filter_prefix` proofs; `length` delegates to the existing private
`length_take_min`, which remains private. The `filter` proof
`empty_if_none`, the public `list_sorted_head_bounded` helper, and
public insert/sort laws live in `Data.Collections.Derived` where
their operations live. In particular, that package must export the
following public attached comparator-congruence proofs. They have
no cost, Nat or Argmin-specific parameter:

```ken
pub proof comparator_cong for insert
      (a : Type)
      (le1 : a → a → Bool)
      (le2 : a → a → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 x y))
      (x : a)
      (xs : List a)
    : Equal (List a) (insert a le1 x xs) (insert a le2 x xs)

pub proof comparator_cong for sort
      (a : Type)
      (le1 : a → a → Bool)
      (le2 : a → a → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 x y))
      (xs : List a)
    : Equal (List a) (sort a le1 xs) (sort a le2 xs)
```

The stable cost-class proof uses the totality
and transitivity already proved for natural `leq_nat`, not new
premises on callers. The shared `bool_false_of_not_true` lemma
belongs to `Core.Classes.LawfulClasses`; neither package duplicates
it. In `Argmin` the public `cost_le`, `least_k` and eight laws lead,
and private induction helpers follow. These are package-factoring
and proof-boundary requirements, not new optimization law types.
`Perm`'s equality function is not used to impose `DecEq a`.

Architect's D0 found all eight generic types feasible with no added
trust and observed mutations of position-only selection, duplicated
cheapest output, skipped cost classes and later-tie selection fail
in scratch; its B1–B8 correction was not a candidate run. This
section adds no `argmin`, `argmin_option`, `argmax`, `argmax_option`
or `find_below` operation or law type change in §§1–3. Section 5
specifies the greatest-cost dual. Arbitrary candidate-order or non-`Nat`
cost variants, infinite or implicit search, heuristic or approximate
results, and runtime complexity or memory bounds remain outside §4.

### 4.4 Invariance under a strict-order-preserving cost transform

`Algorithm.Optimization.Argmin` must export one further public checked
Transparent theorem after `least_k_one_cons` and before `argmax`. Its
exact name, binder order and type are:

```ken
pub theorem least_k_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (k : Nat)
      (xs : List a)
    : Equal (List a) (least_k a (comp a Nat Nat f cost) k xs) (least_k a cost k xs)
```

The transformed cost is on the left. The same `same_order` premise as
§§1.5, 1.7, 3.5 and 3.7 requires `f` to preserve **and reflect**
every strict comparison of natural costs; it is neither a premise
about the candidate type nor a claim that `f` preserves the numeric
costs themselves. The conclusion is structural equality of the
selected **lists**, including the input-relative order of tied
values, for every `a`, `cost`, `k` and finite `xs`. It needs no
`DecEq a` or additional condition on `f`. The existing `comp`
composes `f` with `cost`; no new selection operation is introduced.

The two public Derived proofs in §4.3 keep comparator congruence at
the owners of `insert` and `sort`, not as Argmin-specific copies. The
checked route derives pointwise equality of `cost_le` from
`same_order` using the existing Nat order bridge; it then applies
`sort::comparator_cong` and carries the resulting equality through
`take`. Bridge proofs local to `least_k` remain private. These are
proof dependencies, not additional premises or public optimization
law types; the eight §4.2 law signatures stay unchanged.

The premise cannot be dropped. For a constant transform
`f c = Zero`, transformed `lt_nat (f i) (f j)` reduces to `False`,
while `lt_nat i j` remains open on `i` and `j`. Architect's
X-FLAT-LAW D0 refusal was at this `same_order` premise, not a
rejection of the conclusion of the stated law. At `i = Zero`,
`j = Suc Zero`, the original comparison is `True`, so that constant
transform does not satisfy the premise. On §4.3's four-label input,
flattening the cost preserves input order and yields `[A, B]` at
`k = 2`, whereas the original cost yields `[B, A]`. The separate
CV-owned seed supplies same-form accepting controls and the false
claim's refusal; this section does not treat D0 as official
conformance or an assembled-tip test.

Architect's checked scratch patch on `7fa8d4e58` established the
ruled generic public law and both public attached types without a
new `Axiom`, with disjoint-root trusted identity sets 114 = 114.
That is D0 evidence only, not a committed catalog child, a landed
trust measurement, CI, publication or landing. No existing §§1–4.3
operation or law type, kernel or surface rule changes here.

### 4.5 Prefix stability across selection bounds

> **Section 4.5 status: DRAFT v0
> (SPEC-OPTIMIZATION-LEAST-K-PREFIX).** Architect's AC-0
> `evt_76a9z7987y4wt` ruled a detached D0 on the older base
> `fd523a842465c0bc185140167143ad457d51bc37`. With the same
> provider-first loading, exact trusted GlobalId sets remained equal
> (114 → 114). Derived-owned declarations rose 187 → 188 (public
> heads 66 → 67), and Argmin-owned declarations rose 104 → 105
> (public heads 49 → 50). No fallback fired and no `Axiom` was
> added. The later authoring base `a731359837ec650464b0d17f3f03d64088ec1609`
> does not turn that D0 into a current-base check. These are scratch
> observations, not a check of this `/spec` child, the CV-owned seed,
> the catalog child or assembled tip, official conformance, CI,
> publication, landing or measured landed trust.

`Data.Collections.Derived` must export the following public checked
attached proof immediately after `filter_prefix for take` and before
the private `derived_take_sorted_tail`. It is a generic property of
`take`, not a private Argmin helper:

```ken
pub proof prefix for take
      (a : Type) (k : Nat) (n : Nat) (xs : List a)
    : Equal Bool (leq_nat k n) True
      → Equal (List a) (take a k (take a n xs)) (take a k xs)
```

The premise says `k ≤ n` in the existing public `leq_nat` decision.
It is not a bound expressed specifically as `add`, and it permits
reuse for any two bounds. It is necessary: at `k = 3` and `n = 2`,
`take 3 (take 2 [A,B,C,D])` is `[A,B]`, while
`take 3 [A,B,C,D]` is `[A,B,C]` (X-BOUND). The closed refusal
of the attempted law application lies at the false bound proof;
it is not an input rejection by either `take` call. The checked
proof inducts on `k`, then `n`, then `xs`, lifting the recursive
result with `cong` under `Cons a h`. The `Suc k`/`Zero n` case
refutes its false bound with `absurd`; the remaining base cases
compute. No private or public helper accompanies this proof.

`Algorithm.Optimization.Argmin` must export one public Transparent
checked theorem directly after `least_k_cost_order_invariant` and
before `argmax`:

```ken
pub theorem least_k_prefix
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k xs)
        (take a k (least_k a cost (add k m) xs))
```

This is structural equality of the two **lists**, not just their
costs or value memberships. It has no caller-supplied premise:
`leq_nat_add_left_bound k m` supplies the `k ≤ add k m` fact
required by `take::prefix`. Expand both `least_k` calls over the
**same** stable sort, apply the public attached proof to that one
sorted list, then use `sym` to orient the equality as displayed.
Argmin adds named imports of `add` from
`Data.Numeric.Nat.Arithmetic` and `leq_nat_add_left_bound` from
`Data.Numeric.Nat.Order`. This route adds no helper, postulate,
primitive, `Axiom` or change to an existing §§1–4.4 law type.
Inducting on `k` over the `add`-shaped bound instead is not the
chosen route: `add` recurses on its second argument, so
`add (Suc k) m` remains stuck for open `m`.

On §4.3's input `[A,B,C,D]` with costs `[2,1,2,3]`, stable sort
places tied `A` before `C`. Thus `least_k 2` gives `[B,A]`, and
taking two from `least_k (2+1) = [B,A,C]` gives `[B,A]`:
the tie at the cut is load-bearing. Two stronger claims are false.
The two-least list is **not** the entire three-least list
(X-SAME): `[B,A]` and `[B,A,C]` have different lengths. Nor is it
the last two of the three-least (X-LAST): `[B,A]` differs from
`[A,C]` at its head. The independent closed controls and three
isolated false claims belong to CV's separate seed; the D0's
acceptance and refusal observations do not prove the generic laws
or run that authored seed.

### 4.6 Saturation at a bound covering the whole input

> **Section 4.6 status: DRAFT v0
> (SPEC-OPTIMIZATION-LEAST-K-SATURATED).** Architect's AC-0 D0
> checked the two generic proofs in scratch on `8cf27bd2c`:
> Derived and Argmin passed `ken check` and `ken fmt --check` at rc 0,
> with no new `Axiom`, postulate, primitive or foreign declaration.
> Two mutations of the `take` proof and one bypass of the sorted-length
> transport refused, with the sources restored and checked again.
> The open and closed client checks and the input-order refusal used
> a binary whose source commit was not identified. D0 did **not**
> measure exact `trusted_base()` identity sets; the Foundation package
> test owes that gate. These are scratch observations, not checks of
> this Spec child, the separately owned catalog or CV seed children,
> assembled review, official conformance, CI, publication, landing
> or measured landed trust.

`Data.Collections.Derived` must export one public checked proof attached
to its existing `take`, immediately after `prefix for take` and before
private `derived_take_sorted_tail`:

```ken
pub proof saturated for take
      (a : Type) (n : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) n) True
      → Equal (List a) (take a n xs) xs
```

The sole premise says that the input's length is at most the bound.
This is a generic `List` law, not an Argmin-specific private helper,
and makes no assumption about order, cost or element equality.
Induct on `n` and `xs` in the same order as `take` computes.
Both `Nil` cases close by `Proved`. At `Zero` and `Cons h t`,
`length (Cons h t) ≤ Zero` reduces to `False`; `absurd` refutes
the supplied bound. At `Suc m` and `Cons h t`, the bound reduces
to the corresponding bound on `length t` and `m`; `cong` under
`Cons a h` lifts the recursive equality. No new helper or import
is needed in Derived.

`Algorithm.Optimization.Argmin` must export one public Transparent
checked theorem immediately after `least_k_prefix` and before
`argmax`:

```ken
pub theorem least_k_saturated
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) k) True
      → Equal (List a)
        (least_k a cost k xs)
        (sort a (cost_le a cost) xs)
```

The same sole bound premise refers to the **original** input `xs`,
while `least_k` takes the prefix of its **stable cost sort**, not a
prefix of `xs`. Use public `(proof length for sort)` at
`(a, cost_le a cost, xs)` to equate the sorted length and
`length a xs`. `cong` through `λn. leq_nat n k`, followed by
`trans` with the supplied bound, produces the premise of public
`(proof saturated for take)` for the sorted list. Applying that
proof yields the stated structural `Equal (List a)` conclusion.
There is no second induction or Argmin-local copy of the generic
`take` law, no added premise, import, axiom, postulate, kernel rule
or surface change, and no §§1–4.5 operation or law type changes.

On §4.3's input `[A,B,C,D]` with costs `[2,1,2,3]`, both `k = 4`
(the length) and `k = 9` (past the length) select the entire sorted
list `[B,A,C,D]`, preserving the input-relative tie order of `A`
and `C`. They do **not** return the original `[A,B,C,D]` order.
The CV-owned accepted rows apply `least_k_saturated` at both
bounds and independently check the sorted result. At `k = 3` the
four-element bound is false and the result `[B,A,C]` is not the
full sort; the premise cannot be dropped. A fresh accepted
prefix with the same `k = 4` input and `Refl` form, but claiming
the original input list as the result, must refuse at that false
claim; the accepted sorted-result `Refl` is its control. The
closed bound checks by `Proved`, while the closed structural list
equalities use `Refl`. These finite observations distinguish
sorted saturation from input identity but do not prove the generic
laws or replace the separate CV seed and trust gates.

### 4.7 Stable selection after merging the selected parts

> **Section 4.7 status: DRAFT v0
> (SPEC-OPTIMIZATION-LEAST-K-APPEND-MERGE).** Architect's AC-0
> `evt_4x3a0wnmhs12m` checked the generic Derived and Argmin proofs
> on detached scratch at `d7d1e430e`: provider-first package loading
> found equal exact `trusted_base()` identity sets before and after,
> no added `Axiom`, and Transparent owners for both public laws. A
> proof-breaking mutation in a Derived helper refused during load
> and was restored. This is D0 scratch evidence, not an execution
> of this Spec child, the separate catalog/test or CV seed children,
> assembled AC-T, official conformance, CI, publication, landing or
> measured landed trust. The §1a chain remains at zero; AC-0 preceded
> this text and is not a hard stop.

`Algorithm.Optimization.Argmin` must export one public Transparent
checked theorem immediately after `least_k_saturated` and before
`argmax`, with this exact name, binder order and type:

```ken
pub theorem least_k_append_merge
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (ys : List a)
    : Equal
        (List a)
        (least_k a cost k (list_append a xs ys))
        (least_k a cost k (list_append a (least_k a cost k xs) (least_k a cost k ys)))
```

The result is structural equality of the two **selected lists**,
including their occurrence order under the stable cost sort, not
merely equality of lengths, costs or value memberships. There is
**no caller-supplied premise** on `cost`, `k`, `xs`, `ys` or candidate
equality. Both sides use the same `k`, and the right side calls
`least_k` **again** on the concatenated selected parts. Keeping up
to `k` from each part is sufficient to recover the union's selection;
the concatenated part results need not themselves be that selection.
The law neither says that appending the two part results is already sorted
nor that `take k` of that append is the combined selection. The
stable sort preserves earlier occurrences on equal costs, so a tie
across the parts still selects from `xs` before `ys` when the cut
falls inside that cost class. These are selection semantics, not a
complexity bound, and no candidate-level `DecEq a` is required.

`Data.Collections.Derived` must publish the generic checked attached
law `sort::take_append`, placed after `sort::comparator_cong` and
before private `derived_class_order`. Its exact public type uses a
total, transitive comparator, as in `sort::stable_class`:

```ken
pub proof take_append for sort
      (a : Type) (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x y z : a) → Equal Bool (le x y) True
        → Equal Bool (le y z) True → Equal Bool (le x z) True)
      (k : Nat) (xs : List a) (ys : List a)
    : Equal (List a)
        (take a k (sort a le (list_append a xs ys)))
        (take a k (sort a le (list_append a
          (take a k (sort a le xs)) (take a k (sort a le ys)))))
```

The generic stable-sort fact belongs beside `sort` and `take` in
Derived, not in an Argmin-local helper. Its checked proof absorbs
sorting either part of an append, cuts both sorted parts at `k`,
and re-sorts the surviving append before the final `take`. In
particular, the left and right cuts do not assume that the two
parts have disjoint costs or no ties. Derived's supporting helpers
remain private; the generic proof reuses the public `take::prefix`
and existing list/sort laws rather than introducing a second prefix
mechanism. `least_k_append_merge` instantiates this public law at
`cost_le a cost`: the public `leq_nat` totality and transitivity
proofs discharge the comparator premises. Argmin adds no helper,
new import, `Axiom`, kernel rule or surface form, and no §§1–4.6
operation or law type changes.

For a finite discriminator, take costs `A ↦ 2`, `B ↦ 1`, `C ↦ 1`
and `D ↦ 0`, with `xs = [A,B]`, `ys = [C,D]` and `k = 2`.
Selecting the parts yields `[B,A]` and `[D,C]`; their raw append
begins `[B,A]`, but re-selecting it yields `[D,B]`, the same as
selecting `[A,B,C,D]` directly. The tie between `B` and `C`
retains `B` from the earlier part. Dropping the final re-selection
and returning `take 2` of the appended part results would give
`[B,A]`, not `[D,B]`. Separately, at constant cost with `k = 1`,
`xs = [A]` and `ys = [C]`, the result is `[A]`, not `[C]`:
the cross-part tie is resolved by original occurrence order. These
closed values distinguish the promised selection and tie boundaries;
they do not replace the generic checked proof or the separately
owned CV seed and package trust gate.

### 4.8 Stable selection of mapped candidates

> **Section 4.8 status: DRAFT v0 (SPEC-OPTIMIZATION-LEAST-K-MAP).**
> Architect AC-0 `evt_r9yxp2tff2kp` on `8fa7d8a12` checked all four
> laws and their open clients in scratch. The exact trusted `GlobalId`
> sets were equal at both the Derived and Argmin boundaries
> (114 → 114 → 114), without added `Axiom`, postulate or foreign
> declaration. This does not establish assembled AC-T, official
> conformance, CI or landing.

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem directly after `least_k_append_merge` and before
`argmax`. `map` is imported from `Data.Collections.Derived` after
`sort`, and `comp` is the existing import from
`Core.Function.Combinators`.

```ken
pub theorem least_k_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (k : Nat) (xs : List a)
    : Equal
        (List b)
        (least_k b cost k (map a b f xs))
        (map a b f (least_k a (comp a b Nat cost f) k xs))
```

Selecting after mapping is the same as selecting with the composed cost
`cost ∘ f` and then mapping the result. The equality is structural:
order and multiplicity are preserved, not just costs or membership.
There is no extra premise: `f` need not be injective, even when several
inputs map to the same value. Equal-cost occurrences retain their input
order on both sides because both routes make the same comparisons.

`Data.Collections.Derived` must publish three public Transparent
checked attached laws. Place `insert::map` and `sort::map`, in that
order, directly after `sort::take_append` and before `derived_meet`.
Their premise `same_le` says that `f` carries `le1` to `le2`: every
source comparison equals the target comparison after mapping both
arguments. Neither law requires a total or transitive comparator.

```ken
pub proof map for insert
      (a : Type)
      (b : Type)
      (f : a → b)
      (le1 : a → a → Bool)
      (le2 : b → b → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 (f x) (f y)))
      (x : a)
      (xs : List a)
    : Equal (List b) (map a b f (insert a le1 x xs)) (insert b le2 (f x) (map a b f xs))

pub proof map for sort
      (a : Type)
      (b : Type)
      (f : a → b)
      (le1 : a → a → Bool)
      (le2 : b → b → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 (f x) (f y)))
      (xs : List a)
    : Equal (List b) (map a b f (sort a le1 xs)) (sort b le2 (map a b f xs))
```

Place `take::map` directly after `take::saturated` and before
`derived_take_sorted_tail`. Taking a prefix commutes with mapping
without a comparator or any premise.

```ken
pub proof map for take
      (a : Type) (b : Type) (f : a → b) (n : Nat) (xs : List a)
    : Equal (List b) (map a b f (take a n xs)) (take b n (map a b f xs))
```

The insertion proof uses `same_le` to take the same branch on both
lists, then applies induction in the recursive branch. Sorting uses
that insertion law and induction on the input; the prefix law
reuses the same bound on both lists. Derived's insertion helpers stay
private. For `least_k_map`, the two `cost_le` comparators both reduce
to `leq_nat (cost (f x)) (cost (f y))`, so `same_le` holds by reflexivity.
The theorem combines `take::map` with `sort::map` through the definition
of `least_k`. No new selection operation, `argmin_option` companion or
change to any §§1–4.7 operation or law type is specified.

The closed discriminator takes `xs = [0,1,2]`, `k = 1`, identity cost,
and `f` mapping those inputs to `[2,1,0]`. Selecting on the mapped list
and selecting under the composed cost then mapping both give `[0]`.
Changing only the right-hand selection to use the uncomposed identity
cost gives `[2]`. Architect's D0 refused that claim at the law
application; the finite example does not replace the generic proof.

### 4.9 Option selection of mapped candidates

> **Section 4.9 status: DRAFT v0 (SPEC-OPTIMIZATION-ARGMIN-OPTION-MAP).**
> Architect AC-0 `evt_tk7m1rt9qnm5` on `f15b2cb41` checked both laws
> in scratch, with no added `Axiom` and unchanged exact trusted
> `GlobalId` sets (114 → 114). This does not establish assembled
> AC-T, official seed execution, CI or landing.

`Algorithm.Optimization.Argmin` must export these public Transparent
checked theorems. Place `argmin_option_map` immediately after
`argmin_option_append_takes_right` and before `cost_le`; place
`argmax_option_map` immediately after `argmax_option_append_takes_right`
and before the private `argmin_from`.

```ken
pub theorem argmin_option_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : List a)
    : Equal
        (Option b)
        (argmin_option b cost (map a b f xs))
        (option_image a b f (argmin_option a (comp a b Nat cost f) xs))

pub theorem argmax_option_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : List a)
    : Equal
        (Option b)
        (argmax_option b cost (map a b f xs))
        (option_image a b f (argmax_option a (comp a b Nat cost f) xs))
```

Each law equates selection from the mapped list with selection under
`cost ∘ f` followed by mapping the chosen value, if any. There is no
premise on `f`, including no injectivity requirement. Both routes
preserve the earliest choice on a tie because they compare the same
costs in the same candidate order.

The package-private `option_image` sits immediately before
`option_member`. It sends `None a` to `None b` and `Some a y` to
`Some b (f y)`. A client can define those same two cases under its own
name; the client helper is convertible with `option_image`, which
cannot be selectively imported. The helper keeps the `match` out of
the type: a `match` directly in that position did not parse in D0.
There is no new import or public export outside Argmin.

Both proofs match directly on `xs`. For `Nil`, both sides reduce to
`None b` and `Proved` closes the goal. For `Cons x rest`, the list map
and `nonempty_map` agree by conversion on the head and mapped tail.
The conclusion then follows by lifting the respective §1.9 or §3.9
law at `nonempty_cons a x rest` through `Some b` by `cong`. No extra
list-view proof is needed.

In scratch, both open clients close with their respective laws using
a client-local `image`. Neither `Proved` nor `Refl` alone closes either
open goal. The uncomposed-cost twin refuses in its own declaration
with `KernelRejected(TypeMismatch)`. A separate closed control shows
why composition matters. Map `[0, 1, 2]` to `[2, 1, 0]` and use identity
cost. The mapped and composed-cost minimum routes both give `Some 0`;
the uncomposed route gives `Some 2`. For the maximum, the mapped route
gives `Some 2` and the uncomposed route gives `Some 0`. These closed
values compute without the laws and do not replace the open witnesses.

Section 4.9 adds two public theorems (49 → 51, or 55 → 57 public
declarations) and changes no existing operation or law type.

### 4.10 Narrowing a least-cost shortlist

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem immediately after `least_k_map` and before `argmax`:

```ken
pub theorem least_k_shortlist
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k (least_k a cost (add k m) xs)) (least_k a cost k xs)
```

Selecting the least `k` from the least `k + m` gives the same list as
selecting the least `k` directly. There is no premise on the input or
bounds. The equality is structural and preserves the earliest tied
candidates, including at the shortlist and final cutoffs.

`Data.Collections.Derived` must publish the attached law
`sort::sorted_fixed` immediately after `sort::map` and before
`derived_meet`:

```ken
pub proof sorted_fixed for sort
      (a : Type) (le : a → a → Bool) (xs : List a)
    : is_sorted a le xs → Equal (List a) (sort a le xs) xs
```

The attached law requires `is_sorted` but no totality or transitivity
premise on `le`. It replaces the private `derived_sort_sorted_fixed`;
no parallel name is retained. Its supporting helpers stay private.

For the shortlist theorem, unfold the outer `least_k` to `take` after
sorting. Apply `least_k_sorted` to the shortlist and use
`sort::sorted_fixed` under `take` to remove the re-sort. The remaining
`take` of the shortlist equals direct selection by symmetry of
`least_k_prefix`. No totality or transitivity premise is required.
The existing `sort` import provides the attached law; Argmin adds no
import, and nothing outside Argmin and Derived becomes public.

Architect AC-0 (`evt_4v7m17epkxbn6`) checked both laws in scratch on
`944ac7e20` without adding `Axiom`. The exact `trusted_base()` identity
sets were equal before loading Derived, after loading Derived and after
loading Argmin. Neither `Refl` nor the prefix law alone closes the open
shortlist claim. On `[1, 2]` with identity cost and `k = m = 1`, widening
an already narrowed list gives `[1]`, not the direct `[1, 2]`. With
candidates `A, B, C, D` at costs `2, 1, 2, 3`, the least three are
`[B, A, C]`; narrowing to two gives `[B, A]`, not `[B, C]`. These are
scratch results, not assembled AC-T, official seed execution, CI or
landing evidence.

Section 4.10 adds one public theorem (51 → 52, or 57 → 58 public
declarations) and one public Derived attached law, and changes no
existing operation or law type.

### 4.11 Selection from cost-sorted input

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem immediately after `least_k_shortlist` and before `argmax`:

```ken
pub theorem least_k_sorted_input
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : is_sorted a (cost_le a cost) xs → Equal (List a) (least_k a cost k xs) (take a k xs)
```

On input already sorted by cost, `least_k` returns the first `k`
candidates, with no additional bound premise. This is structural list
equality and retains input order among tied candidates. Unfold
`least_k` to `take a k (sort a (cost_le a cost) xs)`. Derived's public
`sort::sorted_fixed` turns the sole sortedness premise into equality of
the sorted list and `xs`; `cong` carries it under `take a k`. This is
the same step §4.10 applies to a shortlist. It requires no new helper,
import, `Axiom` or export outside Argmin.

Sortedness cannot be dropped: for `[P, Q]` with costs `2, 1` and `k = 1`,
`least_k` gives `[Q]` but `take` gives `[P]`. On `[R, Q, P]` with costs
`1, 1, 2` and `k = 2`, both return `[R, Q]`; the swapped tie order
`[Q, R]` would be cost-sorted but not the required prefix.

Section 4.11 adds one public theorem (52 → 53, or 58 → 59 public
declarations) and changes no existing operation or law type. Section 3.10
adds one more public theorem (53 → 54, or 59 → 60 public declarations).
The six operations and all existing operation and law types are unchanged.

## 5. Stable selection of the k greatest-cost candidates

`Algorithm.Optimization.Argmin` exports `cost_ge` and `greatest_k` as
Transparent functions. With a cost `a → Nat`, `greatest_k` returns at
most `k` candidates in non-increasing cost order, taking earlier input
occurrences first within each cost class. It needs no `DecEq a` or bound
on the costs. Place both definitions, the eight public theorems in §5.1,
and the ninth in §5.3, in that order after `argmax_option_map` and before
the private `argmin_from`.

```ken
pub fn cost_ge (a : Type) (cost : a → Nat) (x : a) (y : a) : Bool = cost_le a cost y x

pub fn greatest_k (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) : List a =
  take a k (sort a (cost_ge a cost) xs)
```

The comparator reverses the arguments of `cost_le`, not the values of
the cost function. Stable `sort` inserts a head into its sorted tail. It
places the head before a tied tail candidate because `cost_ge` is true on
that tie. Taking the prefix therefore retains the earliest occurrences,
even when the bound cuts through a tie class. Reversing the result of an
ascending stable sort would reverse the order within ties as well.

### 5.1 Eight checked public laws

```ken
pub theorem greatest_k_length (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
  : Equal Nat (length a (greatest_k a cost k xs)) (min k (length a xs))

pub theorem greatest_k_member (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a)
  : list_elem a y (greatest_k a cost k xs) → list_elem a y xs

pub theorem greatest_k_sorted (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
  : is_sorted a (cost_ge a cost) (greatest_k a cost k xs)

pub theorem greatest_k_ties_earliest (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (w : a)
  : Equal (List a)
      (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs))
      (take a (length a (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs)))
        (filter a (eq_from_ord a (cost_ge a cost) w) xs))

pub theorem greatest_k_costlier_class_selected
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
  : list_elem a y (greatest_k a cost k xs) → list_elem a z xs
    → Equal Bool (lt_nat (cost y) (cost z)) True
    → Equal (List a) (filter a (eq_from_ord a (cost_ge a cost) z) (greatest_k a cost k xs))
        (filter a (eq_from_ord a (cost_ge a cost) z) xs)

pub theorem greatest_k_separation (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
  : list_elem a y (greatest_k a cost k xs) → list_elem a z xs
    → (list_elem a z (greatest_k a cost k xs) → Bottom)
    → IsTrue (leq_nat (cost z) (cost y))

pub theorem greatest_k_one_nil (a : Type) (cost : a → Nat)
  : Equal (List a) (greatest_k a cost (Suc Zero) (Nil a)) (Nil a)

pub theorem greatest_k_one_cons (a : Type) (cost : a → Nat) (x : a) (rest : List a)
  : Equal (List a) (greatest_k a cost (Suc Zero) (Cons a x rest))
      (Cons a (argmax a cost (nonempty_cons a x rest)) (Nil a))
```

The first three laws give the exact output length, input membership of
any output value, and non-increasing cost order. Both class laws use
`eq_from_ord` on `cost_ge` to compare costs, not candidate identities.
The ties law keeps exactly the input prefix of each cost class up to
that class's selected length. If `y` is selected and a strictly costlier
`z` occurs in the input, the whole class of `z` is selected, with the
same order and multiplicities as in the input. Separation then says
that an input candidate proved absent from the result cannot be
strictly costlier than a selected candidate. Equal costs are allowed
across the selection boundary.

At `k = 1`, `Nil` yields `Nil` and `Cons` yields the singleton of
`argmax` on the same nonempty input. Thus §3.4 gives the corresponding
`argmax_option` result: `None` in the empty case and `Some` of that same
candidate in the nonempty case. The laws return list equalities, not an
Option-valued `greatest_k`.

### 5.2 Proof boundary and finite controls

The two selectors share private comparator-generic proofs rather than
duplicating the least-cost derivation. In particular,
`sorted_prefix_class_complete` proves that a class strictly ahead of a
selected member is included in full. The private
`lt_excludes_reverse_leq` supplies the strict-order step for the
costlier-class law. The one-element proof shares the insertion-choice
lemma but uses its own `greatest_k_sort_cons_step` to agree with
`argmax_from`, rather than the least-cost fold. No new import, public
`Data` lemma, `Axiom`, kernel rule or surface feature is needed.

For input `[A, B, C, D]` with costs `[2, 1, 2, 3]`, the full stable
cost order is `[D, A, C, B]`. The closed controls at `k = 0, 1, 2, 4`
return `[]`, `[D]`, `[D, A]`, and `[D, A, C, B]`, respectively. The
same-form false twin claims `[D, C]` at `k = 2` on a fresh accepted
prefix. It keeps the cost order but drops the earlier tied `A`, so it
violates the tie law. The Architect's scratch twin refused at its own
`Refl`; that observed diagnostic is not a general `Refl` promise.

Architect AC-0 (`evt_6jzvapng0zdew`) checked the catalog block, clients
of all eight laws, and the closed controls on `65fbdca86`. The four
named `cat_optimization_least_k` rows passed in that scratch worktree
with identical trusted identity sets across the Argmin load. This is
scratch regression and trust evidence, not a check of the assembled
AC-T, official conformance, CI or landing.

The initial §5 block grows Argmin from six to eight public operations and
from fifty-four to sixty-two public theorems (60 → 70 public declarations).
All §§1–4 public operation and law types remain unchanged.
Arbitrary candidate order, other cost domains, and complexity are outside
this contract.

### 5.3 Invariance under a strict-order-preserving cost transform

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem immediately after `greatest_k_one_cons`, as the ninth §5
law and the last declaration before the private `argmin_from`:

```ken
pub theorem greatest_k_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (k : Nat)
      (xs : List a)
    : Equal (List a) (greatest_k a (comp a Nat Nat f cost) k xs) (greatest_k a cost k xs)
```

As in §4.4, `same_order` requires `f` to preserve and reflect every strict
comparison of natural costs. That is the only premise. The conclusion is
equality of the selected lists, including the order of tied candidates.
The proof uses comparator congruence for `sort` and carries the equality
through `take` as in §4.4, applying §4.4's pointwise order equality at
swapped arguments because `cost_ge a cost x y = cost_le a cost y x`. The
swap is inline; no additional declaration is needed.

The premise matters. For §5.2's four-label input at `k = 2`, the original
cost gives `[D, A]`, but a constant-zero transform ties all costs and
keeps the input prefix `[A, B]`. It violates `same_order` at `i = 1`,
`j = 2`: the transformed comparison is `False` and the original is
`True`. This discriminator follows from the definitions; it is not an
executed seed result.

Architect AC-0 (`evt_2ksnq85przc02`) checked the inline swap and an open
public client on `9bae6ec6a`. The scratch least-k cost-order and greatest-k
package targets passed with unchanged trusted identity sets across the
Argmin load. This is not assembled AC-T, official conformance, or CI.

Section 5.3 adds one public theorem (62 → 63), bringing Argmin to 71
public declarations (70 → 71). The eight public operations and all prior
operation and law types remain unchanged.

### 5.4 A narrower greatest-cost shortlist is a prefix of a wider one

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem immediately after `greatest_k_cost_order_invariant`,
as the tenth §5 law:

```ken
pub theorem greatest_k_prefix
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (greatest_k a cost k xs) (take a k (greatest_k a cost (add k m) xs))
```

The narrower list is the first `k` entries of the wider one, not the
whole wider list or its last `k` entries in general. This is structural
list equality, preserving the stable order of ties. There is no premise,
including when `k` or `m` is zero or either bound exceeds the input length.

Both `greatest_k` calls unfold to `take` over the same stable `sort` by
`cost_ge`. Apply the public `take::prefix` to that sorted list with
`leq_nat_add_left_bound k m` supplying `k ≤ k + m`, then use `sym` to
orient the equality as displayed. This is §4.5's proof route with
`cost_ge` in place of `cost_le`; it does not invoke `least_k_prefix` or
`greatest_k_cost_order_invariant`. No new helper, import, public `Data`
lemma, `Axiom`, kernel rule or surface feature is needed.

The open client applies `greatest_k_prefix a cost k m xs` with all five
binders open. In D0, bare `Refl` did not close the goal by conversion and
bare `Proved` was rejected by the kernel. Neither is a refusal requirement
on the open goal.

On §5.2's input `[A, B, C, D]` with costs `[2, 1, 2, 3]`, at `k = 2`
and `m = 1`, the narrower list is `[D, A]` and the wider is `[D, A, C]`.
The first two of the wider list are `[D, A]`; its last two are `[A, C]`.
`A` stays ahead of the tied `C`, even across the cutoff. The closed
prefix equality accepted by `Refl` in D0. On separate fresh copies of
its accepted prefix, replacing the right side by the whole wider list
or by its last two entries refused with elaborator `TypeMismatch` at
the twin's own `Refl`. The same-form control distinguishes true from
false here; `Proved` refused even the true closed control in D0 and would
not discriminate these claims. No exact span or diagnostic wording is
required.

Architect AC-0 (`evt_dtjqfczfrsjm`) checked the law and corresponding
clients in scratch on `ddee00d42`. The exact trusted `GlobalId` set was
unchanged (114 → 114) across the Argmin load and after the open client and
closed prefix. This is scratch evidence, not assembled AC-T or official
conformance evidence.

Section 5.4 adds one public theorem (63 → 64), bringing Argmin to 72 public
declarations (71 → 72). The eight public operations and all prior
operation and law types remain unchanged.

### 5.5 A greatest-cost shortlist covering the input is the full sort

`Algorithm.Optimization.Argmin` must export this public Transparent
checked theorem immediately after `greatest_k_prefix` and before the
private `argmin_from`, as the eleventh and final §5 law:

```ken
pub theorem greatest_k_saturated
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) k) True
      → Equal (List a) (greatest_k a cost k xs) (sort a (cost_ge a cost) xs)
```

The only premise is that `k` covers the input length. Under that bound,
the result is the full stable descending-cost sort, as a list: every
candidate is retained and ties stay in input order. This is not the input
order in general, nor the reversal of the stable ascending sort. The same
bound allows the empty input at `k = Zero`. Clients apply
`greatest_k_saturated a cost k xs covered` with a proof `covered` of the
stated Bool equation.

`greatest_k` unfolds to `take` of the list sorted by `cost_ge`. As in
§4.6, `sort::length` supplies the equality between the sorted and input
lengths. Apply `cong` under `λn. leq_nat n k`, then compose with `covered`
using `trans`, to obtain the bound on the sorted list. The public
`take::saturated` at that list closes the goal by conversion. This repeats
§4.6's route at `cost_ge`; it does not invoke `least_k_saturated`.
No new helper, import, public `Data` lemma, `Axiom`, kernel rule or
surface feature is needed.

On §5.2's input `[A, B, C, D]` at costs `[2, 1, 2, 3]`, both `k = 4`
and `k = 9` give `[D, A, C, B]`. Reversing the ascending sort instead
would give `[D, C, A, B]`, reversing the tied pair. At `k = 3`, the
bound is false and the result is `[D, A, C]`, not the full sort.

In Architect D0, `Refl` accepted the true closed list equalities and
refused the false input-order and reversed-ascending claims, as well as
the full-sort claim at the short bound. `Proved` refused even the true
closed list control, but supplied the true closed Bool premises at
`k = 4` and `k = 9`; it could not supply the false premise at `k = 3`.
These probes distinguish a false list conclusion from failure to supply
the bound. No diagnostic wording
or bare proof-form refusal on a true goal is required. The open client
applies the law with its premise intact. D0 ran the refusal probes
cumulatively and did not establish fresh-prefix isolation or confinement
to each false declaration.

Architect AC-0 (`evt_575bzz8gtspwq`) measured identical exact trusted
`GlobalId` sets (114 → 114) across the Argmin load and after the accepted
client prefix in scratch on `707ed4103`. This is not assembled AC-T or
official conformance evidence.

Section 5.5 adds one public theorem (64 → 65), bringing Argmin to 73 public
declarations (72 → 73). The eight public operations and all prior
operation and law types remain unchanged.
