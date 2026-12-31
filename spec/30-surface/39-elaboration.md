# Elaboration: surface → core

> Status: **DRAFT v0**; **§5 (V0) elaborated** to implementation rigor for the
> G1 minimal slice. Normative for *what elaboration must produce and guarantee*;
> the algorithm is specified to the level WS-L/WS-V need. Contract for **V0**
> (the minimal elaborator, `§5`) and the foundation the whole surface rests on.
> Elaboration turns the surface language (`31`–`38`) into fully-explicit **core
> terms** (`../10-kernel/`). It is **untrusted**: the kernel re-checks
> everything it emits. `§2.0` pins the existing in-repo source loader to
> algorithm level. The other parts of `§1`–`§4` and `§6` stay frame-level for
> the full (Phase-3) elaborator; `§5.1`–`§5.7` pin V0 to pseudocode.

## 1. Role and the trust split

The elaborator is the largest, cleverest part of the front end —
implicit-argument insertion, unification, type inference, instance resolution,
`match` compilation, sugar expansion — and **none of it is trusted**. Its output
is a core term the kernel `check`s (`../10-kernel/18 §4`). Consequences:

- A bug in the elaborator yields an **ill-typed core term** the kernel
  **rejects**, or a *well-typed but unintended* term (caught by tests/specs) —
  **never** an unsound acceptance. This is why the surface can be rich and
  evolve quickly while the trusted base stays tiny (`../00-overview.md §3`).
- The elaborator MAY use unification, metavariables, heuristics, and search; the
  kernel has none of these (`../10-kernel/18 §3`). The two are deliberately
  asymmetric: cleverness outside, certainty inside.

## 2. What elaboration does

1. **Source loading, scope & resolution** — load the entry-rooted source graph,
   construct each unit's module environment, and resolve names in it (`§2.0`,
   `33`), rejecting unbound or ambiguous references.
2. **Implicit insertion** — insert implicit arguments `{x:A}` (`32`, `33 §1`) at
   uses, creating metavariables for them.
3. **Type inference & unification** — a bidirectional, **Hindley–Milner +
   dependent** elaboration: propagate expected types inward (checking) and
   synthesize where needed (inference), solving metavariables by **unification**
   up to definitional equality (`../10-kernel/17`). Higher-order cases use
   pattern unification; genuine ambiguity is a reported error, not a guess.
4. **Universe/level inference** — solve level metavariables (`../10-kernel/12
   §4`), emitting explicit levels to the kernel.
5. **Instance resolution** — discharge `where C A` constraints (`33 §5`) by
   instance search (the algorithm: **§6**), inserting the found class-record (a
   proof of subobject membership). **Canonical & coherent** (`OQ-classes`): for
   structure classes
   exactly one canonical instance per (class, head-type) is searchable (orphans
   are rejected at declaration, `33 §5`); search is deterministic and
   structurally bounded (`../10-kernel/17 §4`); two viable candidates is a
   surface error naming both, never a silent pick; overlap is not permitted.
   Property (Ω-valued) classes resolve to any instance — all are equal. A
   wanted-but-non-canonical dictionary is supplied by passing a named instance
   value explicitly (not via search).
6. **`match` compilation** — translate `match` (`34 §3`) into nested `elim_D`
   (`../10-kernel/14 §3`) with the recovered **dependent motive**, and run
   **exhaustiveness + reachability** checking (`34 §4`).
7. **Sugar expansion** — telescopes (`../10-kernel/13 §3`), records → Σ (`33
   §2`), `if` → `elim_Bool`, refinements and `ensures` → checked
   subset-Σ pairs with obligations, written `requires` → Π proof arguments
   (`../20-verification/21 §6`, `22`), proof-claim forms (`prop` / `theorem` /
   attached `proof`) → ordinary checked proof terms over `Ω`, `do`/
   comprehensions (if any) → combinators, numeric literals →
   `fromInteger`/… (`35 §4`), layout → braces (`31 §6`); `@ct`-annotated
   expressions → IFC taint label on the interaction-tree perform node (`36 §3`,
   `../60-security/61 §5a`); `temporal{}`/`Temporal` surface notation →
   `Temporal` inductive data (`../70-behavioral/72`); `Wrapping[T]` / `+%` →
   wrapping-arithmetic primitives (`35 §3`).
8. **Obligation emission** — at each subset or ordinary-`fn` `ensures`
   result leaf, record the proof obligation and put a checked proof term
   or applied typed hole in the pair. A `space` operation instead pairs
   its residual tree with an `AllRet` proof per `ensures` clause
   (`36 §4.3`).
   Written `requires` is owed at the call (`../20-verification/22`).

### 2.0 Source-unit loading and module-scope construction

Cross-file elaboration uses the module loader specified by `33 §3`; it is not a
second parsing or name-resolution path. Its input is a list of catalog roots and
one dotted entry-module path. In the current source-world round, a valid input
has **exactly one populated root**. Zero roots or more than one populated root
are surface errors. Resolution and precedence among multiple roots remain
explicitly deferred to the package-manager round (`33 §3.2`); the elaborator
must not infer or silently order them.

The loader proceeds as follows:

1. Map the dotted module path to its unique source leaf under the root, using the
   role-blind path identity of `33 §3.2`. A leaf/directory collision, two source
   extensions for one leaf, an invalid component, or no source leaf is a surface
   error.
2. Parse the entry unit and discover dependencies lazily from its `import` and
   facade `export M (…)` edges. Repeat from each newly discovered unit; do not
   scan the catalog tree eagerly.
3. Keep an entry-rooted active stack. Encountering a unit already on that stack
   raises `ImportCycle` before either cyclic unit's declarations are admitted.
   Cache each successfully completed unit by canonical module path and elaborate
   it at most once in the run; later edges reuse that result.
4. For each roots-loaded unit, construct a scope from its local declarations,
   explicit imports, the captured compiler vocabulary, and the closed prelude
   floor. This is the complete source-name scope; the same rule applies to
   every other source entry (`33 §3.3`). The exact prelude-floor name
   set is `{Auth, Bool,
   Bottom, BufferSpan, Char, ChildExit, ConsoleOp, ConsoleStream,
   Coproduct, CreatePolicy, Deadline, Decimal, DirEntry, DirectoryHandle,
   DirectoryProgress, Equal, ExitCode, FileError, FileKind, FileMetadata,
   FileOperation, FileTime, GroupAccount, HostIO, IOError, ITree,
   Instant, List, MappingProt, MonotonicInstant, Nat, Nonblocking,
   Option, Pair, ProcessIdentity, ProcessInput, Prod,
   ProgramCaps, Prop, Proved, ReadProgress, ReadResult, ResourceError,
   ResourceKind, ResourceOpenMode, Result, SocketAddress, StateOp,
   SystemNames, SystemProcessors, Top, TransferCount,
   Unit, UserAccount, Utf8Error, WriteProgress, console_resp, eqChar, itree_bind,
   resp_coproduct, resp_state, run_state, state_get, state_put}`
   (`30-taxonomy §4`; `33 §3.3`). These sixty-four checked identities
   are ambiently nameable in source; not all are types. `Top`
   and `Bottom` are proposition constants, `Proved` is a proof binding,
   `HostIO` is a type-level function, and `console_resp`, `eqChar`,
   `itree_bind`, `resp_coproduct`, `resp_state`, `run_state`, `state_get`
   and `state_put` are checked operations. The State operations,
   `StateOp`, `ConsoleOp` and its checked response are protected; bare
   `get`, `put` and `bind` are not reserved by them. Source resolves
   `itree_bind` at the captured sequencing ID, not a mutable bare
   `bind` binding. Bare `bind` may be introduced as a user name.
   Admit a floor constructor only at its exact checked parent and
   subject to its per-type scoped-constructors property and visibility. `Auth`'s
   `NoAccess`/`ReadOnly`/`FullAccess`, `Bool`'s `True`/`False`, `List`'s
   `Nil`/`Cons`, `Nat`'s `Zero`/`Suc`, `Option`'s `None`/`Some`, `Result`'s
   `Err`/`Ok`, and
   `Utf8Error`'s `InvalidUtf8` remain bare and reserved. `ProcessInput`,
   `Prod`, `Unit`, and `FileError` are also unscoped: `MkProcessInput`,
   `MkProd`, `MkUnit`, and `MkFileError` are bare names in the protected set B.
   `ResourceKind` is scoped: `ResourceKind.FsHandle`,
   `ResourceKind.Buffer`, `ResourceKind.Mapping`,
   `ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`,
   `ResourceKind.PipeRead`, `ResourceKind.PipeWrite`,
   `ResourceKind.SocketListener`, `ResourceKind.SocketStream`,
   `ResourceKind.SocketDatagram`, `ResourceKind.ReadinessSet`,
   `ResourceKind.EventCounter`, `ResourceKind.MonotonicTimer`, and
   `ResourceKind.SignalClaim` are its fourteen public constructors.
   They use its exact parent; their bare spellings are not reserved.
   `ExitCode.Success` and `ExitCode.Failure` are scoped;
   `ProgramCaps.MkProgramCaps` is scoped but remains runner-minted and is not
   made public by qualification.
   `Coproduct.InL`, `Coproduct.InR`, `Instant.MkInstant`, `ITree.Ret`, and
   `ITree.Vis` use their exact scoped identities, not bare B names.
   `MonotonicInstant.MkMonotonicInstant` and `Deadline.MkDeadline` likewise
   resolve only at their exact qualified paths (§38 §1.15). The host-fact
   constructors likewise resolve as `SystemNames.MkSystemNames`,
   `SystemProcessors.MkSystemProcessors`,
   `ProcessIdentity.MkProcessIdentity`, `UserAccount.MkUserAccount` and
   `GroupAccount.MkGroupAccount` (§38 §1.17).
   `ConsoleStream`'s entire checked family is scoped:
   `ConsoleStream.Stdin`, `ConsoleStream.Stdout`, and
   `ConsoleStream.Stderr` resolve to its three exact constructor IDs;
   bare `Stdin`, `Stdout`, `Stderr`, and the old generic `Stream`
   spelling do not enter B. `ConsoleOp` is scoped as four exact paths:
   `ConsoleOp.Read`, `ConsoleOp.Write`, `ConsoleOp.Flush`, and
   `ConsoleOp.IsTerminal`; their bare cases do not enter B. Scoped
   constructors do not increase the sixty-four-name count. `DirectoryHandle`
   keeps its constructor private under either spelling; the cases of
   `DirectoryProgress` resolve only as `DirectoryProgress.DirectoryEntries`
   and `DirectoryProgress.DirectoryEnd` (§38 §1.14). `IOError`'s
   complete thirteen-cause family, `CreatePolicy`'s four cases, and
   `ResourceError`'s complete current twelve-case family are scoped: their
   public constructor paths are `IOError.C`, `CreatePolicy.CreateNew` /
   `CreatePolicy.CreateOrTruncate` / `CreatePolicy.CreateOrKeep` /
   `CreatePolicy.CreateNewPrivate`, and the twelve current `ResourceError.C`
   paths, never their bare names. `FileTime` exposes only the exact
   `FileTime.Unchanged`, `FileTime.Now`, and `FileTime.At` paths, never
   the bare leaves.
   The successor `ResourceError.Revoked` (§38 §1.3.1) is not a current
   checked constructor and does not enlarge this family. `BufferSpan` and
   `TransferCount` are scoped; `PrivateBufferSpan` and
   `PrivateTransferCount` are constructor-private and accessible by
   neither bare nor qualified source path. The five additional scoped
   families expose `ReadProgress.ReadSome`, `ReadProgress.ReadEof`,
   `WriteProgress.Wrote`, `ResourceOpenMode.ResourceRead`,
   `ResourceOpenMode.ResourceMetadata`,
   `ResourceOpenMode.ResourceWriteCreate`,
   `ResourceOpenMode.ResourceWriteExisting`, `MappingProt.ReadOnly`,
   `MappingProt.ReadWrite`, `ChildExit.Exited` and
   `ChildExit.Signaled`. `Nonblocking` exposes only the exact checked
   `Nonblocking.Completed` and `Nonblocking.WouldBlock` paths (§38 §1.13.4).
   The first five Increment 3a scoped families add
   `ReadResult.Chunk`/`ReadResult.Eof`,
   `FileMetadata.MkFileMetadata`, `DirEntry.MkDirEntry`,
   `FileKind.KFile`/`FileKind.KDirectory`/`FileKind.KSymlink`/
   `FileKind.KOther`/`FileKind.KFifo`/`FileKind.KSocket`/
   `FileKind.KBlockDevice`/`FileKind.KCharDevice` and the fifteen exact
   checked path-operation cases of `FileOperation` as `FileOperation.Op*`
   paths, including `FileOperation.OpChangeOwner` after `OpSetTimes`
   (§38 §1.12). The additional scoped State carrier resolves `StateOp.Get` and
   `StateOp.Put` at its exact checked constructor IDs; the `State s`
   effect label does not name this carrier as a second type. None
   reserves a bare case name. `Char`, `HostIO`, transparent `Pair`,
   and the proposition/equality members
   have no constructors.
   Admit the separate Pair companion-binding inventory
   `{mk_pair, pair_fst, pair_snd}` only at the three exact pre-source
   identities whose checked types reference the exact floor `Pair`.
   Imports are non-transitive in both directions, as required by `33 §3.3`:
   a unit neither borrows its caller's imports nor exports its own imports
   merely because it was loaded. In every source entry, unimported bare
   uses of `IO`, `write`, `print_line`, `charToInt`, and `leqChar` raise
   `UnboundName`; explicit provider imports resolve to their exact pre-source
   IDs. No source entry falls back to arbitrary implementation globals.
   A rootless external import refuses at its module path (`33 §3.3`).
   Pair's four names enter through the witnessed closed floor inventories,
   never merely because the compiler global map happens to contain them.
