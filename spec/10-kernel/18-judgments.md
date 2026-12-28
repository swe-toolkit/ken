# Judgments, the checking algorithm, and the kernel API

> Status: **K-api elaborated** (implementation-ready). Normative. Collects the
> judgment forms, the conversion ("switch") rule that ties typing to `17`, the
> **bidirectional** check/infer algorithm as defensive pseudocode, the kernel's
> **Rust API surface** (the trusted boundary other components call) with a
> per-entry contract, the trusted-base accounting, and the metatheory status.
> With `11`–`17` this completes the kernel contract (WS-K) — it is the
> *contract* the elaborator (V0), interpreter (X1), prover (V-series), and
> tooling code against, and the surface a published kernel audit (Sec4)
> scrutinizes.
>
> **Freeze status (read before treating §4 as the audited TCB boundary).** This
> chapter is *authored* against the **complete kernel** — the admission gates as
> the per-feature chapters define them (`14 §1`/`§3.2`/`§7.8`/`§8`/`§8.4`/
> `§8.5` finite terminal-support generation, positivity, W-style, and nested-
> positive admission; `16 §5.1` quotient respect; `17 §4` SCT), which it
> **cites** rather than restates. Its API surface is
> correct-by-citation regardless of build timing. But the *freeze* — the claim
> "this is the audited, stable TCB boundary the code actually exposes" — is
> **contingent**: the original K-api freeze held only once the landed
> `ken-kernel` matched its then-current gates, i.e. after **K1.5-build** (W-style
> admission + the `method_type` indexed-family eliminator fix,
> `dec_2vc6ytrbcbfc5`) **and K2c-series-2-build** (non-Ω quotient respect)
> merged. The later nested-positive semantic extension preserves the frozen API
> signature and is partially landed. Current `declare_inductive` admission
> accepts fresh and composed recorded-positive paths, including `Bag Rose` and
> `Bag (Wrap Deep)`, while unknown/non-positive paths reject. Both nested-result
> selector sorts execute. `KERNEL-NESTED-IND` tracks only the independently
> marked generated-family, method, topology, sort, and dependent-motive
> residuals; it is not a blanket current-code rejection. This is the **inverse
> of a stale-frame**: the contract and freeze record both follow the landed
> producer rather than an all-or-nothing node label.

## 1. Judgment forms

The kernel decides four judgments, all relative to a global environment `Σ` (`11
§4`):

```
⊢ Γ ctx              Γ is a well-formed context
Γ ⊢ A type           A is a type      (≡ Γ ⊢ A : Type ℓ for some ℓ)
Γ ⊢ t : A            t has type A
Γ ⊢ a ≡ b : A        a and b are definitionally equal at A   (17)
```

Context well-formedness threads through the binder rules (`11 §3`). The empty
context `⊢ · ctx` is well-formed. A fresh term variable extends a well-formed
`Γ` as `Γ, x : A` when `A` classifies in `Γ` at `Type ℓ` or `Ω_ℓ`. The
extension `Γ, x : A := v` additionally requires `Γ ⊢ v ⇐ A`. The type and
value of the definition are scoped in `Γ`, before `x` is bound; neither can
refer to `x`. There are still no interval or cofibration entries (ADR 0005).

```
  (x : A := v) ∈ Γ                (x : A := v) ∈ Γ
  ───────────────── (Var-Def)     ───────────────── (δ-local)
  Γ ⊢ x : A                       Γ ⊢ x ≡ v : A
```

Here `Γ` is well-formed, and both `A` and `v` in the conclusions are weakened
to the use site. Variable inference returns the declared type, just as for an
assumption. The definition is available to conversion: `whnf` unfolds it
when the variable is reached at the head (`17 §3.2`), not by eagerly replacing
its occurrences in the body. An assumption has no such unfolding.

## 2. The rules, collected

The introduction/elimination/formation rules are stated in the per-feature
chapters and are the typing relation's clauses:

| Connective | Rules in |
|---|---|
| Universes `Type ℓ`, levels, Ω | `12` |
| Π (functions) | `13 §1` |
| Σ (pairs) | `13 §2` |
| Inductives `D`, `cₖ`, `elim_D` | `14` |
| `Eq`, `refl`, `J` | `15`, `16 §2` |
| `cast`, Ω + proof irrelevance, quotients `A/R`, truncation `‖A‖` | `16` |
| Local `let` | here (§2); binder `11 §1`, ζ `17 §1` |
| Primitives | `14 §5` |

**Core `let` (non-recursive; K1 local-definition contract).** Classify the
annotation `A` and check the RHS `v` at `A` in `Γ`. Both modes then type the
body under the checked local definition, without substituting into it. This
is the K1 build target, not a description of the pre-K1 kernel:

```
Γ ⊢ A : Type ℓ or Γ ⊢ A : Ω_ℓ   Γ ⊢ v ⇐ A   Γ, x : A := v ⊢ b ⇒ B
─────────────────────────────────────────────────────────────────  (Let-Inf)
Γ ⊢ let x := v : A in b ⇒ B[v/0]

Γ ⊢ A : Type ℓ or Γ ⊢ A : Ω_ℓ   Γ ⊢ v ⇐ A   Γ, x : A := v ⊢ b ⇐ ↑C
─────────────────────────────────────────────────────────────────  (Let-Check)
Γ ⊢ let x := v : A in b ⇐ C
```

`Let-Inf` transports the inferred type out of the extended context by raw,
capture-avoiding substitution at index 0 (`11 §5`), as Π-elimination
substitutes its checked argument into the dependent codomain. If `B` does
not mention that binder, the transport just strengthens it back to `Γ`
(lowering indices for outer variables). `B[v/0]` is a result type, not a term
to re-infer, and the kernel must not infer `b[v/0]` instead. `let` adds no
universe level.
`Let-Check` weakens the expected type `C` from `Γ` by one binder (`↑C`), then
checks the body directly, including checking-only introductions. These
rules do not change the ζ reduction of an explicit `let` in `17 §1`.

