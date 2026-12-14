# Collection laws and the view abstraction (CAT-3, Layer 1)

> Status: **DRAFT v0** (CAT-3). This chapter is the **contract** for Layer-1
> collections' laws-as-propositions and the agent-facing **view** abstraction
> (the catalog's "view" unit). It **inherits `55`'s lawful-class template
> unchanged** (`55 §3.1`/`§3.2`/`§4`/`§5.2`): laws are `Ω` propositions **proved
> over inductive carriers, zero `Axiom`, zero `trusted_base()` delta**, by the
> two-line induction+`cong` grammar with **per-branch `Proved`-vs-`Refl`** endpoint
> discrimination. **CAT-2-independent** — collection laws are value-level, no
> `Monad` needed. **Kernel-untouched, outer-ring.** Three design forks are
> resolved here (Architect, `main@9fe9617`): **A** `Perm` = count/multiset-
> equality (`Ω`-native), **B** the view is a plain `Σ`-record for the concrete
> flavors that ship now, **C** the family is named `view` (flagship `lens`),
> the operator's call. The `.ken` proofs + any polymorphic-view
> elaborator support are the **Language build**, held for the GPT window; this
> chapter is the elaboration.

## 1. What CAT-3 inherits from CAT-1 (`55`)

Every law below is authored to the same four points CAT-1 pinned, so nothing is
re-litigated:

1. **`Ω` law fields, no truncation for value/predicate equations** (`55 §4`). A
   length-preservation, decomposition, or count equation is `Equal T u v : Ω` —
   a direct value equation, not a bare `∨`/`∃` whose proof-relevant content
   would need `‖·‖` (`16 §6`). The single exception the frame flagged — `Perm`,
   which is *proof-relevant as a relation* — is handled in `§3.1` by the same
   move the landed `Ord.total` law already uses, **not** by truncation.
2. **Proved by induction + `cong`** (`55 §3.1`): a law over an inductive carrier
   is a recursive `view : Equal …` that `match`es the carrier, closes the base
   directly, and lifts the self-call **IH** under the constructor with `cong`
   (`catalog/packages/Core/Logic/Transport.ken.md`, `53 §2`).
3. **Per-branch `Proved`-vs-`Refl`**, never uniform (`55 §3.2`): a branch closes
   with `Proved` when both endpoints reduce to the **same fully-collapsing
   constructor head** — a **nullary** ctor, or one whose components all collapse
   — which goes to `Top` (K7), so the goal is no longer `Eq`-shaped; and with
   `Refl` when they reduce to a **neutral**, *including a non-nullary head with
   a neutral component* (it stays `Eq`-shaped, and `Proved : Top` would be ill-typed
   there). The three
   landed list proofs exhibit all three cases and are the working template:
   `list_left_unit → Refl` (definitional, neutral `x`), `list_assoc`'s `Nil`
   base `→ Refl` (neutral `list_append a ys zs`), `list_right_unit`'s `Nil` base
   `→ Proved` (constructor `Nil a`).
4. **Reuse, don't re-derive, the append monoid** (`§2.4`): CAT-1's proved
   `list_assoc`/`list_left_unit`/`list_right_unit` are generic in the element
   type and cited, not re-proved.

Surface spelling: SURF-1's `view → const`/`fn`/`proc` migration is a **deferred
build** — on `main` today the lexer recognizes only `view`, and both
`catalog/packages/Data/Collections/` and `catalog/packages/Core/Classes/` are 100% `view`-spelled.
**New CAT-3 ops are written `view`**, matching every landed sibling; the keyword
migration re-spells them uniformly when SURF-1's build lands.

## 2. D1 — Structural collection laws

### 2.1 The landed ops, and the two that are not

Landed in `catalog/packages/Data/Collections/Derived.ken.md` (exact signatures, all `view`):

```
list_append (a : Type) (xs : List a) (ys : List a) : List a
take        (a : Type) (n : Nat) (xs : List a) : List a
drop        (a : Type) (n : Nat) (xs : List a) : List a
nth         (a : Type) (n : Nat) (xs : List a) : Option a
```

**Not yet landed anywhere in `catalog/packages/`:** `map`, `filter`, `mem`, `length`,
`min`. Laws that name them are **red-until-built** (the CAT-1 `Functor` posture
— the law is authored now, the proof lands with the op).

### 2.2 The laws, pointwise, `Ω`

Each law is stated character-for-character (as `55 §5.2` pinned) and carried by
`List` at minimum:

```
-- map length-preservation (RED: map, length unlanded)
(a b : Type) → (f : a → b) → (xs : List a) →
  Equal Nat (length b (map a b f xs)) (length a xs)

-- filter membership characterization (RED: filter, mem unlanded)
(a : Type) → (p : a → Bool) → (x : a) → (xs : List a) →
  Iff (mem a x (filter a p xs))
      (And (mem a x xs) (IsTrue (p x)))

-- take/drop decomposition #1 (GREEN: only landed ops)
(a : Type) → (n : Nat) → (xs : List a) →
  Equal (List a) (list_append a (take a n xs) (drop a n xs)) xs

-- take/drop decomposition #2 (RED: length, min unlanded)
(a : Type) → (n : Nat) → (xs : List a) →
  Equal Nat (length a (take a n xs)) (min n (length a xs))
```

`Iff` / `And` are the `Ω` connectives of `16 §1.3` (`⇔` as mutual `→`; `∧` as
the `Σ`-form); `IsTrue b := Equal Bool b True` is the landed Bool-to-`Ω` bridge
(`51`, `lawful_classes.ken:8`). All four are `Ω`-clean value/predicate
equations, so the truncation catch does not fire (`§1` pt 1).

### 2.3 The provable-now / red-until-built split (sharper than the frame)

The frame names `map`/`filter` as the red ops; grounding sharpens it: **only
decomposition #1 is provable now** — it uses only landed `take`/`drop`/
`list_append`. Decomposition #2 needs **both** `length` **and** `min` (only
`nat_sub`, saturating monus, is landed — neither `length` nor `min`), so it joins
`map`/`filter`/`mem` in red-until-built. Decomposition #1's proof is a standard
induction on `n`/`xs` closing by the `§1 pt 3` grammar; the red laws are
authored here and discharged when their ops land.