5. Resolve every imported or re-exported name through the provider's public
   interface to the provider declaration's existing canonical identity. Enforce
   privacy, ambiguity, and re-export clashes before emitting the caller. An
   import or re-export never allocates a replacement declaration or `GlobalId`.
6. After resolution, erase path, scope, import, export, and visibility metadata
   and elaborate the declarations through the ordinary checked path. The kernel
   receives the same flat append-only `Σ` as the fully qualified one-file
   program, with an identical `trusted_base()` delta.

Installing a floor member or Pair companion is a resolution operation over
declarations that already exist. The loader reuses all sixty-four exact
checked prelude-floor identities, including `Top` and `Bottom` as
proposition constants, `Proved`'s proof-term identity, the registered
`eqChar` comparator ID, the three prior State-operation IDs, and the
exact `StateOp`, `resp_state`, `ConsoleOp`, `console_resp`,
`itree_bind` and `resp_coproduct` IDs read by their consumers,
along with constructor IDs derived from recorded
parentage and the exact three Pair companion IDs. It allocates no
declaration and adds no `trusted_base()` entry. A same-spelling top-level
declaration for a floor name, an unscoped floor constructor, or a Pair
companion collides with the immutable B set and is rejected before admission.
In particular, a same-name `BufferSpan` declaration is rejected even though
its private constructor is not available to source under either spelling.
A scoped constructor's bare spelling is not reserved by the floor; a source
declaration may introduce it under the ordinary non-B clash rules of
`33 §3.3`. A separately named same-shaped family has distinct identities and
cannot satisfy a reference to its floor counterpart. Failure to find a
canonical floor identity or companion, a constructor-parent or companion-type
identity mismatch, or any name outside the closed inventories is a surface
error; none falls back to a lookalike or arbitrary implementation global.

A same-shaped local definition does not change this rule. Resolution binds its
new identity, while any already-checked declaration that contains the floor
`Pair` identity continues to contain that exact `GlobalId`; conversion of
transparent bodies does not rewrite provenance. An explicit re-export may
republish the four floor bindings under `33 §4.3`, but it preserves their
identities and allocates no replacement (`34 §"Canonical non-dependent pair
floor family"`).

A front end checking a source entry uses this loader whenever that entry is
addressed through a catalog root. Reading the entry as an isolated file is not
a substitute: it cannot establish the entry-rooted dependency graph or the
per-unit visibility and scope contract above. Standalone and isolated entries
use the same name-resolution rule as roots-loaded entries: the five package
identities are available only through explicit provider imports, while the
closed floor and its scoped `ConsoleStream` constructors remain available
without an import. A rootless file cannot import a catalog provider; a
roots-loaded entry requires one populated root (`33 §3.3`).

### 2.1 Proof-returning dependent `match` motives

When a surface `match` is checked against a known expected type, motive recovery
is part of elaboration. For a proof-returning dependent `match` (`34 §3.5`), the
expected type is itself a proposition, commonly `Equal A lhs rhs`, whose operands
mention the scrutinee directly or through a transparent/reducible expression. The
elaborator MUST treat this as an ordinary dependent eliminator into `Ω`, not as a
non-dependent match whose proof result is inferred from the first arm.

The required elaboration contract is:

1. Infer the scrutinee core term `s` and type `D p̄ ī`; reject non-inductive
   scrutinees with the ordinary `match` type error.
2. Infer/classify the expected target `E[s]`. If it classifies as `Ω_l`, this is
   a proof motive; if it classifies as `Type l`, this is ordinary large
   elimination. These two cases are both valid sorts for `Term::Elim`
   (`../10-kernel/14 §3`). The elaborator MUST NOT force an `Ω` target through
   `Type`, and MUST NOT coerce a `Type` target into `Ω`.
3. Recover the motive by generalizing the expected target over the scrutinee and
   indices: `M = λī x. E[x]`. Transparent aliases and reducible heads needed to
   expose the dependency, including `Equal` unfolding to kernel `Eq`
   (`../50-stdlib/53 §1`), are handled by the same WHNF/transparent-unfolding
   discipline used elsewhere in elaboration. If multiple incomparable
   generalizations remain possible, report an ambiguity/unsupported-dependent-
   motive error; do not choose one silently.
4. For each constructor method, check the branch body against the specialized
   target `E[cₖ fields]` under the constructor telescope and branch refinement
   (`34 §3.3`), including every direct, Π-abstracted, or nested lifted IH in the
   generated method type (`14 §3`–`§3.2`). A branch proof for `E[cᵢ ...]` is
   not acceptable in the `cₖ` branch unless the two propositions are
   definitionally equal after the existing kernel reductions. `Ω` proof
   irrelevance applies only after this type check succeeds at the same
   proposition.
5. Emit `Term::Elim { motive = M, methods, indices = ī, scrut = s }` and run
   the ordinary kernel re-check. The emitted motive may be an ascribed lambda
   when needed so the kernel can infer its codomain sort.

**Audit boundary.** A build that touches this area must classify failures at the
following layers, using Ken-owned reproducers rather than CAT-4 proof-search
speculation:

- **Surface motive construction.** Wrong abstraction of `E[s]` over the
  scrutinee or indices is an elaborator bug. If the emitted core is ill-typed,
  the kernel rejects fail-closed; an elaborator-only fix remains outside the
  TCB so long as `crates/ken-kernel`, `Cargo.lock`, and `trusted_base()` are
  unchanged.
- **Proof-sort handling.** A Type-vs-Omega failure on an otherwise well-formed
  proof motive means some layer tried to classify `Ω_l` as `Type l` (or the
  reverse). If this is in motive recovery, route Language. If the kernel's
  `Term::Elim` checker rejects a motive whose codomain is `Ω_l`, route Kernel
  plus Architect because `14 §3` already admits `Ω`-codomain motives.
- **`Equal` lowering under branch refinement.** `Equal` is transparent to `Eq`;
  branch specialization substitutes the constructor form into the equality
  operands before `Refl`, `Proved`, `J`, `absurd`, or library transport is checked.
  A wrong-specialized branch must still reject. An acceptance of such a branch
  is a soundness issue, not an ergonomic diagnostic bug.
