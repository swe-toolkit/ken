# Kernel-2c (conversion) conformance — series-1 seed cases

Format: `../../README.md`. These pin the K2c **series-1**
(conversion-hardening) acceptance criteria
(`../../../docs/program/wp/K2c-conversion.md`, "Acceptance") and the soundness
commitments from `../../../spec/10-kernel/README.md §6` (#15–16 plus
conversion termination: finite δ retry and SCT admission). Series-1 scope is
the type-directed conversion algorithm hardened to `17 §3` and the **SCT
admission gate** `17 §4`. The three
K2 obs-reduction completeness seams are **series 2** (`seed-obs-completion.md`,
NbE-dependent); the closing section here tags them deferred so a series-1 run
does not mistake them for gaps.

Cases tagged **(oracle)** are to be confirmed against the prototype's observed
behavior by the Spec enclave at build time (`../../../CLEAN-ROOM.md`); cases
tagged **(soundness)** encode a kernel soundness commitment
(`../../../spec/10-kernel/README.md §6`) and must never regress; a
**(property)** case is a meta-property checked by the harness over the whole
corpus, not a single input.

**Grounding note.** SCT admit/reject verdicts are grounded in the size-change
*principle* (`17 §4`), computed deterministically — **not** in the prototype,
which has no SCT gate (SCT is K2c's net-new headline). Observational expected
results re-use the locked reductions of `observational/seed-observational.md`.
The expected results below are determined by the on-`main` spec (`16`/`17`/`18`)
and the settled `(oracle)` size order (primitives without a specified WHNF
rule neutral, `cast`-under-recursion conservatively `?` — pinned by spec-leader
+ Architect, `17 §4`); none
required reading the prototype to author. Citations to `17-conversion.md` are
reconciled against spec-author's **landed** elaboration (`spec-author/work`
`cd3b19d`): §3.2 whnf, §3.3 conv, §3.4 convSpine, §3.5 δ-unfold trigger, §3.6
level equality `convLevel`; §4.1 sct_check, §4.2 size_change_matrix, §4.3 matrix
composition + idempotent closure. (`18-judgments.md` keeps §2 (Conv), §3
bidirectional, §4 API, §5 trusted base.)

**Quotient-term convention.** Unless a case tests failed formation, each
`A/R` below abbreviates formed `A/R/e` with checked `e : IsEquiv A R`
and `R : A → A → Ω_l` (`16 §5`).

---

## Acceptance criterion: SCT-accept (frame Acceptance item 1)

The K1 lesson is load-bearing here (frame "The K1 lesson"; COORDINATION §7):
exercise **lexicographic**, **mutual**, **non-first-parameter**, and
**permuted / position-moving** descent — **not** single-argument structural
recursion, which is the obvious case that hides a too-weak check. Each verdict
is the conformance claim; the per-edge size-change matrix entries are the
spec/impl's to compute and the Architect reviews them.

### conversion/sct-accept-lexicographic (soundness)
- spec: `spec/10-kernel/17-conversion.md §4.1`, `§4.2`
- given: transparent `ack : Nat -> Nat -> Nat` with
  `ack zero n = suc n`,
  `ack (suc m) zero = ack m (suc zero)`,
  `ack (suc m) (suc n) = ack m (ack (suc m) n)` (Ackermann); admit via
  `declare_def`
- expect: **admitted transparent** (SCT-accepted; δ-reducible)
- why: lexicographic descent on the pair `(m, n)` — the outer calls strictly
  decrease `m`; the inner call `ack (suc m) n` holds `m` (`↓=`) and strictly
  decreases `n`. No single fixed argument decreases in every recursive call,
  so a "structural recursion on one fixed argument" check **rejects** it; SCT's
  idempotent closure **accepts** because every idempotent loop has a strict
  decrease thread. Exercises ≥2 parameters and the non-first-parameter (`n`)
  descent.

### conversion/sct-accept-mutual (soundness)
- spec: `17 §4.1` (call graph: cross-definition edges)
- given: mutually-recursive transparent pair
  `isEven zero = true`, `isEven (suc n) = isOdd n`;
  `isOdd  zero = false`, `isOdd (suc n) = isEven n`; admit both
- expect: **admitted transparent** (both)
- why: the call graph has cross edges `isEven -> isOdd -> isEven`; the
  idempotent loop `isEven -> isOdd -> isEven` strictly decreases the single
  argument by two `suc`s (a `↓` composed across two steps,
  `isEven (suc (suc j)) -> isOdd (suc j) -> isEven j`). Exercises the
  cross-call-graph matrix composition a single-definition check never reaches.

### conversion/sct-accept-second-parameter (soundness)
- spec: `17 §4.2` (size-change matrix; descent off the first diagonal)
- given: transparent `g : Nat -> Nat -> Nat`,
  `g acc zero = acc`, `g acc (suc n) = g (suc acc) n` (accumulator); admit
- expect: **admitted transparent**
- why: the strictly-decreasing parameter is the **second** (`n`); the **first**
  (`acc`) strictly **grows** (`suc acc`). A first-argument-only structural check
  rejects (acc grows); SCT accepts because the idempotent self-loop has `↓` on
  the second parameter's diagonal. Directly exercises the frame's
  "idempotent-loop that decreases on a **non-first** parameter."

### conversion/sct-accept-permuted (soundness)
- spec: `17 §4.1`, `§4.3` (matrix composition across a position-moving thread)
- given: mutually-recursive `foo bar` where the descending value moves
  parameter position each step:
  `foo zero b = b`, `foo (suc a) b = bar b a`;
  `bar b zero = b`, `bar b (suc a) = foo a b`; admit both
- expect: **admitted transparent** (both)
- why: the strict-decrease thread on the `a`-value runs through **different
  parameter positions** — `foo.param1 -> bar.param2 -> foo.param1` — so any
  check that fixes the descending argument to one position fails. SCT composes
  the size-change matrices around the idempotent loop and finds the `↓` thread
  regardless of position. Exercises permuted descent and mutual composition
  together.

---

## Acceptance criterion: SCT-reject (frame Acceptance item 2)

Both reject cases below are genuinely non-terminating — rejecting them is the
"never loops" half of kernel totality. (SCT is **sound but incomplete**: it also
refuses some terminating definitions whose descent is not a per-parameter thread
— e.g. a function terminating only by an aggregate `m + n` measure. Those
sound-incomplete refusals are real but their exact verdicts depend on the size
order; exhaustive sound-incomplete cases are deferred to build-time when the
reference interpreter can ground them, rather than locked unground here.)

