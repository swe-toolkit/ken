# Reachability distributes over target disjunction

Format: `../../README.md`.
Spec: `spec/50-stdlib/62-graphs.md` §26.
Ruling: Architect AC-0 `evt_32rn8c5bctcy6`; Steward's option (a),
Dependency-local `target_or`, is settled in `evt_4fsa32mva2dhz`.

These are authored conformance expectations. Architect AC-0's named
scratch observations are identified row by row below; they are not
official conformance-runner results. No tests, package builds, CI,
publication, or landing are claimed by this seed.

## Accepted closed client

This is the accepted AC-0 block. The package and public theorem are
imported from `Algorithm.Graphs.Dependency`.

```ken
import Data.Finite.Finite (bool_finite)

import Core.Classes.LawfulClasses (bool_or, bool_and, bool_not)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_reachable, target_or, graph_reachable_target_or)

fn is_true (v : Bool) : Bool = v

fn is_false (v : Bool) : Bool = bool_not v

const false_to_true : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦ False;
          False ↦ v
        })

theorem one_edge_reaches_true
    : Equal Bool (graph_reachable Bool bool_finite false_to_true False is_true) True =
  Proved

theorem one_edge_reaches_false
    : Equal Bool (graph_reachable Bool bool_finite false_to_true False is_false) True =
  Proved

fn both (v : Bool) : Bool = bool_and (is_true v) (is_false v)

theorem one_edge_misses_both
    : Equal Bool (graph_reachable Bool bool_finite false_to_true False both) False =
  Proved

theorem and_split_refuted
    : Equal
        Bool
        (graph_reachable Bool bool_finite false_to_true False both)
        (bool_and
          (graph_reachable Bool bool_finite false_to_true False is_true)
          (graph_reachable Bool bool_finite false_to_true False is_false))
      → Equal Bool False True =
  λsame. same

theorem target_or_open (g : Graph Bool) (p : Bool → Bool) (r : Bool → Bool)
    : Equal
        Bool
        (graph_reachable Bool bool_finite g False (target_or Bool p r))
        (bool_or (graph_reachable Bool bool_finite g False p) (graph_reachable Bool bool_finite g False r)) =
  graph_reachable_target_or Bool bool_finite g False p r
```

The closed values in this block are the counterexample controls. The
`false_to_true` graph contains only the edge `False → True`. `Bool` has
exactly the vertices `False` and `True`; `both` reduces to `False` at
each, `is_false` is `True` at the start, and `is_true` is `True` at the
other vertex. Thus the disjunction of the reachability results is `True`,
while reachability of `both` is `False`. The type of `and_split_refuted`
reduces to `Equal Bool False True → Equal Bool False True`; it pins the
exact consequence of equating those values. It does not assert a separate
no-confusion theorem. The refusal of the `target_and` twin is a separate
case below.

### `stdlib/graphs/reachability-target-or-open`

- spec: §26; the public law distributes reachability over the pointwise
  disjunction of two targets.
- promise class: durable invariant.
- given: the final theorem `target_or_open` in the accepted block, with
  graph and both target predicates open.
- expect: the client accepts by applying
  `graph_reachable_target_or`; the result remains an equality between
  the reachability result for `target_or` and the disjunction of the two
  individual reachability results.
- measured: Architect AC-0 D0 item 4 checked the accepted block and
  confirmed that this open row cites the public law.
- claimed: the named law is usable with open target predicates, not only
  on the closed Boolean graph.
- gap: this client checks law application, not the theorem's proof body.
- why: open `g`, `p`, and `r` cannot close the row by reducing the
  finite closed controls.

### `stdlib/graphs/reachability-target-or-generic-client`

- spec: §26; the law is polymorphic in the finite carrier, graph, start,
  and both target predicates.
- promise class: durable invariant.
- given: a client open in `q`, `fq`, `g`, `s`, `p`, and `r`.
- expect: the client accepts by applying the public law with those same
  arguments.
- measured: Architect AC-0 D0 item 3 checked a generic selective-import
  client whose body is this law application.
- claimed: the law's public type is usable at a generic carrier and
  open start, graph, and targets.
- gap: a client application does not independently verify the theorem's
  proof body.
- why: the input leaves every law parameter open.

```ken
import Data.Finite.Finite (Finite)

import Core.Classes.LawfulClasses (bool_or)

import Algorithm.Graphs.Dependency
  (Graph, graph_reachable, target_or, graph_reachable_target_or)

theorem generic_target_or_open
      (q : Type) (fq : Finite q) (g : Graph q) (s : q)
      (p : q → Bool) (r : q → Bool)
    : Equal Bool
        (graph_reachable q fq g s (target_or q p r))
        (bool_or (graph_reachable q fq g s p) (graph_reachable q fq g s r))
      =
  graph_reachable_target_or q fq g s p r
```

