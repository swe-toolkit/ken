# Modules & imports conformance — seed cases (ES3)

Format: `../../README.md`. These pin the **module / namespace substrate** of
`spec/30-surface/33-declarations.md §3–4` (ES3, the bounded L4 slice):
`module` / `import` / `pub` / abstract-export are a **surface +
elaboration-time only** device that **elaborates away** to the kernel's
**single flat append-only `Σ`** (`../../spec/10-kernel/11 §4`), with
**abstract export = the existing opaque constant** (`11 §4`: an opaque
constant "is how axioms, FFI signatures, and **abstract interfaces** are
represented"). **Zero new kernel feature, zero `trusted_base()` delta** — the
ES1 minimality invariant (surface built-in set ≡ `trusted_base()` delta,
`../taxonomy/minimality.md`) carries verbatim. N2 extends this same surface
substrate with an **in-repo cross-file loader**. N4 adds the source-world
`program` / `package` admission boundary over that loader. The
content-addressed package manager remains out of scope.

**I4 source-resolution contract.** Every source entry uses the one rule in
`33 §3.3`: only source bindings, lexical enclosing bindings, and the closed
compiler vocabulary make a bare name visible. A catalog-home name requires an
explicit import; a rootless external import refuses at its module path. The
cases below pin this rule alongside the existing module, loader, and admission
boundaries. These are authored expectations, not execution results.

The original ES3 module resolver, the N2 file-discovery producer, and the kernel
mechanisms they ride — the flat `Σ`, opaque constants, and `trusted_base()` —
are landed. The cases retain the ES3 design discriminants, the N2 controlled
cross-file accept↔cycle-reject pair, and add verdict-flipping controls for the
sharpened surface/loader contract without changing the kernel mechanisms.

**Build state — RED UNTIL N4 LANE B.** The §E source-world cases state N4's
anonymous boundary headers, direct-use admission gate, self-admission,
closure-wide coherence, and provenance contract. No current parser accepts the
new headers, so every §E case is red at N4's surface before Lane B. Compiled
instance manifests and re-export-carried instance surfaces are deliberately not
asserted as live: they remain package-manager/post-MRES-9 work.

Grounding (landed `§`-bodies + landed code, content-reconciled — not the
plan): `32 §1` (exclusive import suffixes and declaration-specific `pub`
eligibility), `33 §3` (`module`/`import M`/`import M as N`/
`import M (foo, Bar as Baz)`; dependency-closed source scopes; the kernel sees
a single flattened `Σ`), `33 §4` (visibility: module-private by default +
`pub`; abstract export = opaque interface), `39 §2.0` (the source-unit loader
algorithm and catalog-entry reachability), `11 §4` (the append-only acyclic
flat `Σ`; the opaque constant `c : A` that introduces abstract interfaces),
ES1 `minimality.md` (the `trusted_base()`-delta invariant ES3 must not
perturb), ADR 0014 MRES-1/MRES-2/MRES-3a, and the total role-blind dotted-path
↔ leaf-file bijection in `docs/program/07-catalog-style-guide.md §13`.

## Reading these cases — the ES3 disciplines

**Modules elaborate away — the load-bearing invariant (`33 §3`, AC1).** A
`module`/`import`/`pub`/abstract-export program and its **fully-qualified,
single-namespace equivalent** (every `M.foo` written flat as `M_foo`, no
module) elaborate to the **identical** flat append-only `Σ` — and therefore
the **identical `trusted_base()`**. The witness is **`Σ`-identity /
`trusted_base()`- identity**, not "it type-checks": a module is an environment
fragment resolved at elaboration, invisible to the kernel. The discriminating
direction: a design that put a **kernel-level module or visibility primitive**
into `Σ` (a new `trusted_base()` entry) **fails** the identity; the
elaborates-away form passes. This is the ES1 minimality net pointed at modules
— modules cost the trust root **nothing**.

**Abstract export IS the opaque constant, not a new mechanism (`11 §4`,
AC2).** A type exported name-only (constructors hidden) maps to the
**existing** opaque constant `T : Type` (`11 §4` — the same mechanism as an
FFI signature or an axiom), byte-identical to a hand-written opaque constant.
Information hiding is enforced at **elaboration** (the hidden constructors are
simply **not exported**, so not in scope for a client), **never** by a kernel
"abstract" flag. A client's `match` on a hidden constructor is a **surface**
name-resolution error, not a kernel type error.

**Visibility + resolution are surface-only (`33 §3`/`§4`, AC3/AC4).** Every
resolution failure — unresolved name, private-name access from outside,
ambiguous `use`-open — is a **surface diagnostic that never reaches the
kernel**. The visibility default is **private-by-default + `pub`** (AC4,
settled in `/spec` `33 §4`; the private-name-rejection case (§C) is its
conformance witness).

**Producer-grep (design-time, forward to ES3-build).** Drive the **real
import-resolution** — a case that asserts `M.foo` resolves by **constructing**
the resolved binding itself (rather than exercising the import rule) is
green-vs-green; pin resolution + the visibility rejection against the **stated
rules**, and the `Σ`/`trusted_base()` identity against the **landed** kernel.

## A. Modules elaborate away — zero TCB delta (AC1 ★)

### surface/modules/module-elaborates-to-identical-flat-sigma (soundness)
- spec: `33 §3`/`§3.1` (module = environment fragment → flattened `Σ`),
  `11 §4` (append-only flat `Σ`), ES1 `../taxonomy/minimality.md` (the
  `trusted_base()` invariant)
- given: two programs — (a) `module M { def foo : Nat := 0 }` with `import M`
  and a use of `M.foo`; (b) the **fully-qualified single-namespace
  equivalent** `def M_foo : Nat := 0` with a use of `M_foo` — each elaborated
  to core
- expect: the two produce the **identical** flat append-only `Σ` (same
  declarations, same order — the module is resolved away) and therefore the
  **identical `trusted_base()`** (`11 §4` filter); **no** module / visibility
  / namespace entry appears in `Σ` or the base
- why: (soundness) AC1, the elaborates-away invariant. A module is an
  elaboration-time **environment fragment**; the kernel sees one flat `Σ`
  (`33 §3`, `11 §4`). **Discriminating on `Σ`/`trusted_base()`-identity:** a
  design that admitted a **kernel module or visibility primitive** (a new
  `trusted_base()` entry) would make (a) ≠ (b) — this case **fails** it; the
  elaborates-away form passes. Grounds the ES1 minimality invariant: **adding
  ES3 leaves the surface `trusted_base()` delta unchanged.** Assert the **`Σ`
  / `trusted_base()` equality**, not "both type-check" (that passes
  vacuously).

## B. Abstract export IS the opaque constant (AC2)

### surface/modules/abstract-export-is-the-opaque-constant
- spec: `33 §4` (abstract export), `11 §4` (opaque constant introduces
  abstract interfaces)
- given: a `module M { pub data T = MkT ; … }` exporting `T` **abstractly**
  (name only, `MkT` hidden), vs a hand-written **opaque constant** `T : Type`
- expect: the abstractly-exported `T`'s **kernel representation is
  byte-identical to the opaque constant** — an opaque `T : Type` in `Σ`
  (`11 §4`), δ-blocking, no constructors visible; **no** kernel "abstract"
  flag or new `Decl` variant
- why: AC2, abstract export = the **existing** opaque-constant mechanism
  (`11 §4` — "how … abstract interfaces are represented"). **Discriminating:**
  a design that added a kernel-level "abstract" marker (a new `Decl`/`Σ` form)
  would make the rep **differ** from a plain opaque constant — this case pins
  them **identical**. Information hiding is surface/elaboration, not a kernel
  concept.

### surface/modules/client-match-hidden-ctor-rejected-at-surface (soundness)
- spec: `33 §4` (abstract export hides constructors), `33 §3.3` (resolution)
- given: `module M { pub data T = MkT }` exporting `T` **abstractly**, and a
  **client** module `import M` that attempts `match t { MkT => … }` on a
  `t : T`
- expect: **rejected at the surface** — `MkT` is **not in scope** (not
  exported; the abstract export withholds the constructor), a
  **name-resolution / surface diagnostic**, **not** a kernel type error, and
  the client is **not admitted**
- why: (soundness) AC2, the information-hiding enforcement is **surface**. The
  hidden constructor never enters the client's scope, so the `match` fails
  resolution **before** the kernel. **Discriminating:** the reject is a
  **surface** name error (`MkT` unresolved), **not** a kernel `TypeMismatch` /
  elaboration of a constructor — a design leaking `MkT` into scope (or
  enforcing the hiding by a kernel check) fails. Pairs with the `Σ`-identity
  of the abstract-export case: hiding is real **and** costs the kernel
  nothing.

### surface/modules/public-type-does-not-publish-constructors (soundness)
- spec: `33 §4.1–§4.2` (separate type and constructor exports), `34 §1.1`
  (constructor qualification checks visibility), `32 §1` (data/export syntax)
- given: a real provider file `M.ken` containing
  `pub data Token = MkToken` and `const own : Token = MkToken`; the latter
  establishes that the defining module can construct its own value. Elaborate
  each client independently through the same real loader and resolver, with
  `import M`:
  1. `fn keep (x : M.Token) : M.Token = x`;
  2. `const made : M.Token = M.MkToken`;
  3. `fn inspect (x : M.Token) : M.Token = match x { M.MkToken ↦ x }`.
- expect: provider and client 1 accept; `Token` is in `M`'s public interface,
  while `MkToken` is not. Clients 2 and 3 reject **at surface resolution**
  because `M.MkToken` is not exported; neither reaches a kernel type or match
  error. Merely qualifying the constructor via its visible parent
  (`M.Token.MkToken`) does not change either refusal.
- discriminator: add only `export MkToken` to the provider and rerun all three
  clients. All now accept; both constructor uses select the provider's exact
  checked constructor identity, and the public interface contains a separate
  entry for `MkToken`. Removing only this export restores both rejections
  while client 1 still accepts. Neither an implicit `pub data` constructor
  export nor a qualification bypass can pass this pair.
- staging: `34 §1.1` marks `T.C` qualification as an L2 follow-on; its extra
  refusal arm is red until that surface path is implemented. The `M.C`
  module-qualified pair pins the present visibility boundary independently.

### surface/modules/facade-cannot-publish-hidden-constructor (soundness)
- spec: `33 §4.1–§4.3` (defining-module export and re-export guard),
  `33 §3.2` (facade selection without an import)
- given: use the same provider file `M.ken` with
  `pub data Token = MkToken`, and facade file `N.ken` with only
  `export M (Token)` and `export M (MkToken)`; `N` does not import `M`.
  Elaborate `N` through the real loader and its facade-export selection.
- expect: `N` rejects at **surface resolution of its second export**:
  `MkToken` is absent from `M`'s public interface, so `N` cannot publish it.
  The accepted `export M (Token)` does not make `MkToken` available in `N`'s
  body or interface. Detection does not depend on client use or a kernel
  rejection.
- discriminator: change **only** `M.ken` by adding `export MkToken`, then
  elaborate the same `N` and a client file `Client.ken` that writes `import N`
  and `const made : N.Token = N.MkToken`. Both accept. `N.MkToken`, the client
  term, and `M.MkToken` all select the **same checked constructor identity**;
  `N.Token` retains `M.Token`'s identity. Removing only the provider's export
  restores the facade-site rejection while leaving `export M (Token)` valid.
  A facade that can select a hidden constructor incorrectly accepts the
  negative; one that mints a wrapper identity fails the positive.

## C. Visibility + resolution — surface-only, well-defined (AC3/AC4)

### surface/modules/private-name-access-rejected-at-surface (soundness)
- spec: `33 §4.1` (private-by-default + `pub`, settled), `33 §3.3`
  (resolution)
- given: `module M { def secret : Nat := 0 ; pub def api : Nat := 1 }` (no
  `pub` on `secret`), and a **client** `import M` that references
  **`M.secret`**
- expect: **rejected at the surface** — `secret` is **private**
  (module-private by default, not `pub`-exported), an **unresolved /
  not-exported surface diagnostic**, **not** a kernel error; `M.api`
  (exported) **resolves**
- why: (soundness) AC3 + the **AC4 witness** (private-by-default). Visibility
  is a **surface** predicate on the module interface; a private name is not in
  the export set, so a cross-module reference fails resolution **before** the
  kernel. **Discriminating flip:** `M.api` (pub) accepts, `M.secret` (private)
  rejects — keyed on the **`pub` export set**, on the real resolution rule,
  not a hand-fed visibility flag. Confirms the settled **private-by-default**
  default (`33 §4`, `OQ-syntax` resolved).

### surface/modules/top-level-local-import-clash-rejected
- spec: `33 §3.3` (module-level local/import clash, fail-closed)
- given: `M` exports distinct `foo` and `keep`; one client imports `M.foo`
  unqualified with `import M (foo)` and also declares a top-level `foo`. Run
  both declaration orders. In one arm, never reference either `foo` after
  declaring them.
- expect: both arms reject at the surface with the specific
  **`AmbiguousReference`** diagnostic for `foo`, identifying the distinct
  current-module `foo` and `M.foo` sources. The latent, never-referenced arm
  rejects at the same binding-time gate. Neither arm reaches the kernel.
- why: N3 AC2, the module-level reversal. The two declaration orders and the
  unused arm prevent a use-site-only ambiguity check or silent last-writer/local
  precedence from passing. **RED UNTIL N3 LANE B:** current `bind_import`
  silently keeps the local binding instead of raising the clash.

### surface/modules/import-de-selection-leaves-local-sole-binding
- spec: `33 §3.2`/`§3.3` (positive selection; omission resolves a clash)
- given: `M` exports distinct `foo` and `keep`; the client declares a top-level
  `foo`, then selects only `keep` with `import M (keep)`
- expect: **accepted**. Bare `foo` resolves to the client's local `GlobalId`,
  `keep` resolves to `M.keep`, and `M.foo` is not introduced unqualified.
- why: N3 AC2, the accept side of the name-only clash flip. Relative to the
  reject fixture, the imported `foo` is omitted; a resolver that imports the
  whole module despite the positive list still clashes or resolves `foo` to the
  wrong target.

### surface/modules/per-name-rename-resolves-distinct-targets
- spec: `33 §3.2`/`§3.3` (per-name rename resolves a clash)
- given: the same `M` exports distinct `foo` and `keep`; the client declares
  its own top-level `foo` and writes `import M (foo as bar)`, then references
  both bare names
- expect: **accepted**. Bare `foo` resolves to the local declaration's
  `GlobalId`; bare `bar` resolves to the distinct `GlobalId` of `M.foo`. The
  import creates no new declaration and leaves the two target IDs unequal.
- why: N3 AC2, a structural target discriminator. A parser that confuses the
  inner `as` with module aliasing, or a resolver that binds both spellings to
  one target, cannot satisfy both target assertions. **RED UNTIL N3 LANE B.**

### surface/modules/lexical-binder-still-shadows-imported
- spec: `33 §3.3` (narrower lexical scope, innermost wins)
- given: a client selectively imports `M.foo` with `import M (foo)` and defines
  `fn pick (foo : Nat) : Nat = foo`
- expect: **accepted**. The `foo` in `pick`'s body resolves to the parameter
  (the innermost local/de-Bruijn binding), not the imported `M.foo` `GlobalId`;
  no `AmbiguousReference` is raised.
- why: N3 AC2, the negative boundary of the reversal. This differs from the
  module-level reject by moving only the competing binding into a narrower term
  scope. A resolver that over-applies the new clash rule into lexical binders
  rejects and fails this case.

### surface/modules/inline-child-local-import-shadow-enclosing-local

- spec: `33 §3.2` (imports within a module), `33 §3.3`
  (SH-shadow clause in approved Spec child
  `888f10512c2214c730c2823e6f39dd9b8c0b3b0e`)
- given: two fresh Strict-root programs. `scopeProbe` is a non-B spelling.
  The local arm:

  ```ken
  module LocalOuter {
    const scopeProbe : Nat = Zero;
    module InheritedChild {
      const inheritedUse : Nat = scopeProbe
    };
    module Child {
      const scopeProbe : Bool = True;
      const childUse : Bool = scopeProbe
    };
    const outerUse : Nat = scopeProbe
  }
  ```

  The import arm:

  ```ken
  module Provider {
    pub const scopeProbe : Bool = True
  }
  module ImportOuter {
    const scopeProbe : Nat = Zero;
    module InheritedChild {
      const inheritedUse : Nat = scopeProbe
    };
    module Child {
      import Provider (scopeProbe);
      const childUse : Bool = scopeProbe
    };
    const outerUse : Nat = scopeProbe
  }
  ```
- expect: Both programs accept without `AmbiguousReference`. In
  `LocalOuter.InheritedChild` and `LocalOuter.outerUse`, the reference
  resolves to `LocalOuter.scopeProbe`; in `LocalOuter.Child`, it
  resolves to `LocalOuter.Child.scopeProbe`. In
  `ImportOuter.InheritedChild` and `ImportOuter.outerUse`, it resolves
  to `ImportOuter.scopeProbe`; in `ImportOuter.Child`, it resolves to
  `Provider.scopeProbe`. The `Nat`/`Bool` annotations check these
  choices at both scope boundaries.
- controls: Each unshadowed `InheritedChild` proves that the enclosing
  local is available in a child scope. If the local/import is omitted
  from `Child`, `childUse : Bool = scopeProbe` sees the inherited `Nat`
  and rejects. If the child binding leaks outward, `outerUse : Nat`
  rejects.
- why: The baseline child makes the inherited `scopeProbe` observable;
  the same-name child declaration or import must select its distinct
  target locally, while the later parent use still selects the outer
  binding. This pins both AC-3 SH-shadow forms without making a
  same-scope clash acceptable; `top-level-local-import-clash-rejected`
  remains the same-scope control.
- staging: RED UNTIL `LANG-INLINE-MODULE-ENCLOSING-SCOPE`.

### surface/modules/inline-child-import-shadow-before-import

- promise class: durable invariant
- spec: `32 §1` (`module_item` permits interleaved imports and declarations),
  `33 §3.3` (position-independent selective-import shadow barrier in approved
  Spec child `cc93461454b5ff04df13bbab022cd73f33c261d9`)
- given: two fresh Strict-root programs with the same Provider and ImportOuter.
  `scopeProbe` is a non-B spelling. In the refusal arm, Child uses the name
  before importing it:

  ```ken
  module Provider {
    pub const scopeProbe : Bool = True
  }
  module ImportOuter {
    const scopeProbe : Nat = Zero;
    module Child {
      const beforeImportMarker : Nat = Zero;
      const childUse : Nat = scopeProbe;
      import Provider (scopeProbe)
    };
    const outerUse : Nat = scopeProbe
  }
  ```

  The control keeps the import after two declarations in Child, but places the
  matching use after the import:

  ```ken
  module Provider {
    pub const scopeProbe : Bool = True
  }
  module ImportOuter {
    const scopeProbe : Nat = Zero;
    module Child {
      const beforeImportMarker : Nat = Zero;
      const filler : Nat = Zero;
      import Provider (scopeProbe);
      const childUse : Bool = scopeProbe
    };
    const outerUse : Nat = scopeProbe
  }
  ```
- expect: The refusal arm rejects; do not pin an error variant. Its
  `childUse` must not bind `ImportOuter.scopeProbe`. The control accepts:
  `childUse` resolves to `Provider.scopeProbe`, and `outerUse` resolves to
  `ImportOuter.scopeProbe`.
- controls: A position-sensitive resolver that lets the before-import
  reference fall through to the enclosing `Nat` accepts the refusal arm. The
  control shows that the same import remains usable after earlier declarations
  and that its selected `Bool` binding type-checks.
- why: The pre-import `Nat` annotation makes the forbidden enclosing-local
  fallback an observable acceptance; the imported provider has type `Bool`, so
  the position-independent shadow contract requires refusal instead. The
  control's filler occupies the pre-import declaration slot, keeping the import
  after two declarations in both programs while moving the matching use across
  it.
- staging: RED UNTIL `LANG-INLINE-MODULE-IMPORT-SHADOW-POSITION`.

### surface/modules/protected-name-binding-rejected-renamed-local-resolves
- spec: `33 §3.3` (no source binding may introduce a name in B)
- given: paired clients: (a) declare `def Bool = Nat`; (b) instead declare
  `def LocalBool = Bool`, leaving the registered prelude `Bool`
  untouched
- expect: (a) a hard surface error at the introduction of the protected name
  `Bool`; the diagnostic kind is not further specified here. (b) accepts, with
  `LocalBool` and the prelude `Bool` resolving to distinct `GlobalId`s. There is
  no prelude exclusion input or positive opt-out arm.
- why: N3 AC2. Renaming only the new binding outside B changes the protected-name
  error to acceptance while the prelude environment is fixed. This is not an
  ordinary non-B ambiguity check. **RED UNTIL N3 LANE B.**

### surface/modules/buffer-window-home-and-local-name-are-distinct

- promise class: **normative compatibility vector** — the imported
  `BufferWindow` identity, the unkeyed local name, and the `BufferSpan` floor
  boundary are contract values
- spec: `30-taxonomy §4` (`BufferWindow` is an H home; `BufferSpan` is in B),
  `33 §3.3`, and `39 §2.0`
- given: in fresh roots-loaded and rootless single-file units, use no import
  for the ordinary local `BufferWindow`
  declaration. Pair
  the protected `BufferSpan` declaration with a same-production renamed control:

  ```ken
  data BufferWindow = LocalWindow
  const local_window : BufferWindow = LocalWindow
  ```

  ```ken
  data BufferSpan = LocalSpan
  ```

  ```ken
  data LocalBufferSpan = LocalSpan
  const local_span : LocalBufferSpan = LocalSpan
  ```

  In fresh roots-loaded units, pair the imported home client below with an
  otherwise identical client omitting only the import:

  ```ken
  import Capability.System.Buffer (BufferWindow)
  fn window_id (x : BufferWindow) : BufferWindow = x
  ```
- expect: the local `BufferWindow` declaration accepts with a fresh
  inductive identity in both routes. Each imported `window_id` client
  accepts and resolves `BufferWindow` to its captured pre-source id;
  each omitted-import client refuses with `UnboundName(BufferWindow)`. The
  `BufferSpan` replacement rejects at introduction, while its same-production
  `LocalBufferSpan` control accepts.
- controls: the imported client is the positive control for its
  omitted-import twin. The `BufferWindow` local declaration proves the spelling
  remains available outside B. The renamed `BufferSpan` production controls its
  protected-name refusal.
- maintenance contract: unrelated additions outside B preserve the local
  declaration and explicit-home import pair. Moving either name into or out of
  B requires a §30/§33 contract revision and a deliberate vector update.
- why: `BufferWindow` is a home, not a floor name; its checked identity is
  visible through import while a same-spelled local remains legal. `BufferSpan`
  supplies the paired floor-name refusal.

### surface/modules/per-name-rename-parses-hiding-is-syntax-error
- spec: `32` import EBNF, `33 §3.2` (selection item rename; no `hiding` form)
- given: parse `import M (foo as bar)` and, as the controlled negative, parse
  `import M hiding (foo)` against the same exported-name fixture
- expect: the first reaches import resolution as a selective per-name rename;
  the second rejects specifically with **`ParseError`** at `hiding`, before
  module loading or name resolution. It is not `UnboundName`,
  `AmbiguousReference`, or a later elaboration error.
- why: N3 AC2 pins both grammar orientations. Treating `as` only as a
  module-level alias rejects the positive arm; admitting any exclusion
  production accepts or advances the negative arm. **RED UNTIL N3 LANE B.**

### surface/modules/import-spellings-resolve-to-one-binding
- spec: `33 §3.2` (three import forms plus selective per-name rename)
- given: `module M { pub def foo : Nat := 0 }` and four clients — `import M`
  (uses `M.foo`), `import M as N` (uses `N.foo`), `import M (foo)` (uses
  `foo`), and `import M (foo as bar)` (uses `bar`)
- expect: all four spellings **resolve to the same underlying binding** `M`'s
  `foo` (the same core `GlobalId` in the flattened `Σ`); alias, selection, and
  per-name rename are surface names for one declaration
- why: AC3 plus N3 AC2, the accept anchor. A resolver that duplicates the
  declaration per spelling perturbs the flat `Σ`; one that mistakes per-name
  rename for module aliasing resolves the fourth arm differently. Drive the
  real resolver, not a hand-constructed `M.foo → GlobalId` map. The fourth arm
  is **RED UNTIL N3 LANE B**; the retained three arms remain live.

## D. In-repo cross-file loader (N2; landed producer)

These two cases are one controlled experiment. The root list, `A` unit, and
exported declaration in `B` are fixed. The reject arm changes only `B` by
adding the back-edge `import A`. Thus the observable flips from acceptance to
the named cycle rejection solely on the acyclic-versus-cyclic import-graph
axis; an implementation that never loads either file cannot make both arms
pass.

The harness supplies the resolver a **list of roots** containing exactly one
entry, `roots = [<fixture-root>]`. The spelling of the future Rust entry point
is not pinned here; its semantic input is pinned as the plural root list. Under
the strict, role-blind bijection, `A` and `B` name the unique leaf files
`<fixture-root>/A.ken.md` and `<fixture-root>/B.ken.md`. No in-file module
header or declaration-kind exception participates in resolution.

The harness designates `A` as the entry unit to elaborate in both arms. The
closed cycle is named in import-edge order rooted at that entry, fixing this
fixture's payload as `A → B → A`.

### surface/modules/cross-file-import-resolves-through-single-root-list

- spec: `33 §3.2` (N2 in-repo loader), ADR 0014 MRES-1/MRES-2/MRES-3a,
  `docs/program/07-catalog-style-guide.md §13` (total path↔file bijection)
- fixture: the resolver receives `roots = [<fixture-root>]`, with exactly these
  files:

  `<fixture-root>/A.ken.md`:

  ```ken
  import B

  const answer : Bool = B.value
  ```

  `<fixture-root>/B.ken.md`:

  ```ken
  pub const value : Bool = True
  ```

- expect: **accepted**. Loading `A` follows its `import B` edge lazily, maps
  `B` to the unique `B.ken.md` leaf under the sole populated entry of the
  plural root list, and resolves `B.value` to that file's exported `value`.
  Each unit is loaded and elaborated once in this run. A loaderless
  `UnboundName` for `B` does not satisfy the case.
- why: this drives the real cross-file producer: the consumer does not declare
  or pre-load `B.value`, and the harness does not hand-feed an export map.
  A singleton-only API, an eager whole-tree scan, a declaration-role-dependent
  path rule, or a resolver that stops at `UnboundName` fails at least one pinned
  observation. The case exercises the plural API with one root without
  specifying multi-root precedence.

### surface/modules/import-cycle-rejected-naming-closed-path

- spec: `33 §3.2` (cycle = hard surface error), ADR 0014 MRES-2
- fixture: keep the preceding root list and `A.ken.md` byte-identical. Keep
  `B`'s exported declaration byte-identical and add only the back-edge:

  `<fixture-root>/B.ken.md`:

  ```ken
  import A

  pub const value : Bool = True
  ```

- expect: **rejected at the surface** with the specific `ImportCycle`
  diagnostic kind and the closed cycle payload **`A → B → A`**. At diagnostic
  granularity, a loaderless `UnboundName`, a warning, silent SCC acceptance, or
  a bare `is_err` does not satisfy the case. The
  diagnostic must arise from the active import-stack cycle gate before either
  unit is admitted to the flattened `Σ`.
- why: this is an absence/rejection assertion with an exact gate. The active
  load of `A` requests `B`; the active load of `B` requests `A`, so the second
  `A` closes the named cycle. If Lane B had the precise target bug — accepting
  import SCCs or omitting the active-stack check — this arm would not reject at
  that gate. The acyclic arm above disconfirms coincidental `UnboundName` or
  fixture-syntax rejection: identical `A`, root input, and `B.value` accept
  when the sole back-edge is absent.

## D1. Completed grammar and visibility boundaries

These cases add only the boundaries sharpened by `32 §1`, `33 §3.3`, and
`39 §2.0`. They reuse the existing import, visibility, identity, cycle, and
flat-`Σ` fixtures above rather than making a second home for those properties.
Every rejection has an accepted control that reaches the same production or
loader path; a generic parse failure, missing fixture, or loaderless
`UnboundName` cannot satisfy the set.

### surface/modules/import-module-alias-and-selection-are-exclusive

- spec: `32 §1` (mutually exclusive `import_suffix` alternatives), `33 §3.2`
  (the three import forms)
- given: reuse the `M.foo` provider and the separately accepted
  `import M as N` and `import M (foo)` arms of
  `import-spellings-resolve-to-one-binding`. Against that same provider, a
  third client writes `import M as N (foo)`.
- expect: the two existing controls continue to reach module-alias and
  selective resolution respectively. The combined-suffix client rejects at
  the surface grammar gate before import resolution or kernel admission. The
  spec does not lock a diagnostic message or token span, so the case pins only
  the surface rejection and its phase.
- why: the controls prove that neither suffix is being rejected wholesale. The
  third arm changes only their forbidden combination. A grammar that parses an
  alias and then also consumes a selection list accepts the third arm and
  fails this case; a grammar that rejects every suffix fails a control.

### surface/modules/pub-eligibility-rejects-enumerated-ineligible-placements

- spec: `32 §1` (`visibility` is factoring, not blanket eligibility), `33 §4`
  (public module-interface names)
- given: first parse and elaborate `pub const visible : Bool = True`; it is the
  positive control that proves `pub` itself is live. Then take the smallest
  independently valid positive fixture for each row below and apply only the
  `pub` insertion shown. The source without that insertion must still reach its
  ordinary production in the same run.

  | ordinary accepted form | controlled mutation |
  |---|---|
  | `import M` from `import-spellings-resolve-to-one-binding` | `pub import M` |
  | `import M (foo)` from the same case | `import M (pub foo)` |
  | `export M (foo)` from `facade-reexport-preserves-global-id` | `pub export M (foo)` |
  | `export M (foo)` from the same case | `export M (pub foo)` |
  | the module from `module-elaborates-to-identical-flat-sigma` | `pub module M { … }` |
  | a positive `instance C T { … }` from `../classes/seed-classes.md` | `pub instance C T { … }` |
  | locked postfix derive `data T = MkT derive (DecEq)` (`33 §5.6`) | `data T = MkT pub derive (DecEq)` |
  | the ordinary anonymous `program` header fixture below | `pub program` |
  | the ordinary anonymous `package` header fixture below | `pub package` |
  | a positive `infixl 6 +` declaration `(gated: fixity surface)` | `pub infixl 6 +` |

- expect: `pub const visible` accepts and exports `visible`. Every ordinary row
  retains its independently pinned behavior. Every `pub`-bearing mutation
  rejects as a surface error attributable to an unsupported `pub` placement;
  **RED UNTIL the module/import repair campaign** at this eligibility gate;
  no mutation is accepted and ignored, and none reaches the kernel. The
  ordinary postfix-derive arm must drive the real derive generator and its
  kernel-checked candidate; parser-only recognition is not a positive control.
  The exact diagnostic variant is not pinned because `32 §1` locks eligibility
  and phase, not error spelling. The fixity row becomes live with its ordinary
  positive control when `fixity_decl` is reachable; until then both arms are
  explicitly gated rather than crediting an unrelated unknown-keyword error.
- why: this is an allowed-inventory check over the forms explicitly forbidden
  by `32 §1`, not a token grep. The eligible declaration prevents an
  implementation from satisfying the matrix by rejecting all `pub`. The
  per-row ordinary controls prevent a missing base production from masquerading
  as visibility enforcement. The matrix catches both a blanket `Decl::Pub`
  wrapper that accepts and later ignores unsupported declarations and item
  parsers that silently admit per-item visibility.

## D2. Fresh dependency-closed scopes

The next three cases distinguish a fresh per-unit scope from a shared
compilation-run global map. They use the real loader and real imported
interfaces. A harness that hand-feeds an export map or starts each source in an
unrelated `ElabEnv` does not satisfy them.

### surface/modules/dependency-cannot-borrow-callers-selective-import

- spec: `33 §3.3` (per-unit dependency closure), `39 §2.0` step 4
- fixture: the resolver receives `roots = [<fixture-root>]` and entry `A`, with
  these units:

  `<fixture-root>/C.ken.md`:

  ```ken
  pub const helper : Bool = True
  ```

  `<fixture-root>/A.ken.md` in both arms:

  ```ken
  import C (helper)
  import B

  pub const result : Bool = B.value
  ```

  `<fixture-root>/B.ken.md` in the reject arm:

  ```ken
  pub const value : Bool = helper
  ```

  The accept control adds only `import C (helper)` to `B` before its
  declaration.
- expect: the reject arm reports `helper` unbound while resolving `B`'s surface
  body and admits neither `B` nor `A`. The control accepts and resolves
  `B.value`. `A`'s selective import is unchanged in both arms.
- why: loading `B` because `A` imports it is not scope inheritance. A loader
  that reuses `A`'s import bindings while elaborating `B` accepts both arms;
  adding the one explicit edge to `B` must be what flips rejection to
  acceptance.

### surface/modules/dependency-import-does-not-leak-back-to-caller

- spec: `33 §3.3` (imports are non-transitive in both directions), `39 §2.0`
  step 4
- fixture: use the same `C.ken.md`. `B.ken.md` is fixed in both arms:

  ```ken
  import C (helper)

  pub const value : Bool = helper
  ```

  The reject arm's entry unit is:

  ```ken
  import B

  pub const result : Bool = helper
  ```

  The accept control adds only `import C (helper)` to `A`.
- expect: `B` accepts in both arms. The reject arm then reports `helper` unbound
  in `A`'s surface scope; the control accepts. Loading `B` does not itself bind
  `helper` in `A`.
- why: this is the converse orientation of the preceding case. A loader that
  unions a dependency's selective bindings into its caller accepts the reject
  arm. Keeping `B` byte-identical and changing only `A`'s explicit import makes
  the verdict attributable to caller scope construction.

### surface/modules/closed-floor-accepts-arbitrary-global-does-not

- promise class: **normative compatibility vector** — the thirty pre-existing
  floor members are closed in this fixture's two directions
- spec: `30-taxonomy §4` (current 64-name floor; this fixture tests the
  thirty pre-existing members), `33 §3.3` (the exact floor, three Pair
  companions, and no convenience-global fallback), `39 §2.0` step 4
- given: in a fresh harness arm, first use the ordinary non-loader elaboration
  path to register the transparent Ken definition `def Ambient = Bool` under
  the bare implementation-global spelling `Ambient`. Then invoke both
  `elaborate_module_from_roots` and `elaborate_module_from_roots_v1` on
  the controlled arms below. The rootless no-import
  arm uses the same bare spelling through
  `elaborate_file_v1`.

  1. entry `Floor` contains checked uses of the thirty pre-existing floor identities
     in contract-appropriate positions, every source-visible constructor through
     values and exhaustive matches, all three Pair companion bindings,
     `bytes_at`/`bytes_slice` uses whose results are matched as `Option`, a
     `bytes_decode` use matched as `Result Utf8Error String`, and functions
     typed by `Cap a` and `Resource k`. Constructor coverage includes bare
     `MkUnit` and `MkFileError`; scoped `Coproduct.InL`/`InR`,
     `Instant.MkInstant`, `ITree.Ret`/`Vis`, all thirteen `IOError.C` cases,
     all four `CreatePolicy.C` cases, and all twelve current
     `ResourceError.C` cases; the post-unification `ResourceError.Revoked`
     successor is not a current constructor.
     The `BufferSpan` and `TransferCount` types are reached while their exact
     constructor ids and parents are recorded as private and unavailable to
     source. Bare `InL`, `InR`, `MkInstant`, `Ret`, and `Vis` are not prelude
     references and are covered by separate controls;
  2. entry `Leaky` contains only `pub def X = Ambient`;
  3. entry `Explicit` contains `import Provider (Ambient)` followed by
     `pub def X = Ambient`, while `Provider.ken.md` contains
     `pub def Ambient = Bool`;
  4. entry `Convenience` imports `Core.Logic.EmptyDec` qualified, then contains
     `pub def P = Empty` without a selective `Empty` import;
  5. entry `ImportedEmpty` retains that qualified import and adds
     `import Core.Logic.EmptyDec (Empty)` before the same `pub def P = Empty`
     client;
  6. in an environment retaining the registered `Ambient`, submit
     `const X : Bool = Ambient` through rootless `elaborate_file_v1`.

  Arms 2 and 3 both retain the pre-registered bare `Ambient` in the same kind
  of `ElabEnv`. Arm 4 loads the `EmptyDec` home only through its qualified
  module import, leaving `Empty` unbound; the compiler's internal identity
  does not create a floor binding. Arm 5 adds only the selective name import.
  Arm 6 retains the same
  `Ambient` global but uses a rootless entrypoint. No test-only export map is
  installed.
- expect: arm 1 accepts in all roots entrypoints and every resolved type,
  source-visible constructor, and Pair-companion reference carries the recorded
  pre-source `GlobalId`; the private `BufferSpan` and `TransferCount`
  constructors retain their exact recorded parent ids without becoming
  source-visible. Arm 2 rejects `Ambient` as unbound in all roots routes even though
  the implementation global exists. Arm 3 accepts and resolves `X` through
  the imported provider declaration, not the bare global. Arm 4 rejects
  `Empty` as unbound; arm 5 accepts and resolves it to the imported package
  identity. Arm 6 also refuses with `UnboundName(Ambient)` despite the
  pre-registered global. None changes `trusted_base()`.
- why: the positive reaches each of the thirty pre-existing members through
  ordinary source and the source-facing contracts for the tested types. The
  eight signature-arm types
  are reached through actual built-in primitive signatures. `Bool` and
  `Ambient` are definitionally the same in this fixture, so kernel typing cannot
  distinguish arm 2; only source scope can. `Empty` is compiler-internal, not
  a source floor member; its matching import control proves the source package
  name remains available. `Unit` is admitted with bare `MkUnit`, while the
  `Coproduct`, `Instant`, and `ITree` constructors are scoped. Separate
  source-resolution cases below discriminate ITree qualification from bare
  bindings. Widening all globals, removing the floor, or forbidding explicit
  imports each fails a different arm.

The fifteen-name floor realization, including the three Pair companions, is
historical evidence from `0a94e80dc11c1fab00d6b0b14addb55b0a47192e`, not a
sentinel beside the current contract.

### surface/modules/inline-child-does-not-inherit-enclosing-import

- spec: `32 §1` (inline-body imports), `33 §3.2` (module imports),
  `33 §3.3` (Strict resolution and `UnboundName`)
- given: two fresh Strict-root programs with the same provider and outer
  import. The reject arm contains:

  ```ken
  module Provider {
    pub const scopeProbe : Bool = True
  }
  module ImportOuter {
    import Provider (scopeProbe);
    const outerUse : Bool = scopeProbe;
    module UnimportedChild {
      const childUse : Bool = scopeProbe
    };
  }
  ```

  The accept control keeps the provider and outer import/use, and gives a
  sibling child its own selective import:

  ```ken
  module Provider {
    pub const scopeProbe : Bool = True
  }
  module ImportOuter {
    import Provider (scopeProbe);
    const outerUse : Bool = scopeProbe;
    module ExplicitSibling {
      import Provider (scopeProbe);
      const childUse : Bool = scopeProbe
    };
  }
  ```
- expect: In the reject arm, `ImportOuter.outerUse` resolves through the
  parent import, but `ImportOuter.UnimportedChild.childUse` is rejected
  at the surface with `UnboundName`. The accept control accepts; its outer
  use and `ImportOuter.ExplicitSibling.childUse` resolve through their
  respective explicit imports to `Provider.scopeProbe`.
- controls: The parent use proves the provider and enclosing import are
  valid. The sibling's explicit import is the child-scope acceptance
  control. Both arms are Strict roots, and `scopeProbe` is outside B.
- why: Both arms hold `Provider`, the parent import, and `outerUse` fixed.
  If a child incorrectly inherits the enclosing import, the reject arm
  accepts instead of producing the specified `UnboundName`. The sibling
  control shows that a child-local import is usable. This tests nested
  inline scope, not separate-unit dependency closure.
- staging: **RED UNTIL** `LANG-INLINE-MODULE-ENCLOSING-SCOPE`.

### surface/modules/prelude-floor-reuses-exact-types-and-constructors

- promise class: **normative compatibility vector** — the original
  thirty-name subset and each constructor's scope are contract values; reuse
  of checked identities, allocator accounting, and trust remain durable
  relations
- spec: `30-taxonomy §4` (current 64-name floor; this vector covers the
  original thirty-member subset), `33 §3.3`, `39 §2.0`,
  `38 §1.11.1–§1.11.2`
- given: create a fresh `ElabEnv` and record the `GlobalId` and declaration kind
  of the thirty pre-existing names: `Auth`, `Bool`, `Bottom`, `BufferSpan`, `Char`,
  `Coproduct`, `CreatePolicy`, `Equal`, `ExitCode`, `FileError`, `HostIO`,
  `IOError`, `ITree`, `Instant`, `List`, `Nat`, `Option`, `Pair`,
  `ProcessInput`, `Prod`, `ProgramCaps`, `Prop`, `Proved`, `ResourceError`,
  `ResourceKind`, `Result`, `Top`, `TransferCount`, `Unit`, and `Utf8Error`;
  record every constructor id and kernel parent;
  record `mk_pair`, `pair_fst`, and `pair_snd` plus their exact reference to the
  Pair id; and snapshot `declarations().len()`, `next_global_id()`, and
  `trusted_base()`. Through strict roots elaborate an entry with checked
  declarations that reach every source-visible recorded id, including actual
  `bytes_at`/`bytes_slice`/`bytes_decode`, `Cap`, and `Resource` signatures.
  For each of the fourteen `ResourceKind` constructors, pair an accepted
  qualified value in expected type `ResourceKind` with a rejection of the bare
  leaf in the same position, using separate fresh source units.
  `SpawnPlan` is an explicit home, not a floor name. Through both roots
  entrypoints, import the module `Capability.Process.Child` and selectively
  import `SpawnPlan`, then use it in a typed identity function. Pair each with
  the same source after omitting only the selective item; retain the qualified
  module import so the provider remains loaded. In separate root-loaded units
  that import only the qualified module, compare the accepted
  `ResourceKind.SpawnPlan` control with a `ResourceKind`-typed bare
  `SpawnPlan` use. Repeat that pair through `elaborate_file_v1` with no
  imports at the no-root fixture from
  `isolated-file-discovers-catalog-root-from-source-path`.
  The first
  names a scoped floor constructor; the second attempts to use a home name
  without its import. Also record
  the exact constructor IDs and parent IDs of `PrivateBufferSpan` and
  `PrivateTransferCount` without resolving them from source.
- expect: every emitted type/body contains the corresponding recorded id. The
  original thirty-name prelude subset is `Auth`, `Bool`, `Bottom`, `BufferSpan`,
  `Char`, `Coproduct`, `CreatePolicy`, `Equal`, `ExitCode`, `FileError`,
  `HostIO`, `IOError`, `ITree`, `Instant`, `List`, `Nat`, `Option`, `Pair`,
  `ProcessInput`, `Prod`, `ProgramCaps`, `Prop`, `Proved`, `ResourceError`,
  `ResourceKind`, `Result`, `Top`, `TransferCount`, `Unit`, and `Utf8Error`.
  `ResourceKind` is scoped: its constructor paths are
  `ResourceKind.FsHandle`, `ResourceKind.Buffer`, `ResourceKind.Mapping`,
  `ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`,
  `ResourceKind.PipeRead`, `ResourceKind.PipeWrite`,
  `ResourceKind.SocketListener`, `ResourceKind.SocketStream`,
  `ResourceKind.SocketDatagram`, `ResourceKind.ReadinessSet`,
  `ResourceKind.EventCounter`, `ResourceKind.MonotonicTimer`, and
  `ResourceKind.SignalClaim`; none is a
  bare constructor path. An imported
  `SpawnPlan` type in type position is distinct from the
  `ResourceKind.SpawnPlan` constructor. The inductive members
  and their exact constructors are:

  | parent | constructors |
  |---|---|
  | `Auth` | `NoAccess`, `ReadOnly`, `FullAccess` |
  | `Bool` | `True`, `False` |
  | `Coproduct` | `Coproduct.InL`, `Coproduct.InR` |
  | `FileError` | `MkFileError` |
  | `IOError` | `IOError.AlreadyExists`, `IOError.BrokenPipe`, `IOError.CapabilityDenied`, `IOError.Interrupted`, `IOError.InvalidInput`, `IOError.IsDirectory`, `IOError.NotDirectory`, `IOError.NotEmpty`, `IOError.NotFound`, `IOError.Other`, `IOError.PermissionDenied`, `IOError.Revoked`, `IOError.Unsupported` |
  | `CreatePolicy` | `CreatePolicy.CreateNew`, `CreatePolicy.CreateOrTruncate`, `CreatePolicy.CreateOrKeep`, `CreatePolicy.CreateNewPrivate` |
  | `ResourceError` | `ResourceError.ResourceHostIO`, `ResourceError.Closed`, `ResourceError.MalformedResource`, `ResourceError.RightNotHeld`, `ResourceError.ReleaseFailed`, `ResourceError.ResourceKindMismatch`, `ResourceError.BufferLimit`, `ResourceError.AllocationFailed`, `ResourceError.InvalidOffset`, `ResourceError.InvalidBounds`, `ResourceError.NoProgress`, `ResourceError.MappingLimit` |
  | `BufferSpan` | `PrivateBufferSpan` (private; not source-visible) |
  | `TransferCount` | `PrivateTransferCount` (private; not source-visible) |
  | `List` | `Nil`, `Cons` |
  | `Nat` | `Zero`, `Suc` |
  | `Option` | `None`, `Some` |
  | `ResourceKind` | `ResourceKind.FsHandle`, `ResourceKind.Buffer`, `ResourceKind.Mapping`, `ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`, `ResourceKind.PipeRead`, `ResourceKind.PipeWrite`, `ResourceKind.SocketListener`, `ResourceKind.SocketStream`, `ResourceKind.SocketDatagram`, `ResourceKind.ReadinessSet`, `ResourceKind.EventCounter`, `ResourceKind.MonotonicTimer`, `ResourceKind.SignalClaim` |
  | `ExitCode` | `ExitCode.Success`, `ExitCode.Failure` |
  | `Instant` | `Instant.MkInstant` |
  | `ITree` | `ITree.Ret`, `ITree.Vis` |
  | `ProcessInput` | `MkProcessInput` |
  | `Prod` | `MkProd` |
  | `ProgramCaps` | `ProgramCaps.MkProgramCaps`, visibility unchanged |
  | `Result` | `Err`, `Ok` |
  | `Unit` | `MkUnit` |
  | `Utf8Error` | `InvalidUtf8` |

  `Coproduct` and `Instant` are scoped: bare `InL`, `InR`, and `MkInstant`
  remain unavailable. `ITree` is scoped: `ITree.Ret` and `ITree.Vis` retain
  their checked IDs, while bare `Ret` and `Vis` are not reserved and may be
  bound by source. `FileError` is unscoped and keeps bare `MkFileError`;
  `IOError`, `CreatePolicy`, and `ResourceError` use only their qualified
  constructor paths. The table lists the twelve current `ResourceError`
  constructors; nullary `ResourceError.Revoked` is a post-unification
  successor, not a current checked constructor. `BufferSpan` and `TransferCount`
  retain private constructors, with no bare or qualified source constructor
  path. Each bare
  `ResourceKind` leaf in value position rejects against its accepted qualified
  control. The `SpawnPlan` type accepts only through its explicit selective
  import; the retained qualified module import alone does not bind it. Each
  omitted-item client rejects with `UnboundName(SpawnPlan)`. The qualified
  `ResourceKind.SpawnPlan` value
  accepts in all four routes. Bare `SpawnPlan` refuses with
  `UnboundName(SpawnPlan)` in each route.
  `Unit` is
  unscoped and keeps bare `MkUnit`.
  `Char`, `HostIO`, and checked-transparent `Pair` have no constructors.
  Pair's three companions are bindings, not type members, and each resolves to
  its recorded id. Every constructor still reports the recorded parent.
  Declaration count and allocator advance by exactly the number of source
  declarations, with no
  extra family, constructor, or companion allocation. No recorded floor id
  enters `trusted_base()`.
- why: ids and parentage are the property. Comparing names or data shapes cannot
  distinguish a replacement family, and a source-only positive that never uses
  the byte/capability/resource primitives would not prove their public result
  and parameter types are nameable.
- maintenance contract: adding unrelated non-trusted checked packages or
  definitions outside the floor, or ordinary checked source declarations
  outside B, preserves these thirty pre-existing floor members and the listed
  constructor scopes and per-run checked parent ids, no-allocation floor
  installation,
  and unchanged `trusted_base()` identities.
  A change to these thirty identities or their constructor scopes is a
  **contract change**, not routine test maintenance. A change to the complete
  64-name roster is also a contract change and belongs in the full inventory
  case in `minimality.md` plus the dedicated increment cases below; do not
  broaden this historical subset silently. Never refresh a roster or
  constructor table merely because the implementation reports a new value.
- **MEASURED (carried from old base):** the nine-type floor reused its recorded
  ids and preserved accounting and trust at the old base
  `c1945c6fbbd7b0d8422123904fc6f7138fc85df9`; the four transparent Pair-family
  declarations were `g232`–`g235` and remained
  untrusted. **LANDED:** the fifteen-name floor and the scoped
  `ResourceKind.FsHandle`, `.Buffer`, and `.Mapping` paths are the contract in
  `30-taxonomy §4` and `33 §3.3`, realized at
  `0a94e80dc11c1fab00d6b0b14addb55b0a47192e`. **CURRENT CONTRACT:** this
  row specifies the thirty pre-existing floor members, including the six
  FS/resource additions and their constructor dispositions. The later scoped
  families, State, Console/Char, and Inc3a additions are covered by dedicated
  route cases and
  the exact 64-name inventory in `minimality.md`. This is a conformance
  expectation, not a
  measurement;
  no official conformance-runner result is claimed. **THE GAP:** every
  constructor must retain its recorded parent identity, and equal-shaped or
  same-spelling substitutions must not replace a floor identity.

### surface/modules/nonblocking-outcome-homes-share-one-identity

- promise class: normative compatibility vector.
- spec: `30-taxonomy §4`, `33 §3.3`, and `38 §1.13.4`.
- given: in separate Strict roots, import `Nonblocking`, `Completed`, and
  `WouldBlock` through `Capability.Net.Stream` and
  `Capability.Net.Datagram`. Record the checked IDs and parent IDs for the
  type and both constructors. Also typecheck a client that constructs a
  `Nonblocking Unit` value through one home and consumes it through the
  other. Pair with a local same-shaped outcome family as a distinct-type
  control.
- expect: both homes resolve the same prelude `Nonblocking` ID and the
  same `Completed` and `WouldBlock` constructor IDs, each with parent
  `Nonblocking`. The cross-home value is accepted; the local-family control
  is not accepted as `Nonblocking`. Neither home exposes a second family.
- why: the stream and datagram operations share one checked outcome family;
  same-shaped constructors do not establish shared identity.

### surface/modules/abi-s2-and-rt-clock-floor-types-preserve-identities

- promise class: **normative compatibility vector** — these four floor types,
  their checked identities, and their public/private constructor paths are
  fixed
- spec: `30-taxonomy §4`; `33 §3.3`; `38 §1.14–§1.15`
- given: in a fresh pre-source environment, record the exact `GlobalId` and
  declaration kind of `DirectoryHandle`, `DirectoryProgress`,
  `MonotonicInstant`, and `Deadline`, plus each constructor id and parent.
  Through `elaborate_module_from_roots`,
  `elaborate_module_from_roots_v1`, and rootless `elaborate_file_v1`, use all
  four types without imports:

  ```ken
  fn keep_directory_handle (x : DirectoryHandle) : DirectoryHandle = x

  fn directory_progress_cases (progress : DirectoryProgress) : Bool =
    match progress {
      DirectoryProgress.DirectoryEntries entries ↦ True;
      DirectoryProgress.DirectoryEnd ↦ False
    }

  const instant : MonotonicInstant =
    MonotonicInstant.MkMonotonicInstant 7
  const deadline : Deadline = Deadline.MkDeadline instant
  fn keep_instant (x : MonotonicInstant) : MonotonicInstant = x
  fn keep_deadline (x : Deadline) : Deadline = x
  ```

  In separate clients, pair each qualified public constructor value with an
  otherwise identical use of its bare leaf. Pair each same-name floor type
  declaration with the same declaration under a fresh local type name. Also
  attempt both qualified and bare `PrivateDirectoryHandle` construction; the
  public `keep_directory_handle` use is its positive control. Define a local
  family with bare constructor leaves `DirectoryEntries` and
  `DirectoryEnd` to prove those names are not reserved.
- measured: all four type identities before source loading, each public
  constructor id and parent, private-constructor visibility, and every
  client result.
- claimed: all four types are available at their exact pre-source identities
  with no import. `DirectoryHandle`'s constructor and raw-resource projection
  remain private. `DirectoryProgress` has exactly its two qualified public
  cases. `MonotonicInstant` and `Deadline` use their qualified constructors;
  their bare leaves are not ambient names.
- expect: all qualified clients accept and select the snapshotted identities;
  both bare-leaf clients refuse with `UnboundName` naming the bare
  constructor. Each same-name floor type declaration refuses, while its
  renamed type control accepts. Both private-constructor paths refuse, and
  local constructor spellings accept. Installing these checked floor
  identities allocates no replacement declarations and adds no
  `trusted_base()` entry.
- controls: each qualified public constructor is the positive control for its
  bare-leaf refusal; each renamed local declaration controls its same-name
  floor refusal. The public `DirectoryHandle` type use controls its private
  constructor refusals.
- why: §1.14–§1.15 add these checked floor types and fix their constructor
  visibility. Same-spelled imports, local families, or raw-resource
  projections cannot replace the exact identities selected by the host
  operations.
- staging: post-promotion contract case; do not run against pre-promotion
  main.

### surface/modules/qualified-constructor-in-type-argument

- promise class: **durable invariant** — a qualified constructor in an atomic
  type argument resolves under its canonical parent
- spec: `32 §2–3`, `34 §1.1`, `38 §1.7`
- given: compare two fresh source units. The positive unit is:
  ```ken
  fn keepBuffer (r : Resource ResourceKind.Buffer)
    : Resource ResourceKind.Buffer = r
  const bufferKind : ResourceKind = ResourceKind.Buffer
  const chooseBuffer : ResourceKind = if True then bufferKind else bufferKind
  ```
  The negative unit is:
  ```ken
  const bufferKind : ResourceKind = ResourceKind.Buffer
  fn wrong (r : Resource (if True then bufferKind else bufferKind))
    : Resource (if True then bufferKind else bufferKind) = r
  ```
- expect: the positive unit is accepted. The negative unit is rejected during
  parsing at `if`, where an `atype` is required; `32 §2` adds no general
  expression form to the type-argument grammar.
- why: the positive unit accepts the conditional as a value of `ResourceKind`.
  A focused implementation probe reports `ParseError` with
  `expected a type, found KwIf`; the diagnostic wording is measured, not
  contract-pinned. The negative uses that same expression in type position,
  where it cannot be mistaken for a bare lowercase type variable.

### surface/modules/qualified-type-argument-refuses-another-parent

- promise class: **discriminating** — a same-leaf constructor from another
  family cannot index `Resource`
- spec: `32 §2–3`, `34 §1.1`, `38 §1.7`
- given: in one source unit, declare the checked constructor and value, then
  the function:
  ```ken
  data RivalKind = Buffer
  const rival : RivalKind = RivalKind.Buffer
  fn wrong (r : Resource RivalKind.Buffer)
    : Resource RivalKind.Buffer = r
  ```
- expect: `RivalKind.Buffer` resolves as the constructor with exact parent
  `RivalKind`, and `rival` is well typed. The `wrong` function is rejected by a
  type mismatch: `Resource` requires a `ResourceKind` argument, not a
  `RivalKind` argument. It is not an unresolved-name or parse refusal.
- why: the valid same-leaf constructor is the control. A resolver that selects
  the floor `ResourceKind.Buffer` by leaf spelling would accept the wrong
  `Resource` index and fail this pair.

### surface/modules/module-type-ambiguity-in-type-argument

- promise class: **discriminating** — type-position dual meanings fail closed
- spec: `32 §2–3`, `33 §3.3`, `34 §1.1`
- given: compare three fresh source units. The module-only unit is:
  ```ken
  module Kind { data Buffer = MkBuffer; export Buffer, MkBuffer }
  import Kind
  fn moduleOnly (x : List Kind.Buffer) : List Kind.Buffer = x
  ```
  The type-only unit is:
  ```ken
  module Source { data Kind = Buffer; export Kind, Buffer }
  import Source (Kind)
  data Box (k : Kind) : Type where { MkBox : Box k }
  fn typeOnly (x : Box Kind.Buffer) : Box Kind.Buffer = x
  ```
  The combined unit is:
  ```ken
  module Source { data Kind = Buffer; export Kind, Buffer }
  module Kind { data Buffer = MkBuffer; export Buffer, MkBuffer }
  import Kind
  import Source (Kind)
  fn clash (x : List Kind.Buffer) : List Kind.Buffer = x
  ```
- expect: the module-only and type-only controls are accepted. The combined
  unit rejects with `AmbiguousReference` naming `Kind.Buffer`, before either
  meaning is chosen for the type argument.
- why: the module child type and the constructor path are independently valid.
  The combined arm makes both meanings visible at the same spelling; a parser
  or resolver must not choose the module path by order.

### surface/modules/prelude-protected-name-bindings-and-lookalike-matrix

- promise class: **normative compatibility vector** — the enumerated parent
  and bare constructor names, `Char`, and Pair-family names are protected
  contract values; each collision/renaming pair is a durable relation
- spec: `33 §3.3` (protected-name introduction ban), `39 §2.0`
- given: use a fresh roots-loaded environment for every row. For the six
  newly admitted FS/resource parents, also run the same collision/renaming
  pairs independently in rootless single-file, as specified
  by the route-explicit matrix below. The preceding table
  has twenty-two inductive parent rows: `Auth`, `Bool`, `BufferSpan`,
  `Coproduct`, `CreatePolicy`, `FileError`, `IOError`, `List`, `Nat`, `Option`,
  `ResourceError`, `ResourceKind`, `ExitCode`, `Instant`, `ITree`, `ProcessInput`,
  `Prod`, `ProgramCaps`, `Result`, `TransferCount`, `Unit`, and `Utf8Error`.
  For each parent,
  pair a same-shaped declaration retaining only that protected parent spelling
  with the same declaration changing only the parent to a fresh local name; use
  fresh local constructor names in both arms.
  For each bare constructor in the eleven unscoped families
  (`Auth`: `NoAccess`/`ReadOnly`/`FullAccess`; `Bool`: `True`/`False`;
  `FileError`: `MkFileError`; `List`: `Nil`/`Cons`; `Nat`: `Zero`/`Suc`;
  `Option`: `None`/`Some`; `Result`: `Err`/`Ok`; `Utf8Error`: `InvalidUtf8`;
  `ProcessInput`: `MkProcessInput`; `Prod`: `MkProd`; `Unit`: `MkUnit`),
  use a fresh local parent and rename
  every other constructor. Pair the one-name refusal with the same production
  changing only the target constructor to a fresh local name. In particular:
  - `Unit` parent: `data Unit = LocalMkUnit` rejects; the same production
    `data LocalUnit = LocalMkUnit` accepts.
  - `MkUnit`: `data LocalUnit = MkUnit` rejects; the same production
    `data LocalUnit = LocalMkUnit` accepts.
  - `ProcessInput` parent: `data ProcessInput = LocalMkProcessInput` rejects;
    `data LocalProcessInput = LocalMkProcessInput` accepts.
  - `MkProcessInput`: `data LocalProcessInput = MkProcessInput` rejects;
    `data LocalProcessInput = LocalMkProcessInput` accepts.
  - `Prod` parent: `data Prod = LocalMkProd` rejects;
    `data LocalProd = LocalMkProd` accepts.
  - `MkProd`: `data LocalProd = MkProd` rejects;
    `data LocalProd = LocalMkProd` accepts.
  - `ITree` parent: `data ITree = LocalNode` rejects; the same production
    `data LocalITree = LocalNode` accepts.
  - `IOError` parent: `data IOError = LocalCause` rejects;
    `data LocalIOError = LocalCause` accepts. The independent accepted
    `IOError.NotFound` / refused bare `NotFound` pair below distinguishes
    parent reservation from constructor scoping.
  - `FileError` parent: `data FileError = LocalMkFileError` rejects;
    `data LocalFileError = LocalMkFileError` accepts. Its unscoped constructor
    `MkFileError` refuses in `data LocalFileError = MkFileError`, while the
    same production with `LocalMkFileError` accepts.
  Do not include scoped constructors from `ResourceKind`, `ExitCode`,
  `ProgramCaps`, `Coproduct`, `Instant`, `ITree`, `IOError`, `CreatePolicy`,
  or `ResourceError` in the bare-name
  population; their parent-name rows remain included. For constructor-free
  `Char`, pair `def Char = Int` with `def LocalChar = Int`. For transparent
  `Pair` and its three companion bindings, use the separate matrix in
  `seed-pair-strict-boundary.md`.
- expect: each listed parent and bare-constructor refusal is a hard surface
  error at the binding site; the diagnostic kind is not further specified.
  Every same-production renamed control accepts with a distinct identity and
  correct constructor parentage. `LocalChar` is a distinct checked transparent
  identity. The separate Pair-family rows retain their stated controls.
  Successful positive rows preserve `trusted_base()`.
- why: a generic `expect_err` or one all-names-collide fixture can pass at the
  parser, positivity checker, or wrong binding. Parent-name and constructor-name
  rows vary one name at a time while holding the production fixed. Scoped
  constructor paths are not bare B names, so their names are excluded from the
  bare collision set. `BufferSpan` and `TransferCount` reserve their parents
  without exposing either private constructor. This matrix is bounded to the
  rows named here; it does not claim to cover every member or binding form in B.
- maintenance contract: adding ordinary local declarations outside B without
  colliding with these fixtures preserves every pair. Changing the admitted
  parent roster, bare/scoped status, or constructor visibility requires a
  deliberate `30-taxonomy §4` / `33 §3.3` contract revision and a vector
  update, not a new guessed count or an unnoticed omission.
- **MEASURED (prior root-loading probe):** the tested all-renamed same-shape
  family elaborated under distinct ids; the tested same-spelling floor
  declaration also passed the root loader. The probe did not measure the full
  matrix above. **CLAIMED:** each listed collision rejects at introduction
  while its paired same-production renamed control accepts. The dedicated
  ITree route cases below cover both source-entry forms; the FS/resource
  case below extends the six new parent pairs to default roots and rootless
  loading. **THE GAP:**
  non-inductive floor names `Bottom`, `Equal`, `HostIO`, `Prop`, `Proved`, and
  `Top`, the kernel / built-in vocabulary, and binding forms beyond these
  declarations are outside this case. The separate Pair matrix covers only its
  explicitly listed forms. This case does not discharge the full `33 §3.3`
  binding ban or pin allocator movement.

### surface/modules/fs-resource-scoped-constructors-and-local-lookalikes

- promise class: **normative compatibility vector** — the exact scoped
  constructor inventories, private-constructor exclusions, and admitted
  parent-name boundary belong to the thirty pre-Console/Char floor members
- spec: `30-taxonomy §4` (six newly admitted families), `33 §3.3`
  (scope and protected names), `34 §1.1` (qualified constructor identity)
- given: in each fresh route (roots and rootless single-file), elaborate this
  accepted prefix without a package
  import:

  ```ken
  const qualified_not_found : IOError = IOError.NotFound

  const qualified_policy : CreatePolicy = CreatePolicy.CreateNew

  const qualified_resource : ResourceError = ResourceError.Closed

  fn keep_file (x : FileError) : FileError = x

  fn keep_span (x : BufferSpan) : BufferSpan = x

  fn keep_count (x : TransferCount) : TransferCount = x
  ```

  In each of the two routes (roots and rootless standalone entry), elaborate
  the same accepted prefix in a fresh unit, then
  append only this declaration:

  ```ken
  const bare_not_found : IOError = NotFound
  ```

  The accepted prefix must complete first; the negative is isolated to the
  one removed `IOError.` qualifier, not a missing type, import, or parser
  failure.
- admitted-parent collisions: **in each route separately** (roots and
  rootless single-file), test every row below in
  two fresh source units. Start each with the accepted six-type prefix above.
  Append the rejected `data` in one unit and the renamed `data` in the other.
  Change
  only the parent name between units; retain the fresh constructor spelling.

  | admitted parent | rejected declaration | accepted renamed declaration |
  |---|---|---|
  | `BufferSpan` | `data BufferSpan = LocalSpan` | `data LocalBufferSpan = LocalSpan` |
  | `CreatePolicy` | `data CreatePolicy = LocalPolicy` | `data LocalCreatePolicy = LocalPolicy` |
  | `FileError` | `data FileError = LocalMkFileError` | `data LocalFileError = LocalMkFileError` |
  | `IOError` | `data IOError = LocalCause` | `data LocalIOError = LocalCause` |
  | `ResourceError` | `data ResourceError = LocalResourceCause` | `data LocalResourceError = LocalResourceCause` |
  | `TransferCount` | `data TransferCount = LocalCount` | `data LocalTransferCount = LocalCount` |

  Reject the same-name parent at introduction, after the accepted prefix,
  not at a later reference. The renamed production accepts with a fresh
  checked local parent and constructor, distinct from the recorded floor IDs.
  Each route must establish both observations for **each** of the six rows;
  one roots entrypoint does not stand in for another or for rootless loading.
  The `FileError` family's bare `MkFileError` reservation has its separate
  constructor row in the protected-name matrix above.
- family closure: use the exact 13 `IOError.C`, 4 `CreatePolicy.C`, and 12
  `ResourceError.C` entries of the constructor table in
  `prelude-floor-reuses-exact-types-and-constructors`. For every one of these
  29 `T.C` entries independently, reuse its accepted expression or pattern arm
  from `closed-floor-accepts-arbitrary-global-does-not` in both routes,
  and record the exact checked ID. After the accepted six-type prefix, use two
  additional fresh strict-roots units:

  1. Remove only this occurrence's `T.` qualifier, preserving its arguments,
     type context, and other constructor paths. Bare `C` must refuse at
     surface name resolution. The original qualified arm accepts and resolves
     to its recorded checked ID. The value forms include
     `const bare_policy : CreatePolicy = CreateNew` and
     `const bare_resource : ResourceError = Closed`.
  2. Append `data LocalCase = C`, then
     `const local_case : LocalCase = C`. The name `C` is the **same bare
     leaf**, not a renamed stand-in; `LocalCase` is fresh for this unit.
     After this declaration, use the matching **qualified `T.C` again**
     in its valid typed expression or exhaustive pattern, with the exact
     arguments from the accepted arm. Compare its checked constructor and
     parent IDs against the pre-source `T.C` record. The accepted local
     `C` has a distinct checked ID and the new `LocalCase` parent. Never
     combine different leaves into one unit; a collision in one leaf must
     not hide another's observation. This 29-leaf local-binding matrix runs in
     strict roots; the cross-route bare-use result is pinned by `NotFound` above.

  The nullary policy and resource cases instantiate the strict-roots local
  binding arm as:

  ```ken
  data LocalPolicyCase = CreateNew

  const local_policy : LocalPolicyCase = CreateNew

  const checked_policy_after : CreatePolicy = CreatePolicy.CreateNew
  ```

  ```ken
  data LocalResourceCase = Closed

  const local_resource : LocalResourceCase = Closed

  const checked_resource_after : ResourceError = ResourceError.Closed
  ```

  For `IOError.NotFound` the same arm uses `data LocalCase = NotFound`,
  `const local_case : LocalCase = NotFound`, and a later
  `const checked_after : IOError = IOError.NotFound`. All 29 local-leaf
  acceptances must succeed **in the presence of their qualified checked-ID
  control**. Merely rejecting the bare use as the floor constructor does
  not prove the spelling is unreserved.
- expect: every accepted prefix resolves the six types to their recorded
  pre-source IDs, and its three qualified values to constructors with their
  respective checked parents. Bare `NotFound` rejects at surface name
  resolution **after** the accepted prefix in both routes. Each
  admitted-parent collision rejects at introduction while its paired renamed
  local family accepts in each route. For all 29 scoped leaves, strict roots
  refuse the isolated bare floor use; the same-leaf local constructor accepts
  with a distinct checked parent and ID, and the qualified `T.C` still resolves
  to its original checked ID **after** the local binding. Both routes
  accept the qualified clients; the cross-route unbound-leaf result is pinned
  by the `NotFound` pair. No route changes `trusted_base()` or allocates a
  replacement floor family.
- controls: in each route, the qualified `NotFound` client is the positive
  control for its bare-name refusal. Admitting `IOError` unscoped accepts the
  isolated bare `NotFound` arm and **must redden this case** while the qualified
  positive remains accepted. Reserving **any one** of the 29 bare `C` spellings
  in B rejects that leaf's local `data LocalCase = C` arm at introduction; its
  qualified `T.C` positive and bare floor-use refusal alone would still pass.
  Removing any admitted parent lets its same-name collision arm accept or
  fails the six-type prefix, while its renamed-local control remains valid.
  A parser that rejects every test unit cannot pass the positives.
- privacy boundary: the accepted `keep_span` and `keep_count` functions make
  the two public types nameable. In separate fresh units, reject both
  `PrivateBufferSpan` and `BufferSpan.PrivateBufferSpan` as patterns on a
  `BufferSpan`, with `origin start budget` fields. Likewise reject both
  `PrivateTransferCount` and `TransferCount.PrivateTransferCount` with
  `predecessor remaining` fields on a `TransferCount`. For example, one
  private negative has the otherwise correctly typed pattern:

  ```ken
  fn illegal_span (x : BufferSpan) : BufferSpan =
    match x {
      BufferSpan.PrivateBufferSpan origin start budget ↦ x
    }
  ```

  The bare variant removes only `BufferSpan.`; the TransferCount variants
  use the two recorded fields instead. Reject at surface resolution, not an
  arity mismatch: qualification never widens private constructors. The bare
  `MkFileError` remains the exact checked constructor and is protected as a
  bare name by the parent matrix above.
- maintenance contract: non-trusted additions outside B that preserve the
  six per-run checked parent IDs, each public constructor's scoped path,
  both private families, and unchanged trust keep all pairs green. A
  floor-membership, scope, constructor-visibility or constructor-inventory
  change requires a
  deliberate `30-taxonomy §4` / `33 §3.3` contract revision and vector
  update; do not rebaseline only the failing negative fixture.
- why: the first pair is AC-4's unscoped-`IOError` discriminator, which
  qualified-only positives cannot catch. The parent and local-lookalike
  pairs separate protected types from unreserved scoped leaves. For each scoped
  leaf in strict roots, over-reservation fails its local same-leaf introduction
  even while qualified acceptance and bare floor-use refusal remain green. The
  all-constructor variants keep the per-name rule honest; the private
  pattern rows reject both routes around visibility rather than relying
  on absence from a Rust name table. No official conformance-runner result
  is claimed by stating these cases.

The Console/Char rows implement the `30-taxonomy §4` source-availability
contract for `ConsoleStream` and `eqChar`. They cover
`elaborate_module_from_roots` and `elaborate_module_from_roots_v1`, plus
`elaborate_file_v1`, `elaborate_ken_md_file_v1`,
`elaborate_decl`, literate example fences, and inline REPL submissions. Roots
require explicit imports for package homes; import-omission pairs run through
all roots entrypoints. Rootless entries
refuse bare home uses and external imports at the import module path. The
added Inc3a cases below cover the scoped ConsoleOp family and direct-tree
operations in their specified routes. The CLI-root arm remains covered across
non-catalog `check`, `run`, and `native-build`; the write-shadow arm imports the
other four Console/Char homes plus `host_program`, and uses the local `write`
declaration. No row adds trust or
duplicates a checked definition.

### surface/modules/console-stream-checked-family-and-char-comparator

- promise class: **normative compatibility vector** — the original checked
  carrier and comparator identities survive surface admission
- spec: `30-taxonomy §4`; `33 §3.3`; `34 §1.1`; `36 §1`
- given: in three fresh units, elaborate the following through
  `elaborate_module_from_roots`, `elaborate_module_from_roots_v1`,
  and rootless `elaborate_file_v1`, respectively:

  ```ken
  fn keep_stream (stream : ConsoleStream) : ConsoleStream = stream
  const input : ConsoleStream = ConsoleStream.Stdin
  const output : ConsoleStream = ConsoleStream.Stdout
  const errors : ConsoleStream = ConsoleStream.Stderr
  const same : Bool = eqChar 65 65
  ```

- expect: each route accepts with `ConsoleStream` selecting the pre-source
  checked `Stream` family ID, each qualified constructor retaining its own
  original ID and that family as parent, and `eqChar` selecting Char's
  registered checked comparator ID. `trusted_base()` is identical before
  and after. The carrier's native artifact symbol remains `Stream`, not a
  second family or rewritten native role.
- controls: independently remove either newly admitted floor member; its
  same-name declaration refusal below must turn into acceptance or the
  corresponding checked-reference row above must reject. Keeping one
  other member green does not certify the removed member.

### surface/modules/console-stream-floor-and-unreserved-case-pairs

- promise class: **durable discriminator** — checked parents are reserved,
  scoped case leaves and the generic `Stream` spelling are not reserved
- spec: `30-taxonomy §4`; `33 §3.3`; `34 §1.1`
- given: in separate fresh units in both routes, compare the protected
  names `ConsoleStream` and `eqChar` with their accepted one-name controls:
  `const ConsoleStream : Nat = Zero` and `const eqChar : Nat = Zero` against
  `const LocalStream : Nat = Zero` and `const local_char_eq : Nat = Zero`.
  In separate fresh units for each route, for each leaf `C` of `Stdin`,
  `Stdout`, and `Stderr`, compare `const value : ConsoleStream = C` with the
  accepting same-leaf local control `data LocalCase = C`, followed by
  `const local : LocalCase = C` and
  `const still_checked : ConsoleStream = ConsoleStream.C`.
  Independently declare `data Stream = MkStream` in each route.
- expect: in both routes, both admitted-name declarations reject at
  introduction and their unrelated local controls accept. Each bare scoped
  constructor use refuses at surface resolution, each same-leaf local
  constructor accepts with a different parent and ID, and the qualified checked
  case still resolves after the local declaration. The local `Stream` accepts
  in each route without replacing the ConsoleStream family. No row allocates a
  replacement floor identity or adds trust.
- controls: in each route, erroneously reserving any bare case makes its
  same-leaf local control reject while the qualified positive still passes.
  Adding `Stream` to the floor makes its local-family acceptance reject in each
  route; this is independent of the `ConsoleStream` reservation control.

### surface/modules/inc3a-console-op-and-direct-tree-floor-vocabulary

- promise class: **normative compatibility vector** — the direct Console
  signature, response family, and generic tree operations keep their exact
  checked identities and scoped paths
- spec: `30-taxonomy §4`; `33 §3.3`; `36 §2.1`, §2.2, §2.3, §4.5.7;
  `38 §1.12`
- given: in each of two fresh routes (roots and the rootless single-file
  entry), use no imports and elaborate:

  ```ken
  fn console_operation_cases (op : ConsoleOp) : Bool =
    match op {
      ConsoleOp.Read stream limit ↦ True;
      ConsoleOp.Write stream bytes ↦ False;
      ConsoleOp.Flush stream ↦ True;
      ConsoleOp.IsTerminal stream ↦ False
    }

  fn read_response
      (reply : console_resp (ConsoleOp.Read ConsoleStream.Stdin 1))
    : Result IOError ReadResult = reply

  fn write_response
      (reply : console_resp
        (ConsoleOp.Write ConsoleStream.Stdout b""))
    : Result IOError Unit = reply

  fn flush_response
      (reply : console_resp (ConsoleOp.Flush ConsoleStream.Stdout))
    : Result IOError Unit = reply

  fn terminal_response
      (reply : console_resp (ConsoleOp.IsTerminal ConsoleStream.Stdout))
    : Bool = reply

  fn sequence_tree
      (tree : ITree Nat (λ _. Unit) Nat)
      (continuation : Nat → ITree Nat (λ _. Unit) Nat)
    : ITree Nat (λ _. Unit) Nat =
    itree_bind Nat (λ _. Unit) Nat Nat tree continuation

  theorem sequence_ret
      (value : Nat) (next : Nat → ITree Nat (λ _. Unit) Nat)
    : Equal (ITree Nat (λ _. Unit) Nat)
        (itree_bind Nat (λ _. Unit) Nat Nat
          (ITree.Ret Nat (λ _. Unit) Nat value) next)
        (next value) = Refl

  theorem sequence_vis
      (op : Nat)
      (continuation : Unit → ITree Nat (λ _. Unit) Nat)
      (next : Nat → ITree Nat (λ _. Unit) Nat)
    : Equal (ITree Nat (λ _. Unit) Nat)
        (itree_bind Nat (λ _. Unit) Nat Nat
          (ITree.Vis Nat (λ _. Unit) Nat op continuation) next)
        (ITree.Vis Nat (λ _. Unit) Nat op
          (λ reply. itree_bind Nat (λ _. Unit) Nat Nat
            (continuation reply) next)) = Refl

  fn coproduct_get_response
      (reply : resp_coproduct (StateOp Bool) ConsoleOp
        (resp_state Bool) console_resp
        (Coproduct.InL (StateOp Bool) ConsoleOp (StateOp.Get)))
    : Bool = reply

  fn coproduct_write_response
      (reply : resp_coproduct (StateOp Bool) ConsoleOp
        (resp_state Bool) console_resp
        (Coproduct.InR (StateOp Bool) ConsoleOp
          (ConsoleOp.Write ConsoleStream.Stdout b"")))
    : Result IOError Unit = reply
  ```

  In each route, snapshot the checked identity of `ConsoleOp` and its four
  constructors, `console_resp`, `itree_bind`, and `resp_coproduct`. For each
  Console constructor `C`, in each route, declare a fresh local family with a
  same-named constructor and the same fields, then use both `LocalC.C` and
  `ConsoleOp.C`. These are twelve preserved-same-kind controls. In each of
  the two routes, pair each qualified constructor value with the same
  fully applied bare value, changing only the `ConsoleOp.` qualifier. Use
  `Read ConsoleStream.Stdin 1`, `Write ConsoleStream.Stdout b""`,
  `Flush ConsoleStream.Stdout`, and `IsTerminal ConsoleStream.Stdout` for the
  four pairs. The twelve local same-kind controls use these fields:

  | Constructor | Local family fields |
  |---|---|
  | `Read` | `ConsoleStream`, `Int` |
  | `Write` | `ConsoleStream`, `Bytes` |
  | `Flush` | `ConsoleStream` |
  | `IsTerminal` | `ConsoleStream` |

  For each table row and each route, use two separate fresh source units:
  one contains only the collision declaration, and the other contains only
  its renamed local control. No unit combines multiple collisions.

  | Floor name | Collision declaration | Accepted renamed control |
  |---|---|---|
  | `ConsoleOp` | `data ConsoleOp = LocalCase` | `data LocalConsoleOp = LocalCase` |
  | `console_resp` | `fn console_resp (n : Nat) : Type = Unit` | `fn local_console_resp (n : Nat) : Type = Unit` |
  | `itree_bind` | `fn itree_bind (n : Nat) : Nat = n` | `fn local_itree_bind (n : Nat) : Nat = n` |
  | `resp_coproduct` | `fn resp_coproduct (n : Nat) : Type = Unit` | `fn local_resp_coproduct (n : Nat) : Type = Unit` |

  In each route, pair the accepted `itree_bind` application with a fresh
  source that changes only that callee to bare `bind`; the latter has no local
  binding or import. In a separate unit in each route, declare
  `fn bind (n : Nat) : Nat = n` as an accepted same-spelling local control.
- measured: each route's exact resolved `GlobalId`, including the references
  in the checked type annotations; each constructor parent; all four
  `console_resp` result types; the `resp_coproduct` reductions for State and
  Console; the two `itree_bind` definitional equations; and each paired verdict.
- claimed: the four `ConsoleOp` paths are the complete scoped family and
  reduce to `Result IOError ReadResult`, `Result IOError Unit`,
  `Result IOError Unit`, and `Bool`. `itree_bind` is the floor spelling for
  the captured sequencing identity, with the specified Ret- and Vis-leaf
  graft equations. `resp_coproduct` is the exact checked coproduct response
  operation. Bare `bind` is unbound in every route, but remains a legal user
  declaration; it is never an ambient alias for `itree_bind`.
- the gap: a constructor-name match alone does not prove parent identity or
  the dependent response. The result-typed functions and same-kind local
  controls expose those distinctions independently.
- expect: every qualified client accepts in both routes and resolves the
  snapshotted IDs. Each local constructor keeps a distinct parent while the
  qualified `ConsoleOp.C` still resolves to the original parent and ID. Each
  same-name declaration for `ConsoleOp`, `console_resp`, `itree_bind`, and
  `resp_coproduct` refuses at binding introduction in both routes; its
  renamed local control accepts. The `sequence_ret` and `sequence_vis`
  equalities accept `Refl`. In each route, bare-constructor and bare-`bind`
  clients refuse with `UnboundName`; their qualified and local-name controls
  accept. No route aliases `bind` to the captured `itree_bind` identity. None
  of the floor admissions changes `trusted_base()`.
- controls: each qualified `ConsoleOp.C` is the positive for its bare-name
  refusal. Each local same-kind constructor is an accepted control for its
  paired qualified identity; each renamed operation binding controls its
  same-name floor collision. Each imported or floor operation is independently
  exercised; the State and Console response functions distinguish both
  `resp_coproduct` summands.
- why: the floor is not a type-name alias. Constructor paths, dependent
  response reductions, and source protection are separate contract axes.
- evidence boundary: these are expected fixture outcomes, not an execution
  report; no official conformance-runner result is claimed.

### surface/modules/inc3a-state-direct-operations-retain-checked-ids

- promise class: **normative compatibility vector** — the three public State
  operations retain their exact identities and declared-tree signatures
- spec: `30-taxonomy §4`; `33 §3.3`; `36 §2.1`, §2.4, §4.2,
  §4.5.2–§4.5.3, §4.5.7
- given: in each of two fresh routes (roots and the rootless single-file
  entry), use no imports and elaborate:

  ```ken
  fn state_get_probe (s : Type) (f : Type) (rf : f → Type)
      (unit : Unit)
    : ITree (Coproduct (StateOp s) f)
        (resp_coproduct (StateOp s) f (resp_state s) rf) s =
    state_get s f rf unit

  fn state_put_probe (s : Type) (f : Type) (rf : f → Type)
      (value : s)
    : ITree (Coproduct (StateOp s) f)
        (resp_coproduct (StateOp s) f (resp_state s) rf) Unit =
    state_put s f rf value

  fn run_state_probe (s : Type) (f : Type) (rf : f → Type) (a : Type)
      (initial : s)
      (tree : ITree (Coproduct (StateOp s) f)
        (resp_coproduct (StateOp s) f (resp_state s) rf) a)
    : ITree f rf (Pair a s) =
    run_state s f rf a initial tree
  ```

  The two builders use §4.5.2's checked declared-tree calls: `s`, `f`,
  `rf`, and the value argument are explicit, and each result carrier is
  the stated coproduct tree. The wrappers are pure `fn`s that construct
  tree values; they do not assert the unresolved `visits [State s]`
  spelling or rely on an implicit single-State-to-coproduct lift.
  `run_state_probe` separately consumes a tree already composed over
  State and `f`, as §4.5.3 specifies; it supplies `s`, `f`, `rf`, and
  `a` explicitly to `run_state` before the initial state and tree.

  Snapshot each operation's pre-source `GlobalId`. In separate fresh units
  for both routes, compare these one-name collision pairs:

  | Floor name | Collision arm | Renamed control |
  |---|---|---|
  | `state_get` | `const state_get : Nat = Zero` | `const local_state_get : Nat = Zero` |
  | `state_put` | `const state_put : Nat = Zero` | `const local_state_put : Nat = Zero` |
  | `run_state` | `const run_state : Nat = Zero` | `const local_run_state : Nat = Zero` |

  Also submit `fn get (n : Nat) : Nat = n` and
  `fn put (n : Nat) : Nat = n` in separate units in both routes. These
  local declarations remain legal; no bare-use meaning for either spelling is
  asserted.
- measured: each unimported operation reference's resolved `GlobalId`, its
  contract-matched tree type, and every same-name/local-name verdict.
- claimed: `state_get` and `state_put` are source-nameable at their exact
  floor identities with §4.5.2's explicit-argument coproduct-tree result
  types; `run_state` is source-nameable at its exact floor identity and
  consumes the specified State-plus-`f` tree. Its result type uses
  `Pair a s` in result/state order. Bare `get` and `put` are not protected
  by these operations.
- the gap: an unbound-name refusal could come from an unrelated type error.
  The first two result types match the checked declared-tree signatures, and
  the `run_state` input is already composed as §4.5.3 specifies. The
  one-name local binding control isolates protected-name behavior.
- expect: both routes accept the typed operations and resolve each
  captured ID. Each same-name floor binding refuses at introduction and its
  renamed local control accepts. The local `get` and `put` declarations accept
  in every route. No bare-use meaning for either spelling is asserted; no
  import, trust entry, or replacement identity is introduced.
- controls: the two declared-tree source-call probes and the typed
  `run_state_probe` are positive controls for their corresponding binding
  collisions. The `get` and `put` declarations control that those bare
  spellings remain unreserved.
- why: the source API names are the floor; `State` is an effect label, not a
  second checked carrier type. The declared-tree signatures exercise the
  source-call contract directly; no implicit lift or unresolved row syntax
  is needed.
- evidence boundary: these are specified source/type expectations, not
  execution results or a reduction test for the State fold. No official
  conformance-runner result is claimed.

### surface/modules/console-char-package-homes-export-original-ids

- promise class: **durable provider-edge invariant** — a home export and a
  client import select checked identities rather than mutable spellings
- spec: `30-taxonomy §4`; `33 §3.2`–§3.3; `36 §1`; `37 §5`
- given: one roots-loaded `Capability.Console.Text` file exports
  `IO, write, print_line`, and another roots-loaded
  `Core.Classes.LawfulClasses` file exports `charToInt, leqChar`. The
  Clients through `elaborate_module_from_roots` and
  `elaborate_module_from_roots_v1` each have these selective imports and
  this complete body:

  ```ken
  import Capability.Console.Text (IO, write, print_line)
  import Core.Classes.LawfulClasses (charToInt, leqChar)
  proc write_probe (payload : Bytes) : IO (Result IOError Unit) visits [Console] =
    write ConsoleStream.Stdout payload
  proc line_probe (message : String) : IO Unit visits [Console] =
    print_line message
  const char_code_probe : Int = charToInt 65
  const char_order_probe : Bool = leqChar 65 66
  ```

  Repeat each imported roots client after an unrelated checked declaration
  has taken over flat `globals["write"]` with a fresh ID. For every roots
  entrypoint, make five fresh variants of this complete client: omit exactly
  one selected name from its provider import in each variant and retain
  the other four names. Also test a non-home roots-loaded file with only the
  qualified `import Capability.Console.Text` and no selective `IO` import; it
  attempts `export IO`. For rootless `elaborate_file_v1`, use the same
  four declarations without imports; separately add an external import of
  `Capability.Console.Text` to that rootless source.
- expect: all roots clients accept and every occurrence of the five imported
  names selects its exact original pre-source ID, with no added trust. The
  imported `write` still selects its original ID, not the replacement
  flat-global ID. Each one-name omission rejects with `UnboundName` naming
  exactly the omitted import in every roots entrypoint.
  The non-home `export IO` rejects with `UnboundName(IO)` before interface
  admission. The rootless `elaborate_file_v1` body rejects at its first
  unimported home name; adding the external import rejects with `UnboundName`
  at the `Capability.Console.Text` module path.
- controls: each all-imported roots client is the accepted control for its
  five one-import-omitted variants. The rooted import is
  the positive control for rootless dependency refusal. Deleting any
  compiler-owned home grant makes that home's ordinary export and the
  corresponding roots-client import reject. A same-name local declaration
  inside a home must refuse as ambiguous instead of replacing the exported
  identity.

### surface/modules/literate-home-imports-require-roots

- promise class: **durable provider-edge invariant** — literate fences resolve
  home identities only through imports in their completed module scope
- spec: `30-taxonomy §4`; `31` literate fence roles; `33 §3.3`
- given: under a selected catalog root, create separate `.ken.md` modules for
  a single `ken` fence and a single `ken example` fence. Each fence contains
  this complete source with the two explicit provider imports:

  ```ken
  import Capability.Console.Text (IO, write, print_line)
  import Core.Classes.LawfulClasses (charToInt, leqChar)
  proc write_probe (payload : Bytes) : IO (Result IOError Unit) visits [Console] =
    write ConsoleStream.Stdout payload
  proc line_probe (message : String) : IO Unit visits [Console] =
    print_line message
  const char_code_probe : Int = charToInt 65
  const char_order_probe : Bool = leqChar 65 66
  ```

  In each fence role, make five fresh variants, each omitting exactly one
  selected name from its provider import and retaining the other four names
  and the complete body. Also run the no-import body through rootless
  `elaborate_ken_md_file_v1`, and run a separate rootless fence with an
  external `Capability.Console.Text` import.
- measured: the five imported identities in each accepted roots-loaded fence;
  each one-name omission; and both rootless outcomes.
- claimed: both fence roles elaborate in the completed imported module scope.
  A missing home import does not resolve through a flat global, and a rootless
  fence cannot import a catalog home.
- expect: both imported fence roles accept and resolve all five names to their
  original pre-source IDs. Each omission refuses with `UnboundName` naming its
  omitted name. The rootless no-import fence refuses at the first unbound home
  use; the external-import fence refuses with `UnboundName` at the module path
  `Capability.Console.Text`.
- controls: each imported fence is the positive control for its five
  same-body omissions. The two fence roles are measured independently. The
  root-loaded import is the control for rootless catalog-home refusal.

### surface/modules/home-names-in-declaration-and-repl-entries

- promise class: **durable source-entry invariant** — declaration and REPL
  entries do not obtain package names from implementation globals
- spec: `30-taxonomy §4`; `33 §3.3`
- given: submit each of the four declarations below separately to
  `elaborate_decl`, using a fresh prelude environment and no imports. Each
  declaration is also exercised in a roots-enabled REPL session. The accepted
  session processes the two provider imports before the four source lines.
  Separately submit the standalone expression `charToInt 65` in a fresh
  prelude-only expression scope; the roots-loaded import client above is its
  accepted control. The accepted REPL session uses:

  ```ken
  import Capability.Console.Text (IO, write, print_line)
  import Core.Classes.LawfulClasses (charToInt, leqChar)
  ```

  ```ken
  proc write_probe (payload : Bytes) : IO (Result IOError Unit) visits [Console] = write ConsoleStream.Stdout payload
  proc line_probe (message : String) : IO Unit visits [Console] = print_line message
  const char_code_probe : Int = charToInt 65
  const char_order_probe : Bool = leqChar 65 66
  ```

  In fresh REPL sessions, also omit each of the five imports in turn and
  retain the declaration that uses that name, with all other imports fixed.
  The roots-loaded client in `console-char-package-homes-export-original-ids`
  is the provider-edge positive control for direct `elaborate_decl`.
- measured: the no-import `elaborate_decl` and standalone-expression
  outcomes; the imported REPL identities; and each one-import REPL omission.
- claimed: a fresh prelude-only declaration cannot name a package home. A
  REPL scope with an explicit provider import resolves that exact identity,
  while removing only that import makes the selected name unbound.
- expect: each direct declaration refuses at its first unimported home name;
  the standalone expression refuses with `UnboundName(charToInt)`. The
  imported REPL session accepts and resolves all five names to their
  original pre-source IDs. Each omission refuses with `UnboundName` naming
  only its omitted name. The direct-declaration refusals do not stand in for
  the import-and-use positive control.
- controls: the roots-loaded provider client is the positive control for the
  declaration and expression refusals. Each imported REPL session is the positive
  control for its one-name omission; the other provider imports remain fixed.

### surface/modules/cli-imported-root-exact-id-resolution-report

- promise class: **normative compatibility vector** — each CLI route reports
  exact checked pre-source identity, not merely a compatible spelling
- spec: `30-taxonomy §4`; `30-intrinsic-ledger`; `33 §3.3`; `37 §5`;
  `70 §1.4`
- given: place the accepted root below in a standalone `.ken` file under the
  repository root, outside `catalog/packages`. Its source path selects the
  repository's closed `catalog/packages` root as in
  `isolated-file-discovers-catalog-root-from-source-path`; no catalog module
  path is assigned. Invoke it separately with `ken check`, `ken run`, and
  `ken native-build`, using
  `--resolution-report=<new-path>` immediately after the subcommand. Supply an
  explicit resource profile for native-build. Read each route's own
  `ken.resolution/v1` report file.

  Accepted root:

  ```ken
  program capabilities FS ReadOnly

  import Capability.Console.Text (IO, write, print_line)
  import Core.Classes.LawfulClasses (charToInt, leqChar)
  import Capability.Process.Exit
  import Capability.Process.Exit (host_program)

  proc write_probe (payload : Bytes) : IO (Result IOError Unit) visits [Console] =
    write ConsoleStream.Stdout payload

  const char_code_probe : Int = charToInt 65

  const char_order_probe : Bool = leqChar 65 66

  proc main
        (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
      : HostIO ReadOnly ExitCode
      visits [Console] =
    host_program ReadOnly (print_line "probe")
  ```

  For each of the five Console/Char names, make a fresh roots-loaded variant
  that removes only that name from its provider import and retains the source
  body. Make one more variant omitting only the selective `host_program`
  import while retaining `import Capability.Process.Exit`. Run every imported
  and omitted-import variant through all three CLI routes with
  a fresh report path. Also run the original body through the rootless CLI
  entry with no imports, and run a rootless variant with
  `import Capability.Console.Text (IO)`, each with its own report path. Place
  both under the no-root fixture from
  `isolated-file-discovers-catalog-root-from-source-path`; use its controlled
  working-directory arms for all three CLI routes.

- expect: all three accepted-root invocations accept. Each one-import
  omission, including the separate `host_program` omission, refuses with
  `UnboundName` naming its omitted home name, and the report destination
  remains absent. The rootless no-import CLI source refuses
  at its first unbound home use; the rootless explicit import refuses with
  `UnboundName` at the `Capability.Console.Text` module path and creates no
  report. The reports have
  `route` values `check`, `run`, and `native-build`, respectively; each has
  `module` set to JSON `null`. In each report, `write_probe` references
  pre-source `IO` and `write`, `main` references pre-source `print_line`,
  `char_code_probe` references pre-source `charToInt`, and `char_order_probe`
  references
  pre-source `leqChar`. Documents are byte-identical across routes
  except for the `route` field. No `GlobalId` number appears. Each invocation's
  stdout, stderr and status are identical with and without the flag; without it
  no report is created.
- controls: the all-imported closed-root entry is the positive control for
  each home-import omission. An existing report path refuses creation without
  overwriting it; every elaboration failure leaves no partial report file.

### surface/modules/cli-write-shadow-report-uses-home-imports-and-floor-tree

- promise class: **normative compatibility vector** — a same-spelled source
  declaration changes only its own resolution class in the root report
- spec: `30-taxonomy §4`; `30-intrinsic-ledger`; `33 §3.3`; `36 §2.1`;
  `37 §5`; `38 §1.12`; `70 §1.4`
- given: run the accepted imported root from
  `cli-imported-root-exact-id-resolution-report` with `ken check`, `ken run`, and
  `ken native-build`. For a second standalone `.ken` file under the same
  repository root, outside `catalog/packages`, keep imports for
  `IO`, `print_line`, `charToInt`, `leqChar`, and `host_program`, retaining
  `import Capability.Process.Exit` while omitting only the `write` import,
  and insert the following source declaration before the unchanged
  `write_probe` and `main` declarations:

  ```ken
  proc write (stream : ConsoleStream) (payload : Bytes)
      : IO (Result IOError Unit) visits [Console] =
    ITree.Vis ConsoleOp console_resp (Result IOError Unit)
      (ConsoleOp.Write stream payload)
      (λ reply. ITree.Ret ConsoleOp console_resp (Result IOError Unit) reply)
  ```

  This local tree does not call the shadowed `write`. Run that entry through
  the same three CLI routes, for six invocations total. Give
  each invocation a fresh `--resolution-report=<new-path>` immediately after
  the subcommand and supply the explicit native-build resource profile. Read
  each route's `ken.resolution/v1` report.
- measured: acceptance and report contents for all six invocations; the
  `write_probe` reference class; and the classes of the four other Console/Char
  home identities. In the shadow
  input, also measure the report classes of references to `IO`, `ITree.Vis`,
  `ITree.Ret`, `ConsoleOp.Write`,
  `console_resp`, `Result`, `IOError`, and `Unit`.
- claimed: both roots accept in all three routes. In the baseline, `write_probe`
  uses pre-source `write`; in the shadow, it uses source-declared `write`. The
  `IO`, `print_line`, `charToInt`, and `leqChar` remain classified as
  `pre-source`. The shadow body's floor references receive
  that same classification; exact identities are asserted by the direct-source
  and home cases, not by a report that omits numeric `GlobalId`s.
- the gap: the shadow needs a correctly typed `IO (Result IOError Unit)` value
  without referring to `write`. The checked `ConsoleOp`, `console_resp`, and
  fully applied `ITree.Vis`/`ITree.Ret` constructors form the source-visible
  Console tree.
- expect: all six invocations accept and produce complete reports with
  `module` set to JSON `null`. Each configuration's three documents agree
  except for the `route` field. In the shadow reports, `write_probe` is
  `source-declared`; `IO`, `print_line`, `charToInt`, and `leqChar` remain
  `pre-source`. The report classifies the listed floor
  references as `pre-source`. No
  numeric `GlobalId` appears, and no failed elaboration leaves
  a partial report.
- controls: the unchanged root's three accepted reports are the positive
  controls for the shadow variant. In each shadow route, the source body and
  `write_probe` stay fixed; only the local `write` declaration is added.
  Removing a required floor identity makes the shadow input fail rather than
  turning the missing name into a package import.
- why: the final floor admits the exact response and constructor identities
  needed to construct the tree. A guessed `Axiom`, an unrelated free name, or
  an import from a catalog root cannot stand in for the source-level control.
- evidence boundary: the six expected invocations are specified, not executed
  by this CV contribution. No official conformance-runner, CI, publication, or
  landing result is claimed.

### surface/modules/catalog-resolution-report-lists-entry-root-only

- promise class: **durable invariant** — catalog reports identify the entry
  root, classify imported references, and omit checked-fence declarations
- spec: `70 §1.4`
- given: in a fresh fixture catalog, write `catalog/packages/Dependency.ken.md`
  with a `ken` fence containing `pub const value : Bool = True`. Write
  `catalog/packages/Entry.ken.md` as:

  ````markdown
  # Entry

  ```ken
  import Dependency
  const answer : Bool = Dependency.value
  ```

  ```ken example
  const example : Bool = True
  ```
  ````

  From the fixture root, run:

  ```text
  ken check --resolution-report=<new-path> catalog/packages/Entry.ken.md
  ```

  Read the complete report. In a separate fresh copy of the same catalog,
  change only the example-fence body to
  `const example : Bool = missing_value`; run the same command with a different
  new report path.
- expect: the valid entry accepts with a complete report whose `module` is
  `Entry`. The `declarations` array contains exactly the entry-root declaration
  `answer`; it contains neither imported `Dependency.value` nor checked-fence
  `example`. The `answer` row classifies `Dependency.value` as imported with
  module `Dependency` and declaration `value`. The invalid-fence control rejects
  during source checking because `missing_value` is unresolved; the controlled
  failure leaves no report file.
- controls: the valid example fence is the accepted control for the invalid
  fence; the imported value is its accepted control for report attribution.
  Changing only the example body ensures a rejected control reaches fence
  checking rather than failing earlier in the entry or dependency.
- why: the report is built from the catalog entry's own root results, although
  the check route also elaborates its checked fences and loads imports. This
  case distinguishes those populations and pins the imported identity class
  without asserting implementation text or global IDs.

### surface/modules/catalog-resolution-report-complete-schema-and-order

- promise class: **durable invariant** — the complete report has the specified
  schema, reference classes, and deterministic ordering
- spec: `33 §3.1`; `33 §3.3`; `70 §1.4`
- given: in a fresh fixture catalog, write `catalog/packages/Dependency.ken.md`:

  ````markdown
  # Dependency

  ```ken
  pub const imported_a : Bool = True
  pub const imported_z : Bool = False
  pub const choose :
    Bool -> Bool -> Bool -> Bool -> Bool -> Bool -> Bool -> Bool -> Bool =
    λa. λb. λc. λd. λe. λf. λg. λh. a
  ```
  ````

  Write `catalog/packages/Entry.ken.md`:

  ````markdown
  # Entry

  ```ken
  import Dependency
  const local_a : Bool = True
  const local_z : Bool = local_a
  const answer : Bool =
    Dependency.choose local_a local_z local_a
      Dependency.imported_a Dependency.imported_z
      Dependency.imported_a True False
  ```
  ````

  From the fixture root, run `ken check` with
  `--resolution-report=<new-path>` immediately after the subcommand. Repeat
  from a byte-identical fresh fixture with a different new report path.
- expect: each report is one compact UTF-8 JSON document on one line followed
  by a newline. Its required top-level keys are `schema`, `route`, `module`,
  and `declarations`, in that order, with values `ken.resolution/v1`,
  `check`, `Entry`, and the root route's declaration results. Each declaration
  item has the required keys `declaration` and `references`, in that order.
  The root entries are `local_a`, `local_z`, and `answer` in declaration-result
  order; no imported declaration is a root entry. Do not reject unknown
  additive optional fields. `local_a` has the pre-source references `Bool` and
  `True`; `local_z` has pre-source `Bool` followed by source-declared `local_a`.
  `answer` has pre-source `Bool`, `False`, and `True` in bytewise name order,
  then imported `Dependency.choose`, `Dependency.imported_a`, and
  `Dependency.imported_z` in bytewise module/declaration order, followed by
  source-declared `local_a` and `local_z` in bytewise declaration order. Each
  reference has the fields and values for its class specified by §1.4. Do not
  pin member-key order within a reference object. Repeated uses of `local_a`
  and `imported_a` occur once in their respective reference arrays. No raw
  `GlobalId` number appears. The two reports are byte-identical.
- why: the fixture reaches all three identity classes in one declaration and
  distinguishes array sorting and deduplication from the report's complete
  ordered outer shape.

### surface/modules/isolated-root-owned-postulates-report-source-declared

- promise class: **durable invariant** — a root's checked opaque identities
  retain their source owner on every isolated CLI route
- spec: `33 §3.2` (isolated source path and discovered root);
  `70 §1.4` (checked-identity ownership and complete report)
- given: use a project root `R` with the checked in-repo catalog at
  `R/catalog/packages`. Place the standalone source at `R/app/Entry.ken`,
  outside `catalog/packages`, so its source path discovers `R`.
  Do not hand-feed exports or insert a root flag. Use one identical
  program for `ken check`, `ken run` and `ken native-build`, with the
  ordinary Console and Exit imports needed by its accepted `main`:

  ```ken
  program capabilities FS ReadOnly
  import Capability.Console.Text (print_line)
  import Capability.Process.Exit (host_program)

  theorem assumed : Equal Nat Zero (Suc Zero) = Axiom
  axiom assumed_named : Equal Nat Zero (Suc Zero)
  fn constrained (n : Nat) : Nat ensures Equal Nat result Zero = n
  theorem proved : Equal Nat Zero Zero = Proved
  prove deferred : Equal Nat (Suc Zero) Zero

  proc main
        (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
      : HostIO ReadOnly ExitCode
      visits [Console] =
    host_program ReadOnly (print_line "probe")
  ```

  Invoke all three routes with a fresh
  `--resolution-report=<new-path>` immediately after the subcommand;
  supply the resource profile to `native-build`. Run the same accepted
  source on each route without the report option as the route control.
  Read each complete `ken.resolution/v1` document, not the source text
  or a reconstructed identity map.
- expect: the three flagged and three unflagged CLI invocations
  return status 0; the `constrained.ensures` and `deferred.prove`
  obligations remain open/`unknown`, not proved. For each report,
  `module` is JSON `null` and the `route` field names the
  invoking route. Each of the `assumed`, `assumed_named` and
  `constrained` root rows has a `references` entry
  `{"class":"source-declared","declaration":"<same-root-name>"}`:
  substitute the respective row's declaration name, not a shared
  label. The `axiom` root is a row of its own; neither `= Axiom` nor
  the open `ensures` hole adds an extra root row. The `proved` and
  `deferred` rows have no `source-declared` opaque entry. No report
  contains an unattributed checked identity or a raw numeric ID.
  Each flagged route's ordinary stdout, stderr and status agree with
  its unflagged control; only the flagged route creates its complete
  report. Native-build success here means its source/preparation
  succeeds, not that a produced native artifact was executed.
- why: three independently introduced opaque identities reach the
  checked-identity ownership classifier; classifying by source spelling
  alone or attributing only the explicit `axiom` would miss two of
  them. The `Proved` theorem and `prove` declaration hold the same
  route and report mechanism live without laundering every root into
  `source-declared`. The case reuses the established report schema
  and route controls above; it does not repin their unrelated imported
  identity inventory.
- evidence boundary: this is the expected oracle, not an official
  conformance-runner result or a CI/landing claim.

### surface/modules/resolution-report-option-token-boundaries

- promise class: **durable invariant** — only one leading equals-form token is
  consumed as the report option
- spec: `70 §1.4`
- given: in an isolated directory, create a valid standalone source containing
  `const answer : Bool = True` at the literal path `--resolution-report`; also
  create an identical source at `ordinary.ken`. Invoke (a)
  `ken check --resolution-report`; (b)
  `ken check ordinary.ken --resolution-report=<misplaced-path>`; and (c) create
  a valid source at literal path `--resolution-report=decoy.ken`; ensure
  `decoy.ken` does not exist, then invoke
  `ken check --resolution-report=<first-path> --resolution-report=decoy.ken`.
  Use fresh report destinations.
- expect: (a) accepts as an ordinary source-file check and creates no report.
  In (b), `ordinary.ken` is accepted as the source, and `<misplaced-path>` is
  not created as a report. Do not pin diagnostic text.
  In (c), only the first token is removed as the report option. The literal
  `--resolution-report=decoy.ken` is the source path, a complete report is
  written to `<first-path>`, and no separate `decoy.ken` report is created.
  The report is written to the named file, not stdout or stderr.
- controls: `ken check ordinary.ken` accepts, establishing the ordinary-check
  result for the valid bare-token path in (a).
- why: the valid bare-token path distinguishes ordinary positional acceptance
  from a parser that consumes the token and errors before report creation. The
  accepted ordinary source in (b) likewise rejects a parser that consumes the
  misplaced token and errors before report creation; no diagnostic text is
  frozen.

### surface/modules/catalog-resolution-report-source-constructor-reference

- promise class: **durable invariant** — a root-owned constructor reference
  carries the constructor field required by the report schema
- spec: `34 §1`; `34 §1.1`; `70 §1.4`
- given: in a fresh fixture catalog, write `catalog/packages/Entry.ken.md`:

  ````markdown
  # Entry

  ```ken
  data LocalChoice = Chosen
  const selected : LocalChoice = LocalChoice.Chosen
  ```
  ````

  From the fixture root, run `ken check` with
  `--resolution-report=<new-path>` immediately after the subcommand.
- expect: the entry accepts with a complete report. In the `selected` row's
  `references` array, the family reference is source-declared with
  `declaration` equal to `LocalChoice`. A distinct source-declared constructor
  reference also has `declaration` equal to `LocalChoice` and includes the
  required `constructor` field. Do not pin member-key order or the constructor
  field's value.
- controls: the same entry accepts under `ken check` without the report option.
- why: `Chosen` is a constructor of a family declared in the entry root, so this
  exercises the schema's constructor-specific field without relying on an
  imported or pre-source constructor.

### surface/modules/resolution-report-failure-labels

- promise class: **durable invariant** — report-file failures retain their
  assigned CLI cause identities
- spec: `70 §1.1`; `70 §1.2`; `70 §1.4`
- given: (a) invoke `ken check --resolution-report= <valid-source>`; (b)
  invoke `ken check --resolution-report=<existing-path> <missing-source>`,
  where `<existing-path>` contains sentinel bytes; (c) invoke
  `ken check --resolution-report=<new-path> <valid-source>` with a controlled
  filesystem fixture that refuses creation; (d) repeat the command in (c) with
  a fixture that permits creation but returns an error on report write; (e)
  repeat (d) with a fixture that returns an error on report flush.
- expect: (a)–(c) return status 1 with the code assigned to ledger label
  `cli.resolution_report_create` in domain C. In (b), creation fails before
  the missing source is read and the existing bytes are unchanged. In (d) and
  (e), the controlled failure returns status 1 with the code assigned to
  `cli.resolution_report_write` in domain C. No empty or partial report file
  remains after (c)–(e). Do not pin message text or numeric code
  independently of the active ledger assignment.
- controls: a fresh destination with the missing source reaches the source
  failure rather than `cli.resolution_report_create` and leaves no partial
  report. The same valid source with a healthy filesystem produces a complete
  report.
- why: these controls distinguish failure before source reading from failure
  after report-file creation, and pin the two cause labels rather than generic
  refusal or non-overwrite alone.

The ITree cases below implement the source-resolution slice of
`LANG-PRELUDE-FLOOR-ITREE` AC-1. Qualified constructors, protected type names,
bare-constructor refusals, and same-name local controls use the same rule in
roots-loaded and rootless single-file entries. Bare
`Ret` and `Vis` are outside B: without a source binding or import they refuse,
and local declarations may bind those spellings in every route.

### surface/modules/itree-qualified-constructors-resolve-to-checked-family

- promise class: **normative compatibility vector** — the floor family and its
  scoped constructors retain their checked identities
- spec: `30-taxonomy §4`; `31 §2`; `32 §1`; `33 §2`/§3.3;
  `34 §1.1`; `36 §2.1`/§2.4
- given: in each fresh route — roots-loaded and rootless single-file —
  elaborate:

  ```ken
  record Effect {
    op : Type, resp : op → Type
  }

  const nat_unit_effect : Effect = {op = Nat, resp = λop.Unit}

  fn ret_witness_for (e : Effect) : ITree e.op e.resp Nat = ITree.Ret e.op e.resp Nat Zero

  fn vis_witness_for
        (e : Effect) (op : e.op) (k : e.resp op → ITree e.op e.resp Nat)
      : ITree e.op e.resp Nat =
    ITree.Vis e.op e.resp Nat op k

  fn inspect (e : Effect) (tree : ITree e.op e.resp Nat) : Nat =
    match tree {
      ITree.Ret value ↦ value;
      ITree.Vis op k ↦ Zero
    }

  const ret_witness = ret_witness_for nat_unit_effect

  const vis_witness =
    vis_witness_for nat_unit_effect Zero (λresponse. ret_witness_for nat_unit_effect)

  const inspected_ret = inspect nat_unit_effect ret_witness

  const inspected_vis = inspect nat_unit_effect vis_witness
  ```

- expect: every route accepts. `nat_unit_effect` is an `Effect` value with
  `op = Nat` and `resp _ = Unit`. Both witnesses have the specified
  `ITree e.op e.resp Nat` carrier. The `ITree` type references the exact checked
  pre-source family identity; `ITree.Ret` and `ITree.Vis` resolve to their
  exact checked constructor identities and retain `ITree` as parent.
- why: the local `Effect` record supplies a source-visible signature without
  a floor entry; lowercase `op` and `resp` fields make its projections
  well-formed. Each qualified path is reached through ordinary source typing,
  not a spelling-only inventory. The two constructor witnesses distinguish
  the complete scoped family; bare-name behavior has separate rows below.

### surface/modules/itree-source-name-is-protected-in-all-routes

- promise class: **discriminating** — protected ITree bindings refuse while
  same-production fresh names remain available
- spec: `33 §3.3` (B binding ban); `30-taxonomy §4` (ITree member)
- given: in separate fresh roots-loaded and rootless single-file runs,
  compare each refusal with its one-token control:

  | binding position | refusal source | accepted control |
  |---|---|---|
  | data parent | `data ITree = LocalNode` | `data LocalITree = LocalNode` |
  | data constructor | `data LocalHolder = ITree` | `data LocalHolder = LocalITree` |

  Each row is a separate source unit in each route.
- expect: both protected-name forms refuse at their binding site; each
  one-name control accepts. The refusal does not replace the checked floor
  `ITree` identity. No diagnostic class beyond a hard surface error is pinned.
- why: the controls preserve the data production and change only the spelling
  in B. The two rows distinguish a protected type declaration from a protected
  constructor binding. This case does not cover every binding form in §33 §3.3.

### surface/modules/itree-bare-ret-refuses-all-source-routes

- promise class: **discriminating** — bare `Ret` is not a floor reference
- spec: `33 §3.3`; `36 §2.1`
- given: start with the `ret_witness_for` fixture in
  `itree-qualified-constructors-resolve-to-checked-family`; remove only the
  `ITree.` qualifier from its `Ret` constructor path and run each of the three
  source routes.
- expect: reject at surface name resolution because bare `Ret` is not in scope.
  Do not pin a diagnostic variant or payload.
- why: the otherwise identical qualified fixture accepts in each route. This
  row tests the bare `Ret` lookup independently of `Vis`.

### surface/modules/itree-bare-vis-refuses-all-source-routes

- promise class: **discriminating** — bare `Vis` is not a floor reference
- spec: `33 §3.3`; `36 §2.1`
- given: start with the `vis_witness_for` fixture in
  `itree-qualified-constructors-resolve-to-checked-family`; remove only the
  `ITree.` qualifier from its outer `Vis` path and run each of the three
  source routes.
- expect: reject at surface name resolution because bare `Vis` is not in scope.
  Do not pin a diagnostic variant or payload.
- why: the otherwise identical qualified fixture accepts in each route. This
  row tests the bare `Vis` lookup independently of `Ret`.

### surface/modules/bare-ret-is-bindable-source-constructor-in-all-source-routes

- promise class: **durable invariant** — freed `Ret` remains bindable by source
- spec: `33 §3.3` (scoped ITree family); `36 §2.1`
- given: in fresh roots-loaded and rootless single-file runs, elaborate
  `data LocalRet = Ret`.
- expect: each route accepts and records `Ret` as a constructor of the new
  `LocalRet` family, distinct from checked `ITree.Ret`.
- why: this same-spelling source declaration is the positive control for the
  bare `Ret` refusal on every route.

### surface/modules/bare-vis-is-bindable-source-constructor-in-all-source-routes

- promise class: **durable invariant** — freed `Vis` remains bindable by source
- spec: `33 §3.3` (scoped ITree family); `36 §2.1`
- given: in fresh roots-loaded and rootless single-file runs, elaborate
  `data LocalVis = Vis`.
- expect: each route accepts and records `Vis` as a constructor of the new
  `LocalVis` family, distinct from checked `ITree.Vis`.
- why: this same-spelling source declaration is the positive control for the
  bare `Vis` refusal on every route.

### surface/modules/ord-nat-class-owner-and-reexport-use-one-dictionary

- promise class: **durable invariant** — one canonical dictionary and one
  defining provenance
- spec: `33 §4.3`, `§5.3`, `§5.5.1`; `39 §6.1`;
  `50-stdlib/51 §7`
- given: strict-load the realized `Core.Classes.LawfulClasses` and
  `Data.Numeric.Nat.Order` units. Record the kernel-origin floor `Nat` id and the
  `Ord_instance_Nat` dictionary declared by `LawfulClasses`. Exercise implicit
  `where Ord Nat` once through the class package's public surface and once
  through `Order`'s reader-facing re-export/admission surface.
- expect: the instance record's head is the exact floor `Nat`; both use
  sites select the same dictionary `GlobalId`; successful-resolution provenance
  names `Core.Classes.LawfulClasses`; and the environment contains one
  `(Ord, Nat)` structure entry. Loading/re-exporting `Order` adds no second
  dictionary. The one instance is transparent and kernel-rechecked, adding zero
  `trusted_base()` entries.
- why: selection and provenance are asserted structurally, not inferred from a
  generated name or export text. A build that redeclares the instance in
  `Order`, keys it on a same-shaped family, or rewrites provenance fails at
  least one independent assertion.
- **MEASURED:** both public routes select one id whose registered head and
  defining package are fixed. **CLAIMED:** re-export carries rather than owns or
  duplicates `Ord Nat`. **THE GAP:** §5.5.1 carry must be the route that grants
  the second use; the fixture supplies no direct admission of a second provider.

### surface/modules/prelude-head-does-not-transfer-orphan-ownership

- promise class: **durable invariant** — compiler-installed floor availability
  creates no orphan exception
- spec: `33 §4.3`/`§5.3`, `39 §6.1`
- given: use a minimal structure class `FloorOrder a` with one identity
  operation so the ordinary class/instance production is reached without the
  full `Ord` proof payload. Controlled roots place
  `instance FloorOrder Nat` (a) in the module that defines `FloorOrder`, and
  (b) in an unrelated module that only imports/re-exports `FloorOrder` and sees
  ambient `Nat`. A third control changes only the head to a `LocalNat` data
  family defined beside the instance.
- expect: (a) accepts by the class-owner arm; (b) rejects specifically with
  `OrphanInstance { class = FloorOrder, head_type = Nat }` before registration;
  and (c) accepts by the head-owner arm under a distinct `(FloorOrder,
  LocalNat)` key. Re-exporting either name in (b) does not change its verdict.
- why: the three loci exercise both lawful orphan arms and the forbidden middle
  from the same production. The actual `Ord Nat` positive is separately pinned
  above, so this smaller fixture isolates the general owner predicate rather
  than hand-feeding the desired dictionary.
- **MEASURED:** declaration locus alone selects class-owner accept, unrelated
  reject, and local-head accept. **CLAIMED:** the prelude floor and re-export do
  not transfer head ownership. **THE GAP:** `FloorOrder` stands for the generic
  orphan rule, while the preceding actual-package case binds that rule to
  `Ord Nat`.

## D3. Root, source-path, and lazy-discovery boundaries

The valid anchor for this matrix is
`cross-file-import-resolves-through-single-root-list`: one root, entry `A`, one
unique `A.ken.md` source leaf, and a real `A → B` dependency. The rows below
modify only the named root/path axis. They do not choose precedence among
multiple roots.

### surface/modules/root-and-source-leaf-refusal-matrix

- spec: `33 §3.2` (one-root source-world round and strict path bijection),
  `39 §2.0` steps 1-2
- given: apply these mutations independently to the valid anchor:

  | row | root/path mutation |
  |---|---|
  | zero-root | pass `roots = []` with entry `A` |
  | two-root | pass `[r1, r2]`, with a valid byte-identical `A` leaf in both |
  | invalid-component | pass entry `A.lower`, whose lowercase component is not a module component |
  | no-leaf | pass entry `Missing`, with no corresponding source leaf |
  | dual-extension | add byte-identical valid `A.ken` beside `A.ken.md` |
  | leaf-directory | add directory `A/` beside the valid `A.ken.md` leaf |

- expect: the unchanged anchor accepts. Each mutation rejects at the surface
  before any declaration from the offending entry is admitted. Zero-root and
  two-root reject at root cardinality without probing for precedence.
  Invalid-component rejects path validation; no-leaf rejects source lookup;
  dual-extension and leaf-directory reject the corresponding non-unique source
  identity. The spec locks these concepts and phases, not diagnostic strings,
  so exact messages are not part of the oracle.
- why: the accepted anchor proves the loader, source syntax, and file contents
  are otherwise viable. Each row isolates one guard. Picking the first root,
  preferring `.ken` over `.ken.md`, treating a path as both leaf and directory,
  normalizing a lowercase component, or falling through after no leaf makes its
  row accept or reach the wrong phase.

### surface/modules/isolated-file-discovers-catalog-root-from-source-path

- promise class: **durable invariant** — a standalone source's own
  nearest qualifying ancestor selects its one catalog root, not the
  process directory or a default machine root
- spec: `33 §3.2` (isolated source-path ancestor discovery; no-root
  behavior), `39 §2.0` (strict isolated loader entry)
- fixture: create `C` under a fresh isolated temporary location.
  Before running either no-root control, verify that neither `C`
  nor **any ancestor of `C` through the filesystem root** has a
  `catalog/packages` directory. Do not place `C` beneath an existing
  catalog checkout. Its descendant
  `R/catalog/packages/SourceChoice.ken` contains
  `pub const marker : Bool = False`. The *nearer* qualifying ancestor
  of the source, `R/app`, has its own
  `R/app/catalog/packages/SourceChoice.ken` containing:

  ```ken
  pub const marker : Bool = True
  ```

  Place `R/app/sub/Entry.ken` with the unchanged body:

  ```ken
  import SourceChoice
  theorem marker_true : Equal Bool SourceChoice.marker True = Proved
  ```

  From working directory `C`, invoke `ken check R/app/sub/Entry.ken`
  using that **relative** source spelling. From sibling directory
  `C/outside`, which has no `catalog/packages`, invoke
  `ken check ../R/app/sub/Entry.ken`, containing a literal `..`
  component. Do not pass a root flag or environment override. For a
  no-root control, copy `Entry.ken` byte-identically to
  `C/no-root/app/sub/Entry.ken`; from working directory `C/R` invoke
  `ken check ../no-root/app/sub/Entry.ken`. Also check a separate
  `C/no-root/app/sub/Local.ken` containing only
  `const local : Bool = True`.
- expect: both spellings of the source under `R` accept, and its
  `marker_true` checks using **the nearer**
  `R/app/catalog/packages/SourceChoice.ken`, not the outer
  `R/catalog/packages/SourceChoice.ken` whose `marker` is `False`.
  The byte-identical source copied under `no-root` rejects with
  `UnboundName` naming the `SourceChoice` module path in its `import`,
  before `marker_true` is admitted; no machine/cwd catalog root is
  used. The no-import `Local.ken` accepts without a discovered root.
  In every accepted arm the CLI uses source-path-selected root resolution;
  neither spelling changes module identity or the resulting theorem.
- why: the same import and independent theorem value are reached
  from a relative path and a path containing `..`, with the process
  directory outside `R` on the second arm. The contradictory
  `SourceChoice` providers make nearest-source-ancestor selection
  observable: a loader choosing the outer root reaches the wrong
  value and refuses the otherwise-valid theorem. A loader using the
  process directory, or interpreting the `..` spelling as a different
  source, fails an acceptance arm. Conversely the no-root source
  invoked **from inside** `R` must refuse at its
  import, so a cwd-root fallback cannot satisfy all arms. The
  no-import control distinguishes missing-root dependency refusal
  from a blanket rejection of standalone files. The fixture pins
  source-root discovery only; it does not choose precedence among
  simultaneously supplied catalog roots or duplicate the existing
  `A → B` cycle and one-root-list tests.
- evidence boundary: these are conformance expectations, not an
  official runner or CI observation.

### surface/modules/unimported-poison-is-lazy-imported-poison-rejects

- spec: `33 §3.2` (lazy edge discovery), `39 §2.0` steps 1-2
- fixture: retain the accepted `A → B` root from
  `cross-file-import-resolves-through-single-root-list`. Add an otherwise
  unrelated module `Z` with both `Z.ken` and `Z.ken.md` present and
  byte-identical, so resolving `Z` has the dual-extension surface error from
  the preceding matrix.
- expect: with `A.ken.md` unchanged and no edge to `Z`, elaborating entry `A`
  accepts; the poison is not inspected. Add only `import Z` to `A` and the same
  run rejects at `Z`'s dual-extension source-identity gate. It does not accept,
  report a later name error, or admit `A` first.
- why: a pure successful result cannot reveal an eager scan, so the inert
  poisoned sibling is the structural discriminator. An eager tree walk rejects
  both arms; a loader that never follows imports accepts or misattributes the
  second; only entry-rooted lazy discovery produces accept then reject when the
  sole edge is added.

## D4. Catalog-entry front-end reachability

### surface/modules/catalog-root-entry-check-drives-real-loader

- spec: `39 §2.0` (catalog-root-addressed front ends use the source loader),
  `33 §3.2` (entry-rooted cross-file graph)
- given: reuse the exact root, `A.ken.md`, and `B.ken.md` from
  `cross-file-import-resolves-through-single-root-list`, but invoke the public
  front-end operation that checks module `A` as an entry addressed through that
  catalog root. Supply only the root and entry identity; do not pre-load `B`,
  hand-feed exports, or pass `A` as an isolated file. The concrete CLI/API
  token spelling is `(oracle)` because the spec locks the addressing mode and
  behavior, not a command-line flag.
- expect: the front end accepts and `A`'s reference resolves to `B.value`
  through the same loader contract as the direct N2 harness. Deleting or
  bypassing catalog-root loader routing makes this fixture reject with `B`
  unbound and therefore fails the case. **RED UNTIL the catalog-entry front-end
  route lands:** an isolated-file checker is not a partial pass.
- why: the direct roots-loader case proves the producer works when called; this
  case proves the public catalog-addressed consumer actually calls it. The
  input contains no second route by which `B.value` can appear. The adjacent
  poison pair separately prevents an eager whole-tree scan from satisfying
  reachability by accident.

## D5. Existing module properties retained by reference

This fold does not restate the existing module substrate:

- canonical provider identity and no replacement `GlobalId` remain pinned by
  `import-spellings-resolve-to-one-binding` and
  `../declarations/seed-namespace-export.md`;
- active-stack cycle rejection remains pinned by
  `import-cycle-rejected-naming-closed-path`;
- the flat append-only `Σ` and identical `trusted_base()` delta remain pinned by
  `module-elaborates-to-identical-flat-sigma` and
  `../taxonomy/minimality.md`.

The new cases compose with those homes. A passing strict-scope, path, or
front-end row never substitutes for identity, cycle, or trust-root evidence,
and those existing cases do not substitute for the new boundary flips above.

For pin design, these are the explicit measured/claimed seams. “Measured” here
names what the completed case observes; it does not claim a red-until arm is
already built.

| case group | MEASURED by the case | CLAIMED | THE GAP closed by |
|---|---|---|---|
| suffix | two separate suffixes accept; their combination rejects | suffix alternatives are exclusive | same provider and two independently reaching controls |
| `pub` | eligible `pub` accepts; each named insertion rejects | eligibility is declaration-specific | unmodified production control per row; fixity row gated |
| caller import | adding only the dependency's own import flips its verdict | a dependency cannot borrow caller imports | caller and provider sources otherwise fixed |
| dependency import | adding only the caller's own import flips its verdict | dependency imports do not leak back | dependency source byte-identical |
| floor/global | the thirty pre-existing identities resolve to their recorded IDs; source-visible parent-derived constructors accept; bare ambient and `Empty` reject; explicit import accepts | this vector covers the original subset, not the entire current 64-name roster | actual primitive uses, exact ids/parentage, six FS/resource additions and their constructor scopes, scoped `Coproduct`/`Instant`/`ITree`, bare `MkUnit`/`MkFileError`, definitionally equal ambient type, imported control; ConsoleStream, eqChar, and the Nonblocking home-identity pair have dedicated cases |
| current floor inventory | the signature traversal and internal-provision set close to 64 exact identities, with parent-derived constructor inventory | the current floor is 8 signature plus 56 internal-provision identities and adds no trust; the five host/account types are internally provisioned, and `Nonblocking` still re-exports one identity from the Stream and Datagram homes | `../taxonomy/minimality.md` holds the exact roster; its carried measurements remain historical and no official runner is claimed |
| RT-FS-SET-TIMES and CHANGE-OWNER names | `FileTime` is the exact scoped floor identity with three qualified cases; `FileOperation.OpSetTimes` and `FileOperation.OpChangeOwner` extend its complete family; both timestamp setters and both ownership setters import from `Capability.Filesystem.Authority` | all four setters are H homes, not new floor identities; the 64-name floor and 15-case operation family remain closed | `seed-strict-package-homes.md` pins each explicit import and `taxonomy/minimality.md` pins the exact floor membership and constructor closure |
| Inc3a direct-tree vocabulary | roots-loaded and rootless entry resolve ConsoleOp's four cases, response reductions, itree_bind and resp_coproduct; bare bind is unbound on every route | the scoped families and operation names are the source contract; bare constructors and bind each have same-route positive controls | same-route qualified positives, local-family controls, and captured itree_bind identity; no ambient `bind` alias is claimed |
| State direct operations | two routes use typed state_get, state_put, and run_state references; each protected operation has a collision control and local get/put declarations remain legal | the three checked operation IDs are source-nameable; this case does not claim fold execution | exact typed direct-tree signatures and separate same-name/local-name pairs |
| Inc3a package homes | each of 26 ordinary H names has its own import/omission pair; eight FixedWidth conversions have separate range vectors | the target home set is 98: 81 base rows minus 17 retired FileOperation rows plus 34 additions | `seed-strict-package-homes.md` covers the exact new names and ranges; the counts are normative targets, not test-run measurements |
| root/path | valid anchor accepts; each one-axis mutation rejects at its guard | root and source identities fail closed | one valid loader input plus independent matrix rows |
| laziness | inert poison accepts; adding its sole edge rejects at the poison | discovery follows only entry-rooted edges | identical poisoned tree in both arms |
| front end | root-addressed entry resolves its otherwise unavailable dependency | catalog entry reaches the roots loader | only root and entry supplied; direct-loader producer control separate |

## D6. One owning unit per exact module path

### surface/modules/foreign-inline-path-owner-clashes-in-both-orders

- spec: `33 §3.1` (one owner per exact qualified module path), `33 §3.2`
  (file-path identity), `39 §2.0` (loaded file-unit scopes)
- fixture: with one catalog root, file `P.ken` declares
  `pub const file_only : Nat = Zero`. An independent in-memory unit declares
  `module P { pub const inline_only : Nat = Suc Zero }`. These names are
  deliberately disjoint. In fresh elaboration runs, (a) load file `P` and
  then elaborate the in-memory unit; (b) elaborate the in-memory unit and
  then load file `P`. Record the checked declarations and public interfaces
  after the first successful unit, before the second is attempted.
- expect: the first unit succeeds in each run. The second rejects with the
  **`ModuleOwnerClash` surface diagnostic** naming exact path `P` and both
  owning units, at inline declaration in (a) or file load in (b). The
  checked environment and public interfaces after rejection equal the
  snapshot before the second unit: no `P.inline_only` in (a), no
  `P.file_only` in (b), and no second interface entry. A duplicate-member
  diagnostic, client-lookup failure, parser error, or kernel rejection does
  not satisfy either arm.
- controls: after file `P` alone, an independent in-memory unit declaring
  `module R { pub const other : Nat = Suc Zero }` accepts. Separately, after
  file `P` alone, `module P.Q { pub const child : Nat = Suc Zero }` accepts:
  `P.ken` did not declare `P.Q`, so the strict child is a distinct exact
  path with its own owner. Neither control changes `P.file_only`'s checked
  identity or the file's public interface.
- discriminator: both rejection arms reach the owner gate **without any
  shared member name**, so a per-name duplicate check cannot pass. The `R`
  control rules out blanket inline refusal; the `P.Q` control rules out a
  prefix-based ownership check. A mutable-global last-writer implementation
  accepts the second unit and fails both rejection arms. Assert the checked
  environment and interface snapshots, not only the verdict, so an error
  reported after installing the second unit also fails. **RED UNTIL the
  Language owner gate lands**; no kernel or `trusted_base()` change is needed.

## E. Source-world program/package admission (N4; RED UNTIL LANE B)

These fixtures use packages delivered from source through the N2 loader. This
describes their delivery form, not ADR 0014's boundary-less “source package.”
A package path is the defining-package identity reported by the oracle.
`import` remains the ordinary-name channel; `admits` is independently the
instance channel. The class and head declarations named below are ordinary
valid §5 declarations, and every non-collision provider satisfies the existing
orphan rule before the N4 gate is exercised.

For each successful dictionary lookup, the harness records the resolved
dictionary `GlobalId`, canonical `(class, head)` key, and defining package. The
literal harness field names are not pinned. Where N4 locks diagnostic
provenance, the harness inspects structured package paths and the canonical key;
matching only rendered prose is insufficient. Every case in this section is
**RED UNTIL N4 LANE B** unless stated otherwise.

### surface/modules/two-explicit-admits-resolve-ambient-with-provenance

- spec: ADR 0014 MRES-4/MRES-4c; WP N4 AC2 (source-world admission and
  provenance)
- fixture: package `P`, delivered from source, defines class `Render`, head
  `PItem`, and the sole canonical `instance Render PItem`. Package `Q`, also
  delivered from source, defines head `QItem`; its instance unit explicitly
  writes `import P (Render)` before declaring the sole canonical
  `instance Render QItem`. This is the only inter-package edge, **`Q → P`**;
  `P` has no edge to `Q`. Together with the program-to-provider imports below,
  the complete ordinary import graph is acyclic. The program unit is:

  ```ken
  program
  admits P, Q

  import P (Render, PItem)
  import Q (QItem)
  ```

  Two ordinary declarations in that unit independently require
  `Render PItem` and `Render QItem`, forcing both real instance-search paths.
- expect: **accepted**. Both lookups are ambient—no per-use instance import is
  present—and return the unique canonical dictionary. The first lookup records
  `defining_package = P`; the second records `defining_package = Q`. Their
  `GlobalId`s are distinct and both provenance fields are present.
- why: this is the admitted success anchor. Removing `Q` from only the
  `admits` line must not silently keep the second success merely because
  `import Q` makes `QItem` nameable. Conversely, removing `import Q` may make
  the name unavailable but does not change which instances the boundary admits.

### surface/modules/transitive-coherence-does-not-grant-direct-dispatch

- spec: ADR 0014 MRES-4c (coherence set versus direct-use set); WP N4 AC2
- fixture: package `Q` defines the sole canonical `instance QMark QItem`.
  Package `P` is also delivered from source, declares its own boundary, and has
  this anonymous package file:

  ```ken
  package
  admits Q
  ```

  One of `P`'s units explicitly writes `import Q (QMark, QItem)` and dispatches
  that instance. This is the only provider edge, **`P → Q`**; `Q` has no edge
  to `P`. Together with the program unit's import below, the complete ordinary
  import graph is acyclic and `Q` is genuinely transitive from the program's
  admitted root.

  The program admits only `P`, while its own unit imports the ordinary names
  from `Q` and directly dispatches `QMark QItem`:

  ```ken
  program
  admits P

  import Q (QMark, QItem)
  ```

- expect: **rejected** at instance dispatch with the specific
  `UnadmittedInstance` variant carrying
  `defining_package = Q` and `instance = (QMark, QItem)`. `Q` is nevertheless
  present in the full coherence closure through `P`; the diagnostic is not
  `UnboundName`, `MissingInstance`, `OrphanInstance`, or an overlap error.
- why: this is the two-set discriminator. A buggy gate keyed on the transitive
  coherence closure accepts; a buggy coherence pass filtered to the explicit
  root never observes `Q`. The correct implementation observes `Q` for total
  coherence but rejects the program unit's direct dispatch because `Q` is not
  in the explicit root. As the controlled accept arm, changing only the program
  line to `admits P, Q` accepts and records `defining_package = Q`.

### surface/modules/single-package-self-admits-without-program

- spec: ADR 0014 MRES-4b and package extension; WP N4 AC2
- fixture: one package `Solo`, delivered from source, contains class `SoloMark`,
  head `SoloItem`, its valid canonical instance, and an ordinary declaration
  that dispatches `SoloMark SoloItem`. There is **no program file**, no synthetic
  `admits Solo`, and no second instance-providing package in the source graph.
- expect: **accepted**. The lookup returns the canonical dictionary with
  `defining_package = Solo`; absence of a program header is not an error.
- why: this pins zero-ceremony self-admission. An implementation that requires a
  program for every build rejects; one that disables admission checking
  globally cannot also satisfy the transitive-unadmitted reject above.

### surface/modules/intra-package-duplicate-canonical-rejected

- spec: ADR 0014 MRES-4/MRES-4f (source coherence by construction still
  retains intra-package overlap); `33 §5.3`/`§5.5`
- fixture: one package `P` owns both structure class `Render` and head `PItem`.
  In the same owning module, two declaration sites each define
  `instance Render PItem`; each declaration separately satisfies the orphan
  predicate. An anonymous `package` boundary contains the module, with no
  inter-package import edge.
- expect: the first canonical instance registers; the second rejects at the
  existing `OverlappingInstances` gate for `(Render, PItem)`, carrying both
  declaration spans. Both declarations are in package `P`; no later dispatch or
  import order chooses one silently.
- why: this is the source-constructible §5.5 control after MRES-4f. It reaches
  registration without `UnboundName`, `ImportCycle`, or `OrphanInstance`, then
  flips on only the second same-key declaration. Admission does not replace the
  intra-package overlap gate.

### surface/modules/cross-package-overlap-attempt-is-import-cycle

- spec: ADR 0014 MRES-4f; `33 §3.2` (N2 cycle gate), `§5.3`
- fixture: module `P.Class` owns structure class `Render`; module `R.Head` owns
  head `RItem`. `P.Class` imports `R.Head` to name `RItem` for its candidate,
  while `R.Head` imports `P.Class` to name `Render` for its candidate. The
  harness designates `P.Class` as the entry unit. Both packages are listed by
  the anonymous program boundary, but the ordinary source graph necessarily is
  **`P.Class → R.Head → P.Class`**.
- expect: **rejected upstream** with the specific `ImportCycle` diagnostic and
  closed payload `P.Class → R.Head → P.Class`. Neither candidate registers, so
  the source run does not emit `OverlappingInstances` or a both-package
  collision diagnostic.
- why: this positively asserts MRES-4f's constructive guarantee. The two legal
  orphan loci force opposite import edges; deleting either edge changes the
  failure to `UnboundName`, and accepting both edges would violate N2. Thus at
  most one package can legally define a `(class, head-constructor)` key in one
  acyclic source graph.

### surface/modules/admission-does-not-waive-orphan-rejection

- spec: ADR 0014 MRES-4 (admission composes with orphan and overlap);
  `33 §5.3`
- fixture: the program explicitly admits package `Bad`, but `Bad` declares
  `instance Render RItem` in module `Bad.Orphan`, which owns neither name.
  `Bad.Orphan` explicitly imports `P.Class` for `Render` and `R.Head` for
  `RItem`: edges **`Bad.Orphan → P.Class`** and
  **`Bad.Orphan → R.Head`**. Neither owner imports `Bad.Orphan`, so the complete
  ordinary import graph is acyclic and both names resolve before the orphan
  check. The control relocates the declaration to the module owning `RItem` and
  leaves the program's `admits Bad` line unchanged.
- expect: the first arm rejects at declaration with the specific
  `OrphanInstance` variant and its class/head/declaration provenance; it never
  becomes a registered candidate. The relocated control passes the orphan gate
  and is eligible for registration. It makes no claim that later direct-use
  admission succeeds, because the relocated declaration is not defined by
  package `Bad`.
- why: admission is additive, not a replacement coherence policy. The pair
  changes the declaration locus after the class and head have resolved. The
  explicit one-way edges disconfirm an earlier `UnboundName` or `ImportCycle`;
  an implementation treating `admits` as permission to register an orphan
  flips the wrong arm to registration.

### surface/modules/boundary-headers-are-anonymous

- spec: ADR 0014 MRES-4e/MRES-4a; WP N4 AC2
- fixture: parse two controlled pairs with the same following `admits` section:
  bare `program` versus `program App`, and bare `package` versus `package Lib`.
  No arm contains or implies an entry-point declaration.
- expect: each bare header reaches its `admits` list. `program App` rejects with
  the specific `ParseError` variant at `App`; `package Lib` rejects with
  `ParseError` at `Lib`, both before package lookup, admission, or instance
  search. Neither `App` nor `Lib` becomes an identity or provenance label.
- why: the only identity is the file/package path and the header's presence is
  the role marker. A parser accepting documentary names creates a second,
  divergent identity source. The bare controls disconfirm a parser that simply
  rejects both new keywords.

## F. Compiled-manifest collision (RED UNTIL PACKAGE-MANAGER ROUND)

This forward oracle is normative but **not live in N4 Lane B**. Unlike the
source cases, independently compiled manifests meet at an admission boundary
without sharing one N2 import graph; MRES-4f's source-cycle theorem therefore
does not preclude a genuine cross-package collision here.

### surface/modules/compiled-manifest-collision-names-both-packages

- spec: ADR 0014 MRES-4c/MRES-4f and PKG-3
- fixture: independently compiled package manifests for `P` and `R` each commit
  a canonical structure instance under the same `(Render, RItem)` key. A parent
  boundary admits both manifests and performs PKG-3 cross-boundary coherence
  re-checking. No source import edge connects the two already-compiled packages.
- expect: **rejected** at manifest admission with the canonical-instance
  collision diagnostic carrying key `(Render, RItem)` and both
  `defining_package = P` and `defining_package = R`. Neither manifest order nor
  parent import order may choose a winner. **RED UNTIL the compiled-manifest /
  package-manager round:** N4 Lane B has no manifest input and cannot run this
  oracle.
- why: this is the genuine home of both-package collision provenance. A
  package manager that trusts internal commitments but omits PKG-3's
  cross-boundary re-check silently composes two canonical dictionaries and
  fails this case. The kernel's later dictionary re-check cannot restore
  coherence, so this remains a required package-manager diagnostic.

## G. Program-header capability manifest (I-4 §C)

These fixtures extend N4's anonymous `program` boundary with the capability
manifest settled by the I-4 ruling. The selected source spelling is
`capabilities`, with one family and authority per item:
`capabilities FS FullAccess`. It declares source-owned authority and does not
suggest an external grant counterparty; it is also distinct from
expression-level `requires`. The grammar and spec artifact remain the authority
for the production.

The `admits` and `capabilities` clauses share a header but not a namespace or
reader.
The former supplies package paths to the instance-admission gate; the latter
supplies effect-family authorities to the runner's capability mint. Harness
field names for the two manifest projections are not pinned, but their values,
separation, and consumers are.

I-4 §D lands the source parser, boundary AST, loader projection, and separate
reader seams. I-4 §B is not landed on this seed's base. Each gate below names
the remaining reachability precondition. A harness that directly constructs a
boundary record, inserts a capability into an `ElabEnv`, or calls the raw I-3
producer does not satisfy any gate.

The I-4 §C RESHAPE keeps `readFile` authority-polymorphic and `writeFile`
monomorphic at `FullAccess`. Both wrappers consume opaque capabilities minted from
the parsed header. Ken source has no public `Cap` constructor and no raw
callable `attenuate` or `revoke`. The directory-bracket pair (`38 §1.14.3`)
is the only source-visible producer of a scoped child, passed only to its body;
the raw management actions remain runner/host-internal (`62 §3`/`§4`).

### surface/modules/program-capabilities-clause-carries-declared-authority

- spec: I-4 §C frame deliverable 1 and the accepted I-4 ruling §C/A.2
- fixture: elaborate this boundary and import prefix through the real unit
  parser and loader:

  ```ken
  program
  admits P
  capabilities FS FullAccess

  import P (Render, PItem)
  ```

  Package `P` is the same valid, acyclic provider used by
  `two-explicit-admits-resolve-ambient-with-provenance`. The unit contains an
  ordinary declaration that requires `Render PItem`, so the `admits P` half is
  observed rather than decorative. It also contains I-4 §B's canonical valid
  Program-I entry, which passes its minted `fullCap : Cap FullAccess` directly to
  `readFile FullAccess fullCap path`. No user-level attenuation or capability
  construction intervenes, so the capability half reaches the real runner
  rather than stopping at a parsed record.
- expect: the parser accepts the anonymous header and the boundary manifest
  records exactly `P` in its admitted-package set and exactly `(FS, FullAccess)` in
  its declared-capability map. The two entries remain separately addressable.
  Once I-4 §B consumes that parsed manifest, the runner reads the `FS` entry
  and produces `ProgramCaps FullAccess`; it does not derive the authority from `P`,
  a CLI option, or a default.
- gate: the parser/manifest assertion is **REALIZED by I-4 §D** through the
  source parser, boundary AST, loader projection, and separate reader seams.
  The runner assertion remains **RED UNTIL I-4 §B**. Its reachability is
  parser → boundary AST → loader manifest → runner manifest read →
  `ProgramCaps FullAccess`. A hand-built manifest or a directly minted `Cap FullAccess`
  is not evidence.
- why: changing only `FullAccess` to `ReadOnly` must change the recorded authority
  and resulting `ProgramCaps` index while leaving the admitted package and
  dictionary identity unchanged. A parser that drops the new clause, a runner
  that keeps the old fixed `ReadOnly`, or a shared-list implementation cannot
  satisfy that controlled flip.

### surface/modules/fs-follow-within-scope-header-forms

- spec: `32 §1` and `33 §3.2.1`.
- fixture: run boundary parsing and manifest projection on each header:
  - `program capabilities FS ReadOnly`
  - `program capabilities FS ReadOnly FollowWithinScope`
  - `program capabilities FS ReadOnly "./data" FollowWithinScope`
  - `program capabilities FS ReadOnly "./data" FollowWithinScope, Net Unix`
  - `program capabilities FS ReadOnly FollowWithinScope, Resolve Table "./hosts"`
  - `program capabilities FS ReadOnly NoFollow`
  - `program capabilities FS ReadOnly "./data" NoFollow`
  - `program capabilities FS ReadOnly "./data" FollowElsewhere`
  - `program capabilities Net Unix FollowWithinScope`
  - `program capabilities Net Unix "./data"`
  - `program capabilities Process FollowWithinScope`
  - `program capabilities Process "./data"`
  - `program capabilities Resolve Table "./hosts" FollowWithinScope`
- expect: the first five parse. The first records the omitted policy as
  `NoFollow`; the next two record `FollowWithinScope` with and without an FS
  root; `Net Unix` and `Resolve Table "./hosts"` remain separate declarations.
  Each remaining header is rejected at the unsupported token. The `NoFollow`
  and `FollowElsewhere` diagnostics name that word; the non-FS root and policy
  forms are surface errors at their offending token.
- why: the policy has one explicit spelling, belongs only to `FS`, and does
  not change the distinct `Resolve Table` path declaration. A parser that
  drops the policy, admits a spelling alias, or applies the extension to a
  non-FS family changes the declared grant or path scope.

### surface/modules/fs-effect-without-capability-clause-is-ill-typed

- spec: I-4 §C frame deliverable 5 and the accepted I-4 ruling §A.5
- fixture: use the same program unit, imports, entry signature, and a real
  `readFile ReadOnly partialCap path` call as the accepted `FS ReadOnly`
  control. The negative removes only this header line:

  ```ken
  capabilities FS ReadOnly
  ```

  It leaves `program`, `admits P`, the resolved typed wrapper, and the body
  performing the `FS` effect unchanged. The control and negative are compiled
  from source; the harness does not inject a capability binding.
- expect: the control elaborates through capability passing. The no-clause arm
  rejects before execution with the specific structured
  **`MissingCapability`** diagnostic carrying `effect = FS`. The error is the
  elaborator's named presentation of the kernel-backed ill-typedness;
  it is not `ParseError`, `UnboundName`, `UnadmittedInstance`,
  `CapabilityDenied`, or a bare error result.
- gate: **RED UNTIL I-4 §B.** I-4 §D realizes the parser and boundary-reader
  dependency, but the loader must still resolve the typed API and elaboration
  must reach §B's capability-binding step for the otherwise-identical `FS`
  call. Failure to load `readFile`, calling the raw I-3 producer, or observing
  only an op-time denial does not satisfy this oracle.
- why: correct and buggy paths have opposite verdicts. With the one declared
  family the binding exists and the read is well typed; without it the binding
  is absent and the named static gate rejects. A runner-only check would accept
  both source units and defer the negative to execution, so it fails the flip.

### surface/modules/readfile-is-authority-polymorphic

- spec: `38 §1.3.1` and the I-4 §C RESHAPE ruling
- fixture: compile two source programs through the parsed-header-to-runner path.
  They have identical entry bodies modulo the authority index and header item:

  ```ken
  program capabilities FS ReadOnly
  -- partialCap comes only from ProgramCaps ReadOnly
  readFile ReadOnly partialCap path
  ```

  ```ken
  program capabilities FS FullAccess
  -- fullCap comes only from ProgramCaps FullAccess
  readFile FullAccess fullCap path
  ```

  Neither program names `attenuate`, constructs `Cap`, or calls the raw I-3
  producer.
- expect: both calls elaborate against the one authority-polymorphic signature
  `readFile : (a : Auth) -> Cap a -> Bytes -> FS a (Result FileError Bytes)`.
  With readable files in the capture host, both execute through the wrapper and
  return the file bytes. A fixed `Cap ReadOnly` wrapper rejects the `FullAccess` arm;
  a fixed `Cap FullAccess` wrapper rejects the `ReadOnly` arm.
- gate: **RED UNTIL I-4 §B.** Reachability is source header → I-4 §D boundary
  projection → §B runner mint → `ProgramCaps a` pattern → the actual `readFile`
  wrapper → unchanged I-3 `read_bytes` producer → driver. A hand-created `Cap`,
  a direct `read_bytes` call, or a host-side attenuation call is not evidence.
- why: the two authorities are a controlled signature discriminator. The
  direct `FullAccess` read also rejects the deleted coarse-v1 surface: an
  implementation that still requires `readFile (attenuate fullCap) path`
  cannot satisfy the case.

### surface/modules/anone-readfile-is-typed-but-denied-at-operation

- spec: `38 §1.3.1`, the I-4 §C RESHAPE ruling, and the I-3 FS driver contract
- fixture: a source program declares `capabilities FS NoAccess`, obtains only the
  resulting `noneCap : Cap NoAccess` from `ProgramCaps NoAccess`, and calls
  `readFile NoAccess noneCap path` through the actual wrapper. The capture host
  contains a readable file at `path`.
- expect: the call is **well typed** and reaches the driver. The driver returns
  the named `Err (MkFileError ... CapabilityDenied)` result before any host
  read; the FS trace remains empty. It is not a static `TypeMismatch`,
  `MissingCapability`, parse error, or successful read.
- gate: **RED UNTIL I-4 §B.** The parser/reader prerequisites are REALIZED by
  I-4 §D, but the oracle requires §B's real polymorphic wrapper, header-derived
  `Cap NoAccess`, driver authority check, named error payload, and pre-host trace.
  A directly invoked authority predicate or hand-fed error is not evidence.
- why: authority polymorphism deliberately moves the read floor from the type
  signature to operation time. A stale static `ReadOnly` floor rejects before
  the driver; a missing driver check reads the file. The named result and empty
  trace distinguish both bugs.

### surface/modules/writefile-requires-afull-statically

- spec: `38 §1.3.1` and the I-4 §C RESHAPE ruling
- fixture: compile a pair differing only in the declared authority and the
  resulting `ProgramCaps` index. The `FullAccess` arm passes its minted
  `fullCap : Cap FullAccess` to `writeFile`; the `ReadOnly` arm passes its minted
  `partialCap : Cap ReadOnly` to the same wrapper call. Both name the same path,
  policy, contents, and `FS` row.
- expect: the `FullAccess` arm elaborates and writes through the capture host. The
  `ReadOnly` arm rejects before execution with the named kernel-backed
  `TypeMismatch` diagnostic: actual capability type `Cap ReadOnly`, required
  type `Cap FullAccess`. It does not reach `CapabilityDenied`, and its host trace is
  empty.
- gate: **RED UNTIL I-4 §B.** Reachability requires the actual checked
  `writeFile : Cap FullAccess -> ...` wrapper and both capabilities minted from their
  parsed headers. Calling raw `write_file`, constructing either capability, or
  asserting only an op-time denial does not satisfy the oracle.
- why: this is the non-degenerate static pair for the write guarantee.
  Accidentally making `writeFile` authority-polymorphic accepts the `ReadOnly`
  arm; retaining the ruled monomorphic signature makes only `FullAccess` type-check.

### surface/modules/directory-bracket-is-the-only-scoped-capability-producer

- spec: `38 §1.3.1`/`§1.14.3`, `62 §2.2`/`§3.3`/`§4`, and the I-4 §C
  RESHAPE ruling at exact draft Spec tip
  `a2c234b0f21a67115eb68b49f4030c8ed9b7d25c`; Architect ruling
  `evt_qw0xgqc6zagb`, Steward ruling `evt_32qez0e4jnt5c`.
- fixture: inspect the real Ken source environment after the I-4 wrappers and
  directory-bracket pair are admitted. Separately attempt to resolve the raw
  management names `attenuate` and `revoke`. Enumerate the opaque `Cap`
  constructor surface and every compiler-provided operation that introduces a
  fresh `Cap`, including a `Cap` nested in a callback argument; do not classify
  producers only by direct `Cap` return types. Ordinary `Cap` parameters and
  user functions that pass an existing value are not producer operations.
- expect: the I-4 consuming wrappers are present; resolution of `attenuate`
  and `revoke` still fails with the named `UnboundName` surface diagnostics;
  and `Cap` exposes no constructor. `withCapabilityAt` and
  `withEntryCapabilityAt` are the only compiler-provided operations that
  introduce a fresh `Cap`; each supplies a child only to its body, under the
  bounds in `38 §1.14.3` and `62 §3.3`. No other operation introduces one.
- gate: **RED UNTIL I-4 §B AND THE DIRECTORY BRACKET.** The same real
  environment must contain both I-4 consumers and the two bracket operations
  before absence of any other producer is non-vacuous. Raw management names,
  public constructors, and every additional producer remain absent.
- why: the positive consumers and bracket pair prevent green-vs-green; the
  complete type-path enumeration permits only the two scoped producers. A
  second or general producer, a public constructor, or a raw management wrapper
  fails this structural boundary.

### surface/modules/admits-only-does-not-mint-capability

- spec: I-4 §C frame deliverable 5(c) and the accepted ruling §C
- fixture: an acyclic program imports the valid `P` provider and dispatches its
  canonical instance, with this complete boundary header:

  ```ken
  program
  admits P
  ```

  The unit performs no `FS` effect and contains no `capabilities` clause.
- expect: instance search accepts and records `defining_package = P`, exactly
  as in the N4 admitted control. The separately projected capability manifest
  is empty. The program boundary does not infer `FS`, `ReadOnly`, or `FullAccess`
  from the admitted package, its imports, or the presence of `program`.
- gate: the admission half is **REALIZED by N4 Lane B**, and the separate empty
  capability projection is **REALIZED by I-4 §D**. If I-4 §B observes the
  program, its no-`FS` behavior remains **RED UNTIL I-4 §B** and must be read
  from that parsed empty projection, not from a constructed runner input.
- why: a shared manifest or `admits`-implies-authority coupling spuriously
  populates the capability projection. Removing only `admits P` changes the
  dictionary verdict to `UnadmittedInstance`; it must not change the already
  empty capability projection.

### surface/modules/capability-only-does-not-admit-instances

- spec: I-4 §C frame deliverable 5(c), ADR 0014 MRES-4, and the accepted
  I-4 ruling §C
- fixture: parse this capability-only boundary, with no synthetic or empty
  `admits` line:

  ```ken
  program
  capabilities FS FullAccess
  ```

  The positive body performs an `FullAccess` operation through the typed I-4 API and
  uses no ambient instance. A controlled negative adds only an ordinary import
  of `P (Render, PItem)` and a declaration requiring `Render PItem`; it still
  has no `admits P`.
- expect: the positive header is accepted, its admitted-package set is empty,
  and its declared-capability map is exactly `(FS, FullAccess)`. At I-4 §B the
  runner reads that entry and supplies `ProgramCaps FullAccess`. The controlled
  instance-use arm rejects independently with the existing structured
  `UnadmittedInstance` diagnostic carrying `defining_package = P`; the valid
  capability declaration does not admit `P` or alter that diagnostic.
- gate: header parsing and its two independent projections are **REALIZED by
  I-4 §D**. The controlled instance reject is **REALIZED by N4 Lane B** through
  the ordinary loader and admission gate. The mint and typed-operation
  assertions remain **RED UNTIL I-4 §B** and must be reached from the parsed
  header. Hand-feeding either map is not evidence.
- why: this is the converse controlled experiment to the admits-only case.
  Adding only `admits P` flips the instance-use arm to acceptance and leaves
  `ProgramCaps FullAccess` unchanged. Treating `FS` as a package path, `FullAccess` as an
  admitted identity, or one clause as enabling the other's reader fails one of
  the two orientations.

## Coverage map (AC → cases)

- **AC1** (modules add zero to the TCB):
  `module-elaborates-to-identical-flat-sigma` (soundness).
- **AC2** (abstract export = opaque constant):
  `abstract-export-is-the-opaque-constant`,
  `client-match-hidden-ctor-rejected-at-surface` (soundness).
- **AC3** (visibility + resolution surface-only):
  `private-name-access-rejected-at-surface` (soundness),
  `import-spellings-resolve-to-one-binding`.
- **AC4** (visibility default settled): witnessed by
  `private-name-access-rejected-at-surface` (private-by-default); the OQ
  resolution itself is `/spec §33 §4` + `90-open-decisions.md`.
- **N2** (cross-file path resolution + cycle hard-error + plural-ready roots):
  `cross-file-import-resolves-through-single-root-list` and
  `import-cycle-rejected-naming-closed-path`.
- **Exact-path ownership** (`33 §3.1`):
  `foreign-inline-path-owner-clashes-in-both-orders` (disjoint foreign
  declarations reject in both orders; unrelated and strict-child paths accept).
- **Module/import contract completion** (`32 §1`, `33 §3.3`, `39 §2.0`):
  `import-module-alias-and-selection-are-exclusive`,
  `pub-eligibility-rejects-enumerated-ineligible-placements`,
  `dependency-cannot-borrow-callers-selective-import`,
  `dependency-import-does-not-leak-back-to-caller`,
  `closed-floor-accepts-arbitrary-global-does-not`,
  `root-and-source-leaf-refusal-matrix`,
  `unimported-poison-is-lazy-imported-poison-rejects`, and
  `catalog-root-entry-check-drives-real-loader`.
- **Exact prelude floor and `Ord Nat` provenance** (`30 §4`, `33 §3.3`/
  `§4.3`/`§5.3`, `39 §2.0`/`§6.1`, `51 §7`):
  `prelude-floor-reuses-exact-types-and-constructors`,
  `prelude-protected-name-bindings-and-lookalike-matrix`,
  `buffer-window-home-and-local-name-are-distinct`,
  `nonblocking-outcome-homes-share-one-identity`,
  `ord-nat-class-owner-and-reexport-use-one-dictionary`, and
  `prelude-head-does-not-transfer-orphan-ownership`.
- **ITree source resolution** (`30 §4`, `33 §3.3`, `36 §2.1`):
  `itree-qualified-constructors-resolve-to-checked-family`,
  `itree-source-name-is-protected-in-all-routes`, the all-route bare
  `Ret`/`Vis` refusal rows, and their matching same-name local-binding controls.
  The qualified-family and protected-type cases cover
  both routes. These bounded cases do not claim the full B binding ban.
- **I4 source-entry resolution** (`30 §4`, `33 §3.3`, `39 §2.0`):
  `closed-floor-accepts-arbitrary-global-does-not` checks the same pre-registered
  global on all roots entrypoints and a rootless file. The `console-char`,
  literate, REPL, and CLI cases pair explicit-home acceptance with one-name
  omissions; direct declarations test the rootless no-import refusal against
  the rooted positive control. `seed-strict-package-homes.md` pairs home
  imports across roots and rootless entries. `root-and-source-leaf-refusal-matrix`
  pins the
  rootless external-import module-path refusal. Direct-tree cases use the
  `itree_bind`/qualified-constructor API and reject a bare `bind` alias.
- **N3** (module clash error + explicit resolution, lexical boundary, prelude
  floor, and grammar): `top-level-local-import-clash-rejected`,
  `import-de-selection-leaves-local-sole-binding`,
  `per-name-rename-resolves-distinct-targets`,
  `lexical-binder-still-shadows-imported`,
  `protected-name-binding-rejected-renamed-local-resolves`,
  `per-name-rename-parses-hiding-is-syntax-error`, and the renamed arm of
  `import-spellings-resolve-to-one-binding`.
- **N4** (source-world admission boundary):
  `two-explicit-admits-resolve-ambient-with-provenance`,
  `transitive-coherence-does-not-grant-direct-dispatch`,
  `single-package-self-admits-without-program`,
  `intra-package-duplicate-canonical-rejected`,
  `cross-package-overlap-attempt-is-import-cycle`,
  `admission-does-not-waive-orphan-rejection`, and
  `boundary-headers-are-anonymous`.
- **N4 forward / package-manager gate** (compiled collision + both-package
  provenance): `compiled-manifest-collision-names-both-packages` (**RED UNTIL
  the compiled-manifest/package-manager round**).
- **I-4 §C** (program-header capability manifest, static family gate, and
  orthogonality): `program-capabilities-clause-carries-declared-authority`,
  `fs-effect-without-capability-clause-is-ill-typed`,
  `readfile-is-authority-polymorphic`,
  `anone-readfile-is-typed-but-denied-at-operation`,
  `writefile-requires-afull-statically`,
  `directory-bracket-is-the-only-scoped-capability-producer`,
  `admits-only-does-not-mint-capability`, and
  `capability-only-does-not-admit-instances` (parser / N4 / I-4 §B gates are
  labeled per assertion).

## Cross-case consistency sweep

- **The kernel never sees a module (`33 §3`, `11 §4`).** AC1 (`Σ`-identity),
  AC2 (abstract = opaque constant, no kernel flag), AC3 (every reject is a
  **surface** diagnostic) are one story: **modules/visibility/abstract-export
  exist only at elaboration; the kernel sees one flat `Σ` and nothing
  module-shaped.** A case asserting a kernel-level module entry, a kernel
  "abstract" flag, or a **kernel** (not surface) visibility error would
  contradict this class.
- **Rejects are surface name-resolution, not kernel type errors.**
  `client-match-on-hidden-constructor-…` and `private-name-access-…` are one
  class: the failure is an **unresolved / not-exported** *surface* diagnostic
  that **never reaches the kernel** — never a `TypeMismatch` or an
  admitted-then-caught kernel state.
- **Import is re-naming, not re-declaration.**
  `import-spellings-resolve-to-one-binding` and
  `module-elaborates-to-identical-flat-sigma` agree: every import form
  resolves to **one** underlying `GlobalId`; a form that re-declared per
  import would perturb the flat `Σ` (contradicting AC1).
- **Module clashes and lexical shadowing are disjoint gates.** A top-level
  local plus unqualified import rejects at binding time, including when unused;
  moving only that local into a function parameter accepts and resolves the
  body structurally to the innermost binder. Neither verdict can be implemented
  by a blanket "locals win" or blanket "same spelling errors" rule.
- **Both explicit module-clash resolutions leave one target per bare name.**
  De-selection leaves local `foo` as the sole bare binding. Per-name rename
  leaves local `foo` and imported `bar` as two names for two distinct target
  IDs. Both agree with import-as-renaming and the flat-`Σ` invariant.
- **Prelude remains present in both prelude arms.** The reject arm conflicts
  with the fixed prelude `Bool`; the accept arm changes only the local spelling.
  No import list, `hiding` form, or prelude opt-out participates.
- **Path ownership does not confuse a strict child with its parent.** File
  `P` and an independently declared inline `P.Q` have distinct exact owners;
  the failed foreign inline `P` has the same path as the file owner. Neither
  outcome depends on a shared member spelling or the order of unrelated
  imports. The new owner-clash case pins this separately from N2's source-leaf
  and cycle checks.
- **The N2 pair differs only by one import edge.** The same one-entry root
  list, `A` source, `B.value` declaration, strict bijection, and qualified use
  appear in both arms. With no `B → A` edge, `B.value` resolves and accepts;
  with that sole edge, the active stack closes `A → B → A` and the specific
  cycle gate rejects. No other case in this seed changes that verdict.
- **Fresh scopes cut both transitive directions.** One pair holds the caller's
  selective import fixed and changes only whether the dependency imports it;
  the converse holds the dependency fixed and changes only the caller's import.
  The floor/global case independently separates allowed ambient vocabulary from
  an arbitrary pre-registered Ken global. None can be implemented by clearing
  all imports or disabling the prelude.
- **Floor availability, identity, and instance ownership are separate axes.**
  Strict uses of the thirty pre-existing floor names, every source-visible
  constructor in that subset, and all three Pair companions accept on the
  recorded ids. Dedicated Console/Char cases cover the current floor's
  `ConsoleStream` and `eqChar` additions, including all three scoped Console
  constructors.
  `FileError` keeps bare `MkFileError`; `IOError`, `CreatePolicy`, and
  `ResourceError` constructors require their scoped paths. `BufferSpan` and
  `TransferCount` retain private constructors. `Coproduct`, `Instant`, and
  `ITree` constructors require their scoped paths; `Unit` keeps bare `MkUnit`.
  The `BufferWindow` case pairs local-name acceptance with explicit-home
  identity and omitted-import refusal; `BufferSpan` remains a protected floor
  name. The protected-name matrix specifies same-production refusals
  and renamed controls for its sixteen parent rows and ten unscoped constructor
  families; `Char` and Pair have separate rows. The ITree cases test exact
  constructor paths and the protected type-name guard across both routes.
  Both source routes test bare `Ret` and `Vis` refusals against same-name
  local-binding controls.
  These bounded cases do not claim the full B binding ban. Ambient availability
  still does not make an unrelated module a head owner. The actual `Ord Nat`
  and Pair-instance cases then require class-owned provenance.
  Widening globals, comparing only shapes, or treating re-export as ownership
  satisfies at most one axis.
- **Root refusal does not decide multi-root precedence.** The root/path matrix
  accepts the one-root anchor and rejects zero or two populated roots in this
  source-world round. It says nothing about how a later package-manager round
  orders two roots after that round makes the input legal.
- **Lazy discovery is observable through poison reachability.** The same
  dual-extension poison exists in both arms and only the import edge changes.
  Acceptance without the edge and source-identity rejection with it are
  incompatible with both eager scanning and never following imports.
- **Front-end reachability and loader correctness are separate.** The direct
  N2 case proves the roots loader's behavior. The catalog-entry case supplies
  the same semantic input only through the public front end; both must pass,
  while the poison pair prevents eager scanning from standing in for routing.
- **N4 keeps names, admission, and coherence as three distinct gates.**
  `import` makes a package's exported names available; it does not admit the
  package's instances. The explicit root grants direct dispatch; it does not
  filter the transitive coherence closure or waive orphan/overlap. The
  transitive reject and its one-line accept control prove the two N4 sets are
  neither conflated nor disconnected.
- **N4 provenance follows the defining declaration, never the importing unit.**
  Both admitted successes name their distinct provider packages; the
  unadmitted error names `Q`. The deferred manifest collision enumerates `P`
  and `R`. These observations use structured package-path fields rather than
  import aliases or header labels; the live intra-package overlap retains its
  established both-declaration-span payload.
- **MRES-4f separates a source theorem from manifest defense-in-depth.** In one
  source graph, opposite class-owner/head-owner edges reject at `ImportCycle`
  before a cross-package duplicate can register; the same package still reaches
  `OverlappingInstances`. Independently compiled manifests have no shared N2
  graph, so their both-package collision remains a required deferred check.
- **I-4 keeps admission and authority as orthogonal header projections.** The
  admits-only and capability-only cases are converse controls. Adding or
  removing `admits P` changes only the instance verdict; adding or removing
  `capabilities FS a` changes only the capability binding and `ProgramCaps a`.
  A
  package import never mints authority, and a capability family never admits a
  package. The combined-header case observes both readers in one source unit.
- **Static absence and op-time insufficiency are different gates.** No `FS`
  clause reaches `MissingCapability { effect = FS }` during elaboration. A
  declared `NoAccess` read is well typed but reaches the separately specified
  `CapabilityDenied` driver backstop. An `ReadOnly` write instead fails the
  monomorphic `Cap FullAccess` type gate before execution. These three outcomes are
  distinct; a parse or loader error satisfies none.
- **Capability introduction has bounded routes.** The I-4 read/write pair
  consumes header-derived `ProgramCaps`; the directory-bracket pair is the only
  source-visible operation that supplies a scoped child `Cap`. The adjacent
  surface-enumeration case requires both routes to coexist while raw
  `attenuate`/`revoke`, public `Cap` constructors, and every additional or
  general producer remain absent. Raw semantic management in `62 §3`/`§4`
  stays at the runner/host boundary, never re-exported to Ken.

## Subsumed / not-duplicated (one home per property)

- **Generic effect capability presence** remains EFF3's
  (`../effects/seed-effects.md`, `36 §2.5/§7.3.2`). Section G does not re-pin
  the general `Cap E` rule; it pins the new program-header clause as the source
  of that existing binding. Its controlled pair changes only the header line
  and must reach the same landed `MissingCapability { effect = FS }` gate.
- **Generic `§5` constraints / typeclasses-as-subobjects** remain **Lc's**
  (`../classes/seed-classes.md`, `33 §5`, landed). The two Nat cases here do not
  re-pin class elaboration or the general orphan suite; they pin the new
  bootstrap-head interaction: no source head owner exists, so the existing
  class-owner arm is the only canonical `Ord Nat` placement and re-export does
  not change it.
- **The opaque constant + the flat `Σ` + `trusted_base()`** are the
  **kernel's** (`11 §4`; `../taxonomy/minimality.md` for the delta). ES3
  observes abstract export **as** the opaque constant and modules **as**
  transparent over the flat `Σ`; the mechanisms are the kernel's home.
- **The content-addressed package manager / registry / persisted manifests**
  remain a later round (`63` supply-chain). N4 asserts only source-world
  `program` / `package` / `admits`, instance visibility, and provenance.
  Section F records one explicit RED-UNTIL forward oracle for cross-manifest
  collision provenance; it does not claim a live manifest input. Compiled-
  manifest source-equivalence remains normative forward compatibility.
- **Generic re-export-carried instance surfaces** are specified in `33 §5.5.1`
  and realized by the landed carry computation. The Nat case composes that
  mechanism with a bootstrap head and asserts only identity/provenance; it does
  not duplicate the broader carry suite.
- **Runtime entry selection** is separate from admission (MRES-4a). No fixture
  invents an entry declaration or treats a `program` header as one. I-4's
  §B-dependent cases consume the Program-I entry contract only after its real
  source path lands; this seed does not invent entry syntax.
- **The N3 clash/rename suite does not re-pin the loader.** Its fixtures use
  loaded module interfaces but assert only binding-time diagnostics and target
  identities. The N2 pair remains the home for cross-file success and active-
  stack cycle behavior; §D3 owns the newly explicit root/path/laziness
  boundaries.
- **Canonical identity, cycle behavior, and flat-`Σ` trust posture are not
  duplicated by §D1–§D4.** Their existing homes are enumerated in §D5. The new
  cases assert only grammar eligibility, scope closure, loader refusal, lazy
  discovery, and public front-end reachability.
- **Multi-root precedence** is deferred. The valid current input has one
  populated root. Rejecting the two-populated-root matrix row in this round does
  not choose how a future round resolves or orders that input once it becomes
  legal.

## Build realization (N2 Lane B)

N2 Lane B implements the in-repo loader. Its producer gate is the real
import-edge traversal from the plural root input: the accept arm resolves `B`,
and the cycle arm rejects specifically at `ImportCycle` with `A → B → A`. The
existing `Σ` / `trusted_base()` identity (AC1), abstract-export identity (AC2),
and visibility diagnostics (AC3) remain unchanged. No hand-constructed export
map satisfies the pair.

## Build-forward (module/import contract completion)

The follow-on implements §D1–§D4 without replacing the landed N2 producer. It
makes import suffixes exclusive, rejects `pub` outside the allowed declaration
inventory, constructs a fresh strict scope for every root-loaded unit, fails
closed on root/source-path ambiguity, preserves lazy edge discovery, and routes
the public catalog-entry checker through the roots loader. The three existing
identity/cycle/flat-`Σ` homes in §D5 remain unchanged. A direct call to the
loader does not discharge the front-end row, and an eager scan does not
discharge the lazy-poison pair.

## Build history and current floor contract

The fifteen-name floor and the separate three-companion inventory landed at
`0a94e80dc11c1fab00d6b0b14addb55b0a47192e`. At that historical stage, `Unit`
was not yet a floor member. The keyed-effects build later added `Coproduct`,
`Instant`, and `Unit`, bringing that roster to twenty-three. This ITree slice
adds the source-required type as the twenty-fourth name and scopes its complete
constructor family; the exact population and source-resolution contract are
stated in the cases above. Language's implementer reports 82/82 named rows at
build-only tip `8ba60ac31b1968ad2f06184a3d05c5cc20a7dd63`; those candidate-local
checks concern the earlier build tip, not this ITree extension. They are not CI
or official conformance execution. No official conformance-runner result is
claimed for this corpus.

The original executable closure derives the signature eight and exact
internal `{Nat, Pair, Equal, Prop, Proved, Top, Bottom}` independently; it
never widens resolution from compiler-global presence. Constructor capture
remains exact-parent-derived, including the fourteen scoped `ResourceKind` paths:
`ResourceKind.FsHandle`, `ResourceKind.Buffer`, `ResourceKind.Mapping`,
`ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`,
`ResourceKind.PipeRead`, `ResourceKind.PipeWrite`,
`ResourceKind.SocketListener`, `ResourceKind.SocketStream`,
`ResourceKind.SocketDatagram`, `ResourceKind.ReadinessSet`,
`ResourceKind.EventCounter`, `ResourceKind.MonotonicTimer`, and
`ResourceKind.SignalClaim`.
PX12-SIGNALFD adds this fourteenth scoped path under Architect AC-0
`evt_3rtqj6cb0hpae` and reviewed Spec child
`b15902e210af1a050c6dfeb558b8f0538d56b254` (`evt_4r87enpyvd1aj`). The
then-current 58-name floor-identity count did not change, since constructor
paths are listed separately. This is an authored expectation, not a measurement.
Pair-family capture
reuses the four pre-source ids and keys every companion type to the exact Pair
id. The fifteen-name landing closes the strict-Pair rows and every Pair-binding
clash before allocation. Canonical `Ord Nat`, `Ord Pair`, and `DecEq Pair`
placement follows the class-owner rule. Floor installation adds zero
declarations, ids, or trusted entries.

## Build-forward (N3 Lane B)

This N3 addition is conformance-only. Lane B adds the per-name rename parser
arm and replaces `bind_import`'s silent local-wins behavior with the specific
binding-time clash error, including latent clashes and the fixed prelude floor.
It must not change narrower lexical resolution. No N3 case reaches the kernel,
adds a declaration to `Σ`, or changes `trusted_base()`.

## Build-forward (N4 Lane B)

N4 Lane B implements only the source-world boundary. It parses anonymous
headers, forms the explicit direct-use set, retains the unfiltered transitive
coherence closure, applies one package-membership check after real instance
search, and reports defining-package provenance. It retains §5.5's
intra-package `OverlappingInstances` gate. Cross-package duplicate candidates in
one source graph reject earlier at N2 `ImportCycle` by MRES-4f; Lane B does not
promise an unreachable both-package collision diagnostic. All §E rejects are
surface/elaboration diagnostics and add nothing to the flat `Σ` or
`trusted_base()`. Section F's both-package diagnostic remains RED UNTIL compiled
manifests meet at the package-manager admission boundary. Registries, lockfiles,
content addressing, and test-scoped admission stay unbuilt; the landed
re-export carry computation is reused rather than deferred here.

## Build-forward (I-4 §B + parser dependency)

The parser dependency must populate both header projections from source before
§B consumes them. I-4 §B then reads only the capability projection to construct
`ProgramCaps a`, resolves the typed capability API, and emits
`MissingCapability` when an otherwise-reachable effect family has no
declared binding. The N4 admission reader remains unchanged. Tests that insert
either projection directly, mint a `Cap` outside the runner path, or exercise a
raw authority-polymorphic I-3 producer do not discharge §G.

## Clean-room provenance

The constructor-export and exact-module-path ownership cases were derived
from Ken's specification, settled design rulings, landed code used to check
the as-built gap, and first principles. No `local/refs/` implementation,
permissive reference, copyleft reference, or excluded prototype was consulted
for either clarification. An originality scan is not applicable.