### conversion/sct-reject-self-loop (soundness)
- spec: `17 §4.1`, `§4.3`
- given: transparent `loop : Nat -> Nat`, `loop x = loop x`; admit
- expect: **rejected at admission** (`KernelError`; never admitted transparent)
- why: the self-loop's size-change matrix is `↓=` on the diagonal (the argument
  is unchanged), never `↓`. The idempotent closure has an idempotent loop with
  no strict decrease ⇒ reject. Admitting it would let conversion δ-unfold
  `loop x` forever — a non-termination / decidability break.

### conversion/sct-reject-growing (soundness)
- spec: `17 §4.2`, `§4.3`
- given: transparent `up : Nat -> Nat`, `up n = up (suc n)`; admit
- expect: **rejected at admission**
- why: the recursive argument `suc n` is strictly **larger** than `n` (no
  descent on the structural subterm order), so the idempotent loop has no `↓`
  thread ⇒ reject. Guards against a check that mistakes "the argument changed"
  for "the argument decreased."

### conversion/sct-reject-ctor-wrap (soundness)
- spec: `17 §4.2` (sizeRel: a constructor-wrap is `?`, never `↓=`)
- given: transparent `f : Nat -> Nat`, `f (suc x) = f (suc (suc x))` — the
  recursive argument re-wraps the parameter's field in another constructor;
  admit
- expect: **rejected at admission**
- why: the argument `suc (suc x)` wraps `suc x` in a constructor, so it is
  strictly **larger** — the size relation is `?` (unknown / not-≤), **never**
  `↓=`. `↓=` means structurally ≤ (identity or a non-growing
  projection/permutation); a constructor application grows and must be `?`. The
  self-loop has no `↓` thread ⇒ reject. (Architect blocker companion: the `↓=`
  class must exclude constructor-wrapping.)

### conversion/sct-reject-ctor-wrap-compose (soundness)
- spec: `17 §4.2` (sizeRel `↓=` vs `?`), `§4.3` (`compose(↓=, ↓) = ↓`)
- given: a mutually-recursive transparent pair where one edge **unwraps** (a
  real `↓`) and the other **re-wraps** in a constructor (which must be `?`):
  `p (suc x) = q x`; `q x = p (suc (suc x))`; admit both
- expect: **rejected at admission** — the pair is non-terminating
  (`p 1 → q 0 → p 2 → q 1 → p 3 → …`, the `p`-argument grows without bound)
- why: the **discriminating** case for the `↓=` rule. The `q -> p` edge
  re-wraps `x` as `suc (suc x)` (grows) and MUST be `?`; composed with the real
  `↓` on the `p -> q` unwrap edge, `compose(↓, ?) = ?`, so the idempotent loop
  has no `↓` ⇒ **reject** (correct). If an implementation mis-records the
  constructor re-wrap as `↓=`, then `compose(↓, ↓=) = ↓` fabricates a spurious
  decreasing thread and the **non-terminating** pair is wrongly **admitted** —
  the exact unsoundness the Architect flagged. The single-function
  `sct-reject-ctor-wrap` is rejected under either classification, so it does not
  isolate the bug; this composed pair does.

---

## Acceptance criterion: δ-heavy convertibility terminates (frame item 3)

### conversion/delta-termination (soundness)
- spec: `17 §3.5` (lazy-δ trigger), `§5` (decidability)
- given: `ack` admitted (see `sct-accept-lexicographic`); the closed query
  `convert(Nat, ack (suc^3 zero) (suc^3 zero), suc^61 zero)`
- expect: **convertible (true)** — `ack 3 3` δ-reduces to the numeral `61` and
  conversion halts with yes
- why: forces substantial controlled δ-unfolding of a recursive transparent
  definition; SCT (which admitted `ack`) guarantees the unfolding bottoms out,
  so the query **halts** with the correct yes. Decidability payoff on a δ-heavy
  convertibility. (Numeral: `ack 3 3 = 2^6 - 3 = 61`.)

### conversion/delta-unfold-heads-differ (soundness)
- spec: `17 §3.5` (unfold when heads differ AND ≥1 head is transparent)
- given: two **distinct** transparent constants `f : Nat -> Nat := λ x. suc x`
  and `h : Nat -> Nat := λ x. suc x`; open `a : Nat`;
  `convert(Nat, f a, h a)`
- expect: **convertible (true)** — heads differ (`Const f` vs `Const h`), at
  least one is transparent, so the trigger fires: unfold both to `λ x. suc x`,
  β-reduce to `suc a` vs `suc a`, convert
- why: exercises controlled δ with **≥2 distinct transparent constants** whose
  heads differ (frame K1-lesson). A checker that never unfolds reports these
  unequal (a completeness failure). The Architect's high-value review point.

### conversion/delta-stuck-open-same-head (soundness)
- spec: `17 §3.3` (conv: equal heads compare spines), `§3.4` (convSpine)
- given: `ack` admitted; open `a a' b : Nat` with `a ≢ a'`;
  `convert(Nat, ack a b, ack a' b)`
- expect: **not convertible (false)**, and the query **halts**
- why: both sides share the same transparent head `ack` but it is **stuck** on
  open `a`/`a'` (no constructor to match — neutral). Conversion compares the
  spines position-by-position, finds `a ≢ a'`, and returns false **without**
  eagerly δ-unfolding `ack` (which on open arguments cannot reduce and whose
  eager unfolding would diverge). The observable consequence of the lazy-δ
  discipline on equal heads: correct verdict + termination.

### conversion/delta-distinct-recursive-heads-stuck (soundness)
- spec: `17 §3.5` (distinct recursive-identity boundary), `§5` (totality)
- given: separately admit transparent recursive definitions `map_f` and
  `map_g` with the same type
  `(A : Type 0) -> (B : Type 0) -> (A -> B) -> List A -> List B` and the same
  `Nil`/`Cons` equations, except that each recursive clause calls its own
  returned `GlobalId`; compare their types, then compare `map_f` and `map_g` at
  that function type. Π-η supplies an open list; comparison descends through
  the stuck `List` eliminator and reaches the two distinct self heads on its
  fresh neutral tail.
- expect: the types are **convertible (true)**; the values are **not convertible
  (false)**; both queries **halt on the stated two-MiB stack**
- promise class: **durable invariant** — intended new declarations preserve it;
  only an explicit future equality rule could change the false verdict
- stack instrument: run every query in a child launched with
  `std::process::Command::env_remove("RUST_MIN_STACK")`; inside that child use
  `std::thread::Builder::stack_size` with the named constant
  `CONVERSION_STACK_BYTES = 2 * 1024 * 1024` (two MiB). Two MiB is chosen as
  this contract's fixed small-thread instrument, not from a candidate pass and
  not as a minimum-adequacy claim. The largest closed input has two `Cons`
  cells, so the property needs no input-depth headroom; fixing the finite stack
  makes overflow behavior deterministic instead of machine-dependent. The child
  must exit normally with the stated verdict. Timeout, signal death, or stack
  overflow is failure, never a false result.