- **Kernel `Term::Elim` checking.** The kernel checks the motive against
  `(Δ_i) → D p̄ Δ_i → sort`, each method against the constructor-specialized
  method type, the indices, and the scrutinee (`../10-kernel/14 §3`). If the
  kernel rejects a core term that satisfies those obligations, the finding is a
  kernel completeness bug. If it accepts a method that does not satisfy the
  specialized target, the finding is a TCB soundness bug and requires Architect
  plus Kernel review before build continues.
- **Fail-closed posture.** An implementation may reject a valid proof-returning
  dependent match while the mechanism is incomplete. It may not accept by
  dropping the dependency, replacing the proof target with a constant `Top`, or
  using proof irrelevance before branch methods have checked at their exact
  propositions.

**Expected green/red shape.** The minimized regression for this mechanism should
be smaller than the CAT-4 map proof but preserve the same load-bearing shape:
an option-like or two-constructor scrutinee, a target `P[s] : Ω` such as
`Equal R (f s) (g s)`, and branch bodies that close locally at `P[C0]` and
`P[C1 x]`. The positive case accepts. A sibling where one branch supplies a
proof for the other branch's specialized target rejects. A whole-body
`KernelRejected { TypeMismatch { expected: Type 0, found: Omega0 } }` on this
shape is not an acceptable final diagnostic; it must be classified to one of the
audit layers above.

**Mechanism split rule.** The semantic rule is one rule: dependent elimination
into a proof target. If the minimized reproducer shows separable implementation
work, split implementation only along these boundaries:

- **proof-motive sort recovery** — `Ω` vs `Type` motive classification and
  branch checking for a single-scrutinee proof target; this is required here;
- **generalized scrutinee dependency** — targets that mention a reducible term
  equal to a non-variable scrutinee, nested/multi-scrutinee matrix recovery, or
  other occurrence-selection ambiguity; split only if absent from the minimized
  required seed;
- **indexed-family dependent match** — non-empty index telescopes and
  index-impossible method synthesis remain the existing `34 §4.3`/L2-indexed
  surface unless the minimized proof-motive reproducer truly depends on them.

### 2.2 Dependent constructor declaration elaboration

For an explicit family declaration (`32 §1`, `34 §2`):

```ken
data D (Δ_p) : (Δ_i) -> Type where {
  C : (Δ_k) -> D Δ_p t̄
}
```

elaboration constructs the kernel inductive-family declaration of `14 §1`; it
does not encode constructors as opaque constants, records, smart constructors,
or class dictionaries.

The required elaboration contract is:

1. Elaborate the data-head parameter telescope `Δ_p` and classify the type after
   the colon as an index telescope `Δ_i` ending in `Type ℓ`. A declaration whose
   head does not end in a universe is a data-head error, not a kernel-family
   declaration.
2. For each constructor, elaborate its signature in the context `Γ, Δ_p`.
   Peeling leading explicit binders, implicit binders, and anonymous arrows
   gives the constructor telescope `Δ_k`. Earlier constructor binders are in
   scope for later argument types and for the final result indices.
3. Check the constructor codomain against the declared family: after ordinary
   transparent unfolding and WHNF exposure, it must be definitionally equal to
   `D p̄ ī`, where `p̄` are the data-head parameters in order and `ī` has the
   declared index arity. The index expressions are elaborated in `Γ, Δ_p, Δ_k`.
4. Emit the kernel constructor signature `(Δ_k) -> D p̄ ī` and the enclosing
   kernel inductive declaration. The kernel remains responsible for type
   checking constructor argument types, universe levels, strict positivity,
   W-style admission, nested structural admission, mutual rejection, and
   eliminator generation (`14 §1`/`§8`).
5. When a constructor argument contains recursive values through a declared
   strictly-positive parameter path, elaborate its methods against the
   source-indexed `All`-family application generated by `14 §3.2`. That type is
   available before any method body exists; method checking never depends on a
   completed method vector. A nested match refines the containing value and its
   `All` inhabitant in lockstep, using the aligned host/internal constructors.
   The corresponding branch context receives the motive instance for each
   exposed recursive child and the residual `All` inhabitant for each exposed
   enclosing child. Direct leaves, Π/W-style leaves, primitive Σ components,
   and composed positive-former paths follow the same structural projection.
   Structural recursion and proof-returning branch elaboration consume those
   entries; they do not synthesize an unchecked self-call, erase the lift, or
   expose the generated internal family and constructor names as surface names.

**Diagnostics and staging.**

- A result codomain whose exposed head is not `D`, whose parameters are not the
  declared data-head parameters, whose index arity is wrong, or whose codomain is
  not a family application is reported as a **bad constructor result target**
  naming the constructor and the expected family head.
- A negative recursive occurrence, a nested occurrence through an unknown or
  non-positive parameter, or a mutual-family shape is routed through the kernel
  admission verdict and surfaced at the constructor span; the elaborator does
  not implement a second positivity checker. Declared strictly-positive paths
  are current behavior: fresh `Bag Rose`, composed `Bag (Wrap Deep)`, and
  checked-transparent Sigma heads admit, and nested methods expose their checked
  Type- or Ω-classified results through the contextual selectors of §2.3.
  Individually marked generated-family, topology, sort, and method residuals
  remain staged. The live method residual is narrower: the unary residual
  `ProofWrap` Ω method passes the final kernel re-check, while a binary
  `ProofJoin` method combining two residual host fields reaches both
  associations and selectors before that final re-check reports a type mismatch.
- `{x : A} -> ...` in a constructor signature is an implicit telescope binder.
  Named-argument application and record-field labels inside explicit dependent
  constructor signatures are intentionally staged out; the old `C { f : A }`
  shorthand remains default-result sugar only.
- CAT-5 D3 is not implemented here and must not be routed through this feature.
  The CAT-5 `Source` surface remains governed by the existing CAT-5 contract and
  the immediate unblocker remains `KM-sigma-projection-execution`.

### 2.3 Nested-result association and selector classification

When match compilation creates the branch environment described by `34
§3.1.1`, it derives each structural-result association from the checked method
telescope. It does not infer an association from source names, constructor
names, a field's ordinary type alone, or an owner self-call.

For every nested structural occurrence that supplies a recursive method result,
the elaborator must establish one relation among the resolved source-field
binding, its structural support evidence, and that exact recursive method result.
The relation is valid only when all three belong to the same enclosing method
and support instance, designate the same structural occurrence, are in range,
and are one-to-one in both directions. A result or evidence term cannot serve
two fields, and a field cannot select two results. Validation precedes branch-
body elaboration; failure rejects the enclosing `match` without a guessed,
positional, or name-derived fallback.

For `recursive result for x` or `induction hypothesis for x`, name resolution
first resolves `x` to one surface binding. Either form proceeds only when that
binding has exactly one validated association in the current branch environment.
The elaborator then classifies the type assigned to the associated hidden result
by the checked method telescope. A `Type l` classifier requires
`recursive result for x`; an `Omega l` classifier requires
`induction hypothesis for x`. This classification never examines the sort of
the support-evidence term: that evidence may inhabit `Type` even when the hidden
result's type is classified by `Omega`.

A selector whose spelling disagrees with the result classifier rejects with
`RecursiveResultSortMismatch`, naming the exact required spelling. If unsolved
metavariables leave the result type ambiguous between `Type` and `Omega`, the
selector rejects with `RecursiveResultSortAmbiguous`; the elaborator never
defaults from programmer intent, proof relevance, or the support type. After
these checks it emits the associated hidden result term directly. It never
publishes the hidden term's name, adds a constructor-pattern field, changes the
type of `x`, or rewrites an ordinary call to obtain it. An arbitrary association
satisfying the rule is accepted without appearing in a carrier or constructor
allow-list.

Direct recursive and W-style fields do not acquire this association from their
existing direct/abstracted induction hypotheses. Their established match and
self-call elaboration is unchanged, including when they occur in the same
program as a nested structural field.

## 3. What elaboration must guarantee

- **Well-typed output.** Every emitted core term `check`s in the kernel; if it
  cannot produce one, it reports a precise surface error (not a kernel error).
- **No guessing past ambiguity.** Unsolved metavariables or ambiguous instances
  are surface errors with locations, never silently defaulted (except the
  *declared* defaults: numeric literals `35 §4`, level typical-ambiguity `12
  §4`).
- **Faithful sugar.** Desugaring preserves the surface's intended meaning; the
  round-trip (surface → core → behaviour) matches the surface semantics the
  chapters specify.
- **Totality routing.** Recursive definitions are emitted as eliminator
  applications where structural, else as δ-definitions gated by the kernel's SCT
  (`../10-kernel/17 §4`); a totality failure is surfaced from the kernel's
  verdict.
- **Determinism.** Same surface input → same core output (modulo metavariable
  names), so diagnostics and the protocol (`../20-verification/25`) are stable.

## 4. Errors and diagnostics

- **Surface type errors** (unification failure, unbound name, non-exhaustive
  `match`, ambiguous instance) are reported by the elaborator with source spans
  — these are *L1* errors, distinct from *L2* verification failures
  (`../20-verification/24`).
- The elaborator SHOULD recover and continue (report multiple errors, support
  the LSP), but its *accepted* output is always kernel-checked. Partial programs
  with verification holes still elaborate (the holes are obligations, `22`);
  programs with *type* errors do not (they have no well-typed core image).

Nested-result selector and association failures are L1 surface errors and fail
closed before a branch body is emitted. Their stable diagnostic names and
payloads are:

