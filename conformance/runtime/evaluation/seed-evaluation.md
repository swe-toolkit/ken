# X1 (reference interpreter) conformance — seed cases

Format: `../../README.md`. These pin the **reference interpreter** that **X1**
delivers (`docs/program/wp/X1-interpreter.md`,
`spec/40-runtime/42-evaluation.md`): evaluate **core terms** (`10-kernel/11`,
the elaborator's output) to **values** (`41`, the runtime value model),
realizing exactly the kernel's reductions (`17 §1`), **deterministically**, with
**canonicity** for closed ground computations, with C8 reducing quotient-
class equality to its checked relation, and `unknown` propagation.
**Pure-core (G1) scope** — effects are deferred (below). They extend — and must
not regress — the two on-`main` evaluation anchors in `../seed-runtime.md`
(`runtime/evaluation/canonicity`, `runtime/evaluation/unknown-propagates`).

**Trust posture.** X1 is **not in the TCB for type soundness** — it evaluates
already-kernel-checked core terms; it does not decide typing (`42 §5`, `frame`).
A bug here is a **wrong answer**, silently propagated to every backend validated
against the interpreter (★★, a notch below the kernel). So correctness is by
**agreement with the kernel's own reductions** (`17 §1`, `42 §1`) — the **CAN5
kernel-agreement** cases are the load-bearing oracle anchor — plus the
canonicity/determinism corpus, not a separate trust argument. **`(soundness)`**
tags the **canonicity** cases. For the no-stuck cases, an unexpected neutral on
a closed, well-typed ground input in their stated population would break the
kernel's canonicity commitment (`16 §9`, `42 §3.6`) that X1 must realize.
The class-pair C8 case is pinned separately: it reduces to the checked
relation; if that relation is opaque, its application may itself remain
neutral. The listed reducing outcomes must never regress. A stuck or divergent
X1 on
a listed reducing fixture fails the end-to-end guarantee, so those cases carry
the tag and the never-regress bar.

**Tags.** `(oracle)` — confirmed at build time against Ken's interpreter (safe:
X1 not in the type-soundness TCB): **interpreter-internal** observations (the
evaluation trace and permitted reuse), and — per
`42 §3.3`/`16 §9.1` — the `cast Type Type` non-`refl` reduction and certain
quotient-transport edge cases, which X1 **inherits as `(oracle)`** and does
**not** lock (ground from `16` + the conformance oracle at build time; the
AGPLv3 prototype is **not** mounted). `(property)` — an invariant over a corpus,
not a single trace.