### 2.4 Append monoid — reuse, not re-proof

`Monoid (List a)`'s associativity + unit laws **are** CAT-1's proved
`list_assoc`/`list_left_unit`/`list_right_unit` (`lawful_functors.ken`, generic
`(a : Type) → …`), cited verbatim — no new proof (subsume-don't-proliferate,
frame §2 pin 2). The **parametric instance head** `instance Monoid (List a)`
still does not elaborate on the landed elaborator (free `a` in the head →
`UnresolvedCon`, the `55 §6.1` gap); the landed instance bundles monomorphically
(`Monoid (List Nat)`). So the **generic proofs are reusable today**; the
**parametric `Monoid (List a)` instance form** stays gated on CAT-1-build's
parametric-instance-head piece (`wp/CAT-1-build` D2). This is a
citation-and-gate, not new work.

## 3. D2 — Verified `sort` (the capstone)

### 3.1 Fork A — `Perm` is count-equality (`Ω`-native, not `‖Perm_rel‖`)

A permutation relation is **proof-relevant** — distinct re-orderings are
distinct derivations — so a raw multi-constructor `data Perm … : Ω` is
**inadmissible**: `Ω` proof-irrelevance (`16 §1.2`) collapses the distinct
derivations, and an unrestricted `Type → Ω` admission of a proof-relevant
inductive is exactly what would let `Bool` enter `Ω` and make `true ≡ false`,
breaking consistency (`16 §1.4` + `§1.1`; `§1.3` is the adjacent
*derived-connectives*/truncation home, not this pin). `Perm` is therefore
defined **natively in `Ω` as a count/multiset-equality**:

```
count (a : Type) (eqf : a → a → Bool) (x : a) (xs : List a) : Nat =
  match xs {
    Nil      => Zero ;
    Cons h t => match eqf x h {
                  True  => Suc (count a eqf x t) ;
                  False => count a eqf x t
                }
  }

Perm (a : Type) (eqf : a → a → Bool) (xs : List a) (ys : List a) : Prop =
  (x : a) → Equal Nat (count a eqf x xs) (count a eqf x ys)
```

`count` takes an explicit comparator `eqf : a → a → Bool`, mirroring the landed
`list_eq`/`list_compare` idiom (a comparator argument, not a projected dict).
`Perm` is a `Π` into `Ω` of `Nat`-value-equations, so it lands in `Ω` by the
predicative `max` (`16 §1.1`: `(x : A) → P` with `P : Ω_l` is itself `Ω_l`) —
**zero truncation machinery**, provable by the `§1 pt 2/3` grammar.
(`‖Perm_rel‖` would additionally need relation derivations + truncation
intro/elim, `16 §6` — strictly more machinery for the same `Ω` proposition. It
remains the fallback only for carriers with no decidable element-equality; it is
**not** the pin.)

### 3.2 The `Ord.total` precedent — a soundness move the stdlib already made

Count-equality is not a new trick: it is the **identical move the landed
`Ord.total` law uses**. `lawful_classes.ken` states totality as
`total : (x y : a) → IsTrue (bool_or (leq x y) (leq y x))` — a **decidable
`Bool`-equation** wrapped through `IsTrue`, and its own comment records why: a
*bare* propositional `x ≤ y ∨ y ≤ x` "would be proof-relevant (which side holds
is content) and need `‖·‖` to reach `Ω`," so the decidable `Bool` `bool_or`
sidesteps it. Count-equality does exactly this for permutation: push the
proof-relevant "which reordering" content into a decidable `Nat` count, and keep
the law a value-equation. Same pattern, same soundness argument, already
ratified on `main` — subsume, don't proliferate.

### 3.3 `is_sorted`

`is_sorted` is a structural recursion into `Ω`, the `∧` of pairwise `le`
(`16 §1.3`, no truncation):

```
is_sorted (a : Type) (le : a → a → Bool) (xs : List a) : Prop =
  match xs {
    Nil      => Top ;
    Cons h t => match t {
                  Nil       => Top ;
                  Cons g _  => And (IsTrue (le h g)) (is_sorted a le t)
                }
  }
```

### 3.4 The two correctness laws, and the carrier (`List Bool`)

```
sort (a : Type) (le : a → a → Bool) (xs : List a) : List a   -- total, SCT-terminating

-- ordering
(a : Type) → (le : a → a → Bool) → (xs : List a) →
  is_sorted a le (sort a le xs)

-- permutation
(a : Type) → (le : a → a → Bool) → (xs : List a) →
  Perm a (eq_from_ord a le) xs (sort a le xs)
```