### `stdlib/graphs/target-or-compute-only-refusals`

- spec: §26; the open law client requires the public theorem.
- promise class: durable invariant.
- given: two independent fresh copies of the accepted block. In the
  first, replace only `target_or_open`'s proof body with `Proved`. In
  the second, replace only that proof body with `Refl`.
- expect: both altered theorem declarations refuse. Do not pin a
  diagnostic stage or message as part of the contract.
- measured: Architect AC-0 D0 item 5 observed `Proved` refused with
  `KernelRejected(TypeMismatch)` over the theorem and `Refl` refused
  with elaborator `TypeMismatch` at the token.
- claimed: computation-only proof terms do not replace the public law
  for this open proposition.
- gap: these two closings do not exhaust every possible invalid proof.
- why: the accepted block's open theorem is the unchanged control; each
  refusal changes only its proof term.

## Fresh-prefix conjunction twin

The following is a separate complete program: it repeats the accepted
prefix and appends only the named conjunction target and its false law
claim. It is not appended to or run in the accepted program.

```ken
import Data.Finite.Finite (bool_finite)

import Core.Classes.LawfulClasses (bool_or, bool_and, bool_not)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_reachable, target_or, graph_reachable_target_or)

fn is_true (v : Bool) : Bool = v

fn is_false (v : Bool) : Bool = bool_not v

const false_to_true : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦ False;
          False ↦ v
        })

theorem one_edge_reaches_true
    : Equal Bool (graph_reachable Bool bool_finite false_to_true False is_true) True =
  Proved

theorem one_edge_reaches_false
    : Equal Bool (graph_reachable Bool bool_finite false_to_true False is_false) True =
  Proved

fn both (v : Bool) : Bool = bool_and (is_true v) (is_false v)

theorem one_edge_misses_both
    : Equal Bool (graph_reachable Bool bool_finite false_to_true False both) False =
  Proved

theorem and_split_refuted
    : Equal
        Bool
        (graph_reachable Bool bool_finite false_to_true False both)
        (bool_and
          (graph_reachable Bool bool_finite false_to_true False is_true)
          (graph_reachable Bool bool_finite false_to_true False is_false))
      → Equal Bool False True =
  λsame. same

theorem target_or_open (g : Graph Bool) (p : Bool → Bool) (r : Bool → Bool)
    : Equal
        Bool
        (graph_reachable Bool bool_finite g False (target_or Bool p r))
        (bool_or (graph_reachable Bool bool_finite g False p) (graph_reachable Bool bool_finite g False r)) =
  graph_reachable_target_or Bool bool_finite g False p r

fn target_and (p : Bool → Bool) (r : Bool → Bool) (v : Bool) : Bool =
  bool_and (p v) (r v)

theorem refused_target_and (g : Graph Bool) (p : Bool → Bool) (r : Bool → Bool)
    : Equal
        Bool
        (graph_reachable Bool bool_finite g False (target_and p r))
        (bool_and
          (graph_reachable Bool bool_finite g False p)
          (graph_reachable Bool bool_finite g False r)) =
  graph_reachable_target_or Bool bool_finite g False p r
```

### `stdlib/graphs/reachability-target-and-refusal`

- spec: §26; the law is for disjunction, not conjunction.
- promise class: durable invariant.
- given: the separate fresh-prefix program above. Only the target's
  Boolean operator changes from `bool_or` to `bool_and`; the refused
  theorem attempts to close the conjunction claim with the OR law.
- expect: the copied accepted prefix and `target_and` declaration
  accept; `refused_target_and` refuses at its theorem declaration. The
  closed controls in the prefix independently show a counterexample: the
  left reachability is `False`, while both individual reachability
  results make the conjunction on the right `True`.
- measured: Architect AC-0 D0 item 6 refused the twin with
  `KernelRejected(TypeMismatch)` in its theorem declaration.
- claimed: the OR law cannot discharge the conjunction law.
- gap: the refusal alone does not establish falsity; the closed Boolean
  controls provide the counterexample independently.
- why: the same graph, start, and targets are used; only the operation
  under the claimed law changes.

### `stdlib/graphs/target-or-closed-counterexample-controls`

- spec: §26 and §1.2.
- promise class: durable invariant.
- given: the accepted closed client on the single edge `False → True`,
  start `False`, and targets `is_true` and `is_false`.