- why: source-clause isomorphism and separate SCT admission do not identify two
  declarations. Beneath the stuck eliminator, no ι-step consumes the neutral
  tail and no equality rule equates the distinct self `GlobalId`s. Conversion
  must return false rather than recreate the same comparison on successively
  fresh neutral tails. This pins a yes/no result **and** termination; a timeout,
  stack overflow, larger stack, or timeout-as-success does not satisfy it.
- evidence boundary: **MEASURED** is the type/value verdict pair, the two
  closed canonical positive verdicts below, and stated two-MiB termination.
  **CLAIMED** is rigid distinct recursive identity only at the stuck cyclic
  boundary, without a cyclic equality rule. **THE GAP** is reachability: the
  open fixture must first pass type conversion and then reach the two distinct
  self heads under the neutral tail, while the closed fixtures must make
  ordinary β/ι/δ progress before any rigid-head refusal.
- controls: apply the **unmodified** `map_f`/`map_g` pair to identical closed
  canonical inputs. Both `map_f Bool Bool not Nil` vs
  `map_g Bool Bool not Nil` and the same comparison on
  `Cons true (Cons false Nil)` are **true and halt on the stated stack**:
  finite β/ι/δ reduction reaches the same `List Bool` constructor result before
  the stuck recursive-identity boundary. `map_f` compared with itself at the
  function type is also **true and halts** through equal-head spine comparison.
  Holding types and equations fixed but replacing `map_g`'s recursive self
  occurrence with `map_f` makes the open value comparison **true and halts**;
  restoring `map_g`'s distinct self `GlobalId` flips only that axis to **false
  and halts**. The existing distinct **non-recursive**
  `delta-unfold-heads-differ` pair remains **true and halts** through its finite
  common reduct. A separately admitted recursive function whose constructor
  equation genuinely differs from `map_f` is **false and halts**. These controls
  reject an over-broad rigid-head rule, an always-true relation, and an unbounded
  cross-identity retry that never produces a verdict.

---

## Acceptance criterion: full η + proof irrelevance decide (frame item 4)

### conversion/pi-eta-open (soundness)
- spec: `17 §2`, `§3.3` (η at Π)
- given: `A : Type 0`, `B : A -> Type 1` (≥2 distinct universe levels); open
  `f : (x:A) -> B x`; `convert((x:A) -> B x, f, λ (x:A). f x)`
- expect: **convertible (true)**
- why: Π-η — the algorithm η-expands the neutral `f` under a fresh variable and
  compares `f x ≡ (λ x. f x) x` at `B x`. Open `f`, dependent codomain `B x`,
  ≥2 distinct levels (`Type 0`, `Type 1`). K1 lesson: open + ≥2 type/level
  variables, not a closed single-variable instance.

### conversion/sigma-eta-open (soundness)
- spec: `17 §2`, `§3.3` (η at Σ)
- given: `A : Type 0`, `B : A -> Type 0`; open `p : (x:A) × B x`;
  `convert((x:A) × B x, p, (p.1 , p.2))`
- expect: **convertible (true)** — surjective pairing
- why: Σ-η via projection — `p.1 ≡ (p.1, p.2).1` at `A` and
  `p.2 ≡ (p.1, p.2).2` at `B[p.1/x]` (the dependent second component uses the
  WHNF of the first projection). Open `p`, dependent `B`.

### conversion/unit-eta (soundness)
- spec: `17 §2` (Unit-η / single-constructor record-η)
- given: open `u v : Unit` (two distinct variables); `convert(Unit, u, v)`
- expect: **convertible (true)** — any two `Unit` elements are equal
- why: Unit-η — the checker returns yes at `Unit` without comparing the terms.

### conversion/omega-proof-irrelevance (soundness)
- spec: `17 §2` (Ω proof irrelevance), `§3.3` (conv Step 1); `16 §1.2`
- given: `P : Omega_0`; open `p q : P` (distinct variables); `convert(P, p, q)`
- expect: **convertible (true)** — constant-time yes, contents not inspected
- why: proof irrelevance at `P : Ω` is definitional. The conversion algorithm
  short-circuits at an Ω-typed comparison **before** any structural work.
  Re-tests `observational/omega-pi-convertible` through the unified `17 §3.3`
  conv entry point (the K2c path).

### conversion/omega-universe-not-pi (soundness)
- spec: `17 §3.3` (conv step 1 fires only when `typeOf(A) is Omega_l`; step 5
  structural); `16 §1.2`, `16 §2.2` (propext is *propositional*, not
  definitional, equality)
- given: `Top : Omega_0` (the unit proposition) and `Bottom : Omega_0` (the
  empty proposition); `convert(Omega_0, Top, Bottom)` — the **governing type is
  the universe `Omega_0`**, so `Top`/`Bottom` are compared **as elements**
- expect: **not convertible (false)**
- why: proof irrelevance (`conv` step 1) fires only when the governing type is
  itself a proposition (`typeOf(A) is Omega_l` — comparing two *proofs* of one
  prop). Here the governing type **is the universe** `Omega_0` (a type, not a
  proposition), so the comparison falls through to structural (step 5): two
  **distinct** propositions are not definitionally equal — they are equal only
  when mutually implying (propext, the *propositional* `Eq Omega`, not
  definitional convertibility). If conversion equated all elements of `Omega_l`
  (the unsound `A is Omega_l` disjunct), then `Top ≡ Bottom`, giving a closed
  inhabitant of `Empty` — a consistency break. **Contrast with
  `omega-proof-irrelevance`**: proofs *of* a prop are all equal; propositions
  *as elements of the universe* are not. The existing `omega-pi` case tests the
  former and would not catch this — this case pins the latter (Architect
  blocker regression).

### conversion/omega-universe-distinct-props (soundness)
- spec: `17 §3.3` (conv step 1 guard; step 5 structural)
- given: open distinct propositions `P Q : Omega_0` (distinct variables);
  `convert(Omega_0, P, Q)`
- expect: **not convertible (false)**
- why: the open-term generalization — distinct propositions compared as
  elements of the universe are structurally distinct neutral heads ⇒ not
  convertible. Guards against a checker that special-cases the `Top`/`Bottom`
  literals but still collapses general props at `Omega_l`. (K1 lesson: open
  terms, not just the named-literal instance.)

### conversion/prop-arg-skip-spine (soundness)
- spec: `17 §3.4` (convSpine; prop-argument skip); `16 §8.2`
- given: `A : Type 0`, `P : A -> Omega_0`, `B : Type 0`; open
  `f : (x:A) -> P x -> B`; `a : A`; distinct `p q : P a`;
  `convert(B, f a p, f a q)`