**Soundness and ζ-admissibility.** The algorithmic premises justify the
corresponding declarative judgments: `Γ ⊢ v ⇐ A` entails `Γ ⊢ v : A`;
`Γ, x : A := v ⊢ b ⇒ B` entails `Γ, x : A := v ⊢ b : B`; and
`Γ, x : A := v ⊢ b ⇐ ↑C` entails `Γ, x : A := v ⊢ b : ↑C`. The declarative
substitution principle for a checked local definition is one-way:

```
Γ ⊢ v : A     Γ, x : A := v ⊢ b : B
────────────────────────────────────  (ζ-admissibility)
Γ ⊢ b[v/x] : B[v/x]
```

Thus a checked body under the local definition yields a declarative typing
of the ζ reduct. This is not a claim about rechecking the substituted syntax
in either algorithmic mode (status in §6).

**Change in algorithmic acceptance.** K1 accepts neither a superset nor a
subset of the core lets accepted by the pre-K1 substitution checker:

- With `A = Nat → Nat`, `v = λ (y : Nat). y` and `b = x Zero`, K1 checks the
  body at `Nat`: the head `x` infers its declared function type. The old
  checker instead needs to infer a type for the bare lambda at the head of
  the substituted application, which it cannot do.
- Let `F : Nat → Type 0` eliminate its input, returning `Nat` at `Zero` and
  `Bool` at successors. Thus `F Zero` computes to `Nat`, but `F n` remains
  stuck on a fresh `n`.
  With `A = (n : Nat) × F n`, `C = (n : Nat) × Nat`, `v = (Zero, Zero)` and
  `b = x`, the old checker accepts: the pair checks at both `A` and `C` since
  its first component is `Zero`. K1 instead checks `x` at `C` using its
  declared type `A`. Comparing the two Σ codomains at a fresh neutral `n`
  does not make `F n` convertible to `Nat`, so K1 rejects.

Alongside core `let`, the conversion **switch** also lives here (`17`):

```
  Γ ⊢ t : A      Γ ⊢ A ≡ B : Type ℓ
  ─────────────────────────────────────  (Conv)
  Γ ⊢ t : B
```

A term keeps its type up to definitional equality. (Conv) is where the whole
conversion machinery of `17` is invoked during checking. Ken is non-cumulative
(OQ-2 DECIDED; `10-kernel/12 §3`), so (Conv) uses definitional equality, not
subsumption; any required universe lift is inserted explicitly by the
elaborator. There is no subtype relation `Γ ⊢ A ≤ B` in the kernel.

## 3. The bidirectional algorithm

The kernel implements typing as two mutually-recursive, syntax-directed modes:

```
Γ ⊢ t ⇐ A        check: given Γ, t, and a known type A, verify t : A
Γ ⊢ t ⇒ A        infer: given Γ and t, produce the unique A with t : A
```

The split keeps the algorithm **deterministic** (the syntactic form of `t`, or
of the type `A` in checking mode, selects exactly one rule) and minimizes
annotations. The two modes are the public `infer`/`check` entries (§4). The
pseudocode below is **defensive** — it is written as the kernel computes,
including the failure branches, so it is implementable as-is. It is the *control
flow*; the per-head typing/level rules it dispatches to live in the cited
chapters (`12`–`16`) and are not restated here.

**Notation.** `whnf`, `conv`, `convType`, `convLevel` are the conversion
primitives of `17 §3` (the public names are `whnf`, `convert`, `convert_type`,
`level_eq` — §4). `ctx, A` extends the context with a fresh variable of type `A`
(de Bruijn index 0). `B[u/0]` substitutes `u` for index 0, avoiding capture.
`classify(A)` infers `A` in the current context and requires the WHNF of its
type to be `Type ℓ` or `Ω_ℓ` (`check.rs:160–173`). `inferUniv(t)` is the
helper `A := infer(t); A' := whnf(A); require A' = Type ℓ or Ω_ℓ; return ℓ`
(used wherever a position must be a type), failing `UniverseInconsistency`
otherwise.

### 3.1 `infer` — the type-determining heads