| Diagnostic | Raised when | Carries |
|---|---|---|
| **`StructuralResultOutOfScope`** | the operand of either selector resolves, but that binding has no exact structural-result association in the current branch | the selector span and resolved binding span |
| **`StructuralResultAssociationMissing`** | a nested structural occurrence requires an association, but no complete field/evidence/result triple can be derived | the enclosing match and source-field spans |
| **`StructuralResultAssociationDuplicate`** | a field, support-evidence term, or result term participates in more than one candidate association | the enclosing match span and every implicated source-field span |
| **`StructuralResultAssociationSwapped`** | otherwise local evidence/result terms are paired with different source fields or structural occurrences within the same support instance | the enclosing match span and both crossed field spans |
| **`StructuralResultAssociationForeign`** | an evidence or result term comes from another method, support instance, or enclosing match | the selector or enclosing-match span, the source-field span, and both provenance identities |
| **`RecursiveResultSortMismatch`** | the selected hidden result has a determined `Type l` or `Omega l` classifier, but the source uses the other classifier's selector | the selector and binding spans, the actual classifier, and the exact required spelling |
| **`RecursiveResultSortAmbiguous`** | the associated hidden result's type cannot yet be classified as `Type l` or `Omega l` because metavariables remain unsolved | the selector and binding spans, the unresolved result type, and implicated metavariables |

`UnboundName` remains the diagnostic when the operand identifier itself does not
resolve. None of these seven diagnostics may recover by exposing a hidden
binder, extending a pattern, treating the ordinary field value as its result,
or synthesizing an owner self-call. Missing, duplicate, swapped, and foreign
associations reject the enclosing match even when a guessed pairing would happen
to type-check; ambiguous result classification likewise never selects a spelling
by guess.

## 5. V0 — the minimal elaborator (Phase 1)

For the G1 vertical slice, V0 is a **minimal** elaborator: enough surface to
`parse → elaborate → kernel-check` a trivial dependently-typed program — named
functions (`view`), λ, application, local `let`, type ascription, the dependent
function type `(x : A) → B`, the universe `Type`, and a base type or two
referenced by name. The full inference, instances, `match`, sugar, and literals
grow in Phase 3 (WS-L, `§6`). Keeping V0 minimal de-risks the slice: it proves
the *pipeline shape* — surface → core → kernel verdict — before the elaborator's
complexity lands. V0's output is **kernel-re-checked** (the de Bruijn criterion,
`docs/PRINCIPLES.md`), so V0 is **not in the TCB**: a V0 bug yields a rejected
valid program or a poor diagnostic, never an unsound acceptance (`§1`).

This section pins V0 to implementation resolution. The subsections fix the exact
surface subset (`§5.1`), its concrete syntax and AST (`§5.2`), the
correctness-critical name-resolution-to-de-Bruijn pass (`§5.3`), the
bidirectional surface→core elaboration (`§5.4`), the end-to-end pipeline
(`§5.5`), the error taxonomy (`§5.6`), and the level-discipline reconcile
(`§5.7`). Anything not listed here is **out of V0** and owned by a later WP.

### 5.1 The V0 surface subset

V0's parser and elaborator handle **exactly** these forms — and nothing else
from `31`–`38`:

- **Declarations**
  - `view f (x : A) … : B = expr` — a named (possibly dependent) function; the
    binders `(x : A)` are a telescope desugaring to nested λ and Π (`§5.4`).
  - `let x : A = expr` — a top-level value definition.
- **Types** (the type-position grammar)
  - `(x : A) → B` — the dependent function type (Π); the non-dependent arrow
    `A → B` is the special case where `x ∉ B`.
  - `Type` — the universe, with an optional explicit level (`Type`, `Type 0`,
    `Type 1`, …); a bare `Type` gets an inferred level (`§5.7`).
  - a bare `ConId` — a base type referenced by name (e.g. `Nat`, `Bool`).
- **Expressions**
  - `λ x . expr` (ASCII `\ x . expr`) — λ-abstraction; binders are explicit.
  - `expr expr` — application (left-associative).
  - `ident` — a variable reference (resolved in `§5.3`).
  - `( expr : type )` — type ascription (a checking hint, `11 §1`).
  - `let x : A = expr; y : B = expr in expr` — one or more sequential local
    bindings; the one-binding form remains valid.

**Explicitly out of V0** (each owned elsewhere, do not absorb): `data`/`match`
(`34`, Team Language), `record`/modules (`33`), the proof-claim surface
(`prop` / `theorem` / attached `proof`, `20` / `33`), effects (`36`), FFI (`38`),
numeric and other literals (`35`), implicit arguments `{x : A}` and the
unification that inserts them (`§2.2`–`§2.3`), instance resolution (`§2.5`),
and `match` compilation (`§2.6`). All V0 arguments are **explicit**; V0
performs **no implicit insertion**.

**Base types.** V0 does not declare inductives. The base types it references
(`Nat`, `Bool`) are assumed **pre-declared** in the kernel environment `Σ` as
opaque constants at `Type 0` (`Nat : Type 0`, `Bool : Type 0`; `11 §4`,
`declare_postulate`, `18 §4`). V0 resolves a `ConId` by name against `Σ` and
emits the corresponding constant `c` (`11 §1`); it never synthesises a base
type's *values* (no literals in V0). The smallest end-to-end program needs no
base type at all:

```
view id (A : Type) (x : A) : A = x
```

parses (`§5.2`) → resolves names to de Bruijn indices (`§5.3`) → elaborates to a
core term (`§5.4`) → is accepted by the kernel's `check`/`infer` (`18 §3`).

### 5.2 The V0 parser (concrete syntax → surface AST)

V0 reads the **brace form** of the grammar; layout (`31 §6`) is OQ-syntax and
out of V0 scope. The token set is the minimal lexer of `31 §8`: the keywords
`view let in Type`, the punctuation `( ) : = . ;` and the arrow `->`/`→`, the λ
spelling `\`/`λ`, lowercase-initial `ident` (term variables) and
uppercase-initial `ConId` (base types). The concrete grammar is the minimal
EBNF of `32 §8`; reproduced here for the elaborator's view of it:

```
decl   ::= "view" ident binder+ (":" type)? "=" expr
         | "let"  ident (":" type)?         "=" expr
binder ::= "(" ident+ ":" type ")"
type   ::= "(" ident ":" type ")" "->" type    -- dependent Π
         | type "->" type                       -- non-dependent arrow
         | "Type" level?                         -- universe (level optional)
         | ConId                                 -- base type by name