- expect: **convertible (true)** — the propositional argument position
  (`P a : Ω`) is **skipped** during spine comparison; `p`/`q` never compared
- why: convSpine skips arguments whose binder type is in Ω. Exercises the
  per-position prop-skip inside the structural spine walk with an open
  prop-indexed family `P x`. Distinct `p`,`q` make the test fail on any checker
  that compares the skipped argument.

### conversion/cast-omega-proof-position (soundness)
- spec: `16 §3.1` (Cast formation), `§8.2` (Ω proof irrelevance)
- given: distinct open `A B : Type 0`, `x y : A`, and distinct open
  `p q : Eq (Type 0) A B`. Check both `cast A B p x` and `cast A B q x`
  at `B`; compare them at `B`. Compare `cast A B p x` with
  `cast A B q y` separately at `B`.
- expect: the first pair is **convertible (true)**; the second is **not
  convertible (false)**.
- why: neutral endpoints keep both Casts stuck, while Cast formation fixes
  `p` and `q` at the same Ω-classified equality proposition. The structural
  path skips that proof position without skipping the Type-valued operand.
  Both pairs are checked before conversion, so proof irrelevance never
  licenses comparing ill-typed terms.

---

## Acceptance criterion: obs conversions decide via the unified path (item 5)

These re-test the K2 observational reductions **through** the `17 §3` conversion
entry point (not as standalone reductions — that is `seed-observational.md`):
conversion must consume the obs WHNF rules and decide.

### conversion/cast-refl-through-conv (soundness)
- spec: `17 §3.2` (whnf: cast-refl); `16 §3.2`
- given: `A : Type 0`, open `a : A`; `convert(A, cast A A refl a, a)`
- expect: **convertible (true)** — `cast A A refl a` whnf-reduces to `a`
- why: regularity through conversion — whnf applies `cast A A refl a → a`, then
  `a ≡ a`. The unified algorithm must invoke the obs reduction, not treat
  `cast` as an opaque neutral.

### conversion/eq-by-type-funext-through-conv (soundness)
- spec: `17 §3.2` (whnf: Eq-by-type); `16 §2.2`
- given: `A : Type 1`, `B : A -> Type 2` (≥2 distinct levels); open
  `f g : (x:A) -> B x`; `convert(Omega_2, Eq ((x:A) -> B x) f g,
  (x:A) -> Eq (B x) (f x) (g x))`
- expect: **convertible (true)** at `Omega_2` — `Eq`-at-Π whnf-reduces to the
  pointwise Π of equalities, and the two sides convert
- why: definitional funext is consumed by conversion. The result lands at
  `Omega_(max 1 2) = Omega_2` (level discipline: predicative `max`, the
  **exact** level, per the K2 retro). ≥2 distinct levels, open `f`,`g`,
  dependent `B x`.

### conversion/quotient-eq-through-conv (soundness, C8)
- spec: `17 §3.2`; `16 §2.2`, §5
- given: `R := λ _ _. Top` on `Nat`, a checked total-equivalence witness
  `e`, `Q := Nat / R / e`, and canonical classes `[0]`, `[1]`; query
  `convert(Omega_0, Eq Q [0] [1], R 0 1)`.
- expect: **convertible (true)** at `Omega_0`: class-pair Eq reduces to
  `R 0 1`, which is `Top` at the same level.
- why: this distinguishes the restored C8 reduct from the old neutral rule,
  which would answer false. The quotient is formed with checked `e`.

### conversion/quotient-former-proof-irrelevance (soundness)
- spec: `16 §5`; `17 §3.2`
- given: in context `A : Type l`, `R : A → A → Ω_l`, and distinct
  `e1 e2 : IsEquiv A R`, form `Q1 := A / R / e1` and
  `Q2 := A / R / e2`; query `convert(Type l, Q1, Q2)`.
- expect: **convertible (true)**.
- why: type-former equality compares the carrier and relation. The checked
  equivalence witnesses are proofs in `Ω_l`, so they do not distinguish the
  formed quotient types.

---

## Core `let` typing and ζ (SPEC-CORE-LET-TYPING)

K1 checks each body under its checked local definition. In infer mode it
transports the body's inferred result type out of that context. The separate
ζ rule still reduces an explicit non-recursive binding.

### conversion/nonrecursive-let-zeta-open (soundness)
- spec: `11 §1`/`§3`, `17 §1`/`§3.2`, `18 §1`/`§2`/`§3.1`
- promise class: **durable invariant** — unrelated extensions preserving K1
  must preserve this open local-definition typing and result-type transport.
- given: In context `P : Nat → Type 0`, `f : (n : Nat) → P n`, and distinct
  `x y : Nat`, form `u := let z := x : Nat in z` and
  `t := let z := x : Nat in f z`. Query `infer(t)`, `infer(u)`, `whnf(u)`,
  `convert(Nat, u, x)`, and `convert(Nat, u, y)`.
- expect: `infer(t) = P x`, `infer(u) = Nat`, and `whnf(u) = x`; conversion
  of `u` to `x` is **true**, and to distinct `y` is **false**.
- why: Under `Let-Inf`, `f z` infers `P z` in the local-definition
  context. Transporting the result type with `z := x` gives `P x`. Explicit
  `u` still ζ-reduces to `x`, while distinct neutral Nat variables remain
  unequal.

### conversion/nonrecursive-let-checks-introduction (soundness)
- spec: `11 §1`/`§3`, `18 §1`/`§2`/`§3.2`
- given: In context `x : Nat`, check
  `let z := x : Nat in λ (w : Nat). z` at `(w : Nat) → Nat`.
- expect: accepted.
- why: `Let-Check` checks the lambda under the local definition at the
  weakened Π type. `Var-Def` gives `z` its declared type `Nat`; no inference
  of the lambda or substitution of its RHS is needed.

### conversion/nonrecursive-let-wrong-result-type (soundness)
- spec: `11 §1`/`§3`, `18 §1`/`§2`/`§3.2`/`§4`
- given: In context `x : Nat`, check `let z := x : Nat in z` at `Bool`.
- expect: rejected with `TypeMismatch { expected: Bool, found: Nat }`.
- why: `Let-Check` checks `z` under `z : Nat := x`; `Var-Def` gives it
  type `Nat`, which is not convertible to `Bool`.

### conversion/nonrecursive-let-rejects-wrong-rhs (soundness)
- spec: `11 §1`/`§3`, `18 §1`/`§2`/`§3.1`/`§4`
- given: In context `b : Bool`, infer `let z := b : Nat in z`.
- expect: rejected with `TypeMismatch { expected: Nat, found: Bool }`.
- why: `Let-Inf` checks the RHS `b` against `Nat` in `Γ` before adding
  the local definition or checking its body; `Bool` does not convert to
  `Nat`.