**Effects are OUT (pure-core G1 seam, `42 §6`).** Primitive effects
(`FS`/`Net`/`Clock`/`Console`/`Rand`) and `space`/`becomes` mutable cells are
**out-of-scope stuck forms** — a `perform`/effect node and a `space` cell op are
deliberately **not reduced**, to be wired by the **L5 follow-on** (their
denotation rides `36`'s `ITree`, K1.5-gated, `36 §7.0`). **No effect-evaluation
case is authored here.** So CAN1's no-stuck claim is scoped to the listed pure
reducing population; C8 is pinned separately, and an opaque relation may remain
neutral after its class-pair reduct. An effect node also legitimately
sticks (the deferred seam) and is not a canonicity violation. CAN3
includes a runtime-fault case, which needs neither effects nor divergence.
Effectful and opaque-divergent untaken arms are outside these fixtures.
The `Lazy a` thunk's force/memo lands only if `41`/`42` pin it (`42 §2`).

**Reconcile note (content-verified against landed `42` §1–§7, `ef7d55d`).**
Authored in parallel with spec-author, then reconciled against the *bodies* (not
headings/the draft — the L5 `§2.1` lesson,
`conformance-oracle-grounding-fallback`). Findings folded: (a) branch laziness
is **the eliminator's methods held unevaluated** — `if`/`match`/`&&`/`||` all
elaborate to `elim_D`, and only the scrutinee-selected method fires (ι); it is
**not** a special rule (`42 §2`, `§3.3`), so CAN3 cites that mechanism and its
bug ("methods evaluated strictly before selection"); (b) equal subcomputations
are compared by extensional observations, never slot identity (`42 §3.4`,
`§3.7`); (c) the `unknown` absorbing
connectives **are** the untaken-eliminator-arm rule (`42 §4`); (d) functions
evaluate to **closures** (WHNF), data to **full** normal form, and
kernel-agreement on functions is **up to η at compare time** (`42 §3.5`); (e)
**level-reconcile is N/A** — evaluation carries the kernel's explicit levels and
forms no new types (`42 §3.5`; spec-leader's trivial-PASS). Expected values are
grounded in the landed `42` + the **K2 `seed-observational` locked reductions**
(reused — kernel-agreement means X1 reaches the value the kernel already
computes) + `17 §1`/`16 §9`.

**Citations.** `42-evaluation.md` §1 (reduction table: β/Σ-β/ι/δ/prim/obs, the
kernel-agreement source), §2 (CBV with evaluation-once binding reuse; the
eliminator-branch non-strict position), §3.2 (`eval`/`apply`), §3.3 (per-form
reduction; obs with the C-numbers), §3.4 (evaluation reuse with private
representation), §3.5 (WHNF-vs-full boundary, η-at-compare, levels carried),
§3.6 (canonicity), §3.7 (determinism),
§4 (`unknown` propagation), §6 (effects deferred / stuck forms). Kernel: `17 §1`
(β, Σ-projection, ι, δ, obs, prim), `16 §2.2`/`§3.2`/`§5`/`§6` (observational
computations, C2–C6/C9/C10), `16 §9.1` (the `(oracle)` cast/transport edges),
`14 §5` (audited prim). The **K2 locked reductions**
`kernel/observational/seed-observational.md` (`cast-refl`, `cast-computes-*`,
`quotient-eq`, `quotient-elim`, `eq-inductive-*`). Value model:
`41 §2`/`§2.1`/`§3a`/`§4`/`§6`. V0:
`surface/elaboration/seed-elaboration.md` (the G1 elaboration X1 runs).

**Quotient-term convention.** Every positive quotient fixture is formed as
`A / R / e` with checked `e : IsEquiv A R`; `A/R` abbreviates that formed
type (`16 §5`).

---

## CAN1 — canonicity: reducing ground cases, including C8 (frame AC1)

A closed, well-typed, **ground** term in the computed fragment below evaluates
to a canonical **value**, never a stuck neutral. The class-pair C8 case is
pinned separately and reduces to its checked relation; if `R` has an opaque
head, its application may remain neutral under its own rules (`42 §3.6`). The
listed inductive cases reach constructor form, and data is fully evaluated
(`42 §3.5`); the listed closed observational cases follow their K2-locked
outcomes. These realize the kernel's canonicity commitment, so `(soundness)`.
Effect nodes remain out of scope (`42 §6`).

### runtime/evaluation/can-closed-inductive-to-constructor (soundness)
- spec: `42 §3.6`, `§1` (ι, δ, β, prim table); `14 §5` (prim)
- given: a closed `Nat` computation, e.g. `add 2 3` (δ-unfold `add`, ι on the
  `Nat` eliminator, or `prim` where `Nat`/`Int` is primitive, `42 §3.3`).
- expect: **reduces-to** the constructor form `5`
  (`suc (suc (suc (suc (suc zero))))`, or the typed `Int` value `5` if
  primitive); **fully** evaluated (`42 §3.5`), **not** stuck/neutral. The
  scalar's private representation is not observed (`41 §1`).
- why: the canonicity headline — a closed inductive computation reaches a
  constructor. A bug that leaves the eliminator neutral (un-fired ι) yields a
  stuck term, not `5` — the verdict flips value-vs-stuck. (soundness; AC1.)

### runtime/evaluation/can-cast-refl-to-value (soundness)
- spec: `42 §3.3`/`§3.6` (C5), `16 §3.2`; anchor `seed-observational`
  `cast-refl`
- given: `A : Type 0`, `a : A` closed; `cast A A refl a`.
- expect: **reduces-to** `a` — exactly the value the kernel's `cast-refl`
  reduction locks (**regularity**: cast on a reflexive type equality is the
  identity).
- why: **kernel-agreement on a `(soundness)` reduction** — X1 must reach the
  K2-locked value `a`, not a re-wrapped `cast … a`. A bug that fails cast-refl
  regularity leaves `cast A A refl a` stuck/neutral — flips vs `a`. (soundness.)

### runtime/evaluation/can-eq-by-type-computes (soundness)
- spec: `42 §3.3` (C2–C4, C9), `42 §3.1`/§3.6 (C8),
  `16 §2.2`/§5; anchors `seed-observational` `eq-inductive-same-ctor`,
  `quotient-eq`
- given: closed `Eq`-by-type observations: (a) `Eq Bool true true`; (b)
  `Eq Q [0] [1]` for `Q := Nat / R / e`, `R : Nat → Nat → Ω_0` and
  `R := λ _ _. Top`, with checked total-equivalence witness `e`; (c)
  `Eq Qb [true] [false]` for `Qb := Bool / Rb / eb`,
  `Rb : Bool → Bool → Ω_0`, `Rb x y := Eq Bool x y`, and an explicit
  postulated `eb : IsEquiv Bool Rb` premise.
- expect: (a) **reduces-to** the kernel value for same-constructor `Eq` (the
  conjunction of field equalities, here trivial — exact form `(oracle)`,
  anchored to `eq-inductive-same-ctor`; `Eq` lands in `Ω`, proof-irrelevant
  at the value layer, `42 §3.3`); (b) both engines reduce C8 to `Top`;
  (c) both reduce C8 to `Bottom`, the value of `Rb true false`.
- why: X1 agrees with the kernel's locked reductions. The two relation
  outcomes distinguish computing `R a b` from a neutral equality or a
  hard-coded answer. The `eb` premise is explicit; this row makes no claim
  that the interpreter proves equivalence.

### runtime/evaluation/can-quotient-elim-computes (soundness)
- spec: `42 §3.3` (C9), `16 §5`; anchor `seed-observational` `quotient-elim`
- given: `M : (z : A/R) → Type 0`, `f : (x:A) → M [x]` respecting `R`, closed
  `a : A`; the quotient eliminator applied to the class `[a]`.
- expect: **reduces-to** `f a` (`elim_/ M f r [a] → f a` — the eliminator on a
  canonical class computes the representative branch) — the kernel's locked
  `quotient-elim` value.
- why: quotient elimination computes on a closed class. A bug that leaves the
  eliminator stuck on `[a]` flips vs `f a`. (soundness; AC1.)

### runtime/evaluation/can-no-stuck-closed-ground (soundness, property)
- spec: `42 §3.6` (computed fragment), `42 §6` (effects out of scope)
- given: a corpus of closed **pure** ground terms mixing β, Σ-projection, ι, δ,
  and a prim, e.g. `fst (pair (add 1 1) true)` and
  `(\x. x) ((\y. y) 0)`. C8 is pinned by the dedicated case above rather
  than duplicated in this generic population.
- expect: **each listed fixture reduces to a value** (constructor form /
  immediate); **no** sub-term remains neutral/stuck. Other marked non-value
  outcomes include `unknown` (open hole, CAN4) and opt-in opaque-non-total
  divergence (`42 §3.3`). An opaque relation application may remain neutral
  after the C8 rule reduces the outer equality; an **effect node** is deferred
  and out of scope (`42 §6`), not a canonicity failure.
- why: the canonicity *property* over the reduction forms, not one
  representative (COORDINATION §7). A bug stuck on any one reduction (a missing
  δ-unfold, an un-projected Σ) is caught by the corpus member that exercises it.
  (soundness; property.)

---

## CAN2 — determinism + canonical observations (frame AC2)

Evaluation of a closed term is a **function** (same term → same value,
`42 §3.7`). Equal closure-free canonical results have equal extensional
observations and identical durable canonical bytes where publication is
requested (`42 §3.4`, `41 §4`). Copying or sharing them is private. Ordinary
closures are outside that identity contract (`41 §2.1`); their deterministic
behavior is observed only through selected applications to closure-free ground
results.

### runtime/evaluation/det-same-term-same-value (property)
- spec: `42 §3.7` (determinism), `41 §2.1`
- given: the same closed term whose result is a closure-free comparable ground
  observation, evaluated twice (independent runs)
- expect: **identical observation** — the same comparable scalar or the same
  constructor form and extensional content (`42 §3.7`, `41 §4`)
- why: determinism is what makes X1 a usable oracle. A non-deterministic
  evaluator (e.g. iteration-order-dependent) flips the second run's value.
  (property; the AC2 baseline.)

### runtime/evaluation/det-higher-order-by-ground-application (property)
- spec: `42 §3.5`/`§3.7`, `41 §2.1`
- given: evaluate the same closed term producing an ordinary closure twice;
  apply each result to the same selected well-typed inputs, including inputs
  that exercise captured data, until each probe yields a closure-free ground
  observation
- expect: corresponding observations are identical. The case never compares
  closure equality, slot, hash, code id, captured environment, or provenance.
- why: determinism extends through callable behavior without turning an
  intensional representation into function equality. The probes are selected
  observations, not an exhaustive or extensional decision procedure.

### runtime/evaluation/det-equal-subcomputations-observe-equally (oracle)
- spec: `42 §3.4` (evaluation reuse), `41 §2`/`§4`; extends
  `runtime/values/equal-canonical-values-same-durable-bytes`
- given: a closed term producing the same **closure-free canonical** compound
  value by two independent subcomputations, e.g.
  `pair (big_expr) (big_expr)`
- expect: both components compare equal and, when durably encoded, produce
  identical canonical bytes. An evaluation trace may show reuse, but the case
  does not require reuse, interning, or slot identity.
- why: evaluation-once binding reuse and deterministic value observations are
  semantic; physical sharing is private. (oracle; extends the values anchor.)

### runtime/evaluation/det-map-observation-independent-of-insertion-order (oracle)
- spec: `41 §3a` (`Map`/`Set` non-observable transport), `§4`; `42 §3.7`;
  `52 §1.1,§5.3`
- given: a `Map` (or `Set`) value produced by two evaluation paths with
  **different insertion orders**, e.g. `{1↦a, 2↦b}` built insert-1-then-2 vs
  insert-2-then-1.
- expect: `==` is **true** and ordered `to_list` observations are identical.
  Each result independently survives a durable write/read round-trip to an
  extensionally equal value. The case has no access to internal byte strings
  and asserts neither equality nor inequality across insertion histories.
- why: **verdict-flip**: a value-semantics bug that exposes insertion history
  produces unequal maps or different ordered observations. Correct → equal
  observations; bug → unequal/different. No byte outcome is a conformance
  verdict under R2. The `values/` corpus owns the durable round-trip boundary.
  (oracle; verdict-flip.)

---

## CAN3 — branch laziness = the eliminator fires one method (frame AC3)

`if`/`match`/`&&`/`||` all elaborate to `elim_D` (`14 §3`, `34`);
`elimReduce` forces the scrutinee (CBV), then evaluates **only** the method
its head constructor selects (ι), discarding the others **unevaluated**
(`42 §2`, `§3.3`). "Evaluate only the taken arm" and short-circuit **fall out
of ι**, not a special rule. A generated recursive result is not a written
argument: it evaluates only when its variable is read (`42 §3.3`).

The fault-free examples below assert the **structural/trace** property:
forcing their untaken method would still leave the selected value unchanged.
The faulting-arm case instead observes normal completion versus a runtime
fault (§§2 and 3.6 of `42`). A faulting computation in an untaken method is
not in an evaluated strict position. Unlike the unread strict `let` in
[the strict-fault seed], it must not fault the program.

### runtime/evaluation/lazy-if-taken-arm-only (oracle)
- spec: `42 §2`/`§3.3` (ι fires one method; others held unevaluated)
- given: `if true then x else Y` (≡ `elim_Bool _ x Y true`), where `Y`
  constructs a distinct compound value (e.g. `pair (big_a) (big_b)`).
- expect: **reduces-to** `x`; the `else` method `Y` and its subterms are **not
  evaluated** — no evaluation step enters `Y` in the trace (`(oracle)`).
- why: branch laziness as a structural assertion. The targeted bug — "methods
  evaluated strictly *before* selection" (`42 §2`) — would enter `Y` while
  still returning `x`, so the *value* is unchanged but the **structural** trace
  assertion catches it. (oracle; AC3.)

### runtime/evaluation/lazy-match-taken-branch-only (oracle)
- spec: `42 §2`/`§3.3`
- given: `match (inl a) { inl x → x ; inr y → Y }` (≡ `elim_Sum`), `Y` a
  distinct compound.
- expect: **reduces-to** `a`; the `inr` method `Y` is **not evaluated** and its
  body is absent from the evaluation trace.
- why: only the constructor-selected method evaluates (ι). A strict-all-methods
  bug enters `Y` — caught structurally. (oracle; AC3.)

### runtime/evaluation/shortcircuit-and-or (oracle)
- spec: `42 §2`/`§3.3` (`&&`/`||` are `elim_Bool`)
- given: `false && Y` and `true || Y`, `Y` a distinct compound.
- expect: `false && Y` **reduces-to** `false`, `true || Y` **reduces-to**
  `true`; in both, `Y` is **not evaluated** and its body is absent from the
  evaluation trace.
- why: short-circuit is the `elim_Bool` scrutinee selecting the determined
  method (`42 §2`). (Note: a Kleene `∧`/`∨` over `unknown` does *not*
  discriminate strict-vs-short — `false ∧ x = false` either way, `41 §6` — so
  only the trace discriminates in those fault-free examples. See CAN4 for
  the `unknown` rows.) (oracle; AC3.)

### runtime/evaluation/lazy-untaken-arm-does-not-fault

- spec: `42 §2`, `42 §3.3`, `42 §3.6`, `18a §5.2` (`div_int`), and
  `18a §5.4` (`eq_int`).
- given: run the program in the interpreter and as a native executable on
  a backend that supports `div_int`. The fault is in the `True` method.

```ken
program capabilities FS ReadOnly

import Capability.Process.Exit (host_pure)

fn main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly) : HostIO ReadOnly ExitCode =
  match False {
    True ↦
      match eq_int (div_int 6 0) 3 {
        True ↦ host_pure ReadOnly ExitCode (ExitCode.Failure 2);
        False ↦ host_pure ReadOnly ExitCode (ExitCode.Failure 3)
      };
    False ↦ host_pure ReadOnly ExitCode ExitCode.Success
  }
```

- expect: both lanes complete successfully. An evaluator that also forces
  the untaken method instead raises a zero-divisor fault.
- control: change only the outer scrutinee from `False` to `True`. Both
  lanes now fault at runtime on the zero divisor, before `eq_int` can
  return. A build refusal or a different fault is not a pass.
- why: normal completion on the untaken row and a fault on the selected
  control distinguish skipping an untaken method from dropping the fault
  unconditionally. The verdict does not depend on a diagnostic string or
  a shared exit number.

### runtime/evaluation/unread-generated-recursive-result-does-not-fault

- spec: `42 §3.3` (generated recursive results), `42 §2` (strict positions),
  and `18a §5.2` (`div_int`).
- given: evaluate `pick sample` and `strict_control 0` separately. The first
  entry answers with `7`; evaluating `pick` on the tail would reach
  `div_int 10 0` at the second entry.

```ken
data Entry = MkEntry Int Int

fn pick (xs : List Entry) : Int =
  match xs {
    Nil ↦ 0;
    Cons (MkEntry key value) rest ↦
      match eq_int key 1 {
        True ↦ 7;
        False ↦ div_int 10 value
      }
  }

const sample : List Entry = Cons Entry (MkEntry 1 5) (Cons Entry (MkEntry 2 0) (Nil Entry))

fn strict_control (divisor : Int) : Int = let quotient : Int = div_int 10 divisor in 7
```

- expect: `pick sample` returns the `Int` value `7`. `strict_control 0`
  faults at runtime on the zero divisor, before returning any value. A
  checking refusal or a different runtime fault does not satisfy the case.
- why: the selected method never reads the generated recursive result for
  `rest`, including in the arms of the nested match. The `let` initializer
  is a strict source computation even though `quotient` is unread. Forcing
  both computations loses the first answer; skipping both loses the fault.

### runtime/evaluation/recursive-result-in-an-untaken-arm-is-not-evaluated

- spec: `42 §3.3` (readness of generated recursive results), `14 §3`
  (eliminator methods), and `18a §5.2` (`div_int`).
- given: the following closed core term of type `Int`. `elim_Nat` and
  `elim_Bool` denote core eliminators, not surface constants, and the
  method labels identify the corresponding constructors.

```text
elim_Nat (λ (_ : Nat). Int)
  { Zero ↦ div_int 10 0;
    Suc  ↦ λ (_ : Nat).
      elim_Bool (λ (_ : Bool). Int → Int)
        { True  ↦ λ (_ : Int). 7;
          False ↦ λ (ih : Int). ih }
        True }
  (Suc Zero)
```

- expect: reduces to the `Int` value `7`. `Suc` selects the outer method.
  Its generated recursive result would evaluate the outer eliminator on
  `Zero`, but only the untaken inner `False` arm reads it.
- control: change only the inner `elim_Bool` scrutinee from `True` to
  `False`. The selected method now reads the result, and evaluating it on
  `Zero` faults at runtime on the zero divisor instead of returning a value.
- why: eager evaluation faults even with `True`; unconditional omission
  misses the fault with `False`.

### runtime/evaluation/list-child-result-evaluates-only-where-read

- spec: `42 §2`, `42 §3.3`, `14 §7.8`, and `18a §5.2` (`div_int`).
- given: run the following program in the interpreter and as a native
  executable, with zero, one, and two arguments (`x` for each argument).
  Every non-leaf has two children; the second is `Leaf 0`. For each of the
  two variants below, change only the body of `Cons child _`.

```ken
program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

data T = Leaf Int | Node (List T)

fn count (xs : List Bytes) : Nat =
  match xs {
    Nil ↦ Zero;
    Cons _ rest ↦ Suc (count rest)
  }

fn deep (n : Nat) : T =
  match n {
    Zero ↦ Leaf 1;
    Suc m ↦ Node (Cons T (deep m) (Cons T (Leaf 0) (Nil T)))
  }

fn tag (t : T) : Int =
  match t {
    Leaf k ↦ k;
    Node _ ↦ 3
  }

fn fold (t : T) : Int =
  match t {
    Leaf k ↦ div_int 12 k;
    Node children ↦
      match children {
        Nil ↦ 0;
        Cons _ more ↦
          match more {
            Nil ↦ 1;
            Cons child _ ↦
              match eq_int (tag child) 9 {
                True ↦ recursive result for child;
                False ↦ 5
              }
          }
      }
  }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {
    MkProcessInput args _ _ ↦
      host_pure FullAccess ExitCode
        (ExitCode.Failure (int_to_uint8_raw (fold (deep (count args)))))
  }
```

- expect: the written program (result named only in the untaken arm) and
  the variant with body `5` (result not named) both exit normally with
  statuses `12`, `5`, `5`, respectively, in both lanes.
- control: use the body `let ignored : Int = (recursive result for child) in 5`.
  Both lanes exit normally with status `12` with zero arguments and fault
  at runtime on the zero divisor with one or two arguments. A build refusal
  or a different runtime fault is not a pass.
- why: matching the list and inspecting the source child do not read its
  recursive result. The untaken arm does not read it either; the strict
  initializer does, even though `ignored` is not used.

### runtime/evaluation/pair-child-result-projection-versus-whole-use

- spec: `42 §2`, `42 §3.3` (projection versus whole use), `14 §7.8`, and
  `18a §5.2` (`div_int`).
- given: use the same imports, `count`, `main`, and argument counts as the
  list case. Omit `tag` and replace `T`, `deep`, and `fold` as follows.

```ken
data T = Leaf Int | Node (List ((x : T) × T))

fn deep (n : Nat) : T =
  match n {
    Zero ↦ Leaf 1;
    Suc m ↦ Node (Cons ((x : T) × T) (deep m, Leaf 0) (Nil ((x : T) × T)))
  }

fn fold (t : T) : Int =
  match t {
    Leaf k ↦ div_int 12 k;
    Node children ↦
      match children {
        Nil ↦ 0;
        Cons p _ ↦ (recursive result for p).1
      }
  }
```

- expect: direct projection reads only the first child's result at each
  node. Both lanes exit normally with status `12` for all three inputs.
- control: replace only the body of `Cons p _` with
  `let q : (x : Int) × Int = (recursive result for p) in q.1`. Both lanes
  exit normally with status `12` with zero arguments and fault at runtime
  on the zero divisor with one or two arguments. A build refusal or a
  different runtime fault is not a pass.
- why: binding the whole relevant pair reads both results, even though
  the body projects only the first. Always forcing the pair fails the
  direct projection; skipping the second result in the strict `let`
  fails the control.

### runtime/evaluation/whole-pair-child-results-are-read-left-to-right

- spec: `42 §3.3` (whole use), `42 §2` (first fault), `18a §5.2`.
- given: keep `count`, `main`, and the imports and capability declaration
  from the list case. Replace `T`, `deep`, and `fold` with the definitions
  below, omit `tag`, and run with exactly one argument `x`. The two child
  computations are independent and fault at different primitives.

```ken
data T = Leaf Int | RemainderLeaf Int | Node (List ((x : T) × T))

fn deep (n : Nat) : T =
  match n {
    Zero ↦ Leaf 1;
    Suc _ ↦
      Node (Cons ((x : T) × T) (Leaf 0, RemainderLeaf 0) (Nil ((x : T) × T)))
  }

fn fold (t : T) : Int =
  match t {
    Leaf k ↦ div_int 12 k;
    RemainderLeaf k ↦ mod_int 12 k;
    Node children ↦
      match children {
        Nil ↦ 0;
        Cons p _ ↦ let q : (x : Int) × Int = (recursive result for p) in q.1
      }
  }
```

- expect (reference interpreter): the first fault is the zero divisor in
  `div_int`, not the one in `mod_int`. The current interpreter identifies
  the operation in its fault report (`div_int has zero divisor` versus
  `mod_int has zero divisor`); the observation is the failing operation,
  not the diagnostic's full wording or the shared nonzero status.
- controls: on the same argument, replace only the body of `Cons p _`
  with `(recursive result for p).1` or `(recursive result for p).2`.
  The first faults in `div_int`, the second in `mod_int`. Both confirm
  that the fault observer can tell the two operations apart. Neither an
  admission refusal nor an unrelated runtime fault satisfies the row.
- why: reversing the order of reads in the original whole use on this
  same input faults in `mod_int` and fails the expected observation.
  This order row complements the preceding pair row: the preceding row
  catches skipping the second result, which this one cannot detect once
  the first faults.
- gap (native order): the ordinary native process boundary cannot grade
  this row's fault identity. The arithmetic lowering checks the same
  helper status for both zero divisors and returns the same failure
  without an operation identity. A generic trap is not order evidence.
  A native order check needs an observation before that collapse, such
  as a trace of which operation reaches the failing helper invocation.
  This gap does not change the left-to-right requirement in `42 §3.3`.

[the strict-fault seed]: seed-strict-faults.md

---

## CAN3a — computed `Bool` agrees with constructor elimination

Runtime primitive reduction may produce a closed `Bool` that is then consumed
by the ordinary `Bool` eliminator (`42 §1`, `§3.3`). The selected method MUST
be the one labeled by that computed logical constructor, exactly as for the
corresponding literal `True` or `False`. The orientation pair below is
non-degenerate, the agreement row couples computed and literal elimination,
and the producer property prevents the seam from narrowing to one primitive.

### runtime/evaluation/computed-bool-true-selects-true-method (oracle)
- spec: `42 §1`/`§3.3` (runtime primitive reduction and `Bool` elimination);
  `14 §3`/`§5` (elimination and registered primitives)
- given: a closed primitive computation whose specified `Bool` result is
  `True`, for example `eq_int 5 5`, used as the scrutinee of a `Bool`
  eliminator whose `True` and `False` methods return observably distinct closed
  values.
- expect: evaluation **reduces-to** the value of the `True` method, not the
  `False` method and not a stuck neutral.
- why: pins the positive orientation of a computed `Bool` at the eliminator.
  Distinct method results make a swapped or collapsed selection observable.
  (oracle; verdict-flip.)

### runtime/evaluation/computed-bool-false-selects-false-method (oracle)
- spec: `42 §1`/`§3.3`; `14 §3`/`§5`
- given: a closed primitive computation whose specified `Bool` result is
  `False`, for example `eq_int 5 6`, used with the same kind of discriminating
  `Bool` eliminator.
- expect: evaluation **reduces-to** the value of the `False` method, not the
  `True` method and not a stuck neutral.
- why: supplies the non-degenerate opposite orientation. Together the pair
  rejects swapped selection and a defect that selects one method for both
  `Bool` results. (oracle; verdict-flip.)

### runtime/evaluation/computed-bool-agrees-with-constructor (property)
- spec: `42 §1`/`§3.3`; `14 §3`/`§5`
- given: for each `b` in `{True, False}`, (a) a closed primitive computation
  whose specified result is `b` and (b) the corresponding literal `Bool`
  constructor `b`, each consumed by the same `Bool` eliminator with observably
  distinct methods.
- expect: the computed and literal scrutinees **reduce-to identical selected
  method values** for both `True` and `False`.
- why: the computed result and the constructor literal reach the `Bool`
  eliminator through **independent index derivations**, so agreement is the
  coupling property that ties both routes to the same logical constructor. A
  computed route that is stuck or reverses the constructor association
  disagrees even while literal-constructor elimination remains correct.
  (property; coupling.)

### runtime/evaluation/computed-bool-elimination-producer-independent (property)
- spec: `42 §1`/`§3.3`; `14 §3`/`§5`
- given: closed `Bool` computations from replaceable registered primitives,
  with witnesses from both `eq_int` and `leq_int`, including one computation
  specified to produce each `Bool` constructor, consumed by a discriminating
  `Bool` eliminator.
- expect: every witness **reduces-to** the method labeled by its specified
  `Bool` constructor and therefore agrees with the corresponding literal.
- why: the semantic obligation ranges over primitive computations yielding
  `Bool`, not one producer symbol. This separate property member attaches the
  existing `leq_int` executable witness explicitly, so future coverage cannot
  narrow silently to `eq_int`; it adds no `leq_int`-specific semantic rule.
  (property; producer diversity.)

**Coverage residual.** The four executing witnesses cover the orientation pair,
computed-versus-literal agreement for both constructors, and producer diversity,
so no behavioral member of this family remains uncovered. The current automated
row-claim checker recognizes only `surface/…` ids, however, so these four
`runtime/evaluation/…` claims are not governed by automated heading resolution.
Their headings are resolved directly here; generalizing that checker is a
separate Verify node.

---

## CAN4 — `unknown` propagation (frame AC4)

A term depending on an **open verification hole** yields `unknown` (`42 §4`,
`41 §6`); a **hole-free** term **never** does. The absorbing connectives are the
untaken-eliminator-arm rule (CAN3) in disguise (`42 §4`). Extends
`runtime/evaluation/unknown-propagates`.

### runtime/evaluation/unknown-from-hole-dependent (oracle)
- spec: `42 §4` (`hole h → unknown`), `41 §6`; extends
  `runtime/evaluation/unknown-propagates`
- given: a value whose computation depends on an **open hole** (`24 §2`) — e.g.
  a result guarded by an unproven proposition.
- expect: evaluates to **`unknown`**; the program **runs** (does not fail
  closed), with `unknown` marking exactly where the gap bites.
- why: the operational face of partial verification. A bug that fails closed
  (errors instead of `unknown`) or substitutes a default is caught. (oracle;
  AC4.)

### runtime/evaluation/unknown-strict-and-kleene-table (oracle)
- spec: `42 §4`, `41 §6`
- given: `unknown` in strict-elimination positions and across the connectives.
- expect: **strict elimination on `unknown` → `unknown`**: `apply unknown u`,
  `elimReduce … unknown` (an `unknown` *scrutinee*),
  `primReduce op (… unknown …)`, `cast`/`Eq` on `unknown`, `fst`/`snd` of
  `unknown` — all `unknown` (`42 §4`). **Absorbing connectives**:
  `unknown ∧ false = false`, `unknown ∨ true = true`; **propagating**:
  `unknown ∧ true = unknown`, `unknown ∨ false = unknown`,
  `¬ unknown = unknown`.
- why: each row pinned independently (COORDINATION §7) — the *annihilator* rows
  (`∧false`/`∨true`) resolve despite `unknown` (the `elim_Bool` scrutinee is the
  *known* operand selecting the absorbing method, `42 §4`), the others propagate
  (`unknown` scrutinee). A bug that propagates `unknown` through an annihilator
  (`unknown ∧ false → unknown`), or fails to propagate through a strict
  position, is caught by that exact row. (oracle; AC4 table.)

### runtime/evaluation/unknown-absent-when-hole-free (oracle)
- spec: `42 §4` ("a hole-free program never yields `unknown`"), `41 §6`
- given: **one term shape**, two instantiations: (a) a proposition left as an
  **open hole**; (b) the **same** proposition **discharged by a proof**.
- expect: (a) → **`unknown`**; (b) → the **concrete value** (the proven branch's
  result), **never `unknown`**.
- why: **the verdict-flip** (`42 §4` "hole-present vs hole-absent"), catching
  **both** error directions: over-approximation (a bug emitting `unknown` for
  the hole-free (b) is caught by (b)'s concrete expectation) and
  under-propagation (a bug giving a default for the holed (a) is caught by (a)'s
  `unknown`). (oracle; verdict-flip.)

---

## CAN5 — kernel agreement + G1 end-to-end (frame AC5, AC6)

The interpreter is "the kernel's evaluator, run to completion" (`42 §1`); for a
closed-term corpus its value **matches the kernel's own reduction** — on
**data** exactly, on **functions** up to the kernel's **η** at compare time
(`42 §3.5`). The G1 slice runs V0-elaborated core through X1.

### runtime/evaluation/agree-with-kernel-reduction (property)
- spec: `42 §1` (reduction table), `§3.5` (η-at-compare); `17 §1`
- given: a corpus of closed terms, one per reduction form (a β-redex, a
  Σ-projection, an ι on a constructor, a δ-unfold, a prim).
- expect: X1's value **equals** the kernel's reduction result for each — the
  interpreter is WHNF-run-to-completion to the full value on **data**; a
  **function** stops at a closure `⟨λ ; ρ⟩`, agreeing with the kernel **up to
  η** (`42 §3.5`), which the interpreter need not implement (it produces values;
  the kernel compares them).
- why: the **oracle invariant** — disagreement means X1 is wrong by definition
  (`frame Objective`). A bug in any reduction form flips that corpus member's
  value away from the kernel's. (property; AC5.)

### runtime/evaluation/agree-observational-corpus (soundness, property)
- spec: `42 §1`/§3.1/§3.6; `16 §2.2`/§3.2/§5/§6
  (C2–C6, C8, C9, C10); anchors `seed-observational` `cast-refl`,
  `cast-computes-pi`/`-sigma`/`-inductive`/`-quotient`, `quotient-eq`,
  `quotient-elim`, `eq-inductive-same-ctor`/`-diff-ctor`
- given: the **closed observational** terms whose kernel reductions K2 locked,
  including `Eq Q [0] [1]` for formed `Q := Nat / R / e`, with
  `R : Nat → Nat → Ω_0`, `R := λ _ _. Top`, and checked total-equivalence
  witness `e`.
- expect: X1 evaluates **each** to the **same value** the K2 seed locked (e.g.
  `cast A A refl a → a` C5; closed C8 `Eq Q [0] [1]` reduces to `Top`;
  `cast`-by-type at an inductive → the constructor form with recursive casts
  C6). **Exception — `(oracle)`:** the
  `cast Type Type` non-`refl` reduction and certain quotient-transport edges
  (`16 §9.1`, `42 §3.3`) are **not locked** — X1 inherits the tag and realizes
  whatever `16` settles, grounded from `16` + the build-time oracle (yon not
  mounted).
- why: the load-bearing **kernel-agreement on the `(soundness)` observational
  reductions** — X1 reuses the kernel's locked values, never a divergent one. A
  bug evaluating any observational form differently from the kernel is a silent
  oracle corruption. (soundness; property; AC5.)

### runtime/evaluation/g1-end-to-end (property)
- spec: `frame AC6`; `surface/elaboration/seed-elaboration.md` (V0), `42 §1`
- given: a surface program elaborated by **V0** to core, then run by **X1** —
  e.g. `(\ x . add x 1) 2` (V0 elaborates to the core `App`/`Lam`; X1 evaluates
  via β + prim).
- expect: the value **`3`** (a constructor/immediate) — the vertical slice
  closes: V0 (surface → core) ∘ X1 (core → value) = the expected result.
- why: **G1 end-to-end** — the V0 elaboration anchor feeds X1, and the composed
  pipeline produces the expected value. A bug in either stage (mis-elaboration,
  or mis-evaluation) flips the end value. (property; AC6, the G1 close.)

---

## Regression — X1 extends the on-`main` runtime anchors

### runtime/evaluation/existing-anchors-still-green (property)
- spec: `../seed-runtime.md` (`runtime/evaluation/canonicity`,
  `runtime/evaluation/unknown-propagates`)
- given: the two on-`main` evaluation invariants.
- expect: **unchanged** — X1's granular CAN1 (canonicity) and CAN4 (`unknown`)
  cases **refine** these anchors; they must continue to hold. Pure-core: no
  effect case is added that would alter the existing pure expectations.
- why: X1 conformance is **additive** over the seed-runtime anchors. Pins that
  the granular cases extend, never contradict, the merged invariants. (property;
  regression guard.)

## W1. Subset-Σ proof erasure (`42 §3.2`)

### runtime/evaluation/subset-proof-erased-only-at-omega (soundness)
- spec: `42 §3.2`; `21 §2`; `13 §4`
- status: **deferred — LANG-REFINEMENT-PROOF-ERASURE** (the runtime erasure
  route is a separate implementation dependency)
- given: in context `P : Int → Ω`, checked core pairs with carrier `5`:
  (a) `Pair(5, ?h 5) : Σ(n:Int).P n`, where `?h 5 : P 5` is open; and (b) a
  relevant `Σ(n:Int).Bool` whose second component is an open Bool hole. Also
  query the checked subset type against `Int`.
- expect: (a) evaluates to carrier `5` without demanding its proof hole;
  `Proj1` also evaluates to `5`, while the checked core type remains the subset
  Σ and is not convertible to `Int`. (b) remains a strict pair whose second
  component evaluates to `unknown`; projecting that component yields
  `unknown`, while the first projection remains `5`.
- why: erasure is selected by the checked type's Ω classification, not by the
  Pair constructor or the presence of a hole. The relevant control catches
  unconditional proof-field erasure; the subset arm catches an evaluator that
  forces an Ω proof before discarding it.

## W3. Kernel-classified Ω erasure plans (`46 §4`, `47 §1`)

### runtime/evaluation/omega-plan-erases-alias-hidden-proof-arguments (property)
- spec: `46 §4`, `47 §1`, `42 §3.2`
- status: **deferred — W3 (`LANG-REFINEMENT-PROOF-ERASURE`)**.
- given: transparent type aliases `ProofBase = Top` and
  `ProofAlias = ProofBase`; `fn drop (p : ProofAlias) : Int = 7`;
  `fn hidden : Int = drop ?h`, where `?h : ProofAlias` is open; and the
  relevant control `fn keep (n : Int) : Int = n` with
  `fn relevantCall : Int = keep 7`.
- expect: across these bodies, the only nonempty plan sets are `drop`'s
  `erased_binders` containing its Ω-domain λ binder and `hidden`'s
  `erased_subterms` containing the `?h` argument node; all other plan sets are
  empty. The classifier follows the checked type through the aliases and the
  checked function Π domain, not source spelling or argument syntax. Erasure
  skips the hole and removes the proof binder and argument, so `hidden` returns
  `7` rather than `unknown`; `keep` retains its Int binder and argument and
  returns `7`.
- why: a spelling-based plan misses the proof argument even though its checked
  type has sort Ω after weak-head normalization. The Int control detects
  over-erasure. Pair-only coverage does not exercise the application-argument
  and binder positions.
- pin:
  - **MEASURED:** the plan's canonical node sets and `hidden`/`keep` results.
  - **CLAIMED:** aliases that kernel-classify at Ω erase both the proof
    binder and argument; the Int control remains relevant.
  - **THE GAP:** only kernel type inference and sort WHNF distinguish the
    alias from data; the open-hole outcome and Int control witness that path.

### runtime/evaluation/omega-plan-presence-and-semantic-hash (property)
- spec: `46 §§3.1-4`, `47 §1`/§4
- status: **deferred — W3 (`LANG-REFINEMENT-PROOF-ERASURE`)**.
- given: a valid W3 package with one `omega_erasure_plans` entry for every
  checked declaration body, keyed by stable declaration symbol, and an earlier
  v0 package without the section. For the hash probe, compare otherwise
  identical hash inputs whose plan differs only by omitting an in-range,
  tag-correct Ω-binder id, while all other semantic inputs are fixed.
- expect: the complete W3 package validates and its selected closure proceeds
  to erasure. Absence of a plan for a selected declaration refuses before
  lowering. The earlier package may still be validated and inspected, but does
  not lower through Ω-keyed erasure. A plan-only change changes
  `core_semantic_hash`; after recomputing the changed artifact's
  `artifact_hash`, retaining the original claimed core hash rejects for a
  semantic-hash mismatch. The hash probe does not claim that the alternate plan
  is correct or lowerable. A plan is a semantic input, not a proof certificate,
  and is not keyed by producer-local `GlobalId`.
- why: this separates the W3 lowering requirement from the earlier v0
  inspection allowance and pins the plan's semantic-hash participation without
  confusing it with source or annotation changes.
- pin:
  - **MEASURED:** per-body stable-symbol plan coverage, lowering refusal, and
    the recomputed `core_semantic_hash` after a plan-only mutation.
  - **CLAIMED:** W3 consumes complete plans and hashes their semantic content.
  - **THE GAP:** keep other semantic inputs fixed and recompute `artifact_hash`
    so a stale envelope hash cannot mask plan-hash participation.

### runtime/evaluation/omega-plan-range-and-tag-errors-refuse (property)
- spec: `46 §4`, `47 §1`/§4
- status: **deferred — W3 (`LANG-REFINEMENT-PROOF-ERASURE`)**.
- given: a complete, well-hashed W3 package with the alias-hidden hole and
  Ω-domain binder from the preceding case plus a subset-Σ `Pair`/`Proj1` body;
  then independently mutate one plan set at a time:
  put an id absent from the canonical body encoding in each of
  `erased_subterms`, `erased_binders`, and `collapsed_sigmas`; point
  `erased_binders` at an in-range non-λ/`let` node; and point
  `collapsed_sigmas` at an in-range node other than `Pair`/`Proj1`. Recompute
  both package hashes for each malformed-plan variant.
- expect: the valid plan passes package validation. Each malformed variant
  rejects as an invalid plan before erasure; the recomputed hashes prevent a
  stale-hash refusal from masking the range or tag check. No extra tag
  restriction is asserted for `erased_subterms` beyond an in-range node id.
- why: the three sets share a range rule, while binder and collapsed-Σ sets
  have distinct node-tag rules. Separate mutations prove each stated refusal is
  reachable without treating an unrelated hash mismatch as evidence.
- pin:
  - **MEASURED:** validator decisions after resolving ids to canonical body
    nodes and checking binder/Σ node tags.
  - **CLAIMED:** all three sets reject out-of-range ids; only binder and
    collapsed-Σ sets have the stated tag restrictions.
  - **THE GAP:** recompute both hashes and mutate each arm independently, so
    malformed-plan refusal is not a stale-hash false positive.