expr   ::= ("\" | "λ") ident+ "." expr          -- lambda
         | expr expr                             -- application (left assoc)
         | "let" let_binding (";" let_binding)* "in" expr
         | "(" expr ":" type ")"                 -- ascription
         | ident                                 -- variable
         | ConId                                 -- base type used as a term
         | "Type" level?                         -- universe used as a term
let_binding ::= ident (":" type)? "=" expr
level  ::= NAT                                   -- 0, 1, 2, …
```

The last two atoms reflect that **types are terms** (`../10-kernel/11 §1`): a
base type (`Nat : Type 0`) and a universe (`Type n : Type (suc n)`) are ordinary
terms and may appear in expression position — e.g. the body of `let x : Type =
Type in x`. `->`/Π appears only in *type* position (after `:` or in a binder),
so a bare function type is not a V0 expression.

`->` is right-associative; application binds tightest; ascription `:` is
loosest (`32 §6`). The parser emits a **surface AST** carrying source spans on
every node (for `§5.6` diagnostics):

```
Decl ::= ViewDecl name (binder list) (Type option) Expr   -- params, result, body
       | LetDecl  name (Type option) Expr

Expr ::= EVar  name span                  -- unresolved: still a name
       | EApp  Expr Expr span
       | ELam  name Expr span               -- single binder (see desugaring below)
       | ELet  (nonempty LetBinding list) Expr span
       | EAsc  Expr Type span
       | ECon  name span                    -- base type used as a term
       | EUniv (level option) span          -- Type / Type n used as a term

LetBinding ::= name (Type option) Expr span -- name, annotation, RHS

Type ::= TPi   name Type Type span          -- (x : A) -> B   (x bound in B)
       | TArr  Type Type span               -- A -> B         (sugar: x ∉ B)
       | TUniv (level option) span          -- Type | Type n
       | TCon  name span                    -- base type ConId
       | TVar  name span                    -- a type-position variable (e.g. A)

binder ::= (name list) Type                 -- (x y z : A)
```

A type-position identifier may be a base type (`TCon`, uppercase) or a bound
type variable (`TVar`, lowercase, e.g. the `A` in `(A : Type) → A`); the case
distinction (`31 §2`) tells them apart at parse time. Names in `EVar`/`TVar`
are still surface names; `§5.3` replaces them with de Bruijn indices.

### 5.3 Name resolution → de Bruijn (the correctness-critical core)

This is the **one** pass where V0 can silently produce a *well-typed-looking but
wrong* core term: a capture or mis-scoping bug yields a term the kernel will
happily check — against the wrong binder. The kernel cannot catch it (it only
sees indices, which would resolve to *something*), so V0 must get it right. The
algorithm is the standard scope-stack walk:

```
resolve(scope, node):                  -- scope: name list, innermost first
  case node of
    EVar(name):
      i := indexOf(scope, name)         -- first (innermost) match, 0-based
      if i = none:  error Unbound(name, node.span)
      return RVar(i, name)              -- keep name for diagnostics only
    ELam(x, body):
      return RLam(x, resolve(push(x, scope), body))   -- single binder
    EApp(f, a):
      return RApp(resolve(scope, f), resolve(scope, a))
    EAsc(e, t):
      return RAsc(resolve(scope, e), resolveTy(scope, t))
    ECon(c):   return RCon(c)             -- base type as a term; resolved in Σ
    EUniv(l):  return RUniv(l)            -- Type / Type n as a term
    ELet(bindings, body):
      return resolveLetGroup(scope, ∅, bindings, body)

resolveLetGroup(scope, seen, bindings, body):
  case bindings of
    []:
      return resolve(scope, body)                 -- every group name is in scope
    LetBinding(x, tyopt, rhs, span) :: rest:
      if x ∈ seen: error DuplicateLocalBinding(x, span)
      tyopt' := mapTy(resolveTy(scope), tyopt)     -- x NOT in its own annotation
      rhs' := resolve(scope, rhs)                 -- x NOT in its own RHS
      tail' := resolveLetGroup(push(x, scope), seen ∪ {x}, rest, body)
      return RLet(x, tyopt', rhs', tail')          -- existing single-binder node

resolveTy(scope, ty):
  case ty of
    TPi(x, A, B):
      A' := resolveTy(scope, A)
      B' := resolveTy(push(x, scope), B)          -- x bound in B (only)
      return RPi(x, A', B')
    TArr(A, B):
      return RArr(resolveTy(scope, A), resolveTy(scope, B))   -- no binder
    TUniv(lvl):  return RUniv(lvl)
    TCon(c):     return RCon(c)                    -- base type, resolved in Σ later
    TVar(name):
      i := indexOf(scope, name)
      if i = none:  error Unbound(name, ty.span)
      return RVarTy(i, name)

indexOf(scope, name):                  -- de Bruijn: distance to nearest binder
  scan scope from the front (innermost); return the 0-based position of the
  first entry equal to name, or none.
```

**Desugaring to single binders.** Lambda and Π binder groups are flattened to
nested single-binder forms in a parse pre-pass, *before* resolution, so their
resolved AST (`RLam`, `RPi`) is uniformly single-binder:

- a λ over several names `\x y z . e` → `\x . \y . \z . e`;
- a binder group `(x y z : A)` → three Π/λ binders each of type `A`;
- a `view f (x : A) (y : B) : C = body` → nested λ over the parameter telescope
  with the declared type read as the matching nested Π `(x : A) → (y : B) → C`.

A local binding group is lowered during the scope walk instead: `b1; ...; bn`
becomes `RLet(b1, RLet(..., RLet(bn, body)))` in source order. Resolving before
each recursive step is load-bearing: earlier names enter scope for every later
annotation and RHS, while a binding cannot see itself or a later name. The
duplicate-name check runs over the source group before lexical shadowing could
make a repeated sibling appear to be an ordinary nested shadow. The resulting
resolved and core terms are structurally identical to the explicitly nested
single-binding spelling, modulo source spans.

Parameter binders thus enter the scope stack left-to-right (outermost first),
exactly as λ/Π binders do (`§5.4`). The output is a **resolved AST** (`RVar` /
`RVarTy` carry an index; binder sites retain the source name for error messages
only — the index is what elaboration emits).

**Properties this pass must have:**

1. **Shadowing is by stack discipline.** An inner binder of the same name hides
   an outer one because `indexOf` returns the *first* (innermost) match. No
   special shadowing logic is needed or permitted — getting this from the stack
   is what makes it correct.
2. **A binder scopes only where the grammar says.** In `(x : A) → B`, `x` is in
   scope in `B` but **not** in `A`. In a local binding group, `x_i` is absent
   from its own annotation and RHS, present in every later binding, and present
   in the body (there is no local recursion). The pseudocode pushes each binder
   on exactly the right recursive call.
3. **Unbound is a name-resolution error**, raised *here* with a source span
   (`§5.6`), never deferred to the kernel.

**Worked shadowing case** (the load-bearing guard — AC4). The guard must be
**discriminating**: correct resolution and a capture bug have to produce
*observably different* outcomes, or the test passes vacuously and catches
nothing (the discriminating-case discipline). A program whose body merely
*rejects* under both resolutions does **not** qualify — the verdict, or the
emitted index, has to differ. The right shape pairs a shadowing binder of a
**different type** than the intended one with a codomain the **intended**
binder satisfies:

```
view f (A : Type) (x : A) : Type -> A = \B . x
```

Its declared type is `(A : Type) → (x : A) → (Type → A)`, i.e.
`Pi(Univ 0, Pi(Var 0, Pi(Univ 0, Var 2)))`. Resolving the body `\B . x`, the
scope stack at the occurrence of `x` is (innermost first):

```
[ B ,  x ,  A ]      -- from \B , then the params (x : A)(A : Type)
  0    1    2
```

`indexOf(scope, "x")` skips `B` (name `B` ≠ `x`) and matches at **index 1** —
the outer `x` parameter (type `A`). The elaborated core is
`Lam(Univ 0, Lam(Var 0, Lam(Univ 0, Var 1)))`; checked against the declared
type, the body `x : A` meets the codomain `A` (`Var 2` under the three binders),
so it **kernel-accepts**. A capture bug that instead resolved `x` to the
innermost binder (**index 0** = `B : Type`) would emit `… Lam(Univ 0, Var 0)`,
whose body has type `Type ≢ A` — the kernel **rejects**. The two resolutions
give **opposite verdicts**, so the case genuinely exercises the resolver.

The discriminating signal is the **resolved index itself** (`Var 1`, not
`Var 0`); conformance asserts it **structurally** on the emitted core term —
verdict-independent, so the guard holds even where a kernel verdict alone would
be ambiguous (`§5.6`, AC4). (Contrast the tempting non-example
`… : (A : Type) → A = \A . x`: the inner λ shadows with the *same* name and
type-role as the codomain binder, so *both* the correct and the captured
resolution reject — the test would pass vacuously and guard nothing.) This case
is **required**, not optional: name resolution is the one V0 pass whose errors
the kernel cannot backstop — a mis-resolution that stayed well-typed would be a
silent, well-typed-but-wrong term (`§1`).

### 5.4 Elaboration — surface → core (the algorithm)

Elaboration is **bidirectional** (`§2.3`, `18 §3`): `check` pushes a known type
inward, `infer` synthesises one. It runs on the *resolved* AST (indices, not
names) and emits core terms (`11 §1`). V0's minimal forms keep it small: `infer`
for variables, applications, and ascriptions; `check` for λ and `let`; a single
`infer`-then-convert fallback everywhere else.

Both judgments below carry an implicit `owner_label: String`. An enclosing
named declaration supplies its derived label; a public standalone-expression
API requires its caller to supply a stable semantic audit owner explicitly.
Every recursive `infer`/`check` call preserves that context. The label is never
derived from the expression being checked.

```
infer(Γ, e) → (Term, Type):
  case e of
    RVar(i):                                          -- 11 §1 variable
      A := lookup(Γ, i)                               -- type at de Bruijn index i
      return (Var(i), A)
    RApp(f, a):                                       -- 13 §1 Π-Elim
      (f', tf) := infer(Γ, f)
      Pi(x, A, B) := whnf(Γ, tf)  or error NotAFunction(f.span, tf)
      a' := check(Γ, a, A)
      return (App(f', a'), subst(B, a'))              -- B[a'/x]
    RAsc(e, t):                                       -- 11 §1 ascription
      A := elabType(Γ, t)
      e' := check(Γ, e, A)
      if introTail(e'): return (Ascript(e', A), A)    -- kept: the kernel cannot
                                                      -- infer an introduction form
      return (e', A)                                  -- otherwise erased after check
    RUniv(Some n):  return (Univ(n), Univ(suc n))     -- 12 §1 U-Type
    RUniv(None):    u := freshLevelMeta()
                    return (Univ(u), Univ(suc u))     -- 12 §4 (solved in §5.7)
    RCon(c):        return (constOf(Σ, c), typeOf(Σ, c))  -- base type as a term
    RVarTy(i):      return (Var(i), lookup(Γ, i))     -- type-pos var, term pos

check(Γ, e, expected) → Term:
  if e = RCon("Axiom"):
    id := declare_postulate(Σ, owner_label, [], expected)
    return Const(id)                                     -- checked-mode intercept
  case (e, whnf(Γ, expected)) of
    (RLam(x, body), Pi(y, A, B)):                     -- 13 §1 Π-Intro
      body' := check(extend(Γ, A), body, B)           -- under x : A; B already binds y≡x
      return Lam(A, body')                            -- core λ carries its domain A
    (RLam(_, _), notPi):
      error LambdaVsNonFunction(e.span, notPi)
    (RLet(x, tyopt, rhs, body), expected):            -- 11 §1 let
      (rhs', A) := case tyopt of
                     Some t -> let A = elabType(Γ, t) in (check(Γ, rhs, A), A)
                     None   -> infer(Γ, rhs)
      body' := check(extend(Γ, A), body, expected)
      return Let(A, rhs', body')                      -- let _ := rhs' : A in body'
    (e, expected):                                    -- 18 §3 mode switch (Conv)
      (e', inferred) := infer(Γ, e)
      if convert(Γ, Type ℓ, expected, inferred):  return e'      -- 17 §3.3
      else  error TypeMismatch(e.span, expected, inferred)
        -- convert compares the two *types* at their common universe Type ℓ,
        -- exactly as the kernel's (Conv) mode switch does (18 §3).

elabType(Γ, t) → Term:                                -- type-position elaboration
  case t of
    RPi(x, A, B):                                     -- 13 §1 Π-Form
      A' := elabType(Γ, A)
      B' := elabType(extend(Γ, A'), B)
      return Pi(A', B')                               -- (x : A') → B'
    RArr(A, B):
      A' := elabType(Γ, A)
      B' := elabType(Γ, B)                            -- same Γ: source has no binder
      return Pi(A', weaken(B'))                       -- lift past the unused Π binder
    RUniv(Some n):  return Univ(n)                    -- Type n      (12 §1)
    RUniv(None):    return Univ(freshLevelMeta())     -- bare Type   (12 §4, §5.7)
    RCon(c):        return constOf(Σ, c)              -- base type by name (11 §4)
    RVarTy(i):      return Var(i)                     -- a type-position bound variable
```

`introTail(e')` holds when the tail of `e'` (`e'` itself, or recursively the
body of a core `let`) is an introduction form the kernel checks but cannot
infer (18 §3.1): a λ, pair, reflexivity proof, quotient class, or truncation
element. Its checked type is retained for later kernel inference; other
checked ascriptions are erased. No surface expression elaborates to a
quotient class yet, so that arm has no surface witness; the work that adds a
surface quotient-class introduction adds its RAsc conformance case.

**`Axiom` is a checking-mode elaborator intercept, not a kernel term.** The
intercept runs before ordinary constructor lookup and requires the `expected`
type supplied by `check`; there is no corresponding inference rule. It calls
`declare_postulate` with that expected type. The kernel classifies the type and,
on success, admits a fresh typed, body-less opaque declaration; elaboration
returns only an ordinary constant reference to that declaration. An ill-formed
expected type is rejected by the ordinary declaration check. No `Axiom` node is
emitted into core syntax and no kernel judgment recognizes one.

Because the rule depends only on checking mode, `Axiom` is legal in every term
position that has an expected type, including an instance field or a nested
operand checked against a known parameter type. Its postulate label comes from
the current semantic owner (`18 §4.2`): either the enclosing named declaration
or the explicit caller of a public standalone-expression API. The public API's
owner argument is required and non-optional, so an ownerless call is
unrepresentable. The label is never inferred from the expression, source
position, module, allocation order, session counter, gensym, or a generic
sentinel such as `"standalone expression"` or `"test"`. The declaration sugar
`axiom N : T` is only
`theorem N : T = Axiom` (`32 §1`): it does not deprecate, remove, hoist, or
otherwise restrict expression-position `Axiom`. Multiple `Axiom` occurrences
within one semantic owner legitimately receive the same owner label while
`declare_postulate` gives each a distinct `GlobalId`.

Notes tying each clause to the kernel:

- **`Lam` carries its domain.** The core λ is `λ (x : A). t` (`11 §1`,
  `13 §1` Π-Intro); V0 takes the domain `A` from the *expected* Π, so the
  emitted λ and the Π agree by construction — there is no separate annotation to
  drift. This is why λ is a **`check`** form, never `infer` (an unannotated λ
  has no inferable domain in V0).
- **Application is `infer`.** The head's type is whnf-reduced (`17 §3.2`) to
  expose a Π; the argument is `check`ed against the domain; the result type is
  the codomain with the argument substituted, `B[a'/x]` (`13 §1` Π-Elim). V0
  never guesses the head type.
- **The mode switch is the only conversion call.** Every non-canonical `check`
  falls to `infer`-then-`convert` (`18 §3`), the algorithmic (Conv) rule. V0
  surfaces a `convert = false` as a `TypeMismatch` with the *surface* span
  (`§5.6`); it does **not** insert a `cast` (V0 has no `Eq` proofs to cast
  along — casts are a Phase-3/observational concern, `16`). Because the K1
  kernel's `convert` is total and decidable (`18 §3`, `17 §5`), the switch
  always returns a definite yes/no.
- **No unification across terms.** V0's only metavariables are **level** metas
  (`§5.7`); term-level inference is the explicit bidirectional walk above. This
  keeps V0 far simpler than the full elaborator (`§2.3`), which is licensed
  because V0's surface is explicit-enough that nothing else needs solving.

The emitted core term is **fully explicit**: de Bruijn indices, explicit domains
on every λ and Π, and explicit levels on every `Univ` (`§5.7`). It contains no
metavariables — V0 solves all level metas before emission — so the kernel
receives exactly the language of `11 §1`.

For a local binding group, `resolveLetGroup` has already produced the existing
nested `RLet` chain. The `RLet` clause above therefore elaborates `b_1` under
the incoming context, extends that context for `b_2`, and continues
left-to-right until it checks the body under every group binding. It emits the
same ordered nest of existing core `Let` terms as the explicitly nested surface
spelling. There is no grouped core term, new conversion rule, recursion
mechanism, or trusted-base entry.

### 5.5 The pipeline

V0 is a straight-line pipeline from source text to a kernel verdict; the kernel
is the sole judge and is never bypassed.

```mermaid
flowchart LR
  src["surface text"] --> lex["lex (31 §8)"]
  lex --> parse["parse (32 §8)"]
  parse --> sast["surface AST"]
  sast --> res["resolve names (5.3)"]
  res --> rast["resolved AST (de Bruijn)"]
  rast --> elab["elaborate (5.4)"]
  elab --> core["core Term (11)"]
  core --> kern["kernel check / infer (18 §3)"]
  kern --> ok["Ok rechecked term"]
  kern --> err["Err diagnostic"]
```

Each stage can fail and is the origin of one error class (`§5.6`): the lexer and
parser raise **parse errors**; resolution raises **unbound-name errors**;
elaboration raises **lambda-vs-non-function** and surfaces the kernel's
**type-mismatch**. The accepted output is **always** a core term that the
kernel's `infer`/`check` (`18 §3`) has re-derived a type for — V0 emits the
term and reports the kernel's verdict; it has no acceptance path of its own.

### 5.6 Errors

V0 produces three error classes, each tagged with a source span and attributed
to the stage that raised it (`§4` — these are L1 surface errors, distinct from
L2 verification failures):

- **Parse error** — from the lexer/parser (`31 §8`/`32 §8`), with the span of
  the offending token or region.
- **Unbound name** — from name resolution (`§5.3`), naming the unresolved
  identifier with its span. Raised *here*, never deferred to the kernel (an
  unbound name has no de Bruijn index to emit).
- **Type mismatch** — from the kernel's `convert`/`infer` failing on the emitted
  core term (`18 §3`, `17 §3.3`), re-surfaced at the originating *surface* span
  with the expected and inferred types. Includes `NotAFunction` (a non-Π head in
  application) and `LambdaVsNonFunction` (a λ checked against a non-Π), which V0
  detects structurally before the kernel call.

V0 SHOULD recover and report multiple errors where it can (parse and
name-resolution errors compose across independent declarations; the LSP wants
this, `§4`), but its **accepted** output is always kernel-checked — a program
with a type error has no well-typed core image and is rejected, never partially
admitted (`§3`).

### 5.7 Level-discipline reconcile

Per the standing directive, every formation rule in `§5.4` that produces or
manipulates a universe level is given its **explicit** level computation and
reconciled against `10-kernel/12-universes.md` — citing the section, not merely
deferring to it.

- **Universe (`elabType` `RUniv`).** `Type n` elaborates to `Univ(n)`, and the
  kernel types it by `Univ(n) : Univ(suc n)` — the **(U-Type)** rule, `12 §1`.
  There is **no** `Type n : Type n` and no `Type : Type` (Girard's paradox,
  `12 §1`); V0 emits a concrete `n`, so the kernel checks the literal rule. A
  **bare** `Type` elaborates to `Univ(?u)` for a fresh level metavariable `?u`
  (`§5.4`); `?u` is solved during elaboration (below) and the emitted core has
  an explicit level — the kernel **never** receives a level metavariable
  (`12 §4`).

- **Dependent function type (`elabType` `RPi`/`RArr`).** `(x : A) → B`
  elaborates to `Pi(A', B')`; the kernel types it by the predicative
  **(Π-Form)** rule, `13 §1` / `12 §2`:

  ```
    Γ ⊢ A' : Type ℓ₁     Γ, x : A' ⊢ B' : Type ℓ₂
    ──────────────────────────────────────────────
    Γ ⊢ (x : A') → B' : Type (max ℓ₁ ℓ₂)
  ```

  The function type takes the **`max`** of domain and codomain levels and does
  **not** drop to a lower universe (predicativity, `12 §2`) — V0 stores no level
  on the `Pi` node (it is derived by the kernel), so there is nothing for V0 to
  get wrong here *except* not inventing a level: V0 emits `Pi(A', B')` and lets
  (Π-Form) compute `max`. For the trivial `id`, `(A : Type 0) → (x : A) → A` has
  level `max(suc 0, max 0 0) = 1` by (Π-Form) over the two nested Πs — `Type`
  itself sits at `Type 1`, its element `A` at `Type 0`.

- **Non-cumulative (`OQ-2`, `12 §3`).** `A : Type ℓ` does **not** give
  `A : Type (suc ℓ)`; lifting is **explicit**. V0 inserts **no** implicit lifts
  and has no subtyping — a "universe too low" mismatch is surfaced as a
  `TypeMismatch` (`§5.6`), not silently coerced. (Cumulative ergonomics are a
  later untrusted-elaborator concern, `12 §3`; V0 does not pay that cost and the
  kernel never sees a subtyping query.)

- **Level metavariable solving.** V0's only metavariables are levels. Solving is
  a semilattice unification over `ℓ ::= 0 | suc ℓ | max ℓ ℓ | ?u` (`12 §1`):
  constraints arise where two universes must agree (e.g. an ascription forcing
  two `Type`s equal). An **unconstrained** `?u` is defaulted to `0` — *typical
  ambiguity*, the one declared level default (`12 §4`, `§3`). After solving, V0
  emits the explicit level; the kernel re-checks each level equality as an
  ordinary decidable level conversion (`12 §1`, `17 §3.6`) at every use, so a
  wrong solve is caught by the kernel, not trusted. Level abstraction is only at
  top-level declarations (`12 §4`); V0 emits explicit level arguments on any
  polymorphic-constant use and never makes a level a first-class term.

- **Decidable level equality.** Level comparison during the mode switch and at
  every `Univ` is the kernel's `convLevel` (`17 §3.6`) over the semilattice laws
  (`max` associative/commutative/idempotent, `max ℓ 0 = ℓ`, `suc (max ℓ₁ ℓ₂) =
  max (suc ℓ₁) (suc ℓ₂)`, `12 §1`). It is total and decidable, so the level
  side of conversion never stalls — consistent with the K1 kernel contract
  (`18 §3`).

This reconcile confirms V0's level computations are exactly those of `12`:
universes step by `suc`, function types take the predicative `max`, lifting is
never implicit, unconstrained levels default to `0`, and every level reaching
the kernel is explicit and decidably checked.

## 6. Instance resolution — the algorithm (Lc)

> **impl-ready (Lc).** The algorithm-level elaboration of the `where C A`
> discharge (step `§2.5`) and the coherence policy (`33 §5.5`, ADR 0008). The
> *shapes* (class→record, instance→value, constraint→implicit) are `33 §5`; this
> is the **resolution procedure**, its **termination metric**, and the
> **diagnostics**. **No new kernel feature** — the search is proof search over
> the landed record/Σ machinery, and its termination is the **landed SCT**
> (`../10-kernel/17 §4`) on the reified dictionary group (§6.4).

### 6.0 Class-field purity metadata (SURF-2)

Class-field purity is an additive surface/elaboration check over the `33 §5.2`
class-record shape. It is not a second class system and not a kernel feature.

**Parse/store.** The class field grammar is:

```
class_field ::= field_purity? field_name ":" type
field_purity ::= "const" | "fn" | "proc"
```

The parser stores the optional keyword with the field declaration, e.g.
`Decl::ClassDecl.fields` becomes declaration-order triples
`(Option<DefKeyword>, field_name, field_type)` or an equivalent field record.
`None` means the field is unmarked and keeps the pre-SURF-2 behaviour.

During `elab_class_decl`, the elaborator registers the keyword as class metadata
parallel to the existing field vectors:

```
ClassInfo {
  field_names    : Vec<String>,
  field_types    : Vec<Term>,
  field_purities : Vec<Option<DefKeyword>>,
  ...
}
```

`field_types` remains the only input to the emitted right-nested Σ telescope and
to the kernel-computed class sort (`33 §5.1`). `field_purities` is erased before
kernel emission: it must not affect the class type, the Σ chain, `sort_sigma`,
property-vs-structure classification, orphan/overlap policy, or
`trusted_base()`.

**Class-field marker validation.** A marked class field is validated at class
declaration time against the field's declared type/telescope, before any
instance exists. The classifier input is the field signature read from
`field_types[i]`, not an implementation expression and not a hidden field-binder
list. Thus `const seed : Int` and `fn unary : Int -> Int` are well-shaped pure
fields; `const bad : Int -> Int`, `fn bad : Int`, and `proc bad : A -> A`
reject unless the declared type itself carries the effect/row-polymorphic shape
that earns `proc`. The `proc traverse` field in `56 §5.1` is the intended
positive case: its declared telescope is row-polymorphic through the abstract
applicative argument, so the stored marker is earned by the field signature.

**Instance-field enforcement.** Instance elaboration still computes field values
in class-declaration order and checks each implementation against its
properly-substituted expected type (`compute_ordered_field_values`, `33 §5.3`).
For a marked field, the same step also checks that the field implementation is
compatible with the already-stored field classification, reusing the existing
SURF-1 static-purity classifier/check (`36 §1.6`):

- `None` — no keyword to satisfy. As for every field, the row of the
  implementation must be covered (`33 §5.2`).
- `Some(Const)` / `Some(Fn)` — the implementation must classify as pure with
  the corresponding explicit-value-arity rule; false-purity/effect escape is a
  hard L1 error.
- `Some(Proc)` — the implementation must classify as `proc` by the existing
  SURF-1 criteria, including the row-variable/effect-polymorphic case. A
  best-case pure instantiation does not downgrade the field; the declared field
  signature is what is checked.

This check is a factorization/reuse of the definition-level
`check_surface_purity` path, not a parallel classifier. A mismatch is reported
at the instance field span with the declared class field and expected keyword in
the diagnostic; it is not deferred to the kernel.

**Projection classification.** `.field` projection continues to elaborate to
the same Σ projection term (`proj1(proj2^i(d))`) with the same substituted field
type. In addition, when the base is a known class dictionary, `infer_proj`
consults `ClassInfo::field_purities[i]` and attaches that static-purity
classification to the projected expression. Therefore, if
`Traversable.traverse` is declared `proc`, a use such as `d.traverse` classifies
as `proc` at the call site and routes through the ordinary effect/purity checks.
An unmarked field attaches no keyword; its row is released as for every
field (`33 §5.2`).

**Build extension points.** The minimal implementation surface is exactly the
existing class path: the parser's class-field loop accepts an optional
`DefKeyword`; the class AST carries it; `ClassInfo` stores it parallel to
`field_names`; the instance Σ-Intro field check enforces it through the SURF-1
purity path; and `RExpr::RProj`/`infer_proj` returns the projection's stored
field purity to downstream classification. No `crates/ken-kernel` or
`Cargo.lock` change is in scope.

### 6.1 The instance environment (built from declarations)

Resolution reads an **instance environment** the elaborator accumulates as it
processes `instance` declarations (`33 §5.3`). Each accepted instance registers
one entry:

- **key** — `(class C, head-type h)`, where `h` is the **outermost type
  constructor** of the instance's head (`head(List a) = List`, `head(Int) =
  Int`); the arguments under `h` are matched at resolution.
- **value** — the instance record value (or, for a **parameterised** instance
  `instance C (F ā) where C Gᵢ ...`, the **dictionary-builder** — a function
  from the sub-constraint dictionaries to the `C (F ā)` record, §6.4).
- **registration is gated** by the **orphan check** (`33 §5.3`) and the
  **overlap check**: registering a second entry under an existing
  `(C, h)` key for a **structure** class is the overlap error (§6.7), caught at
  declaration. Property (Ω) classes are never keyed for canonicity — they need
  no registry beyond "an instance exists."
- A compiler-installed floor head has no source head-owner module. The orphan
  check therefore accepts its canonical instance only on the class-owner arm.
  For the key `(Ord, Nat)`, `Nat` is the exact floor family; the defining
  module is `Core.Classes.LawfulClasses`, because that module defines `Ord`.
  The same rule places canonical parameterised `(Ord, Pair)` and
  `(DecEq, Pair)` entries in that class-owning module, keyed by the exact
  compiler-origin floor `Pair`. Re-export or ambient floor membership can carry
  and select those dictionaries but never changes their declaration provenance.
  `Data.Numeric.Nat.Order` does not register a second `(Ord, Nat)` entry, and no
  Pair facade becomes a head owner.

### 6.2 The search procedure

Discharging an inserted implicit `{d : C A}` (`33 §5.4`) runs `resolve`:

```
resolve(Γ, C, A) → Term:                       -- returns the dictionary for  C A
  s := sortOf(Γ, recordType(C, A))             -- the class record's KERNEL sort (33 §5.1)
  h := head(A)                                  -- outermost type constructor of A
  case s of
    Omega:                                       -- PROPERTY class — coherence is free
      d := anyRegisteredInstance(C)              -- all instances defeq (16 §1); first found
        or error NoInstance(C, A, span)
      return d                                    -- never ambiguous: any instance does
    Type:                                         -- STRUCTURE class — canonical convention
      case lookupAll(instanceEnv, C, h) of
        []        -> error NoInstance(C, A, span)             -- 33 §5.5 / §6.7
        [inst]    -> dischargeSubConstraints(Γ, inst, A)       -- recurse (§6.4), then build
        c₁,c₂,… -> error AmbiguousInstance(C, A, [span c₁, span c₂, …])
                    -- names ALL viable candidates; NEVER a silent pick (AC3)
```

- **The sort is the switch (`AC4`).** `resolve` consults the **kernel-computed
  sort** of the class record (`33 §5.1`), not a flag: `Ω` ⇒ property branch
  (any instance), `Type` ⇒ structure branch (canonical). A single procedure
  serves both kinds; the discriminant is structural.
- **Determinism + no guessing (`§3`).** For a structure class the `(C, h)` key
  admits **at most one** registered entry (overlap is rejected at declaration,
  §6.1); the lookup is therefore a function. Two viable candidates surfacing at
  search time (e.g. via a genuinely ambiguous head) is the **ambiguity error
  naming both** — never a default. `resolve` inserts a `d.opᵢ` **projection**
  (`13 §2`) for each class-operation use in the body.
- **Coherence (`AC1`).** Because the key is `(C, head(A))` and the registry has
  one canonical entry per key, the **same** `(class, head-type)` resolves to the
  **same** instance at every site — "the `Ord A`" is a function of `A`,
  program-wide, the property the law-carrying prover relies on (ADR 0008).

### 6.3 Sub-constraints and the built dictionary

A parameterised instance carries its own constraints:

```
instance Ord (List a) where Ord a { … }     -- needs an  Ord a  to build  Ord (List a)
```

`dischargeSubConstraints` resolves each sub-constraint (`Ord a`) **recursively**
via `resolve`, then applies the instance's builder to the found
sub-dictionaries, yielding the `Ord (List a)` record value. The recursion is
what §6.4 must bound.

### 6.4 Termination — the landed SCT on the reified dictionary group

Instance search terminates by the **existing** size-change checker
(`../10-kernel/17 §4`), **not** a second termination mechanism. A parameterised
instance's builder (`mkOrdList : {a} → Ord a → Ord (List a)`) is *itself*
non-recursive — it takes its sub-dictionary as a parameter — so the recursion
that must be bounded is the **resolution's**, and the reuse is literal via
reifying that resolution:

- **Reify the resolution as a dictionary-definition group.** Discharging a goal
  `C A` that needs sub-goals `C Gᵢ` emits one δ-definition per **distinct**
  `(class, type)` sub-goal reached — `d⟦C A⟧ := mkInst (d⟦C G₁⟧) …` — admitted
  through the real `declare_def` / **`declare_recursive_group`**
  (`check.rs:983`, `sct_check` at `:1033`). The edges of this group are exactly
  the instance-dependency graph.
- **Bound by the landed `sct_check`.** `declare_recursive_group` runs
  **`sct_check`** on that group at **admission time**, under the **structural
  subterm order**
  (`17 §4.2`) keyed on each node's **head-type**: a sub-goal's head-type (`a`,
  `Gᵢ`) is a **strict structural subterm** of its parent's (`List a`, `F ā`). A
  **well-founded** instance chain (`Ord a ⇒ Ord (List a)`: `a ⊏ List a`) yields
  a group that either bottoms out or strictly descends — **`sct_check` accepts**
  (`AC6`-accept). A **cyclic / non-decreasing** set (`instance C A where C A`,
  or `C a ⇒ C (F a)` with `F` non-decreasing) yields a node that transitively
  **references itself with no head-type decrease** — a recursive group
  `sct_check` **rejects** (`AC6`-reject) — a **declaration/admission-time**
  error with a non-termination diagnostic, *never a search-time hang*.
- **Why this is not a second checker.** The reified resolution *is* a
  δ-recursive definition group; the kernel already bounds those. Termination is
  decided by
  the **real landed `sct_check`** — the producer-grep target for `AC6` is that
  path (`check.rs`), not a bespoke instance-graph traversal. The elaborator's
  search additionally maintains the goal stack and can short-circuit a
  non-decreasing step for a faster diagnostic (the same `17 §4.2` metric), but
  the **authoritative** bound is the kernel SCT on the reified group — the two
  agree by construction.
- **Reification faithfulness (NORMATIVE — the load-bearing requirement).** The
  SCT bound is sound **only if** the reified group's δ-recursion **mirrors the
  actual resolution recursion** — one node per distinct sub-goal, one edge per
  `dischargeSubConstraints` call (§6.3), the head-type carried per node. A
  reified group that dropped an edge (or keyed a node on anything but the
  resolution sub-goal) would make `sct_check` bound the **wrong** recursion, so
  a non-terminating search could slip an accepting SCT verdict. The build MUST
  emit the group as the exact image of the resolution graph; **`AC6` is
  discriminating on this** — the non-terminating case must reach reject **via
  `sct_check` on the real reified group** (grep the producer), not via an
  elaborator-side proxy that could diverge from what the kernel checks.

### 6.5 Named-instance explicit passing (bypasses search)

A named instance value `byLength : Ord String` (an ordinary `let`/`view` of
record type, `33 §5.5`) is passed by **making the implicit explicit** at the
call site — the surface `f {d = byLength} x` / positional dictionary application
(grammar `32`, the implicit-as-explicit form). Elaboration binds `d := byLength`
**directly**, so `resolve` is **not called** for that argument. Explicit passing
therefore **cannot perturb** implicit canonicity (§6.2): at the same type, an
*implicit* `where Ord String` still runs `resolve` and selects the **canonical**
`Ord String` (`AC5`). Explicit and implicit are distinct code paths — one is
value application, the other is search.

### 6.6 `derive` — generate a candidate, let the kernel re-check

`derive (DecEq, Show)` (`33 §5.6`) runs a **generator** per derivable class:

```
deriveInstance(C, dataDecl D) → instance candidate:
  build the operation bodies by structural recursion over D's constructors
    (e.g. DecEq: eq (Cᵢ x̄) (Cⱼ ȳ) = i==j && ⋀ eq xₖ yₖ ; Show similarly)
  build the law proofs (e.g. DecEq.ok) by the same structural recursion
  assemble the record value  (op̄ , law̄) : C D
  emit it through declare_def  ── the KERNEL re-checks ops AND proofs
```

Generation is **untrusted**: the candidate is admitted by the **real
`declare_def`** (§6.4's path), so a malformed generated instance — a wrong
op body, an unprovable law — **fails the kernel check**, not a soft elaborator
gate (`AC7`, soundness). **Producer-grep:** the derive path MUST emit its
candidate through `declare_def`/kernel-check; a test that *inserts a ready-made
dictionary* and re-checks a downstream consumer is green-vs-green (it re-tests
the consumer, not derivation). Derivable classes are a fixed structural list;
a non-structural class is not derivable (`33 §5.6`).

### 6.7 Diagnostics (T1-protocol, with spans)

Each resolution failure is an **L1 surface error** (`§4`) carried on the
**T1 agent protocol** (`../20-verification/25`) with source spans:

| Diagnostic | Raised when | Carries |
|---|---|---|
| **`OrphanInstance`** | an `instance C T` names neither `C` nor `T` in its module (`33 §5.3`) | the instance decl span; the class + head-type |
| **`OverlappingInstances`** | a second instance registers under an existing `(C, h)` structure key (§6.1) | **both** instance decl spans |
| **`AmbiguousInstance`** | search finds ≥2 viable candidates for a structure goal (§6.2) | the use-site span; **all** candidate spans |
| **`NoInstance`** | no registered instance for `(C, head(A))` | the use-site span; the wanted `C A` |
| **`NonTerminatingInstances`** | the reified dictionary group fails `sct_check` (§6.4) | the offending instance span; the non-decreasing cycle |

Never a silent pick and never a hang: ambiguity and non-termination are
**reported**, per `§3` (no guessing past ambiguity) and ADR 0008.

### 6.8 Landed vs. net-new (producer-grep honesty)

All of `class`/`instance`/`where`/`derive` — surface, AST, parser, the instance
environment, and the search — is **net-new** (no landed producer today; the
conformance suite drives the code the Lc build creates, grepping it is the real
elaborator path, not a synthetic "class" literal). The **soundness-critical**
ACs bottom out in **landed** producers: `AC7` (`derive`) and every instance
ride the real **`declare_def`** re-check (`check.rs`); `AC6` (termination) is
the real
**`sct_check`** on the reified dictionary group (§6.4); the record/Σ
encoding targets the landed kernel forms **`Term::Sigma`, `Term::Pair`,
`Term::Proj1`, and `Term::Proj2`** (`13 §2`); and
property-class coherence is the landed **Ω-PI** (`16 §1`). The net-new logic is
the *desugaring, the orphan/overlap check, and the search*; the *trust root it
rests on is landed and unchanged* — subsume-don't-proliferate.

### 6.9 Standard-operator call completion

An occurrence of a standard operator (`33 §6.1`) is written with two operands,
while the bindings behind `≤` and `≥` take four arguments — a carrier, a
dictionary, and the two values. The elaborator **completes the omitted prefix**
at the use site and then checks a **fully saturated ordinary application** in
the kernel. No new term former, no special call shape, and nothing reaches the
kernel that an explicit fully-applied call could not have written by hand.

Completion proceeds in the order: infer the operand carrier; then resolve the
required dictionary by the ordinary instance search of `§6.2`, or, for `≠`,
select the registered comparator for that carrier (`33 §6.2`); then check the
saturated application. A failure at any step is an ordinary elaboration error
at the occurrence, never a silent fallback to a different meaning.

**The policy binds to the defining `GlobalId` and its checked telescope, never
to the occurrence's glyph text.** Three consequences follow, and each is a way
an implementation gets this wrong:

- **A renamed standard binding still completes.** Import aliasing and
  re-export republish the same canonical identity (`33 §4.3`), so an occurrence
  reaching `ord_leq_at` under any path or alias completes. The glyph is not
  what is recognised.
- **An unrelated local `≤` stays ordinary.** A user's own operator with that
  spelling has a **different** `GlobalId` and receives no completion. It
  elaborates exactly as its own declaration says, and shadowing or importing it
  does not capture the standard meaning.
- **A partially applied standard binding stays partially applied.**
  `ord_leq_at Nat d` is a valid two-argument application yielding a function,
  and completion does **not** reinterpret it as a four-argument call in need of
  a prefix. Completion supplies a prefix for an occurrence written in operator
  position; it does not rewrite explicit applications.

This policy is implementable **only because** `33 §6.1` makes the standard
meanings ordinary top-level bindings. A class **method** has no `GlobalId`: a
class elaborates to a record type (`33 §5.2`) whose fields are names within it,
and `d.leq` is a projection out of a dictionary value, not a global. Text that
described `≤` as *"the `leq` method of `Ord`"* would name something the policy
has nothing to key on. `ord_leq_at` is a binding with a canonical identity
whose **body** projects `leq`; the identity is what completion recognises, and
the projection is an implementation detail of that binding.

### 6.10 `∈` — carrier-first completion

`∈` completes by the policy of `§6.9` and adds no second dispatcher. One rule
is specific to it, and it is load-bearing:

**Infer the RHS carrier FIRST.** For `q ∈ c`, elaborate `c`, resolve the one
canonical `Membership` dictionary for its head by the ordinary search of
`§6.2`, project the provider's `Query`, and only then check `q` against that
type. **The LHS is never used to guess among carrier meanings.**

The order is not a preference. A provider is keyed on the container's head
(`33 §5.5`), and the query type is determined *by* the provider — so inferring
from the LHS would have to guess which carrier was meant in order to know what
the LHS should be, which is the circularity carrier-first avoids. An
implementation that infers from the LHS will appear to work wherever the query
type happens to be unambiguous and will diverge exactly where two providers
accept the same query type over different containers.

A missing provider, an ambiguous one, or a container with no admitted provider
is an **ordinary instance-resolution error** at the occurrence (`§6.7`), never
a fallback to a different meaning and never a silent acceptance.

Completion keys on `membership_member_at`'s `GlobalId` and its checked
telescope, on exactly the terms `§6.9` states — so a renamed or re-exported
membership binding still completes, a user's own `∈` does not, and an explicit
partial application stays partially applied.

## 7. What WS-L/WS-V must deliver here (V0, then L-stream)

The elaborator: scope resolution, implicit insertion, bidirectional HM+dependent
inference with unification up to conversion, level inference, instance
resolution, `match`→`elim_D` with exhaustiveness, full sugar expansion, and
obligation emission — all producing kernel-checked core, with stable surface
diagnostics. Proof-returning dependent `match` motives add the focused
`34 §3.5`/`§2.1` seed: a positive `Ω`-target case and a wrong-specialized-branch
negative that classify any Type-vs-Omega whole-body rejection to a named layer.
**V0** delivers the minimal slice (G1); the rest grows with the
surface. **Instance resolution (§6)** is the **Lc** slice — the search
algorithm, its landed-SCT termination, and the T1 diagnostics. Conformance:
`../../conformance/surface/elaboration/` — well-typed-output invariant (every
accepted program's core image checks), ambiguity-is-an-error cases, and
`match`-exhaustiveness compilation; `../../conformance/surface/classes/` — the
Lc suite (`33 §5` + §6): coherence, orphan/overlap, property-vs-structure by
sort, named-explicit escape, SCT termination, `derive`-kernel-checked, and the
prover-citable law field.