### conversion/k1-let-infers-through-declared-function-type (soundness)
- spec: `11 §1`/`§3`, `13 §1`, `18 §1`/`§2`/`§3.1`
- promise class: **durable invariant** — a body application can use the
  declared type of a checked local definition.
- given: In the empty context, query `infer((λ (y : Nat). y) zero)` and
  `infer(let f := λ (y : Nat). y : Nat → Nat in f zero)`.
- expect: the raw lambda application is rejected in infer mode; the local-let
  application is accepted with inferred type `Nat`.
- why: The raw application has a non-inferable lambda head. Under the local
  definition, `Var-Def` gives `f` its declared function type, so the body
  application infers; `Let-Inf` then transports `Nat` out. Substituting the
  raw value first puts that non-inferable lambda at the application head.

### conversion/k1-let-uses-its-declared-type (soundness)
- spec: `11 §1`/`§3`, `13 §2`, `14 §3`, `17 §3.2`, `18 §1`/`§2`/`§3.2`
- promise class: **durable invariant** — the bound variable has its declared
  type, not every type at which its value also checks.
- given: Define transparent `F : Nat → Type 0` by
  `F n = elim_Nat M Nat S n`, where `M : Nat → Type 1` is
  `λ (_ : Nat). Type 0` and `S : (n : Nat) → Type 0 → Type 0` is
  `λ (_ : Nat) (_ : Type 0). Bool`. Let
  `A := (n : Nat) × F n`, `C := (n : Nat) × Nat`, and
  `v := (zero, zero)`. In the empty context, check `v` at both `A` and
  `C`; then check `let x := v : A in x` at both expected types `A` and `C`.
- expect: `v` is accepted at both `A` and `C`; the local-let term is
  accepted at `A` and rejected at `C`.
- why: `F zero` reduces to `Nat`, so both value checks succeed. Under
  K1, `x` has declared type `A`; the local-let check succeeds at `A` and
  fails at `C`. At a fresh neutral `n`, `F n` remains stuck and `A` is
  not convertible to `C`. The pre-K1 rule substitutes `v` before checking
  the body, so it accepts the pair at both types.

---

## Registered primitive kernel-WHNF conversion (KERNEL-LEQ-INT-LITERAL-REDUCTION)

These cases exercise `convert`/kernel WHNF directly, **not** the interpreter's
runtime `prim_reduce` or `apply`. The two operations below are the specified
kernel-WHNF `Op` exceptions (`17 §1`); registration alone leaves other Ops
neutral. Both cases have **durable-invariant** promise class: an extension to
unrelated registered operations must not change their verdicts.

### conversion/leq-int-registered-literal-order (soundness)
- spec: `16 §2.2`, `17 §1` (prim row), `18a §5.2.2(3)`
- given: a kernel environment with registered `IntLit : Int`, registered
  `leq_int : Int → Int → Bool`, and the two Bool constructors. Let
  `L = IntLit(170141183460469231731687303715884105727)` (`2^127 - 1`) and
  `H = IntLit(170141183460469231731687303715884105728)` (`2^127`). Query
  kernel `whnf` and `convert(Bool, leq_int L H, True)`; reverse the operands
  and query `whnf(leq_int H L)` and conversions of `leq_int H L` to `True`
  and `False`. In an open context `x : Int`, query
  `whnf(leq_int x 0)` and `convert(Bool, leq_int x 0, True)`.
- expect: `whnf(leq_int L H) = True` and the corresponding conversion is
  **true**; `whnf(leq_int H L) = False`, conversion to `True` is **false**,
  and conversion to `False` is **true**. The open `leq_int x 0` remains the
  same neutral application under WHNF and does **not** convert to `True`.
- why: the independent total-order verdicts straddle signed `i128`; a
  truncating or reversed comparison fails at least one direction. The
  false-side fence rejects an always-`True` reducer, and the open neutral
  control rejects unguarded reduction. These are proof-relevant kernel
  conversion queries; an interpreter value cannot make them pass.

### conversion/string-to-list-char-checked-literal-view (soundness)
- spec: `17 §1` (prim row), `18a §5.9.1(1)`/`(4)`, `21 §2`, `37 §2.4`,
  `42 §1`
- status: **deferred — W5 K-a Char subset-pair view**. Until then the
  transitional checked-literal view constructs bare `IntLit` elements.
- given: a kernel environment with checked `String` and
  `Char = Σ(c:Int).isScalar c`, registered
  `string_to_list_char : String → List Char`, its installed literal-view
  identity, and the `List Char` `Nil`/`Cons` constructors. Let `s` be the
  admitted checked String literal `"A😀"` (scalars `U+0041` and `U+1F600`),
  and let `xs = Cons Char (Pair(IntLit 65, tt))
  (Cons Char (Pair(IntLit 128512, tt)) (Nil Char))`. Query kernel `whnf` of
  the view applied to `s` and `convert(List Char, string_to_list_char s, xs)`;
  compare also with the otherwise identical list in **reversed** order.
  Separately, use an open variable `z : String` and a closed **non-literal**
  neutral `list_char_to_string (Nil Char)` (the registered inverse, which
  has no kernel reduction rule) as view arguments. Compare the open view
  with `xs` and the closed inverse-view with `Nil Char` at `List Char`.
- expect: `whnf(string_to_list_char s) = xs` and conversion to `xs` is
  **true**; conversion to the reversed list is **false**. Each `Char` element
  is the checked pair `Pair(IntLit c, tt)`, not the bare `IntLit c`. For both
  non-literal arguments WHNF preserves the neutral application. The open view
  does **not** convert to `xs`; the closed inverse-view does **not** convert
  to `Nil Char`.
- why: `U+1F600` occupies four UTF-8 bytes but one `Char` scalar; the exact
  constructor list pins scalar values, proof pairs, and order, not a byte view.
  The kernel checks every pair at the subset-Σ `Char` type when admitting the
  literal view. The open and closed non-literal controls pin the checked-literal
  guard. The interpreter may erase `tt` at runtime, but kernel conversion keeps
  the subset type; runtime value agreement alone cannot satisfy this case.

---

## Int/UInt8 literal computation (KERNEL-UINT8-INT-LITERAL-COMPUTATION)

These cases query kernel WHNF, not runtime `prim_reduce` or `apply`. `raw(n)`
abbreviates `int_to_uint8_raw (IntLit n)`. The fixture has the registered
`Int` carrier and `IntLit` form, all checked
literal-operation identities, the registered `UInt8` carrier, `raw`,
`uint8_to_int`, and Bool constructors. These cases have the **durable invariant**
promise class: unrelated registrations preserve their results. The `leq_int`
accept and neutral case is the row above. Int-only rows use open Int operands;
division and modulo also test zero-divisor guards. `raw(256)` applies to UInt8
operands and Eq at UInt8. These finite vectors are not the build child's
256-by-256 differential.