- expect: `one_edge_reaches_true` and `one_edge_reaches_false` accept
  with `True`; `one_edge_misses_both` accepts with `False`; and the
  closed target-or search in the final row below accepts with `True`.
  `and_split_refuted` accepts with its type reduced to
  `Equal Bool False True → Equal Bool False True`.
- measured: Architect AC-0 D0 item 4 checked the accepted block; item 8
  also checked the closed disjunctive search.
- claimed: the fixture's three answers distinguish OR from AND.
- gap: these closed values do not establish the generic theorem.
- why: `False → True` reaches the true target from `False`; the false
  target also holds at the start; no vertex satisfies both predicates.

### `stdlib/graphs/target-or-closed-wrong-value-controls`

- spec: §26 and §1.2.
- promise class: durable invariant.
- given: two separate fresh copies of the accepted block. In one, change
  only `one_edge_misses_both`'s result from `False` to `True`. In the
  other, change only `one_edge_reaches_true`'s result from `True` to
  `False`.
- expect: each altered theorem refuses; do not pin diagnostic text.
- measured: Architect AC-0 D0 item 7 observed `KernelRejected(TypeMismatch)`
  for both wrong-value controls.
- claimed: the closed controls reject both wrong Boolean answers.
- gap: these controls do not prove the generic OR law.
- why: each wrong answer changes one result on the fixed graph while
  preserving its accepted counter-control.

### `stdlib/graphs/reachability-target-or-converts-client-predicates`

- spec: §26; the named function and law have the same pointwise
  disjunction behavior.
- promise class: durable invariant.
- given: client-defined `either` and `either_fn` with the same body as
  `target_or Bool is_true is_false`.
- expect: both law applications accept by definitional conversion.
- measured: Architect AC-0 D0 item 8 checked the function client and
  the constant whose body is a lambda.
- claimed: clients may use an equivalent named function or constant in
  place of the prelude target function.
- gap: the clients use Bool predicates and do not establish conversion
  for arbitrary carriers.
- why: the checked function bodies are definitionally equal.

```ken
import Data.Finite.Finite (bool_finite)

import Core.Classes.LawfulClasses (bool_or, bool_not)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_reachable, target_or, graph_reachable_target_or)

fn is_true (v : Bool) : Bool = v

fn is_false (v : Bool) : Bool = bool_not v

const false_to_true : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦ False;
          False ↦ v
        })

fn either (v : Bool) : Bool = bool_or (is_true v) (is_false v)

const either_fn : Bool → Bool = λv. bool_or (is_true v) (is_false v)

theorem either_uses_target_or
    : Equal Bool
        (graph_reachable Bool bool_finite false_to_true False either)
        (bool_or
          (graph_reachable Bool bool_finite false_to_true False is_true)
          (graph_reachable Bool bool_finite false_to_true False is_false)) =
  graph_reachable_target_or Bool bool_finite false_to_true False is_true is_false

theorem either_fn_uses_target_or
    : Equal Bool
        (graph_reachable Bool bool_finite false_to_true False either_fn)
        (bool_or
          (graph_reachable Bool bool_finite false_to_true False is_true)
          (graph_reachable Bool bool_finite false_to_true False is_false)) =
  graph_reachable_target_or Bool bool_finite false_to_true False is_true is_false
```

### `stdlib/graphs/reachability-target-or-closed-search`

- spec: §26; the OR of the closed targets is reachable on the edge.
- promise class: durable invariant.
- given: the accepted block's `false_to_true`, `is_true`, and `is_false`.
- expect: the final theorem in the following complete client accepts
  with `True`.
- measured: Architect AC-0 D0 item 8 checked this closed search with
  `Proved`.
- claimed: the disjunctive target is reachable from the fixed start.
- gap: this closed search does not prove the generic law.
- why: the target is true at `True`, reached by the single edge.

```ken
import Data.Finite.Finite (bool_finite)

import Core.Classes.LawfulClasses (bool_or, bool_not)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_reachable, target_or)

fn is_true (v : Bool) : Bool = v

fn is_false (v : Bool) : Bool = bool_not v

const false_to_true : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦ False;
          False ↦ v
        })

theorem one_edge_reaches_either
    : Equal Bool
        (graph_reachable Bool bool_finite false_to_true False
          (target_or Bool is_true is_false))
        True =
  Proved
```

## Evidence boundary

Architect AC-0 D0 reports the accepted client, generic law application,
`Proved`/`Refl` refusals, conjunction twin, wrong-value controls,
conversion clients, and closed disjunctive search as scratch observations.
Only those observations are labelled `measured` above. They do not mean
this Markdown seed or an official conformance runner was executed. No
permissive or copyleft reference was consulted for this seed.