**Proved carrier is `List Bool`, not `List Int`.** `DecEq Int`/`Ord Int` are
`Axiom`-holed (the `Int` primitive's laws are honest visible postulates), and
`Ord Char` derives from their audited assumptions via `Proj1` without a
new Char postulate (`18a §5.9.1`). **Among these three carriers, only `Bool`
has an `Axiom`-free `DecEq`+`Ord`** on `main` (K7 wired `Ord Bool`/`DecEq Bool` as
kernel-checked zero-delta proofs). On `List Int` the honest-sort proof cannot be
discharged `Axiom`-free, and the verdict-flip would degenerate to
reject-vs-reject (green-vs-green vacuity). So **D2's proof obligations and D4's
ACCEPT arm carry on `List Bool`**; `List Int`/generic appear only where a law is
comparator-parametric and needs no concrete lawful instance.

### 3.5 `eq_from_ord` — the capstone needs no separate `DecEq`

`count`'s comparator for the `Perm` law is derived from the **same `le` the sort
uses** — no extra dictionary:

```
eq_from_ord (a : Type) (le : a → a → Bool) (x : a) (y : a) : Bool =
  bool_and (le x y) (le y x)
```

For a lawful order this decides `Equal a`: `antisym` gives `eq_from_ord le x y =
True → Equal a x y`, and `refl` gives the converse. `DecEq`'s `sound`/`complete`
fields (`lawful_classes.ken:25`) tie `eq` to kernel `Equal`, so `count` counts
up to *the same* equality the law is about — no equality-mismatch hole (Fork A
pt 3). A standalone generic `Perm` (not via a sort) instead takes a `DecEq a`
parameter directly (landed `51`).

### 3.6 Sort algorithm and termination

**Insertion sort** is the shipped algorithm: `insert le x` walks the list
placing `x` before the first element it is `le`, and `sort` folds `insert` over
the input. Both recursions are **structural** on the list argument
(SCT-terminating on the `Cons`-tail measure, no fuel), so the
`declare_recursive_group` termination gate admits them (the same posture as
`take`/`drop`/`nth`). Insertion sort remains the `Data.Collections.Derived`
reference. The separate merge sort in §3.8 recurses on fuel rather than
requiring the termination checker to recognize that each half is shorter.

### 3.7 The verdict-flips (AC4)

Each correctness law flips at its **named field**, specific variant, on `List
Bool`:

- **Non-permuting "sort" (a dedup) fails `Perm`.** For `xs = [True, True,
  False]`, the honest `sort` preserves `count True = 2` and its `Perm` proof
  discharges by induction (the per-branch endpoints — base `count _ Nil = Zero`
  on both sides → `Proved`, inductive steps → `Refl`/`cong` — are pinned at
  build with CV, `§1 pt 3`, since `sort`/`count` are red-until-built); a dedup drops
  the count to `1`, so the goal is `Equal Nat 2 1`, uninhabited → **rejected at
  `perm`**.
- **Non-ordering "sort" (identity on a descending list) fails `is_sorted`.** A
  descending pair leaves `IsTrue (le h g)` at `IsTrue False`, which is
  uninhabited → **rejected at `is_sorted`**; the honest sort reorders so the pair
  reduces to `IsTrue True = Top`, closed by `Proved` (constructor-headed, `§1 pt
  3`).

A masked postulate (closing a sort law with `Axiom`) is a non-empty
`trusted_base_delta` (AC2), rejected by the delta gate — the CAT-1/CAT-2 two-arm
net (honest → conversion / masked-`Axiom` → delta-gate → `Bottom`).

### 3.8 Stable merge sort

`Algorithm.Sorting.MergeSort` supplies a stable list sort for clients such as
`sort` and `uniq`, and a two-run merge for clients with sorted inputs. It does
not replace or change `Data.Collections.Derived.sort`. The catalog
implementation and its Completion laws are owed by the Foundation child.

```ken
pub fn merge (a : Type) (le : a → a → Bool)
    (xs : List a) (ys : List a) : List a

pub fn merge_sort (a : Type) (le : a → a → Bool) (xs : List a) : List a
```

`le x y` means that `x` may precede `y`. If either input to `merge` is empty,
return the other unchanged. Otherwise compare the two heads `x` and `y`. If
`le x y` is `True`, emit `x` and advance only the left input; if it is `False`,
emit `y` and advance only the right input. In particular, when both directions
are `True`, the left head wins. `merge` is total on arbitrary lists; it does not
check sortedness or repair an unordered input.

`merge_sort` starts with fuel equal to the input length. At zero fuel, use
`Derived.sort` on the current list. At positive fuel, return an empty or
singleton list unchanged. For a list of length `n ≥ 2`, split at `⌊n/2⌋` into
a contiguous prefix and suffix, sort each at one less fuel, and merge with the
sorted prefix on the left. The fuel worker, halving and dropping helpers are
private; no `Derived` export changes.

The fallback is reached at the public entry for empty input, where the
reference sort returns empty. For nonempty input, each call has positive fuel
at least as large as its current length: a split produces two nonempty lists
of length at most `n − 1`. Thus no nonempty public sort runs insertion sort.
Each split level takes linear list work and at most a linear number of
comparisons across its sublists; halving gives `O(n log n)` list work and
comparisons for `n ≥ 2`. This is an algorithmic bound, not a wall-clock or
stack guarantee for a particular evaluator or comparator.

#### Completion laws

These are the three public laws required for completion. `is_sorted`, `Perm`,
`list_append` and the reference `sort` are from `Data.Collections.Derived`.

```ken
pub theorem merge_sorted
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
    : is_sorted a le (merge a le xs ys)

pub theorem merge_perm
      (a : Type)
      (le : a → a → Bool)
      (xs : List a)
      (ys : List a)
      (eqf : a → a → Bool)
    : Perm a eqf (list_append a xs ys) (merge a le xs ys)

pub theorem merge_sort_agrees
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal Bool (le x y) True
        → Equal Bool (le y z) True
        → Equal Bool (le x z) True)
      (xs : List a)
    : Equal (List a) (merge_sort a le xs) (sort a le xs)
```

- `merge_sorted` lets a client merge two ordered runs and use the result as an
  ordered run again. It needs totality and both input proofs, not transitivity.
- `merge_perm` lets a client carry occurrence counts through merge, including
  duplicates. It holds for any counting comparator `eqf`; neither sortedness
  nor laws on `le` or `eqf` are premises.
- `merge_sort_agrees` lets a client transport the reference sort's laws to the
  faster sort. Under exactly the totality and transitivity premises of
  `stable_class for sort`, the results are equal as lists, not just by counts.
  Thus the relative order of distinct payloads with equivalent keys is
  preserved; no antisymmetry or payload equality test is required.

The checked design for the agreement law inducts on fuel. At zero fuel both
sides use the reference sort. At a split, merging the two reference-sorted
halves gives the reference sort of their append, which is the original list.
This proof does not depend on showing that the public fuel bound is sufficient.
The catalog child must check all three proofs without adding a trusted identity
or changing `Derived`, the surface language, or the kernel.

The [companion seed][merge-sort-seed] separates ascending order, stable payload
order, and duplicate retention. It also includes a direct left-tie merge.

[merge-sort-seed]: ../../conformance/stdlib/collections/seed-merge-sort.md

### 3.9 Adjacent-duplicate removal

`Algorithm.Sorting.Dedup` supplies `dedup` for `uniq` and for clients that
remove duplicate keys after sorting. A `uniq` client can pass its whole-line
byte equality; `dedup` itself neither inspects bytes nor sorts the input.
There is no dependency on `Algorithm.Sorting.MergeSort` in either direction.

```ken
pub fn dedup (a : Type) (eq : a → a → Bool) (xs : List a) : List a =
  match xs {
    Nil ↦ Nil a;
    Cons x rest ↦ Cons a x (dedup_after a eq x rest)
  }

fn dedup_after (a : Type) (eq : a → a → Bool) (last : a) (xs : List a) : List a =
  match xs {
    Nil ↦ Nil a;
    Cons y rest ↦
      match eq last y {
        True ↦ dedup_after a eq last rest;
        False ↦ Cons a y (dedup_after a eq y rest)
      }
  }
```

`dedup_after` is private. Keep the first element if there is one. Compare
each next element with the **last kept** element, in that argument order,
not with the previous input. A discarded element never becomes the next
comparator argument in place of the last kept one. With an equivalence this
keeps the first payload of each contiguous run; equivalent elements in
separate runs need not be removed. The operation also accepts arbitrary Bool
comparators and follows the same scan without first testing their laws.

#### Completion laws

The four public laws below are required for completion. In their types,
`map`, `filter`, `list_elem`, `list_append`, `is_sorted` and `eq_from_ord`
are from `Data.Collections.Derived`, and `And` is the proposition from
`Core.Logic.Conjunction`.

```ken
pub theorem dedup_sublist
      (a : Type)
      (eq : a → a → Bool)
      (xs : List a)
    : ‖ (marked : List (Pair Bool a)) ×
        (source : Equal (List a)
          (map (Pair Bool a) a (pair_snd Bool a) marked) xs) ×
        Equal (List a)
          (map (Pair Bool a) a (pair_snd Bool a)
            (filter (Pair Bool a) (pair_fst Bool a) marked))
          (dedup a eq xs) ‖

pub theorem dedup_no_adjacent
      (a : Type)
      (eq : a → a → Bool)
      (xs : List a)
      (before : List a)
      (x : a)
      (y : a)
      (after : List a)
      (split : Equal (List a) (dedup a eq xs)
        (list_append a before (Cons a x (Cons a y after))))
    : Equal Bool (eq x y) False

pub theorem dedup_covers
      (a : Type)
      (eq : a → a → Bool)
      (reflexive : (x : a) → Equal Bool (eq x x) True)
      (symmetric : (x : a) → (y : a)
        → Equal Bool (eq x y) True → Equal Bool (eq y x) True)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal Bool (eq x y) True
        → Equal Bool (eq y z) True
        → Equal Bool (eq x z) True)
      (xs : List a)
      (x : a)
      (member : list_elem a x xs)
    : ‖ (y : a) × And (list_elem a y (dedup a eq xs))
        (Equal Bool (eq x y) True) ‖

pub theorem dedup_sorted_distinct
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal Bool (le x y) True
        → Equal Bool (le y z) True
        → Equal Bool (le x z) True)
      (xs : List a)
      (sorted : is_sorted a le xs)
      (before : List a)
      (x : a)
      (between : List a)
      (y : a)
      (after : List a)
      (split : Equal
        (List a)
        (dedup a (eq_from_ord a le) xs)
        (list_append a before (Cons a x (list_append a between (Cons a y after)))))
    : Equal Bool (eq_from_ord a le x y) False
```

- `dedup_sublist` lets a client rely on output payloads appearing in input
  order, with no replacement or extra occurrences. The witness marks each
  original position with a Bool; selecting the true marks gives the output
  exactly, not just up to `eq`. The truncation promises a subsequence without
  requiring the package to expose the marks as data.
- `dedup_no_adjacent` lets a client use every neighboring output pair as a
  run boundary. It checks `eq x y` in output order and has no equivalence
  premise: `y` became the next kept element because that comparison with
  `x` was false.
- `dedup_covers` lets a client know that every input element still has an
  equivalent representative, even if its own payload was discarded. It
  states existence, not a lookup operation. The three premises state the
  caller's equivalence explicitly.
- `dedup_sorted_distinct` lets `sort | uniq` rule out equivalent output
  elements anywhere, not just next to each other. The split chooses an
  earlier `x` and any later `y`; `between` may be empty. The input must be
  sorted by `le` and the scan must use `eq_from_ord a le`, the conjunction
  of the two directions of `le`. The law needs transitivity, not totality.

The catalog child must prove all four laws with no new trusted identity.
The checked design for `dedup_sorted_distinct` uses transitivity to carry
sortedness past skipped elements and shows that no later retained element
can precede an earlier retained one under `le`. The proof needs no change to
`Derived`, the kernel, or the surface language.

### 3.10 Comparing two sorted inputs

`Algorithm.Sorting.SortedCompare` supplies the two-input walk for `comm`.
It lives in `catalog/packages/Algorithm/Sorting/SortedCompare.ken.md`,
with no dependency on `MergeSort` or `Dedup` in either direction. The
`LC_ALL=C comm` client uses `bytes_ord_leq`, the same order as `sort`.
Reading files, splitting records, checking input order, selecting columns
and laying out output are client responsibilities. The public function and
law signatures below omit their bodies.

```ken
pub data Compared (a : Type) : Type where {
  FirstOnly : a → Compared a;
  SecondOnly : a → Compared a;
  InBoth : a → a → Compared a
}

export FirstOnly, SecondOnly, InBoth

pub fn sorted_compare (a : Type) (le : a → a → Bool)
    (xs : List a) (ys : List a) : List (Compared a)

pub fn compared_first (a : Type) (rows : List (Compared a)) : List a
pub fn compared_second (a : Type) (rows : List (Compared a)) : List a
pub fn compared_common (a : Type) (rows : List (Compared a)) : List a
pub fn compared_value (a : Type) (row : Compared a) : a
```

If the first input is empty, emit a `SecondOnly` row for each remaining
second-input value, in order. If the second input is empty, emit a
`FirstOnly` row for each remaining first-input value, in order. With two
heads `x` and `y`, emit one row and continue as follows:

| Comparison | Row | Advance |
| --- | --- | --- |
| `le x y = False` | `SecondOnly y` | Second input only |
| `le x y = True` and `le y x = True` | `InBoth x y` | Both inputs |
| `le x y = True` and `le y x = False` | `FirstOnly x` | First input only |

The common test is `eq_from_ord a le x y` (§3.5). Each common row consumes
one occurrence from each input, so duplicates pair one for one rather than
being collapsed into a set. The walk is total for arbitrary finite lists
and Bool comparators; it does not check or repair sortedness. Each row
consumes at least one input element, decreasing the total remaining length.

The list projections preserve row order:

- `compared_first` takes `x` from `FirstOnly x` and `InBoth x y` and drops
  `SecondOnly` rows.
- `compared_second` takes `y` from `SecondOnly y` and `InBoth x y` and drops
  `FirstOnly` rows.
- `compared_common` takes `x` from `InBoth x y` and drops both single-side
  variants.

`compared_value` returns the sole payload of a single-side row and `x` for
`InBoth x y`. Common rows keep both payloads because equivalent keys need
not identify equal records. Choosing the first payload as the row value
must not lose the second payload needed to reconstruct its input. With
`bytes_ord_leq`, equivalence does imply equal byte values.

For the catalog child, use the structural recursion pattern of
`merge`/`merge_into`: on `Cons x xt` the outer walk passes
`sorted_compare a le xt` to the inner walk as a continuation
`rest : List a → List (Compared a)`. The inner walk descends on the second
list for `SecondOnly`; after `InBoth` it continues with `rest yt`, and after
`FirstOnly` with `rest (Cons a y yt)`, where `yt` is the second tail. Each
recursive definition thus descends structurally on one list. Reuse the
pattern, not the MergeSort module. In the catalog source, lead with
`sorted_compare` and the laws; put the projections and private tail helpers
later.

#### Completion laws

The following three public theorems are required for completion. Reuse
`is_sorted`, `eq_from_ord`, `count` and `map` from `Data.Collections.Derived`,
`min` from `Data.Numeric.Nat.Order`, and `And` from `Core.Logic.Conjunction`.
The totality and transitivity premises have the same types as in
`merge_sort_agrees`.

```ken
pub theorem sorted_compare_recovers
      (a : Type)
      (le : a → a → Bool)
      (xs : List a)
      (ys : List a)
    : And
        (Equal (List a) (compared_first a (sorted_compare a le xs ys)) xs)
        (Equal (List a) (compared_second a (sorted_compare a le xs ys)) ys)

pub theorem sorted_compare_common_count
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal Bool (le x y) True
        → Equal Bool (le y z) True
        → Equal Bool (le x z) True)
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
      (v : a)
    : Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (sorted_compare a le xs ys)))
        (min (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys))

pub theorem sorted_compare_sorted
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal Bool (le x y) True
        → Equal Bool (le y z) True
        → Equal Bool (le x z) True)
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
    : is_sorted a le (map (Compared a) a (compared_value a) (sorted_compare a le xs ys))
```

- `sorted_compare_recovers` lets clients reconstruct both inputs exactly,
  including payloads, duplicate occurrences and input order. Neither
  sortedness nor comparator laws are premises.
- `sorted_compare_common_count` lets clients count paired occurrences using
  the walk's `eq_from_ord` test. It needs sorted inputs and
  transitivity, not totality. On `FirstOnly x`, the failed `le y x` test
  rules out equivalence to the second head `y`. For any later second-input
  value `z`, sortedness and transitivity give `le y z`; `le z x` would
  then imply the same failed direction. On `SecondOnly y`, `le x y`
  fails at the heads, and for any later first-input value `z`, `le x z`
  likewise rules out `le z y`.
- `sorted_compare_sorted` lets a client use the row values in output order
  as a sorted list. After `SecondOnly y`, the next row value may be `x`:
  totality gives `le y x` from the failed `le x y` test. After `InBoth x y`,
  the next row value may be the next second-input head `y'`: transitivity
  combines `le x y` with `le y y'` to put `x` before it.

The catalog child must prove these laws without adding a trusted identity,
byte primitive or class. The comparison and laws are generic; they do not
inspect byte representations.

### 3.11 Joining two sorted inputs on a key

`Algorithm.Sorting.MergeJoin` supplies the sorted walk for joining records
on a key. Its catalog home is
`catalog/packages/Algorithm/Sorting/MergeJoin.ken.md`. It imports
`Compared`, `FirstOnly`, `SecondOnly`, `InBoth` and `compared_common` from
`Algorithm.Sorting.SortedCompare` (§3.10), with no dependency on `MergeSort`
or `Dedup`.

A join row is a `Compared a`, not a new type. `InBoth x y` retains the
first-input record `x` and the second-input record `y`. The §3.10
projections `compared_first` and `compared_second` do not in general recover
the inputs from a join: a record with `k` partners occurs `k` times. The
join's single-side projections instead select just the unpaired rows.
The public signatures omit their bodies.

```ken
pub fn merge_join (a : Type) (le : a → a → Bool)
    (xs : List a) (ys : List a) : List (Compared a)

pub fn compared_first_only (a : Type) (rows : List (Compared a)) : List a
pub fn compared_second_only (a : Type) (rows : List (Compared a)) : List a
pub fn compared_keys_agree (a : Type) (le : a → a → Bool) (row : Compared a) : Bool
pub fn no_equivalent_in (a : Type) (le : a → a → Bool) (others : List a) (x : a) : Bool
```

- `compared_first_only` takes `x` only from `FirstOnly x`;
  `compared_second_only` takes `y` only from `SecondOnly y`. Both preserve
  row order.
- `compared_keys_agree a le row` is `eq_from_ord a le x y` on `InBoth x y`
  and `True` on either single-side row.
- `no_equivalent_in a le others x` is
  `leq_nat (count a (eq_from_ord a le) x others) Zero`, true exactly when
  the count is zero.

The walk does not check or repair sortedness. Use §3.10's continuation
pattern: the outer walk descends on the first list. When `xs` is empty,
`merge_join` emits a `SecondOnly` row for each value of `ys`, in order.
For `Cons x xt`, it calls `join_into a le x xt (merge_join a le xt) ys`.
The argument `rest : List a → List (Compared a)` to the private
`join_into` is the walk for the first tail `xt`.

| Second input and test | Rows | Continue with |
| --- | --- | --- |
| `Nil` | `FirstOnly x` | `rest (Nil a)` |
| `Cons y yt`, `le x y = False` | `SecondOnly y` | `join_into a le x xt rest yt` |
| `Cons y yt`, `le x y = True`, `le y x = False` | `FirstOnly x` | `rest (Cons a y yt)` |
| `Cons y yt`, `le x y = True`, `le y x = True` | One `InBoth x y'` per record `y'` in the leading run satisfying `eq_from_ord a le x y'`, in order | `rest next` |

In the common case, a non-recursive lookahead on `xt` chooses `next`. If
`xt` begins with `x2` and `eq_from_ord a le x x2 = True`, keep the current
second list `Cons a y yt` so the run pairs again with `x2`. Otherwise
(`xt` is empty or its head fails that test), drop the leading equivalent
run before continuing. Already paired second-input records then do not
resurface as `SecondOnly` rows. For sorted inputs under a transitive
comparator, each first-input record of a matching run is paired with
all second-input records of that run, in their order, before moving on to
the next first-input record.

Use two private helpers for the run: one drops the leading equivalent
run, and the fused `join_run a le x ys after` emits its `InBoth` rows
followed by `after` (the result of `rest next`), without list append.
Both stop at the first failed equivalence test or the end of the list,
and recurse only on the second tail. The inner walk likewise recurses
only on the second tail. Even when lookahead keeps the second cursor,
calling `rest` proceeds on the first tail. Each recursive definition
therefore descends structurally on one list. In the catalog source, lead
with `merge_join` and the laws, then the projections and predicates,
then the private helpers.

#### Completion laws

Exactly these three public theorems are required. Reuse `is_sorted`,
`eq_from_ord`, `count` and `filter` from `Data.Collections.Derived`, `mul`
from `Data.Numeric.Nat.Arithmetic`, `leq_nat` from
`Core.Classes.LawfulClasses`, `And` from `Core.Logic.Conjunction` and
`compared_common` from `Algorithm.Sorting.SortedCompare`. Transitivity
has the same type as in §3.10. No law requires totality.

```ken
pub theorem merge_join_sound
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a)
    : Equal (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le xs ys))
        (merge_join a le xs ys)

pub theorem merge_join_count
      (a : Type) (le : a → a → Bool)
      (transitive : (x : a) → (y : a) → (z : a)
        → Equal Bool (le x y) True → Equal Bool (le y z) True → Equal Bool (le x z) True)
      (xs : List a) (ys : List a)
      (sx : is_sorted a le xs) (sy : is_sorted a le ys) (v : a)
    : Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (merge_join a le xs ys)))
        (mul (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys))

pub theorem merge_join_unpaired
      (a : Type) (le : a → a → Bool)
      (transitive : (x : a) → (y : a) → (z : a)
        → Equal Bool (le x y) True → Equal Bool (le y z) True → Equal Bool (le x z) True)
      (xs : List a) (ys : List a)
      (sx : is_sorted a le xs) (sy : is_sorted a le ys)
    : And
        (Equal (List a) (compared_first_only a (merge_join a le xs ys))
          (filter a (no_equivalent_in a le ys) xs))
        (Equal (List a) (compared_second_only a (merge_join a le xs ys))
          (filter a (no_equivalent_in a le xs) ys))
```

- `merge_join_sound` lets a client rely on every joined row's keys
  agreeing, even on unsorted inputs. Only the run test emits `InBoth`,
  and both single-side variants pass the filter. There is no sortedness
  or comparator-law premise.
- `merge_join_count` lets a client compute the joined multiplicity of a
  key by multiplying its two input counts. Sortedness and transitivity
  make equivalent occurrences contiguous. The lookahead keeps the
  second run for each equivalent first record and drops it after the last.
  A failed `le y x` rules out a match for `x` at `y` and, by transitivity
  with the second list's order, at any later second record. A failed
  `le x y` likewise rules out a match for `y` at `x` or any later first
  record.
- `merge_join_unpaired` gives the client each side's unmatched records
  in input order, with duplicates preserved. The same failed tests rule
  out partners still ahead. Once a paired run is dropped, the first walk
  has reached its last equivalent record: under sortedness and
  transitivity no later first record can match that run. The last run
  also drops when the first tail is empty, so paired second records are
  not emitted in the trailing `SecondOnly` rows.

The catalog child must prove these laws without adding a trusted identity,
byte primitive or class. The generic walk and laws do not inspect byte
representations.

## 4. D3 — The view abstraction

### 4.1 Fork C — the name: family `view`, flagship `lens`

The six flavors are the **view** family; the projection flavor is a classic
**lens**. The family name is **`view`** — the operator's veto-window call
(`§90`). It is **not** a collision: SURF-1 **retires the `view` *keyword***
(definitions become `const`/`fn`/`proc`), which **frees the word `view`**, and
`view` is the software-industry-standard term for a read projection — so it is
the best umbrella for the family. Flagship flavor `lens` and the six-flavor
structure (`§4.2`) are unchanged. (This was operator-facing ergonomics — the
same axis SURF-1 routed to the operator — so the enclave pinned the structure
and law forms and the operator picked the token.)

**Build-order note (keyword still lexed on `main`).** The `view` keyword is
**spec-retired** but still recognized by the lexer today (`KwView`; SURF-1's
`.ken` migration is a deferred GPT-window build). So a **capitalized**
family/record type (`View`, like `Functor`/`Lens`) is collision-free and builds
independently; only a **lowercase** `view` identifier would require CAT-3-build
to **sequence after** SURF-1's keyword-retirement build. The concrete records
here take **capitalized type names** (`View`/`Lens`/…) and **no lowercase `view`
field** — the setoid-morphism form's projection field is named `project`, not
`view` (`§4.2`) — so the chapter introduces no `view` identifier at all and is
**build-order-independent**; the Steward tracks the dependency regardless. (The
ops in `§2` are written with the still-live `view` *keyword*, `§1` — that is the
intended use of the keyword on `main`, not a colliding identifier.)

### 4.2 Fork B — the mechanism, per-flavor

The view is **ordinary Ken** — a `Σ`-record bundling operations with their
coherence proofs (the lawful-class *shape*, but a first-class *value*: a type
has many views, so a view is not a resolved instance). Grounded per-flavor
against landed machinery, not hand-waved:

| Flavor | Mechanism (grounded on `main`) | Ships |
|---|---|---|
| **projection (lens)** | `Σ`-record `{ get; set; get_set; set_get; set_set }` over a concrete carrier (`class` landed) | now (D3 mandate) |
| **representation (iso)** | `Σ`-record `{ to; from; to_from; from_to }`, concrete | now (fast-follow) |
| **refinement** | the surface `{x:A|φ}` syntax is landed (`ast.rs TRefine`, parser `parse_refinement_type`, `21 §6.1`); the target core focus is `Σ(x:A).φ` with a checked proof component (`21 §6.3`, `22`). The current carrier-only lowering is superseded by the subset-Σ cut, not a second permanent form. A refinement view projects a focus of `{x:A|P x}` | syntax now; subset-Σ at W5 |
| **indexed** | a key/position view `Key → Option A` / a lens family; plain Ken (full maps are CAT-4) | now |
| **quotient-respecting** | **setoid-morphism form** `{ project : A→B; respects : (x y : A) → R x y → Equal B (project x) (project y) }` — a plain `Σ`-record, **no quotient type needed** (the field remains `project`; retiring the `view` keyword frees `view` for ordinary identifier use — `§4.1`); **quotient-carrier form** (a view *out of* `A/R`) needs a surface path the parser lacks (`§4.3`) | setoid now; carrier later |
| **obligation-producing** | the Ward / L12 / L14 seam — rides landed refinement-obligation machinery (`capabilities.rs attenuate` already emits a kernel-re-checked refinement obligation). **Boundary only** per frame — state the seam, coordinate Lane B / L12 / L14, do not fully specify | seam stated, deferred |

### 4.3 Concrete now, polymorphic later — the one shared surface wall

The **polymorphic** forms — `Lens s a`, `Iso a b`, `Repr a b` — need a
**two-parameter dependent record** (law fields depending on `get`/`set`), which
landed **surface** Ken cannot express: `class` takes a **single** type parameter
(`parser.rs parse_class_decl`); `data` is multi-parameter but its constructor
arguments are **non-dependent atoms** (`parse_ctor_decl`, no named telescope),
so a law field cannot depend on an operation field; there is no surface `Σ`. One
**bounded outer-ring extension** — a parameter telescope on `class` (a cousin of
CAT-1 `§6`'s higher-kinded piece) — unlocks the entire polymorphic family at
once, **kernel-untouched, no new `Term`/`Decl`** (the kernel already admits
dependent `Σ`).

The frame mandates only the **concrete** lens, so the resolution is:

```mermaid
graph LR
  subgraph now["Ships now (concrete, landed surface)"]
    L[lens] --- I[iso/representation] --- R[refinement] --- IX[indexed] --- SM[setoid-morphism]
  end
  subgraph later["Design now, build as fast-follow"]
    P["polymorphic Lens s a / Iso a b<br/>gated on multi-param class"]
    QC["quotient-carrier view<br/>gated on surface quotient-intro"]
    OB["obligation-producing<br/>Lane B / L12 / L14 seam"]
  end
  now --> later
```

Both walls — **multi-parameter `class`** and **surface quotient-intro** (the
kernel has `Term::Quot`/`QuotClass`/`QuotElim`, `16 §5`, but the parser has only
refinement, not quotient-intro) — are **design-now, build-later**: they re-fork
to the Steward **when their general forms are built** (AC1), not now. This
chapter ships every flavor **concrete** and states the polymorphic law form.

### 4.4 The lens coherence laws (proved over a concrete carrier)

The shipped projection flavor is a lens onto the first component of a concrete
product `Pair Bool Bool` — `get := pair_fst Bool Bool` and `set s b := mk_pair
Bool Bool b (pair_snd Bool Bool s)`. These names refer to the canonical
compiler-origin floor family (`../30-surface/34 §"Canonical non-dependent pair
floor family"`), whose checked transparent definitions expose the existing Σ
and its negative rule (`13 §6`). The strict named-family vector is RED-UNTIL the
floor-realization build admits the existing four identities; no package import
or ambient fallback participates. With that boundary stated, the three classic
coherence laws are `Ω`-valued and proved by the `§1 pt 3` grammar:

```
-- get-set: reading back what you set
(s : Pair Bool Bool) → (b : Bool) → Equal Bool (get (set s b)) b
-- set-get: setting what you read changes nothing
(s : Pair Bool Bool) → Equal (Pair Bool Bool) (set s (get s)) s
-- set-set: the last set wins
(s : Pair Bool Bool) → (b c : Bool) →
  Equal (Pair Bool Bool) (set (set s b) c) (set s c)
```

All three close **definitionally** — and all three are `Refl`, **none `Proved`**,
precisely because the `Pair` head is **non-nullary with a neutral component**
(`§1 pt 3`): `get-set` computes by Σ-β (`pair_fst (mk_pair b _) ⇝ b`) to the
neutral `b` on both sides → `Refl`; `set-set` computes by Σ-β to the *identical*
term `mk_pair c (pair_snd s)` on both sides → `Refl` (the `mk_pair` head does
**not** collapse to `Top` — its component `pair_snd s` is neutral — so
`Proved : Top` would be ill-typed); `set-get` holds by **definitional Σ-η**
(`mk_pair (pair_fst
s) (pair_snd s) ≡ s`, `13 §6`), so the goal reduces to `Equal _ s s` → `Refl` —
no `match` on the Σ-pair. No `DecEq`/`Ord` instance is needed (the lens laws are
structural over
`Pair`), so the `§3.4` carrier caveat does not bind here. The polymorphic
`Lens s a` states the same three laws with `s`/`a` abstract, gated on `§4.3`'s
multi-param `class`.

### 4.5 The obligation-producing seam

The obligation-producing flavor — a view whose *use* emits a proof obligation —
is the **Ward / L12 / L14 boundary**. It rides the landed refinement-obligation
machinery (`capabilities.rs attenuate` already emits a kernel-re-checked
refinement obligation at attenuation), so the mechanism exists; but its full
specification belongs to Lane B / L12 / L14, not here. This chapter **states the
seam and stops** (frame §6): an obligation-producing view is a projection whose
`set`/`view` carries a refinement precondition discharged at the use site.

## 5. Derivation paths and `trusted_base()` delta (AC1/AC2)

Every CAT-3 unit is **ordinary Ken over the built-ins**, with its derivation
path stated (the catalog discipline, `README §intro`):

- **D1/D2** — `map`/`filter`/`length`/`min`/`sort`/`insert`/`count`/`is_sorted`
  are Ken `view`s over `List`/`Nat`/`Bool` and the landed `collections` ops; the
  laws are Ken proofs over the kernel's `Eq`/`cong`/`match`. Append monoid
  **reuses** CAT-1's proofs. **Zero `trusted_base()` delta; zero `Axiom`** in
  any shipped law (the `List Bool` carrier is what makes this achievable —
  `§3.4`).
- **D3** — the view records and their coherence proofs are Ken `Σ`-records +
  Ken proofs; the view uses the landed `{x:A|φ}` **surface syntax**. D3
  itself has **zero kernel diff and no new `Term`/`Decl`**; the separate
  subset-Σ replacement of that surface type's core representation is W5
  (`21 §2`, `34 §5`). The two design-now/build-later extensions (multi-param
  `class`, surface quotient-intro) are outer-ring (`ken-elaborator`-only) and
  re-fork to the Steward when built.

## 6. Acceptance (mapping to the frame's AC1–AC7)

- **AC1 — kernel-untouched.** No `ken-kernel` diff, no `trusted_base()` delta,
  no new `Term`/`Decl`. The two surfaced elaborator walls are design-now,
  build-later Steward re-forks (`§4.3`), not taken here.
- **AC2 — proved, zero `Axiom`.** Every shipped law is a real kernel proof;
  append monoid reuses CAT-1's proofs; the `List Bool` carrier keeps the sort
  laws `Axiom`-free (`§3.4`).
- **AC3 — `Perm` is `Ω`-sound.** Count/multiset-equality, `Ω`-native, no raw
  multi-ctor `Ω` inductive, no truncation (`§3.1`, grounded on `16
  §1.4`/`§1.1`).
- **AC4 — sort correctness flips.** Non-permuting → fails `Perm`; non-ordering →
  fails `is_sorted`; each at the named field, specific variant (`§3.7`).
- **AC5 — laws `Ω`, pointwise, one field.** All laws are `Ω`, stated pointwise,
  one canonical field (`§2.2`, `§3.4`, `§4.4`; `55 §4`/`§5.2`).
- **AC6 — view mechanism grounded.** Enumerated per-flavor against landed
  machinery (`§4.2`); the shipped lens has its coherence laws proved (`§4.4`);
  the name does not collide with the retired `view` keyword (`§4.1`, token to
  Steward).
- **AC7 — green.** `cargo test --workspace` + rosetta corpus green at build; the
  new package(s) under `catalog/packages/` carry a MANIFEST + derivation path.
  (Build-time AC, held for the GPT window; the red-until-built D1 laws flip
  green there.)