### conversion/literal-op-dispatch-by-identity (soundness)
- spec: `16 §2.2`
- given: Let `otherAdd` be a distinct GlobalId with symbol `add_int`, type
  `Int → Int → Int`, and no literal-operation registration. Query
  `whnf(add_int (IntLit 2) (IntLit 3))` and
  `whnf(otherAdd (IntLit 2) (IntLit 3))`.
- expect: the registered operation reduces to `IntLit 5`; the unregistered
  same-spelling operation remains unchanged and neutral.
- why: only the checked GlobalId selects a literal rule; a matching symbol
  and type do not grant kernel computation.

### conversion/literal-op-bool-by-identity (soundness)
- spec: `16 §2.2`
- given: Use a fresh environment for each case, with a fixture Int literal
  carrier, `Bool'` declaring `F'` first and `T'` second, and the same
  `eq_int' : Int → Int → Bool'` signature throughout. Unless specified
  otherwise, the fixture certificate is for `eq_int'` and the fixture Int
  carrier, with `bool_true = T'`. In each ordered pair below the first
  constructor is `true_id` and the second is `false_id`.
  1. Register the op as `(T', F')` with no certificate; query
     `whnf(eq_int' (IntLit 3) (IntLit 3))` and
     `whnf(eq_int' (IntLit 3) (IntLit 4))`.
  2. Declare the certificate first, then register the op as `(T', F')`.
  3. Declare the certificate first, then register the op as `(F', T')`.
  4. Register the op as `(F', T')` first, then declare the certificate.
  5. Register the op as `(T', F')` first, then declare the certificate.
  6. Try to declare the certificate with `bool_true = F'` and the ill-shaped
     equality operation `bad' : Int → Bool'`. Then register `eq_int'` as
     `(T', F')` and query `whnf(eq_int' (IntLit 3) (IntLit 3))`.
  7. Try to register the op as `(F', F')`. Then declare the certificate
     with `bool_true = T'`.
- expect: In 1, registration succeeds and the queries return `T'` and `F'`,
  respectively. Both registrations succeed in 2 and 5. In 3, the certificate
  is accepted and the op registration is refused. In 4, the op registration
  is accepted and the certificate registration is refused. In 6, the
  certificate is refused, the op registration succeeds, and the query
  returns `T'`. In 7, the op registration is refused because the identities
  are not distinct, and the certificate is accepted.
- why: constructor position does not select Bool results; the first
  successful registration fixes the truth identity for that inductive. The
  mismatch cases have no earlier registration of the refused kind, so a
  duplicate-registration guard cannot account for either refusal. In 6 and
  7, recording `F'` before validation would wrongly block the next
  registration. Neither case has an earlier successful registration, so
  no duplicate guard or real mismatch can account for that failure.

### conversion/int-add-literal-and-open-neutral (soundness)
- spec: `16 §2.2`, `18a §5.2.1(1)`
- given: With `x : Int`, let `N = 170141183460469231731687303715884105728`
  (`2^127`). Query `whnf(add_int (IntLit N) (IntLit 1))` and
  `whnf(add_int x (IntLit 1))`.
- expect: the first is
  `IntLit 170141183460469231731687303715884105729`; the second remains
  unchanged and neutral.
- why: the result crosses the signed `i128` boundary; an open operand does
  not satisfy the literal guard.

### conversion/int-sub-literal-and-open-neutral (soundness)
- spec: `16 §2.2`, `18a §5.2.1(1)`
- given: With `x : Int`, let `N = -170141183460469231731687303715884105728`
  (`-2^127`). Query `whnf(sub_int (IntLit N) (IntLit 1))` and
  `whnf(sub_int x (IntLit 1))`.
- expect: the first is
  `IntLit -170141183460469231731687303715884105729`; the second remains
  unchanged and neutral.
- why: subtraction is exact below the signed `i128` boundary; an open operand
  does not satisfy the literal guard.

### conversion/int-mul-literal-and-open-neutral (soundness)
- spec: `16 §2.2`, `18a §5.2.1(1)`
- given: With `x : Int`, let `M = 18446744073709551616` (`2^64`). Query
  `whnf(mul_int (IntLit M) (IntLit M))` and
  `whnf(mul_int x (IntLit 1))`.
- expect: the first is
  `IntLit 340282366920938463463374607431768211456`; the second remains
  unchanged and neutral.
- why: the closed product is `2^128`; an open operand does not satisfy the
  literal guard.

### conversion/int-eq-literal-and-open-neutral (soundness)
- spec: `16 §2.2`, `18a §5.2.1(1)`
- given: With `x : Int` and `H = 340282366920938463463374607431768211456`
  (`2^128`), query `whnf(eq_int (IntLit 0) (IntLit 0))`,
  `whnf(eq_int (IntLit 0) (IntLit H))`, and
  `whnf(eq_int x (IntLit 0))`.
- expect: the first two results are `True` and `False`, respectively; the
  open application remains unchanged and neutral.
- why: zero and `2^128` are distinct mathematical integers despite sharing a
  128-bit residue; the open operand is not a literal.

### conversion/int-div-literal-and-guards (soundness)
- spec: `16 §2.2`, `18a §5.2`
- given: With `x : Int`, query `whnf(div_int (IntLit -7) (IntLit 3))`,
  `whnf(div_int x (IntLit 3))`, and
  `whnf(div_int (IntLit 7) (IntLit 0))`.
- expect: the first is `IntLit -2`; both other applications remain
  unchanged and neutral.
- why: division truncates toward zero; an open operand or zero divisor
  leaves no reduct.

### conversion/int-mod-literal-and-guards (soundness)
- spec: `16 §2.2`, `18a §5.2`
- given: With `x : Int`, query `whnf(mod_int (IntLit -7) (IntLit 3))`,
  `whnf(mod_int x (IntLit 3))`, and
  `whnf(mod_int (IntLit 7) (IntLit 0))`.
- expect: the first is `IntLit -1`; both other applications remain
  unchanged and neutral.
- why: `m - n * trunc(m/n)` gives `-1`; an open operand or zero divisor
  leaves no reduct.

### conversion/uint8-to-int-literal-and-guards (soundness)
- spec: `16 §2.2`, `18a §5.7`
- given: With `x : UInt8`, query `whnf(uint8_to_int (raw(255)))`,
  `whnf(uint8_to_int x)`, `whnf(uint8_to_int (raw(256)))`, and
  `whnf(uint8_to_int (raw(-1)))`.
- expect: the first is `IntLit 255`; the other applications remain
  unchanged and neutral.