`infer` dispatches on the head of `t`. The **inferable** heads are those whose
type is determined by `t` alone (a variable's binding, a former's formation
rule, an elimination's annotations). The **non-inferable** heads — `λ`, pair,
`refl`, a quotient class `[a]`, a truncation element — carry no type to read off
and **fail in infer mode** (the caller reaches them in checking mode, §3.2).

```
function infer(env, ctx, t):                       // Γ ⊢ t ⇒ A
  case head(t) of
    Var(i):           return ctx.lookup(i)         // or VarOutOfScope if i ∉ Γ
    Const(c, ℓ̄):      (Δℓ, A) := Σ.const_type(c)    // 11 §4
                      require |ℓ̄| = |Δℓ|            // else LevelArityMismatch
                      return A[ℓ̄ / Δℓ]
    Type(ℓ):          return Type(suc ℓ)           // 12 §1  (no Type:Type)
    Omega(ℓ):         return Type(suc ℓ)           // 12 §5  Ω_ℓ : Type (suc ℓ)
    Pi(A, B):         ℓ₁ := inferUniv(A)
                      ℓ₂ := inferUniv₍ctx,A₎(B)
                      return Type(max ℓ₁ ℓ₂)        // 13 §1  (predicative)
    Sigma(A, B):      ℓ₁ := inferUniv(A)
                      ℓ₂ := inferUniv₍ctx,A₎(B)
                      return Type(max ℓ₁ ℓ₂)        // 13 §2
    App(f, u):        F := whnf(infer(f))
                      require F = Pi(A, B)           // else NotAFunction{f}
                      check(u, A)
                      return B[u/0]
    Proj1(p):         P := whnf(infer(p)); require P = Sigma(A,B)  // NotASigma
                      return A
    Proj2(p):         P := whnf(infer(p)); require P = Sigma(A,B)
                      return B[Proj1(p) / 0]
    Ascript(t', A):   inferUniv(A); check(t', A); return A
    Let(x, A, val, body):                       // Let-Inf (§2)
                      classify(A); check(val, A)
                      ctx' := ctx, x : A := val
                      B := infer₍ctx'₎(body)
                      return B[val/0]          // transport only the result type
    IndFormer/Constructor/Eq/Cast/Quot/Trunc:
                      // formation/intro/elim typing of the cited chapter:
                      // 14 (D, applied cₖ), 15/16 §2 (Eq formation),
                      // 16 §3 (cast), 16 §5 (A/R), 16 §6 (‖A‖). Returns the
                      // former's universe (Type(…)/Ω_…) or the result type.
                      // (refl is a *checking* form — see §3.2, not here.)
    Elim{M, m̄, ī, s} / QuotElim{M, f, r, s} / TruncElim:
                      // check motive/methods/indices/scrutinee against the
                      // eliminator schema (14 §3 / 16 §5.1 / 16 §6); the
                      // result is the motive applied to the indices + scrutinee.
                      // Quotient elim at a non-Ω motive checks `r` against the
                      // respect schema (16 §5.1) before admitting the elim.
    Lam | Pair | Refl | QuotClass | TruncElt:
                      fail "not inferable — supply a checking type"
```

`infer` returns the **unique** type up to conversion (Ken has no subtyping, so
there is no choice to make). Every `require` that fails returns a `KernelError`
(§4) naming the offending subterm. A `Let` infers only when its body infers
under the local definition; a checking-only body has the separate checking
route.

### 3.2 `check` — the type-driven heads and the mode switch

`check` handles `Let` directly to preserve checking mode, dispatches on the
**type** for the introduction heads that need one (this is where η enters),
and sends remaining heads to the **mode switch**.

```
function check(env, ctx, t, A):                    // Γ ⊢ t ⇐ A
  if t = Let(x, L, val, body):                    // Let-Check (§2)
      classify(L); check(val, L)
      ctx' := ctx, x : L := val
      check₍ctx'₎(body, weaken(A, 1))             // check, not infer
      return Ok
  W := whnf(A)
  case (t, W) of
    (Lam(_, b), Pi(A₁, B)):                        // 13 §1; domain from the type
        check₍ctx,A₁₎(b, B)                         // η is consumed by conv, not here
        return Ok
    (Pair(a, b), Sigma(A₁, B)):                    // 13 §2
        check(a, A₁); check(b, B[a/0]); return Ok
    (Refl(a), Eq(A₁, x, y)):                        // 15 §2
        check(a, A₁); require conv(A₁, x, a) ∧ conv(A₁, y, a)
        return Ok                                  // Eq : Ω ⇒ content irrelevant
    (QuotClass(a), Quot(A₁, R, e)):  check(a, A₁); return Ok   // 16 §5; R/e checked at Quot-Form
    (TruncElt(a), Trunc(A₁)):     check(a, A₁); return Ok      // 16 §6
    // intro forms whose target is an inductive/primitive are checked by their
    // formation rule against W (14, 14 §5).
    _otherwise:                                    // ── the mode switch ──
        A' := infer(t)                             // (Conv), algorithmic form
        if convType(A, A') then return Ok
        else fail TypeMismatch{ expected: A, found: A' }
```

The `_otherwise` arm is the **generic infer-then-convert mode switch** — the
algorithmic form of (Conv) (§2). The `Let` arm instead checks its body under
the local definition at the weakened expected type; conversion may occur
within that recursive check. For the generic switch, `convType` (`convert_type`)
compares the expected and inferred types for definitional equality (`17 §3.3`).
Because conversion is **total and decidable**
(`17 §5`, via the SCT admission gate `17 §4` plus the finite δ-retry boundary
`17 §3.5`), the switch always halts with a definite yes/no — there is **no third
"unknown"** outcome in the kernel. A checking-mode
proof of `Eq A a b` reduces, after the `Refl` rule above, to checking against
the proposition `Eq A a b` (which computes by `16 §2`); since `Eq : Ω`, proof
irrelevance (`16 §1`) means the proof *content* is never compared.

### 3.3 No unification, no guessing

The elaborator (`../30-surface/39-elaboration.md`) produces fully-explicit core
terms with enough ascription that `infer`/`check` never need to *guess*: there
is **no unification, no metavariable solving, no implicit insertion** in the
kernel. A non-inferable head reached in infer mode (§3.1) is an elaborator bug
surfacing as a `KernelError`, not a gap the kernel fills. This is a load-bearing
TCB-minimality property (§5): a kernel that "helpfully" solved a missing
annotation would have absorbed elaborator logic into the trusted base.

## 4. The kernel API (the trusted boundary)

Everything outside the kernel reaches it only through this surface. The API is
**total and decidable**: every call halts with a definite result. The signatures
below are the **landed `ken-kernel` surface** (grounded against the code, not an
idealized sketch); names and shapes are **normative**. Two conventions the
contract depends on: the kernel keys every declaration on a `GlobalId` it
allocates (source binding remains the elaborator's job; the postulate
declarator additionally requires the kernel-inert audit label pinned below),
and all term inputs are **by reference** (`&Term`); `env` is `&mut GlobalEnv`
for the declarators (they extend Σ) and `&GlobalEnv` everywhere else.

### 4.1 The stable surface

```rust
// ── Environment construction — each call re-checks; nothing trusted on input.
//    Every declarator returns the fresh GlobalId (Err ⇒ Σ left unchanged).
fn declare_def(env: &mut GlobalEnv, level_params: Vec<LevelVar>,
               ty: Term, body: Term) -> KernelResult<GlobalId>;
fn declare_recursive_group(
        env: &mut GlobalEnv, specs: Vec<(Vec<LevelVar>, Term)>,
        bodies_fn: impl FnOnce(&[GlobalId]) -> Vec<Term>)
        -> KernelResult<Vec<GlobalId>>;
fn declare_inductive(env: &mut GlobalEnv,
        build: impl FnOnce(GlobalId) -> InductiveSpec) -> KernelResult<GlobalId>;
fn declare_postulate(env: &mut GlobalEnv, name: String,
                     level_params: Vec<LevelVar>, ty: Term)
                     -> KernelResult<GlobalId>;
fn declare_primitive(env: &mut GlobalEnv, level_params: Vec<LevelVar>,
                     ty: Term, reduction: PrimReduction) -> KernelResult<GlobalId>;

// ── Core judgments — relative to a checked env + a context; terms by-ref.
fn infer(env: &GlobalEnv, ctx: &Context, t: &Term) -> KernelResult<Term>;
fn check(env: &GlobalEnv, ctx: &Context, t: &Term, ty: &Term) -> KernelResult<()>;
fn convert(env: &GlobalEnv, ctx: &Context, ty: &Term, a: &Term, b: &Term) -> bool;
fn convert_type(env: &GlobalEnv, ctx: &Context, a: &Term, b: &Term) -> bool;
fn level_eq(a: &Level, b: &Level) -> bool;            // 17 §3.6 convLevel
fn whnf(env: &GlobalEnv, ctx: &Context, t: &Term) -> Term;       // weak-head NF
fn normalize(env: &GlobalEnv, ctx: &Context, t: &Term) -> Term;  // full NF (NbE)

// ── Elaborator precondition — raw syntactic well-formedness (no env, no types).
fn raw_well_formed(ctx: &Context, t: &Term) -> KernelResult<()>;

// ── Trusted-base enumeration and read-only dependency query (§5).
impl GlobalEnv { fn trusted_base(&self) -> Vec<GlobalId>; }
fn postulates_reachable(env: &GlobalEnv, term: &Term) -> BTreeSet<GlobalId>; // W4 target, not landed
```

The **input** to `declare_inductive` is the lightweight `InductiveSpec`
(`level_params, params, indices, level, constructors: Vec<CtorSpec>`); the
**stored** form callers read back via `env.inductive(id)` is `InductiveDecl`
(allocated ids, the built former type, and checked per-constructor recursion
metadata). The existing `recursive_positions` identifies direct and Π-bound
positions; any nested positive paths and parameter-polarity facts are
kernel-internal metadata, not a new caller-supplied assertion. For each checked
strictly-positive carrier parameter, that stored metadata also identifies the
two internal source-indexed `All` declarations generated by `14 §1`/`§3.2`.
Their ids are not additional return values and their names are not public.
Kernel-originated provenance marks them terminal: callers cannot request that
classification, their positive-position facts are absent from the general
enclosing-former lookup, and checking them cannot trigger support generation.
The generator may consume an earlier admitted host's support declaration and
its checked polarity only while checking another generated support
declaration. The `build` closure receives the family's fresh `GlobalId` so
constructor signatures can self-reference `D` (e.g. `suc : Nat → Nat`).
`PrimReduction` is `OpaqueType | Op { symbol } | Literal`.
`KernelResult<T> = Result<T, KernelError>` (§4.4).

### 4.2 Per-entry contract

Every entry is **stable** (frozen — V0/X1/V-series build against it) unless
marked internal. "Pre" is what the caller must guarantee; "Guarantee" is what an
`Ok`/`true` result means; "Errors" are the `KernelError` variants (§4.4) the
entry may return.

| Entry | Pre | Guarantee on success | Errors |
|---|---|---|---|
| `declare_def` | `ty`, `body` raw-well-formed over `·` | `· ⊢ ty type`; `· ⊢ body ⇐ ty`; the def's group passes **SCT** (`17 §4`); `id` admitted **transparent** (δ-unfoldable). Pre-admitted opaque during checking so `body` may self-reference `id` | `TypeMismatch`, `UniverseInconsistency`, `NotTerminating` (SCT reject ⇒ `id` removed, Σ unchanged), `IllFormedDecl` (level closure, `12 §4`; `Σ` unchanged) |
| `declare_recursive_group` | one `(level_params, ty)` per member; `bodies_fn` returns one body per member, in order | each `ty` checked; all members pre-admitted opaque; each body checked; **SCT on the whole group**; accept ⇒ all transparent; **reject ⇒ the whole group rolled back** | as `declare_def`; `NotTerminating` rolls back every member |
| `declare_inductive` | `build(id)` yields a well-formed host `InductiveSpec` self-referencing `id`; callers cannot mark a spec as terminal support | the host signatures, universes, **strict positivity** (`14 §8`), **W-style boundary** (`14 §8.4`), and **nested-positive boundary** (`14 §8.5`) check. If the host has `p` checked positive carriers, exactly `2p` first-order `All^Type` / `All^Omega` families then pass ordinary indexed-inductive checks (`14 §1`/`§3.2`). Kernel provenance classifies them as terminal support: each stored `InductiveDecl` carries its constructor records, its generic `Term::Elim { fam, … }` form checks ordinarily, and it triggers neither support generation nor general enclosing-former registration. Success atomically appends the host and fixed support set as `Decl::Inductive` entries; no eliminator declaration or `GlobalId` is created. Nested method types and ι use those same family applications (`14 §7.8`). Any failure rolls the entire transaction back, so `Σ` is unchanged. The admission subset is landed; only the independently marked nested completeness residuals remain gated on `KERNEL-NESTED-IND` | `PositivityViolation`, `IllFormedDecl`, `ConstructorUniverseViolation`, `LevelArityMismatch` |
| `declare_postulate` | `name` is a non-positional audit label; `ty` raw-well-formed over `·` | `· ⊢ ty type`; `id` admitted **opaque** with `name`; **recorded in the trusted base** (appears as a named entry in `trusted_base()`). A postulate of an empty type is admitted but **visible** as an assumption | `TypeMismatch`, `UniverseInconsistency`, `IllFormedDecl` (level closure, `12 §4`; `Σ` unchanged) |
| `declare_primitive` | `ty` raw-well-formed; `reduction` the primitive descriptor | `· ⊢ ty type`; `id` admitted opaque with its descriptor; non-literals are recorded in the trusted-base ledger. `Literal` is admitted only at a type that reduces to a monomorphic opaque primitive type at `Type ℓ`, or to a data type whose one constructor has at least one argument, each of such an opaque type. `Op` names interpreter dispatch (§5). Kernel WHNF uses the registered Int and UInt8 literal rules (`16 §2.2`) and the registered `string_to_list_char` view on a checked `String` literal (`17 §1`); other Ops remain opaque to conversion | `TypeMismatch`, `UniverseInconsistency`, `IllFormedDecl` (level closure, `12 §4`, or `Literal` at any other type; `Σ` unchanged) |
| `infer` | `ctx` well-formed; `t` raw-well-formed | returns the **unique** `A` with `ctx ⊢ t ⇒ A` (§3.1); for `Let`, classifies its annotation, checks its RHS, infers the body under the local definition, and transports the result type out of the binder | `VarOutOfScope`, `NotAFunction`, `NotASigma`, `LevelArityMismatch`, `TypeMismatch`; a non-inferable head (including a `Let` body under its local definition) ⇒ error |
| `check` | `ctx` well-formed; `t` raw-well-formed; **`ty` a well-formed type** | `ctx ⊢ t ⇐ ty` (§3.2); `Let` checks its body under the local definition at the weakened `ty`; unmatched heads use the infer-then-convert mode switch | `TypeMismatch` (including wrong `Let` RHS or result), plus errors from recursive checks or `infer` |
| `convert` | `a`, `b` both check at `ty` | `true` ⇔ `ctx ⊢ a ≡ b : ty` (`17`); **total + decidable**. Threads `ty` for η + the Ω-PI shortcut (`16 §8.2`) | none — returns `bool`; the caller manufactures the error |
| `convert_type` | `a`, `b` are types | `true` ⇔ `ctx ⊢ a ≡ b type` (`17 §3.3`; types take no η). **This is the entry the (Conv) mode switch calls** | none — `bool` |
| `level_eq` | — | `true` ⇔ `a ≡ b` as levels (`12 §1`/`§6.1` semilattice normal form; `17 §3.6`). Total | none — `bool` |
| `whnf` | `t` raw-well-formed | **weak-head normal form**: head is not a redex. **Infallible** — an ι arity mismatch leaves the eliminator stuck/neutral, which is sound (`14 §7.6`). Defined local variables unfold at the head; global δ is enabled at the head (`17 §3.2`) | none — total |
| `normalize` | `t` well-typed | **full normal form** (NbE): whnf then normalize under binders. Total on well-typed terms | none — total |
| `raw_well_formed` | — | `Ok` ⇒ `t`'s de Bruijn indices are in scope under `ctx` and it uses no reserved former — the **elaborator precondition** before `infer`/`check` | `VarOutOfScope`, `IllFormedDecl` |
| `GlobalEnv::trusted_base` | — | enumerates **exactly** the postulates and the primitives other than literals (as `GlobalId`s), excluding the prelude (`Top`/`Bottom`/`tt`) and excluding definitions/inductives (re-checked, not trusted); every postulate id resolves to its audit label — §5 | none — total |
| `postulates_reachable` (W4 target) | `term` is a checked core term in `env` (possibly under a checked context) | returns the exact set of postulate `GlobalId`s reached from `term` through its term substructure and transparent declaration bodies, following δ dependencies transitively; primitives are not postulates — §5. Read-only and off `check`/`convert` | none — total on checked input |

The required `String` is an audit label stored on the opaque declaration, not a
term and not part of definitional identity. `Decl::Opaque` has a required,
non-optional `name: String` field, and every `declare_postulate` caller
MUST supply the corresponding required argument; there is no default, optional,
or builder path for an unnamed postulate. This type-level requirement forces
surface, elaborator, and Rust-side producers through the same naming choke
point.

A surface `Axiom` in a top-level declaration uses that declaration's canonical
name. An `Axiom` in an instance field uses exactly
`Class.HeadType.field`. The caller of a public standalone-expression API
supplies a stable semantic audit owner through a required, non-optional
argument; an ownerless call is unrepresentable. Another non-surface elaborator
or Rust producer supplies its stable declared symbol at the same entry point.
No producer may derive a label from an expression, source position, module
fallback, `GlobalId`, allocation order, session counter, generated counter,
gensym, occurrence index, or generic sentinel. Multiple `Axiom` occurrences in
one semantic owner therefore legitimately share the same owner label while
retaining distinct `GlobalId`s; both entries remain visible in
`trusted_base()`. Labels identify semantic
owners, not individual occurrences. Inserting an unrelated declaration or field
cannot rename an existing postulate. The current corpus has at most one
canonical structure instance per class/head pair by coherence
(`../30-surface/33 §5.5`), but that observation is not a unique-label
invariant.

The label is deliberately kernel-inert (`11 §4`). Apart from storing it and
making it available to audit enumeration, the kernel MUST NOT read it:
conversion, typing, admission, positivity, universe checking, and elimination
may not branch on a postulate label. In particular, two declarations with
different labels are not distinguished *because* of those labels; their
ordinary `GlobalId`s already provide declaration identity.

**Internal (reachable but not the frozen contract):** the gate functions
`check_positivity`, `sct_check`, and the quotient respect/relation checks (these
fire *through* `declare_inductive`/`declare_def`/`infer`, §4.3); the
K2-reduction helpers in `obs`; and `GlobalEnv` bookkeeping (`add_decl`,
`fresh_id`, `remove_last`, `upgrade_to_transparent`, `const_type`,
`transparent_body`, `inductive`, `constructor`, `lookup`, `decls`). External
components do **not** call these; they are kernel-internal and may change
without a contract break.

### 4.3 The admission gates (cited, not restated)

Admission *semantics* are normatively owned by the per-feature chapters; §18 is
the API *surface* and **cites** them, so the contract can never disagree with
the chapter it points at. Every public host input passes every applicable gate.
Generated support specs pass the ordinary formation, positivity, universe, and
constructor checks. Their generic `Term::Elim` uses pass the ordinary
eliminator checks, while terminal provenance excludes the host-only generation
and enclosing-registration steps.

| Gate | Fires at | Accept ⇔ | Cite | Reject error |
|---|---|---|---|---|
| Strict positivity | `declare_inductive` | every recursive occurrence of `D` is strictly positive (`Pol::Plus`) | `14 §8` | `PositivityViolation` |
| W-style admission (K1.5) | `declare_inductive` | a Π-bound recursive arg `(b:B) → D Δ_p t̄` has `D` only as **target**, `B` `D`-free; the **eliminator** generates the Π-abstracted IH + W-ι | `14 §2.1`/`§8.4` (gate) + `§3.1`/`§7.7` (elim/ι) | `PositivityViolation` |
| Intrinsic lift generation | `declare_inductive` host transaction | a host with `p` checked strictly-positive carrier parameters generates exactly `2p` first-order source-indexed `All` families; each checks as terminal support, triggers no `All`-of-`All`, and is excluded from the general enclosing-former lookup; host plus fixed support set commit all-or-none | `14 §1`/`§3.2`/`§7.8` | ordinary inductive-declaration error; `Σ` unchanged |
| Nested-positive admission | `declare_inductive` | every nested occurrence follows checked strictly-positive parameter positions; unknown/non-positive positions reject; the method binder names the previously generated source-indexed `All` application and nested ι constructs an inhabitant of that same type | `14 §8.5` (gate) + `§3.2`/`§7.8` (lift/ι) | `PositivityViolation` |
| Level closure | `declare_def`, `declare_recursive_group`, `declare_inductive` (host and generated support), `declare_postulate`, `declare_primitive` | `level_params` are pairwise distinct and every level variable in the declaration's level-bearing terms (type, body, inductive telescopes and family level, constructor fields, explicit `level_args`) is one of them | `12 §4` | `IllFormedDecl`; `Σ` unchanged |
| Literal type | `declare_primitive` | a `Literal` has one of the admitted type shapes | §4.2 | `IllFormedDecl`; `Σ` unchanged |
| SCT (δ-termination) | `declare_def`, `declare_recursive_group` | every idempotent self-loop has ≥1 strict descent (`↓`) on the diagonal | `17 §4` | `NotTerminating` |
| Quotient respect (K2c-s2) | `infer`/`check` on `QuotElim` | Ω-target motive: respect-free; **Type-target motive: the respect proof checks against the `cong`/`cast` respect schema** | `16 §5.1` | `BadEliminator` |

Positivity, W-style admission, finite intrinsic lift generation, and nested-
positive admission fire **inside** the one atomic host transaction. Its support
subchecks reuse the ordinary structural gates but cannot re-enter host
generation; an error at any stage leaves `Σ` unchanged. Level closure fires
before classification in every declarator; for definitions it checks
signatures before staging and each body before the transparent upgrade.
SCT fires inside the definition declarators; quotient respect is checked
when a `QuotElim` term is **typed** (so it is gated at admission of the
elimination, not a separate declarator). This is why an "invoking"
conformance test per gate (Acceptance §3)
drives the gate through its host entry, flipping accept↔reject on the gate
condition alone.

### 4.4 `KernelError` is a typed enum (honest minimality)

The error is a **typed enum**, not a single string blob — so the reason is
**variant-specific**, not one uniform "subterm + two types" payload:

- `TypeMismatch { expected, found }` — the two non-converting types (the (Conv)
  failure; the mode switch manufactures it from a `false` `convert_type`).
- `NotAFunction { head }`, `NotASigma { head }` — the failing **subterm** (the
  mis-eliminated head).
- `VarOutOfScope { index, depth }`, `UniverseInconsistency { expected, found }`,
  `ConstructorUniverseViolation { argument, family }`, and
  `LevelArityMismatch { expected, found }` — precise, structured.
- `PositivityViolation(..)`, `NotTerminating(..)`, `BadEliminator(..)`,
  `IllFormedDecl(..)` — the admission-gate rejections.

This is **minimal and precise** (the failing subterm and/or the two types), but
note `convert`/`convert_type` themselves return bare `bool` — there is no error
object at the conversion boundary; the *caller* (the `check` mode switch) builds
`TypeMismatch`. The kernel never returns a *partial* result or an `unknown`:
those are verification-layer concepts (`../20-verification/24-diagnostics.md`).
It answers typed/not-typed, equal/not-equal. Turning a `KernelError` into a
human/agent diagnostic is V4's job, not the kernel's.

### 4.5 Proof checking is `check` — there is no `check_proof`

The prover (`../20-verification/23-prover.md`) returns a certificate **term**;
checking it **is** typing — `check(env, ctx, proof, goal)`, where `goal` is the
proposition (`12 §5`). There is no separate `check_proof` entry: the de Bruijn
criterion is literally one call to `check`. A wrong certificate fails
`check`; it cannot make a false proposition inhabited — the soundness firewall
around the untrusted prover/Z3 (§5).

### 4.6 Freeze gating (the build-sequencing dependency)

§18 is **authored** now against the complete-kernel gates (§4.3, correct by
citation). The **freeze** — "§4 is the audited TCB boundary the code exposes" —
is **contingent** and is a **hard gate on the K-api merge Decision**, not prose:
the API-stabilization merge must land **after both**

1. **K1.5-build** — W-style admission *and* the `method_type` indexed-family
   eliminator fix (`dec_2vc6ytrbcbfc5`); until it lands the kernel both rejects
   W-style inductives (the pre-K1.5 blanket Π-bound gate is still active)
   **and** would mis-type W-style eliminators for indexed families, so
   "W-style is in the TCB boundary, soundly" is not yet true; and
2. **K2c-series-2-build** — non-Ω quotient respect (`16 §5.1`); until it lands
   the kernel rejects non-Ω `QuotElim`.

The K-api merge Decision is gated on these two builds being
**green-and-merged**, so the surface the contract claims is the surface the code
actually exposes the day K-api lands (cross-ref the banner's freeze-status
note).

That historical freeze did not claim the later `14 §8.5` nested-positive
extension or its `14 §3.2` intrinsic families. The extension now partially
executes behind the same frozen `declare_inductive` signature: fresh and
composed recorded-positive paths admit, unknown/non-positive paths reject, and
both selector sorts are available. The transaction remains finitely closed by
kernel-originated terminal-support classification and adds no public caller
mode. `KERNEL-NESTED-IND` now gates only the individually marked
family/method/topology/sort completeness residuals. The unary residual Ω method
kernel-checks; the binary method combining two residual host fields currently
fails closed only at its final generated-method kernel re-check.

## 5. The trusted base (what soundness actually rests on)

Ken's audited boundary has three categories. Kernel proof soundness rests on
the declarations/signatures in all three; runtime value correctness additionally
relies on the interpreter semantics named by (2):

1. **The kernel code** implementing §1–§4 and `11`–`17` (the Rust core) — this
   includes the admission gates (§4.3: positivity, W-style, finite intrinsic
   lift generation with terminal support, nested-positive, SCT, quotient
   respect), which are
   *trusted-as-code* but **re-run on every input**: nothing is admitted without
   passing, so the gates add no per-program assumption.
2. **The primitive declarations and operation registrations** admitted via
   `declare_primitive` (`14 §5`) — opaque constants, enumerated for audit
   except for literals. Their declared types are part of the proof-soundness
   TCB. In the landed system an `Op` symbol dispatches the interpreter's
   `prim_reduce`; that implementation is not executed by kernel conversion.
   The kernel-WHNF `Op` exceptions are the registered Int and UInt8 literal
   rules (`16 §2.2`) and the registered `string_to_list_char` view on a
   checked `String` literal (`17 §1`). That kernel code is trusted for
   proof soundness. The interpreter's specified partial functions must be
   correct for runtime semantic correctness; an incorrect runtime result
   alone is not a kernel proof.
3. **Any postulates** admitted via `declare_postulate` — each is an *assumed*
   axiom carrying the stable audit label required by §4.2; a postulate of an
   empty type would make the system inconsistent.

Nothing else is trusted for proof soundness: not the elaborator, the prover,
Z3, the surface compiler, or the runtime. The kernel MUST be able to
**enumerate the audited declarations in (2) and (3)**
on request via the method `GlobalEnv::trusted_base() -> Vec<GlobalId>` (§4.1),
which returns **exactly** the postulates and the primitives other than
literals — excluding the prelude (`Top`/`Bottom`/`tt`) and excluding
definitions/inductives, which are re-checked rather than trusted. Every returned
postulate id resolves to the label stored by `declare_postulate`, so a reviewer
or agent sees names rather than an allocation-order-only list. This includes
postulates minted internally by the elaborator or its Rust support, not only
surface `Axiom` expressions. Idiomatic Ken adds **no** postulates; classical
axioms, if used, appear here and are visible (`16 §1.3` — Ω is
intuitionistic, excluded middle is not assumed).

Literals are not listed. The entry for an opaque primitive type `N : Type ℓ`
is the assumption that `N` is a type and that it has values. It means this
whether or not `Σ` holds a literal at `N`: one may be declared at any time,
and the report does not change. The entry for a postulated type assumes no
value of it, and §4.2 admits no literal there. A literal at a data type adds
nothing to these entries. The type of each argument of its constructor is an
opaque primitive type, so a value of it is assumed already. The constructor
applied to such values has the same type as the literal and can replace it
in every derivation, since a literal at a data type has no reduction.

For a checked certificate `p`, `postulates_reachable(env,p)` traverses
its core term and the transitive δ-closure of referenced **transparent**
definitions, accumulating postulate identities in a finite set; a
visited-identity guard handles shared dependencies. It does not unfold
opaque postulates, invent proof evidence, classify assumptions by their
spelling, or change checking, reduction, conversion or `trusted_base()`.
A reachable open **obligation hole** prevents an unconditional `proved`
verdict (`../20-verification/21 §5.4`); a reachable audited contract axiom
remains visible in the assumption boundary, without by itself demoting a
checked proof. The query is a read-only inspection tool (K-b, W4), not
an additional kernel equality or trusted proof rule.

The enumeration records trusted primitive declarations/signatures, not a
blanket permission to compute registered operations in conversion. Other
`Op` execution remains in the tested-not-trusted interpreter ring. The
kernel-executed `Op` rules are the registered Int and UInt8 literal rules
(`16 §2.2`) and the checked-literal `string_to_list_char` view (`17 §1`).
That kernel code is trusted without adding a declaration to `trusted_base()`.
Promoting any other `Op` into conversion remains a separate K3 decision.

The concrete enumeration of clause (2) — every native (`declare_primitive`)
operation, **adversarially** re-adjudicated against the surface chapters
(`35`/`37`/`38`), each with its verdict (`NATIVE` / `DEMOTE→derived` /
`RETIRE`), its correctness-AC, the class laws it forecloses to
**postulate-only**, and its
differential-oracle net — is the **primitive-operation registry**
(`18a-primitive-registry.md`, BUILTINS Phase 1). It is the auditable surface
behind clause (2)'s runtime semantic contract: the operation entries in
`trusted_base()` are exactly the ops it ratifies `NATIVE`. Where a native op
meets an input outside its total domain the registry pins an
**obligation-emitting / error-surfacing** interpreter result — never a silent
wrong value (the partiality discipline, `18a §2`). This oracle checks runtime
values; it is not evidence of kernel conversion.

## 6. Metatheory status (honest accounting)

The kernel's soundness commitments (`README.md §5`) and their current status:

| Commitment | Status |
|---|---|
| No `Type:Type` / universe consistency | **By construction** (`12`); tested. |
| Subject reduction | **Argued** from the rules; extended to the K2c-s2 reducts (cast-at-inductive-index, J-at-dependent-motive, Type-target quotient elim — `16 §8.4`), W-style ι (`14 §9.4`), and nested lifted ι (`14 §9.5`); to be mechanized. |
| Local definitions (K1): ζ-admissibility | **Argued** by the substitution lemma for definitions, standard for pure type systems with definitions (Severi–Poll); to be mechanized. |
| Confluence / unique normal forms | **Argued** (standard for this calculus). |
| Strong normalization of the core | **Argued** (β/Σ-β/`let`/ι/η/obs; the **prim** rules join by algebraic conservation, `17 §5`). W-style and nested lifted ι terminate by **finiteness and structural descent** (`14 §9.4`/`§9.5`), not by stuckness; the hard metatheorem overall. |
| δ-termination → decidable checking | **By the SCT admission gate plus the finite δ-retry boundary** (`17 §3.5`, §4–§5): size change bounds recursive re-entry within one admitted group; distinct recursive identities do not gain cyclic symbolic equality. Tested. |
| Canonicity (closed terms compute) | **Required + tested** (`16 §9`, observational). The observational reductions are now **complete** (K2c series-1+2): the three formerly sound-but-stuck seams all compute (`16 §3.2`, `§4.1`, `§5.1`). A literal at a data type (`Decimal`) is a closed constant that does not reduce to the constructor. |
| Decidable conversion | **Proven** for OTT (`TTobs`/`CICobs`, ADR 0005); Ken follows. **K2c delivers operational decidability**: `convert` is total via SCT-bounded intra-group recursion and the finite cross-identity retry discipline (`17 §3.5`, §4–§5), so the (Conv) mode switch (§3) always halts. |
| Consistency (no closed `· ⊢ p : ⊥`) | **Argued** from SN + canonicity. |

"Argued" means there is a standard proof for systems of this shape
(observational TT — `TTobs`/`CICobs` — + inductives + a terminating δ;
canonicity and decidable conversion are *proven* for OTT, ADR 0005) and Ken
intends to *follow* it, not that Ken has a machine-checked proof yet. A
mechanized kernel-soundness proof is a later goal (strategy G5 documents the
story; full mechanization is post-self-host, `../../docs/program/02-roadmap.md`
Phase 5). This table is the kernel's "known-risk register"; the conformance
corpus exercises each commitment behaviorally even where the metatheorem is not
yet mechanized.

**Level discipline (this chapter).** §18 introduces **no** level-computing rule
of its own: the formation universes are computed by the cited rules (`12`/`13`
predicative `max`, `15`/`16 §2` `Eq : Ω_ℓ`). Local definitions and the `let`
rules classify at existing universes without computing a new level. (Conv)
and its algorithmic mode switch operate **at** a universe without arithmetic
on levels: they ask `convert_type` (and, for the universe heads,
`level_eq` = `convLevel`, `17 §3.6`) whether two types are definitionally equal.
Non-cumulativity (`12 §3`, OQ-2) means (Conv) compares levels by **equality, not
subsumption** — `Type 0 ⇐ Type 2` is rejected (no implicit lift). Universe
consistency is by construction (`12`); there is nothing here that the level
calculus of `12` does not already settle.

## 7. What the kernel checks here

A conforming kernel MUST implement the four judgments (§1) with the collected
rules (§2) including (Conv); the bidirectional infer/check algorithm (§3) with
the single conversion call at the mode switch and **no** unification/guessing
(§3.3); the API (§4) as a **total, decidable** surface matching the §4.2
per-entry contract, whose every declarator re-checks its input and passes the
§4.3 admission gates (positivity, W-style, finite intrinsic lift generation,
nested-positive, SCT, quotient respect); a typed, minimal `KernelError` (§4.4);
proof checking as `check` with no separate `check_proof` (§4.5); and the
`trusted_base()` enumeration (§5). It
MUST NOT contain implicit insertion, error recovery, or proof search — those
belong to untrusted layers. Conformance:
`../../conformance/kernel/judgments/` — infer/check round-trips, the (Conv)
switch (a term that checks only via a conversion step), one **invoking** test
per admission gate flipping accept↔reject on the gate condition alone, a
certificate-checking case (prover output re-checked) and its wrong-certificate
rejection, an ill-typed term rejected with a minimal error, and a
`trusted_base()` enumeration test. Per §4.6, the admission-only nested-positive
invocation is current, while the individually marked generated-family, method,
topology, sort, and dependent-motive residuals remain gated on
`KERNEL-NESTED-IND`. The W-style/positivity and non-Ω-quotient cases already
ride their landed builds.