- why: widening computes only for a recognized in-range byte; variables and
  out-of-range raw values are not recognized.

### conversion/uint8-checked-add-literal-and-guards (soundness)
- spec: `16 §2.2`, `18a §5.3`
- given: With `x : UInt8`, query `whnf(add_uint8 (raw(200)) (raw(55)))`,
  `whnf(add_uint8 (raw(200)) (raw(100)))`, `whnf(add_uint8 x (raw(1)))`,
  and `whnf(add_uint8 (raw(256)) (raw(0)))`.
- expect: the first is `raw(255)`; the other three applications remain
  unchanged and neutral.
- why: the inclusive in-range sum computes; overflow, a variable, and an
  unrecognized byte do not.

### conversion/uint8-wrapping-add-literal-and-guards (soundness)
- spec: `16 §2.2`, `18a §5.3`
- given: With `x : UInt8`, query
  `whnf(wrapping_add_uint8 (raw(200)) (raw(100)))`,
  `whnf(wrapping_add_uint8 x (raw(1)))`, and
  `whnf(wrapping_add_uint8 (raw(256)) (raw(0)))`.
- expect: the first is `raw(44)`; the other two applications remain
  unchanged and neutral.
- why: only the explicitly wrapping operation takes the residue modulo 256;
  its operands must still be recognized bytes.

### conversion/uint8-eq-literal-and-neutral (soundness)
- spec: `16 §2.2`
- given: With `x : UInt8`, query `whnf(Eq UInt8 (raw(47)) (raw(47)))`,
  `whnf(Eq UInt8 (raw(47)) (raw(48)))`, `whnf(Eq UInt8 x x)`, and
  `whnf(Eq UInt8 (raw(256)) (raw(256)))`.
- expect: the first two reduce to `Top` and `Bottom`, respectively; each
  other Eq proposition remains unchanged and neutral.
- why: recognized equal and distinct bytes decide the proposition;
  unrecognized endpoints stay neutral. The neutral checks observe WHNF and do
  not expect `refl` rejection.

### conversion/uint8-raw-literal-guard (soundness)
- spec: `16 §2.2`, `18a §5.7`
- given: Query `whnf(raw(47))`, `whnf(raw(256))` and `whnf(raw(-1))`, where
  `raw(n)` is `int_to_uint8_raw (IntLit n)`.
- expect: all three remain the same applications; `raw(47)` is recognized
  as a byte by the other cases, while `raw(256)` and `raw(-1)` are not and
  never become `raw(44)` or `raw(255)`.
- why: `raw` has no rewrite rule. The literal recognizer accepts only values
  in `[0, 255]`.

## Acceptance criterion: decidable level equality (level-discipline, plan §6.1)

The conversion path decides universe equality via the decidable level
semilattice (`12 §1`). These pin `convLevel` against the settled level calculus
— predicative `max` (associative, commutative, idempotent, unit `0`),
`max l 0 = l`, and `suc (max l1 l2) = max (suc l1) (suc l2)` — **reconciled, not
merely cited**.

### conversion/level-max-computes (soundness)
- spec: `17 §3.6` (level equality); `12 §1`
- given: `convert(Type 3, Type (max 1 2), Type 2)`
- expect: **convertible (true)** — `max 1 2 = 2`, and `Type 2 : Type 3`
- why: `max` on closed levels computes; basic level normalization in conversion.

### conversion/level-max-unit-open (soundness)
- spec: `17 §3.6`; `12 §1` (`max l 0 = l`)
- given: open level variable `l`; `convert(Type (suc l), Type (max l 0),
  Type l)`
- expect: **convertible (true)** for **all** `l` — the unit law `max l 0 = l`
- why: level equality must hold on **open** levels via the semilattice
  equations, not only closed numerals. K1 lesson: open level variable.

### conversion/level-suc-distrib-open (soundness)
- spec: `17 §3.6`; `12 §1` (`suc (max l1 l2) = max (suc l1) (suc l2)`)
- given: open levels `l1 l2` (≥2 distinct level variables);
  `convert(_, Type (suc (max l1 l2)), Type (max (suc l1) (suc l2)))`
- expect: **convertible (true)** for all `l1, l2`
- why: the `suc`/`max` distribution law is part of decidable level equality;
  conversion normalizes both sides to one form. ≥2 distinct open level
  variables — the degree of freedom the K1 lesson demands.

### conversion/level-distinct-not-convertible
- spec: `17 §3.6`; `12 §1`
- given: distinct open levels `l1 l2`; `convert(_, Type l1, Type l2)`
- expect: **not convertible (false)** — distinct level variables are not equal
- why: the negative case — `convLevel` must **not** identify distinct level
  variables. A too-eager normalizer that collapses levels would license
  `Type:Type`-adjacent unsoundness. Pairs with the positive laws above.

---

## Acceptance criterion: structural neutral comparison (supports frame item 6)

### conversion/neutral-same-head-spine (soundness)
- spec: `17 §3.3` (conv Step 4), `§3.4` (convSpine)
- given: open `x : A -> A -> B`; open `a a' b : A` with `a ≢ a'`;
  `convert(B, x a b, x a b)` and `convert(B, x a b, x a' b)`
- expect: first **true**, second **false** — same head `x`, compare spines
  position-by-position
- why: neutral-vs-neutral with equal heads compares arguments at the head's
  type; a mismatch in one position (`a` vs `a'`) yields not-convertible. Spine
  length ≥2 with an open head.

### conversion/neutral-diff-head (soundness)
- spec: `17 §3.3` (conv Step 4: different heads, neither transparent)
- given: distinct variables `x y : A -> B`; open `a : A`;
  `convert(B, x a, y a)`
- expect: **not convertible (false)** — different **opaque** heads, neither a
  transparent constant, so no δ-unfold is possible
- why: distinct neutral heads are not convertible and the checker must **not**
  attempt to unfold a variable/opaque head. Pairs with
  `delta-unfold-heads-differ` (which **does** unfold, because there the heads
  are transparent constants).

---

## Acceptance criterion: decidability — every query halts (frame item 6)

### conversion/decidable-halts (property)
- spec: `17 §5`; `18 §6` (decidable conversion)
- given: every conversion and type-checking query exercised by this file and
  `../judgments/seed-judgments.md`, run by the conformance harness, including
  `delta-distinct-recursive-heads-stuck`
- expect: **every query halts** with a definite yes/no (or typed error) — no
  infinite loop, no semi-decision, no stack overflow
- why: decidability is the K2c payoff and a meta-property of the whole corpus,
  not a single case. SCT bounds recursive re-entry within each admitted group;
  the distinct recursive-identity boundary stops symbolic cross-group retry;
  and the core reductions are strongly normalizing. A regression that makes
  any query diverge breaks the "kernel is a checker, always halts" contract.

---

## Series-2 (obs-completion) — LANDED

The three K2 obs-reduction completeness seams (placeheld here as sound-stuck
under series-1) are **completed by K2c series-2**; they now **reduce / gate**.
The two **reduction**-side seams are pinned in
`../observational/seed-obs-completion.md`:

- **cast-at-inductive-index** → `cast-inductive-index-rewrite` (reduces, suc-
  injectivity) + `cast-inductive-open-index-stuck` (the guard-gated adversarial)
  + the mutual sibling `eq-inductive-dependent-telescope`.
- **j-non-constant-motive** → `j-dependent-motive-fires` (the J-cast fires for
  **every** non-`refl` `e`; only the inner cast may stall at an open index — not
  a stuck `J`).

The **quotient-`respect`** seam is an **admission-time** gate (no new `whnf`
reduction, so conversion termination is untouched, `16 §5.1`), so its
discriminating cases live here.

### conversion/quotient-respect-schema-rejects-non-respecting (soundness)
- spec: `16 §5.1`, `§5` (Quot-Elim)
- given: `R := λ _ _. Top` on `Bool`, and formed `Q := Bool / R / e` with
  `e` a checked total-equivalence witness; motive `M := λ _. Bool`
  (a **Type** target,
  `Type 0`); function `f := λ x. x` (observes the representative);
  `elim_/ M f r q`
- expect: **rejected** at admission — **no** valid respect proof `r` exists
- why: a Type target gates admission on the full `cong`/`cast` respect schema
  (`§5.1`): `r` must prove `Eq (M [x]) (f x)
  (cast (M [y]) (M [x]) (sym (cong M h')) (f y))` for all `R`-related `x y` —
  transporting `f y : M [y]` to the result `M [x]` (kernel convention `cast A B
  e (a:A) : B`, `§3.1`; **corrected per the `16 §5.1` erratum**, not the
  reverse). With `M` constant `cong M h' ≡ refl` and the `cast` collapses by
  regularity (`§3.2`) **regardless of direction**, so the demand reduces to `Eq
  Bool (f true) (f false) = Eq Bool true false ⇝ Bottom` (`§2.2`) — uninhabited.
  The kernel **forms the expected type and `check`s `r`**; admission fires only
  on success, so the observing `f` is **rejected**. The K2 closed-`Empty`
  adversarial: a kernel that raw-well-formed `r` (the series-1 "soundness TODO")
  would **accept** it and reduce `elim_/ M f r [true] ⇝ f true = true`,
  distinguishing `R`-related `true`/`false` — a closed inhabitant of `Empty`.
  **Constant motive: the verdict flips on respect-validity but NOT on the cast
  direction** (regularity collapses it) — the direction is exercised by
  `quotient-respect-schema-dependent-motive` below.

### conversion/quotient-respect-schema-accepts-respecting (soundness)
- spec: `16 §5.1`
- given: the same formed `Q := Bool / R / e`, `M := λ _. Bool` (Type
  target), but a **respecting** `f := λ _. true` (ignores the
  representative)
- expect: **accepted**, and `elim_/ M f r [a] ⇝ f a = true` (the i-reduction,
  `§5`, unchanged)
- why: a constant `f` respects any relation — the schema demands `Eq Bool (f x)
  (cast (M [y]) (M [x]) (sym (cong M h')) (f y))`, which at the constant motive
  is `Eq Bool true (cast Bool Bool refl true)` and reduces (`cast` regularity,
  `§3.2`) to `Eq Bool true true ⇝ Top` — inhabited. **Verdict-flip:** same
  `A/R`/`M`, the verdict flips on **respect-validity** — observing `f` rejected
  (above) vs respecting `f` accepted here. Admission-gate only; the i-reduction
  is unchanged. (Direction-agnostic at a constant motive — the cast-direction
  flip is `quotient-respect-schema-dependent-motive` below.)

### conversion/quotient-respect-omega-target-unchanged (soundness)
- spec: `16 §5.1`, `§5` (respect-free Ω target)
- given: a formed quotient `Q := A / R / e` with motive
  `M : (z : Q) → Omega` (an **Ω** target); `elim_/ M f r [a]`
- expect: **accepted** respect-free, `⇝ f a` — **unchanged** from K2
- why: the dispatch is on the motive-codomain **sort** — `typeOf(M z) = Omega_l`
  (i.e. `M z : Ω`), **not** `M z ≡ Omega_l` (the Ω-element-vs-proof line: PI is
  about *elements of a proposition*, `16 §1.2`). For an Ω target any two
  inhabitants of `M [x]` are equal by Ω-PI, so `r` is free (well-scoped only).
  Series-2 must **not** regress this K2 deliverable. Adjacent-case guard (the
  Ω-shortcut trap): a kernel dispatching on `M z ≡ Omega_l` (syntactic) instead
  of `typeOf(M z) = Ω` (sort) would mis-gate a respecting Ω-target elim, or
  wrongly free a Type-target elim whose motive merely *mentions* Ω.

### conversion/quotient-respect-schema-dependent-motive (soundness)
- spec: `16 §5.1` (transport direction), §5 (Quot-Elim), §3.1 (`cast`)
- given: `R := λ _ _. Top` on `Bool`, and formed `Q := Bool / R / e`
  with `e` a checked total-equivalence witness. In an open context,
  `x := true`, `y := false`, and `h : R x y`. An abstract motive
  `M : (z : Q) → Type 0` makes
  `M [true]` and `M [false]` distinct neutral types; `f : (b : Bool) →
  M [b]`. Attempt both the correct-direction `r_ok` and reversed-direction
  `r_bad` respect forms for `elim_/ M f r [true]`.
- expect: kernel admission **accepts** `r_ok` and **rejects** `r_bad`.
  The ascription `h' : Eq Q [x] [y]` is legal by conversion from `h`.
- why: non-degenerate motive endpoints expose the transport direction. The
  expected schema casts `f y : M [y]` to `M [x]` by
  `cast (M [y]) (M [x]) (sym (cong M h')) (f y)`; the reversed form does
  not check. This is an executed admission case, not only a `whnf` query.

---

## Regression: K1 + K2 conformance unchanged

### conversion/k1-k2-subset-still-green (soundness)
- spec: `spec/10-kernel/README.md §6`
- given: all K1-scoped cases (`../seed-k1.md`, `../seed-kernel.md`) and
  K2-scoped cases (`../observational/seed-observational.md`)
- expect: **all pass** — K2c hardens conversion; it does not change the
  observable equality K1/K2 already pinned
- why: the observable equality MUST be identical whichever way it is computed
  (frame Guardrails). K2c's lazy-WHNF + SCT must not regress any K1/K2 case.
