# The surface taxonomy: built-in, prelude, standard-package

> Status: **Normative** for the built-in/prelude/package **line** and the
> minimality invariant; the concrete membership lists grow with WS-L (each entry
> settled by the derivation-path table, `../../conformance/surface/taxonomy/`).
> This is the organizing chapter for the everyday surface: it fixes *what must
> be primitively provided* versus *what is ordinary Ken*, mirroring the kernel
> discipline at the surface. It elaborates the operator principle — **built-ins
> = the minimum set from which everything else is built; everything beyond is a
> standard package** — and makes it a **soundness** property, not just an
> ergonomic one.

## 1. The principle — the surface is a small generating core plus derived Ken

The kernel is a small audited trust root; everything else is re-checked. The
surface mirrors this: a **minimal built-in set** (the surface analog of the TCB)
generates the everyday surface, and everything else is **ordinary Ken** the
kernel re-checks. Minimality is not an aesthetic — it is **TB-Sound +
TB-Complete at the surface** (`../60-security/64 §1.1`):

- a "built-in" that is actually Ken-**derivable** is **bloat** — a surface
  over-claim, the over-large-TCB failure (surface TB-Sound: no phantom
  built-in);
- a "package" with **no** derivation path from the built-ins is a **hidden
  built-in** — an assumption that slipped in unlisted (surface TB-Complete: no
  hidden built-in).

### 1.1 The invariant (normative)

> **The surface built-in set ≡ the surface `trusted_base()` delta.** A prelude
> or standard entry that has a Ken-**derivation witness** lands as a re-checked
> `definition` (a `declare_def`, **out** of `trusted_base()`); only an entry
> with a genuine **irreducibility witness** stays a `postulate`/`primitive`
> (**in** `trusted_base()`). So the set of surface built-ins and the audited
> trusted base **coincide** — the surface analog of TB-Complete's
> choke-point-equals-filter (`64 §1.2`).

This makes "built-in vs package" **the same line** as "audited trust-root vs
re-checkable Ken." The derivation-path table (CV's `/conformance` artifact) that
proves the taxonomy *is* simultaneously the TCB-hygiene proof: it drives the
invariant in **both** directions — no built-in has a derivation path
(irredundant) and no package/prelude entry lacks one (complete).

The **built-in name set B** for resolution and binding protection (`33 §3.3`)
spans two trust tiers: the irreducible kernel/built-in vocabulary of §3 and the
closed, re-checked prelude of §4. A name being permanently available and
unshadowable does **not** put its Ken-defined declaration in `trusted_base()`;
the invariant above applies to the irreducible tier, not to every name in B.
Keeping the prelude minimal limits the names authors cannot bind.

## 2. The three tiers

| Tier | What it is | Trust level | In `trusted_base()`? |
|---|---|---|---|
| **Built-in** | irreducible — cannot be defined in Ken from other built-ins | the **surface TCB**: audited primitives / assumed at the boundary | **yes** (primitive/postulate) |
| **Prelude** | Ken-defined and **always present**: a primitive signature names it, or internal provision exposes one canonical checked identity | re-checked `definition` | **no** |
| **Standard package** | Ken-defined, **optional**, explicit `import` | re-checked `definition` | **no** |

The two lower tiers are both **re-checked Ken** (out of the trusted base); they
differ only in **availability**. A prelude entry is always in scope because the
primitive-signature closure needs it or because source must reach one canonical
internally provided identity. A package is imported. "Always there" ≠
"irreducible" — a prelude entry is a definition the kernel re-checks, not a
trust-root assumption.

## 3. The built-in set — the surface TCB (irreducible)

Exactly these are primitively provided; each is irreducible (there is no more
primitive Ken to define it from):

- **Primitive types + the literal affordance** — the types
  `Int`/`Float`/`String`/`Bytes` (`35`, `37`) are admitted via
  `declare_primitive` (item-2, in the base once); the parser's reading of a
  literal token is base syntax. `Char` is instead the checked transparent
  refinement over `Int` (`18a §5.9`, and therefore the signature-arm prelude
  member in §4), not a surviving primitive type. Each literal *value* is a
  **primitive-constant term** of its type — computed, so **out** of
  `trusted_base()` (§6; the current per-literal `declare_postulate` is the
  highest-volume hygiene item). The type
  is irreducible; nothing is more primitive than the machine representation the
  primitive ops compute on.
- **Audited primitive operations** (`../10-kernel/14 §5`) — machine
  arithmetic/comparison and the `String`/`Bytes` primitives, each a
  `Decl::Primitive` whose registered `Op` symbol dispatches runtime evaluation
  on values. These bottom out in the interpreter's audited `prim_reduce`
  surface and are **not** Ken-definable. Registration alone does not make an
  operation compute in kernel conversion. The specified exceptions are
  the registered Int and UInt8 literal rules (`../10-kernel/16 §2.2`) and
  the checked-literal `string_to_list_char` view (`../10-kernel/17 §1`); other
  registered Ops remain opaque until K3. An equation over a neutral Op result
  needs a visible proof assumption rather than computation by `Refl`.
- **The effect / FFI boundary** — `foreign` and the base `IO`/effect primitive
  (`[Console]`/`[FS]` etc., `38`, L5/L7). I/O cannot be pure Ken; the boundary
  is a listed assumption.
- **Base elaborator syntax** — the language forms themselves: λ, application,
  `let`, `match`, annotation, `data`/`view`/`instance`, refinement types, the
  **operator-infix + fixity** affordance, **`if`-sugar**, and the **minimal
  `module`/`import`** (F3a). These are how source becomes core; they are not
  values one could define.

Everything else on the everyday surface is one of the two re-checked tiers
below.

## 4. The prelude tier — Ken-defined, always-present, closed

Some Ken-definable types must be present before ordinary source-unit
resolution. There are two reasons. A built-in primitive may name the type in
its signature: comparison primitives have type `Int → Int → Bool`, so `Bool`
must already exist even though it is ordinary `data Bool = True | False` Ken
(§6, F1). Or the implementation may already have installed one canonical,
kernel-checked identity that the surface contract requires source to name and
that a source declaration cannot recreate. That identity may originate at the
kernel boundary or in the compiler bootstrap: both are language internals that
the prelude bridges to the surface. This is the surface analog of the kernel's
`Top`/`Bottom`/`tt` prelude (`64 §1`): fixed Ken vocabulary excluded from
`trusted_base()` yet always present in a closed set. The
internal-provision arm also admits a checked operation when an exact-ID
native reader and independent source-name need both hold; it is not
limited to inductive type identities.

> **Prelude membership rule (normative, checkable).** A Ken-defined,
> source-resolved identity is in the prelude **iff** at least one of these
> arms has a witness:
>
> 1. **Signature arm.** A built-in primitive's type signature names the type.
> 2. **Internal-provision arm.** Before source-unit elaboration, the
>    implementation has installed one canonical identity through ordinary
>    kernel checking, and a **native mechanism is keyed to that exact
>    identity** — the kernel, the elaborator's exact-ID reader, the effect
>    reifier, erasure/lowering, or the host runner — so that a source
>    declaration of the same structure allocates a distinct `GlobalId`
>    that **fails to interoperate** with that mechanism
>    rather than reproducing the identity. The witness records which mechanism
>    does the keying and whether the origin is the kernel boundary or the
>    compiler bootstrap. The surface contract independently requires programs to
>    name that exact identity — even at a single boundary, such as the Program-I
>    entrypoint. The two are a conjunction: a bootstrap-installed identity that
>    no mechanism is keyed to (a source equivalent would serve) is bloat, and so
>    is a machinery-keyed identity that no surface contract makes source name.
>
> The prelude is the **closed union** of the two witnessed inventories, never a
> fallback to arbitrary compiler globals. Presence in the compiler's global map
> is not an internal-provision witness. Each member has an explicit internal
> origin and exact pre-source identity; a missing or substituted identity fails
> closed. A signature-arm type that no primitive signature names is bloat. An
> internal-provision identity with no independent source-reachability
> requirement, or whose identity source can reproduce, is likewise
> bloat. A missing witnessed member is a gap. Kernel syntax and native
> formers remain built-ins and are referenced directly rather than
> duplicated as prelude bindings.
>
> A companion operation joins an internal-provision member's floor-binding
> closure only when that member's surface contract names it, its checked type is
> keyed to the member's exact `GlobalId`, and floor installation reuses the
> companion's exact pre-source `GlobalId`. This is a closed companion inventory,
> not authority to expose arbitrary compiler helpers.

**Reserved-name specificity (normative for every internal-provision
admission).** Because authors cannot bind a name in B anywhere, a new
reserved spelling must closely enclose the identity's meaning, not consume a
generic name for a narrow intrinsic. A generic constructor can be made
specific by type qualification; a generic name not covered by that route
needs a rename before admission. Spec owns public spelling in `35`/`38`
and the [ledger](30-intrinsic-ledger.md); any rename lands atomically with
the floor identity, roster/count, catalog callers and fixtures.
`NotFound`, `Other` and `Unsupported` are admitted only as
`IOError.C` paths, with no bare reservation or rename. `write` is a
package name, not a reserved floor spelling; package qualification
resolves its specificity probe. The Console carrier is source-renamed
from generic `Stream` to `ConsoleStream`; its `Stdout` case resolves
only as `ConsoleStream.Stdout`, not as a bare reservation.
`Instant` passes specificity as a type with a scoped `Instant.MkInstant`
constructor, not a bare `MkInstant` reservation. The clock promotion adds
two scoped types by the same rule: `MonotonicInstant` with
`MonotonicInstant.MkMonotonicInstant`, and `Deadline` with
`Deadline.MkDeadline`. Neither constructor leaf is a bare reservation.
`Success` and `Failure` have passed it as the qualified paths
`ExitCode.Success` and `ExitCode.Failure`; neither bare spelling joins B.
A per-type scoped-constructors choice supplies specificity
structurally: `IOError.NotFound` is unambiguous without reserving
bare `NotFound`. Type qualification is supported in expressions
and patterns for every data type (`34 §1`), even when its constructors
remain bare. The property changes only source visibility and the B
inventory, never a constructor's checked identity or the number of floor
identities.

The prelude is a **second minimality target** — the same TB-Sound discipline
(`is_prelude` is exactly `{Top, Bottom, tt}`, no catch-all) applied at the
surface. The signature inventory is obtained by traversing the type of every
built-in primitive declaration and collecting its Ken-defined type identities;
it is not a census of selected registration helpers. That inventory is exactly
**`{Auth, Bool, Char, List, Option, ResourceKind, Result, Utf8Error}`**:

- comparisons name `Bool`, and the `String ↔ List Char` operations name `List`
  and `Char`;
- `bytes_at`/`bytes_slice` name `Option`, while `bytes_decode` names `Result`
  and `Utf8Error`;
- the opaque primitive former `Cap : Auth → Type` names `Auth`, and
  `Resource : ResourceKind → Type` names `ResourceKind`.

The internal-provision arm adds `{Nat, Pair, Decimal}` and the five
kernel-machinery-keyed proposition and equality members
`{Equal, Prop, Proved, Top, Bottom}`. This is one general arm over
internal origin, not a Pair-specific exception or third membership
route. `Nat` is the kernel-origin member: the ordinary checked
inductive `data Nat = Zero | Suc Nat` that source must use as the
canonical natural/index carrier. `Pair` is the compiler-bootstrap
member: one checked transparent type identity whose surface meaning
is the non-dependent kernel Sigma (`34`). The five proposition/equality
members are each keyed to the kernel's own machinery, so a
source-defined equivalent fails to interoperate (`../10-kernel/16 §1`):
`Top` and `Bottom` are the kernel's `Ω₀` truth and falsity prelude
constants and `Proved : Top` their canonical proof; `Equal` is the
surface-nameable definition whose body **is** the kernel's computing
observational equality `Eq` (a source `data Equal` forfeits `Eq`'s `J`/`refl`
computation); `Prop` is the surface-nameable alias for the proposition sort
`Ω₀` (its own kernel type is `Type (suc 0)`, its body is `Ω₀`), present only
because the surface grammar has no `Ω` token and used only in type-annotation
position. Each is a kernel constant or a re-checked definition — **out** of
`trusted_base()` exactly as the original ten, adding no entry.

`Decimal` is the compiler-bootstrap, checked transparent type identity
required by §35 §2.3. The elaborator types `d` literals against the
pre-source `Decimal` identity (or its unfolded internal type), and its
`+`, `-`, `*` and `==` dispatch selects the existing pre-source
operations through that unfolded type identity. A same-spelled source
definition allocates a different identity and cannot replace either
native reader. The checked alias has no public constructor family;
its representation remains internal. Source needs `Decimal` without
an import, so this exact checked identity joins the internal-provision
floor, not a package home or a new primitive.

`SocketAddress` is the checked Net address type of `38 §1.13`. The
prelude declares it before source, and its exact identity is keyed: the
checked Net acquisition operations and `socket_local_address` are typed
against it, and the prelude records its three representation constructor
IDs as canonical runtime roles. A same-spelled source declaration
allocates a different identity that those operations reject. Source must
name the one identity from two homes with no import edge between them:
`Capability.Net.Stream` and the `SocketResource (Option SocketAddress)`
case of `Capability.System.Error`'s refusal envelope. So it joins the
internal-provision floor, not a package home. The family is scoped and
constructor-private: `PrivateSocketIPv4`, `PrivateSocketIPv6` and
`PrivateSocketUnix` are hidden at their qualified paths, no bare
constructor name enters B, and values come only from the Stream smart
constructors. `Capability.Net.Stream`'s `export SocketAddress`
republishes the same checked identity and allocates none, as does
`Capability.Net.Datagram`'s (`38 §1.13.1`), which also re-exports the
Stream smart constructors. Floor
admission alone adds no postulate or `trusted_base()` entry.

The entrypoint-ABI contract (`33 §3.2.1`) adds five checked, pre-source
identities under the same internal-provision arm: `ExitCode`,
`ProcessInput`, `ProgramCaps`, `HostIO`, and `Prod`. The admission check
constructs its expected `main` type from those exact identities;
`ProcessInput`'s environment field contains `Prod Bytes Bytes`. A
same-shaped source declaration cannot replace them. `HostIO` is a
**type-level function** of the authority and result type, not an inductive
family with a constructor. `Prod` is retained as a distinct inductive
family, not retargeted to the existing `Pair`: its `MkProd` constructor
is selected by native environment-pair consumers, whereas `Pair` is a
kernel Sigma with no constructor ID. Retargeting that representation is
outside this admission.

Three effect/clock source-required checked identities also satisfy the
internal-provision arm: `Unit` is the canonical effect-response result named
by `36 §1.1` and §2.1, with its exact pre-source type ID captured in
`PreludeEnv.unit_id` and its constructor keyed by the effect runtime;
`Coproduct` is the canonical signature sum required by `36 §2.3` and
§4.5.7, with its exact pre-source type ID in `PreludeEnv.coproduct_id`
and its injection IDs selected by native composition;
`Instant` is the source-named clock result in `36 §1.1`, with its
pre-source `MkInstant` constructor ID selected by the native clock response
and its exact `Instant` parent. A same-shaped source declaration of any of
the three cannot replace the checked identity. The three type names pass
the specificity rule: the generic injections and clock constructor are
qualified as `Coproduct.InL`, `Coproduct.InR`, and
`Instant.MkInstant`; `Unit` keeps its bare `MkUnit` constructor.

`ITree` satisfies the same internal-provision conjunction. The
compiler installs one kernel-checked inductive before source resolution
and captures its `PreludeEnv.itree_id` with the checked `Ret` and `Vis`
constructor IDs. Effect lowering and the host interpreter select that
family and its constructors by exact identity; a same-shaped source
`ITree` cannot substitute for the installed family. The effect surface
independently requires programs to name `ITree` and construct its
`Ret`/`Vis` nodes (`36 §2.1`, §2.4). The source-required type enters the
floor under its existing spelling, not as a primitive or a new kind of
membership witness. Its complete constructor family is scoped as
`ITree.Ret` and `ITree.Vis`: the unchanged checked constructor IDs
remain reachable, while bare `Ret` and `Vis` are neither floor names
nor reserved spellings. Other source declarations may bind those bare
names under the ordinary non-B clash and visibility rules (`33 §3.3`).

Six FS/resource families also satisfy the internal-provision conjunction.
Native code produces or reads their exact checked constructor IDs, which
fix their parent type identities; independently, `38 §1.3.1` and
`§1.7.1–2` require source to name those types. `FileError` carries public
file-operation failures; `IOError` carries their thirteen distinct causes,
including `Revoked`; and `CreatePolicy` selects the `writeFile` creation
mode. `BufferSpan` crosses the bounded transfer operations, `TransferCount`
is carried by read/write progress, and `ResourceError` carries distinct
resource failures. A same-shaped source type cannot replace any of these
six families. None is a new primitive or a trusted-base entry. Native
`CreatePolicy` suffix readers still require the unchanged artifact leaf
`CreatePolicy::CreateNew` (and its sibling policy leaves); constructor
scoping changes source paths, not these checked identities or leaves.

Five further scoped families meet that same two-witness rule:
`ReadProgress` and `WriteProgress` are the checked results of bounded
buffer and pipe transfers (`38 §1.7.2`, §1.11); `ResourceOpenMode`
selects the checked FS acquisition mode (`38 §1.3.1`); `MappingProt`
selects the checked mapping protection (`38 §1.9`); and `ChildExit`
is the checked result of waiting for a child (`38 §1.11`). Native
operation signatures and result handling use each family's exact
pre-source identity and constructor IDs, while the surface must name
the matching type and its public cases. A same-shaped source family
cannot replace a native-keyed identity. The five types, not their
constructor leaves, are new counted floor members. All five families
are scoped; source names the cases only as `T.C`.

The Console stream carrier and the character comparator meet the same
internal-provision conjunction. The host interpreter selects the exact
checked `Stdin`, `Stdout`, and `Stderr` constructor IDs and their parent;
native lowering reads their pre-source stable-symbol leaves from an
operand typed by the canonical Console carrier. Source must name that
carrier and its selectors for console input and output. The generic
source spelling `Stream` conflicts with the distinct §37 library
`Stream`, so the admitted source type is `ConsoleStream`, with the
complete constructor family available only as `ConsoleStream.Stdin`,
`ConsoleStream.Stdout`, and `ConsoleStream.Stderr`. The native artifact
leaves retain their pre-source `Stream::C` spelling and exact checked
IDs; this source rename does not allocate another family.
`eqChar` is a checked comparator operation, not a type: the Char
`==` plan and character literal matching select its registered exact
ID, while §34's literal equality and §37's character operations
require the canonical comparator to be source-nameable. String
literal patterns must read that same registered ID rather than a
mutable spelling lookup. The candidate rekeys that reader, so a
same-spelling source declaration cannot change its comparator.

The direct-ITree source vocabulary has four further internal-provision
members. The exact checked `ConsoleOp` carrier and `console_resp` response
family are selected by the effect reifier and native Console operations;
source needs them to construct a direct Console tree with a plain-value
leaf. `ConsoleOp` is scoped as the complete `ConsoleOp.Read`,
`ConsoleOp.Write`, `ConsoleOp.Flush`, `ConsoleOp.IsTerminal` family;
none of those four cases is bare-reserved. The space desugarer selects
the checked `bind` and `resp_coproduct` identities by exact ID; direct
State and composed-effect trees need both, and a direct Console tree
needs the generic sequencing identity. The floor spelling of that
sequencing identity is **`itree_bind`**, not the colliding generic
`bind`: it resolves at the captured checked ID. Bare `bind` is not
reserved or ambiently bound to the compiler sequencer; a user
`fn bind` is legal under the ordinary non-B rules. The response
operation keeps the specific spelling `resp_coproduct`.
These four admissions allocate no new checked identity and add no
`trusted_base()` entry. HostIO-only uses can still migrate to the
checked `host_bind` and related wrappers without admitting their
`FSOp`, `AmbientOp`, `fs_resp` or `ambient_resp` internals.

Thus the closed **floor-identity roster** has sixty-four names: the exact
checked identities source may name without an import, not a type
roster. **`{Auth, Bool, Bottom, BufferSpan, Char, ChildExit,
ConsoleOp, ConsoleStream, Coproduct, CreatePolicy, Deadline, Decimal,
DirEntry, DirectoryHandle, DirectoryProgress, Equal, ExitCode, FileError, FileKind,
FileMetadata, FileOperation, FileTime, GroupAccount, HostIO,
IOError, ITree, Instant, List, MappingProt, MonotonicInstant, Nat, Nonblocking,
Option, Pair, ProcessIdentity, ProcessInput, Prod, ProgramCaps, Prop,
Proved, ReadProgress,
ReadResult, ResourceError, ResourceKind, ResourceOpenMode, Result,
SocketAddress, StateOp, SystemNames, SystemProcessors, Top, TransferCount,
Unit, UserAccount, Utf8Error, WriteProgress,
console_resp, eqChar, itree_bind, resp_coproduct, resp_state,
run_state, state_get, state_put}`**. The prior forty-seven identities,
`ConsoleOp`, `console_resp`, `itree_bind` and `resp_coproduct` are
re-checked; floor admission alone adds no postulate or `trusted_base()`
entry. Their qualified constructors and the Pair companions are
separate from this 64-name count. These identities are not all types:
`Top` and `Bottom` are proposition constants, `Proved` is a proof
binding, `HostIO` a type-level function, and `console_resp`, `eqChar`,
`itree_bind`, `resp_coproduct`, `resp_state`, `run_state`, `state_get`
and `state_put` are checked operations. Bare `get`, `put` and `bind`
are not floor names or reserved by these operations. The definable
`And`/`Dec`/`Yes`/`No` stay **out** (source-constructible, with a
`Core/Logic` package home, and no internal-provision witness). The
`Empty` needed by `space` desugaring is different: its identity is
captured before source elaboration and read by exact ID
(`prelude.empty_id`), but no surface contract independently requires
source to name it. It belongs internally, not in the floor. The
source name `Empty` is provided by the explicit-import catalog package
`Core.Logic.EmptyDec`, not by the prelude; its checked identity
is distinct from the compiler's. `Pair`'s floor-binding closure contains the
exact three companions `{mk_pair, pair_fst, pair_snd}`. They are operations,
not type members. Their checked types reference the canonical
`Pair` identity, and their bodies use the kernel pair-introduction and
projection formers. The four-name surface
`{Pair, mk_pair, pair_fst, pair_snd}` reuses the compiler-installed transparent
`GlobalId`s; floor installation declares nothing, allocates no identity, and
adds no `trusted_base()` entry. Kernel `Sigma`/`Pair`/`Proj1`/`Proj2` remain
representation and computation authority, not provider declarations or another
identity family.

For an inductive floor member, constructor names are governed **per type** by
the scoped-constructors property (`33 §3.3`, `34 §1`). An unscoped floor type
reserves its whole kernel-recorded constructor family as bare names in B; a
scoped floor type reserves **only the type name**, and its constructors are
reachable solely as `T.C`, not reserved as bare spellings. No source entry
admits a partial constructor family, and each constructor's parent remains
the exact floor identity. Abstract or constructor-private visibility still applies
(`33 §4.2`); qualification cannot expose a hidden constructor. The existing
`ResourceKind` floor is scoped: `ResourceKind.FsHandle`,
`ResourceKind.Buffer`, `ResourceKind.Mapping`, `ResourceKind.SpawnPlan`,
`ResourceKind.ChildProcess`, `ResourceKind.PipeRead`,
`ResourceKind.PipeWrite`, `ResourceKind.SocketListener`,
`ResourceKind.SocketStream`, `ResourceKind.SocketDatagram`,
`ResourceKind.ReadinessSet`, `ResourceKind.EventCounter`,
`ResourceKind.MonotonicTimer`, and `ResourceKind.SignalClaim` are the
fourteen public constructor paths, not additional bare names in B.
`ExitCode` is scoped: `ExitCode.Success` and `ExitCode.Failure` are
available, not bare `Success`/`Failure`. `ProgramCaps` is scoped: its runner-minted
`MkProgramCaps` has no bare reservation; when visible, it uses the
qualified path `ProgramCaps.MkProgramCaps`. Its existing visibility is
unchanged. `Coproduct` and `Instant` are scoped:
`Coproduct.InL`, `Coproduct.InR`, and `Instant.MkInstant` resolve to
their exact checked constructor IDs, whereas bare `InL`, `InR` and
`MkInstant` do not enter B. `MonotonicInstant` and `Deadline` likewise
admit only `MonotonicInstant.MkMonotonicInstant` and `Deadline.MkDeadline`
at their exact checked IDs; bare `MkMonotonicInstant` and `MkDeadline`
do not enter B. The five host-fact types likewise expose only
`SystemNames.MkSystemNames`, `SystemProcessors.MkSystemProcessors`,
`ProcessIdentity.MkProcessIdentity`, `UserAccount.MkUserAccount` and
`GroupAccount.MkGroupAccount` (§38 §1.17), not the bare leaves.
`ITree` is scoped as a complete family:
`ITree.Ret` and `ITree.Vis` retain their exact constructor IDs, while
bare `Ret` and `Vis` do not enter B and may be bound by source.
`ConsoleStream` is scoped as a complete family: only the type name
enters the counted floor, while `ConsoleStream.Stdin`,
`ConsoleStream.Stdout`, and `ConsoleStream.Stderr` reach their exact
pre-source constructor IDs. Bare `Stdin`, `Stdout`, and `Stderr` do not
enter B; the unrelated source name `Stream` is not reserved.
`ConsoleOp` is also scoped as a complete four-case family: only its
type name enters the counted floor; its `Read`, `Write`, `Flush` and
`IsTerminal` cases resolve as `ConsoleOp.C` at their exact IDs, not
as bare B names.
`FileError` is unscoped: `MkFileError` is bare and reserved. `IOError`
is scoped as the complete thirteen-cause family: each source path is
`IOError.C` (including `IOError.NotFound`, `IOError.Other`,
`IOError.Unsupported` and `IOError.Revoked`), and no bare cause enters B.
`CreatePolicy` is scoped: `CreatePolicy.CreateNew`,
`CreatePolicy.CreateOrTruncate`, `CreatePolicy.CreateOrKeep`, and
`CreatePolicy.CreateNewPrivate` resolve to their exact checked IDs; no bare
policy case enters B. `ResourceError`
is scoped as the complete twelve-constructor family: source uses
`ResourceError.C` paths, and no bare error name enters B. `BufferSpan`
and `TransferCount` are scoped; their `PrivateBufferSpan` and
`PrivateTransferCount` constructors retain their checked IDs and private
visibility, with no bare reservation or newly public qualified path.
The earlier scoped families expose `ReadProgress.ReadSome`,
`ReadProgress.ReadEof`, `WriteProgress.Wrote`,
`ResourceOpenMode.ResourceRead`, `ResourceOpenMode.ResourceMetadata`,
`ResourceOpenMode.ResourceWriteCreate`,
`ResourceOpenMode.ResourceWriteExisting`, `MappingProt.ReadOnly`,
`MappingProt.ReadWrite`, `ChildExit.Exited` and `ChildExit.Signaled`
at their exact checked constructor IDs; none reserves a bare leaf.
`Nonblocking.Completed` and `Nonblocking.WouldBlock` likewise resolve
only as qualified paths to their exact checked IDs (§38 §1.13.4).
Increment 3a admits six more complete scoped families:
`ReadResult.Chunk`/`ReadResult.Eof`, `FileKind.KFile`/
`FileKind.KDirectory`/`FileKind.KSymlink`/`FileKind.KOther`/
`FileKind.KFifo`/`FileKind.KSocket`/`FileKind.KBlockDevice`/
`FileKind.KCharDevice`,
`FileMetadata.MkFileMetadata`, `DirEntry.MkDirEntry`, the now fifteen exact
checked path-operation cases of `FileOperation` as `FileOperation.Op*`
paths ending with `FileOperation.OpChangeOwner` (§38 §1.12), and
`StateOp.Get`/`StateOp.Put` (§36 §4.2). The `State` label is not a second
checked operation type: `StateOp s` is that
signature's source-nameable operation carrier; `resp_state s` is its
checked response family. Their constructor identities and native
artifact leaves stay unchanged; no bare constructor spelling joins B.
`ResourceOpenMode.ResourceWriteCreate` carries the existing
`CreatePolicy` value. `ProcessInput`, `Prod` and `Unit` are unscoped:
their whole constructor families, respectively `MkProcessInput`,
`MkProd` and `MkUnit`, are bare reserved names. `HostIO`, `Char`,
and transparent `Pair` have no constructor family; `eqChar`,
`resp_state`, `run_state`, `state_get` and `state_put` are operations, not
families.
A same-shaped source family or definition has a different identity
and is not the floor member. Every floor identity, constructor, and
companion is re-checked and **out** of `trusted_base()`.

**Other effect-surface and Program-I identities remain candidates.** The
internal-provision arm can be applied to identities the effect reifier, erasure,
or host runner keys, but only when the independent source-naming requirement
also holds. `Unit`, `Coproduct`, `Instant` and `ITree` are admitted on exact-ID
keying and independent `36` source needs. The monotonic reply selects the
checked `MonotonicInstant` constructor and the sleep operand reader selects
the exact constructors of `Deadline` and `MonotonicInstant`. Source needs
these types independently to inspect readings and construct deadlines
(§38 §1.15). The six earlier FS/resource families and the five earlier
scoped families above are admitted on
exact-ID keying and independent `38` source needs. Increment 3a adds
`ReadResult`, `FileMetadata`, `FileKind`, `DirEntry` and
`FileOperation`: the interpreter and native lowering construct or read
their exact checked constructor identities, and §38 §1.12 or §33 §3.3
independently requires source to name each family. A package home
cannot substitute for these five floor admissions. ABI-S2 admits
`DirectoryHandle` and `DirectoryProgress` by the same two-witness rule
(§38 §1.14). The checked directory batch operation consumes the exact handle
family, and the native reply selects the exact progress constructors. Source
independently needs those types to name the bracket body argument and to
match a batch or end. Both families are scoped: `PrivateDirectoryHandle`
and its projection stay private, and only
`DirectoryProgress.DirectoryEntries` and `DirectoryProgress.DirectoryEnd`
resolve as public cases. Neither a constructor leaf nor a directory
procedure enters the floor. The space desugarer
also builds `StateOp s` and `resp_state s` using
their exact checked pre-source IDs (`elab.rs:22321–22336`), while
§36 §4.2's `run_state` signature independently requires a program to
name both identities for a direct State tree. These two join the floor
without a new intrinsic, postulate or trust entry. The
`ConsoleStream` constructor family and `eqChar` also have separate
exact-ID keying and source-need witnesses. The space
desugarer reads the exact pre-source IDs of `run_state`, `state_get` and
`state_put` when it builds State effects (`36 §4.5`); that section
independently requires programs to name those operations. They enter
protected B as floor identities, not Pair companions or mere names in
a mutable global table. Mere registration does not admit any
identity. A source wrapper over an ABI (for example
`Capability/Process/Exit`'s `exit_with`/`exit_from_result`) does not become
an intrinsic identity by using one. `host_exit` is keyed but has no independent
source-name requirement: it remains compiler-internal; an example using that
name does not grant it floor membership. `elaborate_space_decl` uses
`prelude.empty_id` when it builds the `space` effect and state fold
(`36 §4.1–4.2`). The compiler captures that identity before source
elaboration, and a same-program `data Empty` cannot replace the desugarer's
exact ID. Its use is internal output: no current source contract requires
programs to name that exact identity. Source-level `Empty` is provided
by the explicit-import `Core.Logic.EmptyDec` package with a distinct
identity, not by this compiler identity. A future `36` contract
requiring source to name the desugarer's exact `Empty` would be a
separately gated source-contract change. Once keying and that independent
source need both hold, the existing rule admits `Empty` to
the floor without per-name operator approval; the catalog `Empty` then retires,
with the roster/count changed atomically. This
contingency adds no present floor member.

The [open per-name intrinsic ledger](30-intrinsic-ledger.md) records candidate
names, possible keying mechanisms, missing witness arms, and the separate
spec-promised package surface. The membership rule above is the complete
criterion: **once the exact pre-source identity is proven keyed by a native
mechanism and independently required by the surface contract, that name joins
the always-present, reserved floor**. The witnessed roster and its count change
atomically with realization. The final list is reported to the operator for
information, not submitted for per-name permission. No compiler-provided
intrinsic import module exists as an alternative route: a keyed identity that
source must name cannot be made optional without surprising shadowing.

PX12-NONBLOCKING Inc A admits `Nonblocking` by the same two-witness rule
(§38 §1.13.4). The interpreter's reply reifier selects the exact checked
constructors by ID, and source independently needs the family to name
the result and distinguish completion from would-block. The Stream and
Datagram package re-exports carry that same scoped identity; neither
adds a floor name. `SystemNames`, `SystemProcessors`, and `ProcessIdentity`
meet the same two-witness rule (§38 §1.17): host replies select their exact
checked constructors, and source needs the types to name and inspect the
answers. They brought the floor to sixty-one. The native operand reader
selects `FileTime`'s exact constructors, and source independently needs the
type to supply time operands (§38 §1.12). Only `FileTime.Unchanged`,
`FileTime.Now`, and `FileTime.At` resolve; their bare leaves are not
reserved. `FileTime` brought the floor to sixty-two identities.
`UserAccount` and `GroupAccount` meet the same two-witness rule as the
other host-fact types (§38 §1.17): host replies select the exact checked
constructors and source needs the types to name and inspect the answers.
They bring the floor to sixty-four identities.
Until D0 proves both witness clauses for another candidate, that candidate
has no new ambient availability.
`BufferWindow`, `ResourceBodyResult`, `ResourceBracketResult`, the `FS`
source alias, `read_bytes` and `write_file` are source-promised but
unkeyed: they remain outside B as package material, not internal-only
identities. In particular, `BufferWindow` is unreserved;
a same-name source declaration is allowed under the ordinary non-B
rules. `FS` as an effect/capability label does not
make the distinct type alias keyed. A keyed identity without an independent
source-name requirement stays compiler-internal; an unkeyed, promised
definition belongs in an explicit package; an unkeyed, unpromised
registration may be removed after its uses are measured. A ledger row
alone does not admit a name, and registering it in `globals` proves
neither clause. Each added checked floor member remains out
of `trusted_base()`.

**Increment 2b explicit-import home roster (outside the floor).**
The following two catalog modules home the D0 §3 mapping and
child-process remainders at their existing checked pre-source IDs.
Their Increment 2b delivery added no floor member, primitive,
postulate or `trusted_base()` identity (§38 §1.9, §1.11):

- `Capability.System.Mapping` (8): `MappingHandle`, `MappingWindow`,
  `MkMappingWindow`, `MappingSource`, `Anonymous`, `FileBacked`,
  `mapBytes`, `mapWrite`. `MappingHandle` is abstract: its private
  constructor and fields are not exported. The two public families
  include all their constructors.
- `Capability.Process.Child` (12): `ChildStdio`, `ChildPipe`,
  `ChildNull`, `ChildInherit`, `spawn_plan`, `with_environment`,
  `with_stdin`, `with_stdout`, `withChild`, `wait_child`,
  `take_stdout`, `read_pipe`. `ChildStdio` is exported with all three
  public constructors; the plan constructor stays private.

`Capability.System.HostModel` homes the checked description of what a
`HostIO` action asks and is answered (`50-stdlib/99-host-model §3`):
the request and reply types with all their constructors, the run of an
action and its laws. It adds no floor member, primitive, postulate or
`trusted_base()` identity. The private operations, the types of their
answers, and the functions that take such an operation and describe it
stay without a source name. The helpers that describe a value which a
program can hold are names of the package: `answer_told`, `span_told`,
`told_length`, `buffer_told` and `read_told`.

`ChildExit` and `MappingProt` remain scoped floor families, not
package-home rows. `withMapping` remains in
`Capability.System.Resource`. Increment 3a adds `SpawnPlan`,
`with_stderr`, `take_stdin` and `take_stderr` to the same Child home,
preserving the plan's private constructor. It also homes the checked
wrapper `read` in `Capability.Console.Text`, `wall_now` in
`Capability.Time.WallClock`, and `host_clock` in
`Capability.Process.Exit`. The exact `ReadResult`
family is **not** homed with `read`: it is scoped floor, including both
qualified constructors. An explicit import makes each package name
available through its checked home; an unimported use refuses
`UnboundName` in every source entry. Floor names need no import.

**Increment 3a strict-entry disposition roster.** The AC-0 census on
`f3c016f89` identified fifty source-written blocked names in 98 files and
424 dumped sources. Each row below is a separate resolution obligation,
not a claim that one acceptance test covers every spelling. R means
rewrite an exact checked expression; H means an explicit-import home at
the existing pre-source identity; B means the scoped floor with its
complete exact constructor family; I means no source route because the
only user becomes a Rust core fixture; Q means Architect disposition is
still owed and no guessed home is authorized. `FileOperation` is a
fifty-first, already-homed family independently discovered by applying
§4 to its native reader and §33 §3.3 source promise. For an H row the
strict-entry pin accepts a real user source with the named import and
refuses the same use with that import removed as `UnboundName`. For a B
row the pin accepts the exact floor name without an import, refuses a
same-spelled source replacement of that checked identity, and, for a
public constructor, accepts `T.C` but not its bare spelling. For an R
row the pin accepts the stated replacement in the same user source and
checks its denotation against the original checked expression. An I row
has no Strict source pin: its test instead pins the original planner
property over the core fixture. Unruled non-exact R shapes remain Q to
Architect; no guessed home or pin is authorized. No row in this roster
switches `check`, `run` or `native-build` to Strict; that is Increment 3b.

| Blocked spelling | Disposition on its written use | Strict-entry pin / owner |
|---|---|---|
| `host_exit` | R: `host_pure a ExitCode c` | Exact return tree; import `Capability.Process.Exit`. |
| `bind` | R: use floor `itree_bind` for a direct ITree, or `host_bind a X Y m k` for a complete HostIO instance | `itree_bind` has the same exact checked ID in both modes; bare `bind` stays legal as a user declaration in Strict, not protected B. HostIO rewrite imports `Capability.Process.Exit`. |
| `resp_coproduct` | B | Checked generic response family; direct composed-effect trees name it without an import. |
| `AmbientOp` | R: part of the same complete HostIO instantiation | `HostIO a R` conversion; other instances Q. |
| `FSOp` | R: part of the same complete HostIO instantiation | `HostIO a R` conversion; other instances Q. |
| `ambient_resp` | R: part of the same complete HostIO instantiation | `HostIO a R` conversion; other instances Q. |
| `fs_resp` | R: part of the same complete HostIO instantiation | `HostIO a R` conversion; other instances Q. |
| `inject_l` | H: `Core.Effect.Coproduct`; exact HostIO uses may still rewrite to `host_fs a R act` | Import the checked generic injection for direct coproduct trees; HostIO rewrite imports `Capability.Process.Exit`. |
| `ConsoleOp` | B | Complete scoped four-case family at exact IDs; bare cases remain unreserved. |
| `console_resp` | B | Checked Console response operation, no H row. |
| `intToChar` | H | `Core.Classes.LawfulClasses` beside `charToInt`. |
| `writeAt` | H | `Capability.System.IO` beside `readAt`. |
| `readNext` | H | `Capability.System.IO` beside `readAt`; transfer in order (§38 §1.7.1). |
| `writeNext` | H | `Capability.System.IO` beside `writeAt`; transfer in order (§38 §1.7.1). |
| `setLength` | H | `Capability.System.IO` beside `writeAt` (§38 §1.7.1). |
| `sync` | H | `Capability.System.IO` beside `writeAt` (§38 §1.7.1). |
| `flush` | H | `Capability.Console.Text` beside `write`. |
| `FileMetadata` | B | Scoped `FileMetadata.MkFileMetadata`, no H row. |
| `Write` | R: replace the hand-built Console `Vis` by `let _ = write s b in k` | Import `Capability.Console.Text (write)`; same oracle output for the affected program; non-Console shapes Q. |
| `freeze` | H | `Capability.System.Buffer` beside `BufferHandle`. |
| `intToUInt64` | H | `Data.Numeric.FixedWidth`, with all eight safe `intTo{N}` siblings; no native exact-ID capture. |
| `is_terminal` | H | `Capability.Console.Text` beside `flush`. |
| `And` | R: import `Core.Logic.Conjunction (And)` | Existing exported `and as And` is a distinct checked identity; preserve each user's own verdict. |
| `and_fst` | R: import `Core.Logic.Conjunction (and_fst)` | Same user's verdict with the existing package identity. |
| `and_intro` | R: import `Core.Logic.Conjunction (and_intro)` | Same user's verdict with the existing package identity. |
| `and_snd` | R: import `Core.Logic.Conjunction (and_snd)` | Same user's verdict with the existing package identity. |
| `StateOp` | B | Checked source operation carrier for `State s`; complete scoped `StateOp.Get`/`StateOp.Put`, no H row. |
| `file_metadata` | H | `Capability.Filesystem.Authority` with FS file wrappers. |
| `read_link` | H | `Capability.Filesystem.Authority` with FS file wrappers (§38 §1.12). |
| `resourceMetadata` | H | `Capability.System.Resource` with resource brackets. |
| `resp_state` | B | Checked `(s : Type) → StateOp s → Type` response operation, not a constructor; no H row. |
| `ReadResult` | B | Scoped checked Console-read reply family, no H row. |
| `host_clock` | H | `Capability.Process.Exit` with HostIO lifts. |
| `system_names` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `system_processors` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `process_identity` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `user_by_number` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `user_by_name` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `group_by_number` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `group_by_name` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `user_groups` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `niceness` | H | Import from `Capability.System.Host` (§38 §1.17). |
| `change_niceness` | H | Import from `Capability.Process.Child` (§38 §1.11.5). |
| `read` | H | `Capability.Console.Text` with `write`. |
| `wall_now` | H | `Capability.Time.WallClock` with clock helpers. |
| `writeAll` | H | `Capability.System.IO` with positioned transfer operations. |
| `write_all_advance_start_prop` | H | `Capability.System.IO`; import its checked proposition at the existing pre-source identity to state the start-offset advance for any span and count. |
| `write_all_advance_start` | H | `Capability.System.IO`; import and apply its checked proof to that proposition at generic span and count. |
| `Chunk` | B | `ReadResult.Chunk`, not bare. |
| `DirEntry` | B | `DirEntry.MkDirEntry`, no H row. |
| `DirectoryHandle` | B | Scoped type; constructor and projection private, no H row. |
| `DirectoryProgress` | B | `DirectoryProgress.DirectoryEntries` and `DirectoryProgress.DirectoryEnd`, no H row. |
| `Eof` | B | `ReadResult.Eof`, not bare. |
| `KBlockDevice` | B | `FileKind.KBlockDevice`, not bare. |
| `KCharDevice` | B | `FileKind.KCharDevice`, not bare. |
| `KDirectory` | B | `FileKind.KDirectory`, not bare. |
| `KFifo` | B | `FileKind.KFifo`, not bare. |
| `KFile` | B | `FileKind.KFile`, not bare. |
| `KOther` | B | `FileKind.KOther`, not bare. |
| `KSocket` | B | `FileKind.KSocket`, not bare. |
| `KSymlink` | B | `FileKind.KSymlink`, not bare. |
| `MkFileMetadata` | B | `FileMetadata.MkFileMetadata`, not bare. |
| `Not` | R: import `Not` from `Core.Logic.Not` for `p → Bottom` | Definitional equality for the same proposition; other uses Q. |
| `ReadFile` | I: internal; no Strict-source disposition | The fixture's computed-op relay becomes a Rust core term with its planner-structure assertion preserved; no source home. |
| `append_file` | H | `Capability.Filesystem.Authority`. |
| `change_entry_mode` | H | `Capability.Filesystem.Authority`. |
| `change_mode` | H | `Capability.Filesystem.Authority`. |
| `create_directory` | H | `Capability.Filesystem.Authority`. |
| `create_private_directory` | H | `Capability.Filesystem.Authority` (§38 §1.3.1). |
| `create_symbolic_link` | H | `Capability.Filesystem.Authority` with FS file wrappers (§38 §1.12). |
| `create_hard_link` | H | `Capability.Filesystem.Authority` with FS file wrappers (§38 §1.12). |
| `set_times` | H | `Capability.Filesystem.Authority` with FS file wrappers (§38 §1.12). |
| `set_entry_times` | H | `Capability.Filesystem.Authority` with FS file wrappers (§38 §1.12). |
| `change_owner` | H | `Capability.Filesystem.Authority` with FS file wrappers (§38 §1.12). |
| `change_entry_owner` | H | `Capability.Filesystem.Authority` with FS file wrappers (§38 §1.12). |
| `inject_r` | H: `Core.Effect.Coproduct`; exact HostIO uses may still rewrite to `host_console a R act` | Import the checked generic injection for direct coproduct trees; HostIO rewrite imports `Capability.Process.Exit`. |
| `intToInt8` | H | The same eight-name `Data.Numeric.FixedWidth` home; not a separate two-name route. |
| `withDirectory` | H | `Capability.Filesystem.Authority`; checked directory bracket (§38 §1.14). |
| `withCapabilityAt` | H | `Capability.Filesystem.Authority`; checked capability bracket at a directory (§38 §1.14.3). |
| `withEntryCapabilityAt` | H | `Capability.Filesystem.Authority`; checked capability bracket at a directory (§38 §1.14.3). |
| `readDirectoryBatch` | H | `Capability.System.IO` beside `readAt` (§38 §1.14). |
| `remove_directory` | H | `Capability.Filesystem.Authority`. |
| `remove_file` | H | `Capability.Filesystem.Authority`. |
| `rename_file` | H | `Capability.Filesystem.Authority`. |
| `FileOperation` | B, pre-existing H home withdrawn | At Increment 3a, the complete scoped sixteen-case family entered B; its seventeen H rows were withdrawn. |

The two IO advance-start H rows are beyond the historical Increment 3a
ninety-six-row roster and the later fifty-six non-home additions; neither
changes those historical counts or the floor-identity roster. They use
existing checked pre-source identities, not copied package definitions or
new bare Strict names. A usable home requires the same Strict client to
state a generic law in imported vocabulary and apply the checked proof;
import acceptance and no-import `UnboundName` alone test nameability, not
whether a law's statement is writable. Under the current private
`write_all_advance_span` definition, the open
`write_all_advance_start_prop span count` also checks by `Refl`
without importing the proof. That reduction is not the H-row promise
or a required alternative client route. Citing the named checked
`write_all_advance_start` proof preserves the package's public law
boundary if the private step later ceases to reduce that way; neither
home claims the proof is the only current route. The 21 other
IO/Resource equations listed in the [ledger](30-intrinsic-ledger.md)
stay checked but internal: no H row, helper export, or Resource law
follows from them.

The `And` quartet rewrites the four measured users by importing
`Core.Logic.Conjunction`; its exported `And` is an alias for that
module's `and`, **not** the former pre-source `And` identity or the
different `Core.Logic.And` family. Preserve the verdict of each user's
source; no pre-source H row is added. For `Write` and hand-built
`ConsoleOp`/`console_resp` trees in the measured fizzbuzz users, the
exact changed-proc rewrite replaces `proc f : IO B visits [Console]`
by `proc f : B visits [Console]`, a `Vis` of `Write s b` followed by
`k` by `let _ = write s b in k`, and a final Console `Ret` by the
payload `x`. §36 §2.5 denotes the payload result as the same Console
tree; the checked `write` body and `bind` Vis equation justify the
rewrite. The observable program result, not the presence of a source
constructor spelling, is the pin. Non-equivalent recursion or
non-Console shapes remain Q to Architect. The example block calling
`host_exit NoAccess ExitCode.Success` takes the already ruled R form
`host_pure NoAccess ExitCode ExitCode.Success`, imported from
`Capability.Process.Exit`; its static-main-not-entrypoint assertion
must remain unchanged.

The `ReadFile` row is a **fixture-only** source withdrawal, not a source
home or general rewrite. The mixed-owner-relay fixture computes a host
operation value that the package wrappers cannot express. Its
hand-built HostIO tree moves to a Rust core term in 3b; the existing
planner-structure assertion must remain
byte-equivalent. The six separate `FSOp` DIVERGE sources use the ruled
exact HostIO wrapper rewrite, not a new source home for `FSOp`. None of these
examples creates source-name need for internal `ReadFile`, `FSOp`,
`AmbientOp`, `fs_resp` or `ambient_resp`. The independent direct-tree
Console source need admits `ConsoleOp` and `console_resp` under §4.

The four further Child homes have one strict-entry user pin **per name**;
the same source without its `Capability.Process.Child` import refuses
`UnboundName`. The plan constructor remains private.

| Additional name | Disposition | Strict-entry pin |
|---|---|---|
| `SpawnPlan` | H: `Capability.Process.Child` | Use the type with imported `spawn_plan`; a private plan constructor stays hidden. |
| `with_stderr` | H: `Capability.Process.Child` | Set one plan's stderr target under its import. |
| `take_stdin` | H: `Capability.Process.Child` | Take the selected pipe write end under its import. |
| `take_stderr` | H: `Capability.Process.Child` | Take the selected pipe read end under its import. |

Increment 3a's H roster changed from eighty-one existing rows to ninety-six:
it removed seventeen `FileOperation`-family rows and added eight FS
Authority wrappers, `writeAt` and `writeAll` in System.IO, `freeze` in
System.Buffer,
`resourceMetadata` in System.Resource, `flush` and `is_terminal` in
Console.Text, `intToChar` in LawfulClasses, the four Child rows, and
`read`, `wall_now` and `host_clock` as above, plus the complete eight-name
safe fixed-width narrowing family in `Data.Numeric.FixedWidth` (§35 §5):
`intToInt8`, `intToInt16`, `intToInt32`, `intToInt64`, `intToUInt8`,
`intToUInt16`, `intToUInt32` and `intToUInt64`, plus `inject_l`
and `inject_r` in `Core.Effect.Coproduct`. The pre-home Rust capture
census on the authorized base found no exact-ID reader of these safe
checked definitions outside their registration in `conversions.rs`; the
two `intToUInt64` occurrences in checked Ken bodies are source uses, not
native ID captures. Each of these eight checked names needs its own
Strict-entry discriminator: an imported same-user-source use accepts,
and removing only the import refuses `UnboundName`; range probes at
each target's inclusive bounds and just outside them distinguish safe
`Option` narrowing from an unchecked raw cast (§35 §5). A home row
alone does not publish a name: each owning module also exports its
assigned checked identity. No H row is added for a scoped floor family
or checked floor operation, including `ConsoleOp`, `console_resp`,
`itree_bind` and `resp_coproduct`. The generic direct-tree residue has
its final class disposition; a shape outside this ruled class still
requires an Architect disposition before its strict pin can be called
complete. Inc 3a changes vocabulary and source imports only, never
the CLI route; 3b owns the route switch and its separate full-population
acceptance.

The later non-home-families node adds **fifty-six explicit-import
homes**, all at existing checked pre-source identities: the 48
`checked{Add,Sub,Mul}{T}` and `saturating{Add,Sub,Mul}{T}`
arithmetic names for the eight widths in `Data.Numeric.FixedWidth`
(§35 §5); `RangeError`, its public `MkRangeError` constructor and
`intToUSize`, `intToISize`, `intToCInt` in that same home;
`isScalar` and `inRangeBool` in `Core.Classes.LawfulClasses` beside
Char's checked helpers; and the name-only `ClockIO` alias in
`Capability.Time.WallClock`. The eight `intTo{T}` fixed-width
narrowings were already homed in Increment 3a and are not part of
this fifty-six-row delta. `ClockIO` appears in public checked
signatures, so its name needs an import; its `ClockOp` and
`clock_resp` body formers remain private representation, as do
`FSOp` and `AmbientOp` beneath the already writable `HostIO`.
The family of a public inductive is exported whole, not just its
name: `RangeError.MkRangeError` resolves under its package import.
None of these homes joins the ambient floor or allocates a new ID.
ABI-S2 later removes the whole-list directory read's H row and adds
`withDirectory` and `readDirectoryBatch`, a net gain of one H row.

The stopped-command extension adds one explicit-import home outside the
Increment 3a census. It adds no floor name.

| Additional name | Disposition | Source use |
|---|---|---|
| `SignalContinue` | H: `Capability.Process.Child` | Import the checked `ChildSignal` constructor for `signal_child` (§38 §1.11.4). |

`Ordering` is **not** prelude — no built-in primitive returns it (comparisons
return `Bool`, and 3-way `compare` is an `Ord` **class method**, a package, F2),
and it has no internal-provision witness. It is therefore a standard-package
type; adding a `compare : A → A → Ordering` primitive *would* make it prelude,
but that enlarges the built-in set for no minimality gain and is **not** taken.
The derivation-path table (`../../conformance/surface/taxonomy/`) pins the exact
closed inventories and flags any over-inclusion as bloat (§6, `OrdResult`).

**Implementation staging.** Increment 3a fixed the historical
fifty-one-identity floor and Pair's three checked companions. This
later node adds `Decimal` to the floor, yielding fifty-two identities.
PX11 then adds `SocketAddress` (`38 §1.13`), yielding fifty-three.
ABI-S2 adds the two directory families (`38 §1.14`), yielding fifty-five.
RT-CLOCK-OP-NATIVE-PROMOTION adds `MonotonicInstant` and `Deadline`
(`38 §1.15`), yielding fifty-seven. PX12-NONBLOCKING Inc A adds
`Nonblocking` (`38 §1.13.4`), yielding fifty-eight. Host system facts
(§38 §1.17) add three scoped types, yielding sixty-one, and three separate
H operation rows in `Capability.System.Host`; the historical H counts
above do not include them. `FileTime` (§38 §1.12) then brings the floor to
sixty-two; the two filesystem wrappers are separate H rows.
Account look-ups (§38 §1.17) add `UserAccount` and `GroupAccount`, bringing
the floor to sixty-four, and five separate H rows in `Capability.System.Host`.
The two transfers in order (§38 §1.7.1) add two H rows in
`Capability.System.IO` without changing the floor or the historical H counts.
The prior forty were delivered before Increment 3a; `ReadResult`,
`FileMetadata`, `FileKind`, `DirEntry`, `FileOperation`, `StateOp` and
`ConsoleOp` require complete scoped constructor families and source-path
migrations. The checked `resp_state`, `console_resp`, `itree_bind` and
`resp_coproduct` operations must be admitted at their exact pre-source
identities.
All eleven additions to the prior forty are atomic in one assembled
candidate. The earlier Spec
child's code parent `1fc285c6` enumerated its then-current forty;
that historical count is not evidence for this Increment 3a target.
Candidate-local tests do not establish official conformance, CI or
landing. The five unkeyed, source-promised Console/Char operations
or aliases remain package identities: `IO`, `write`, and
`print_line` are exported at their exact pre-source IDs by
`Capability.Console.Text`; `charToInt` and `leqChar` by
`Core.Classes.LawfulClasses`. These existing homes export the captured
checked IDs, not copied definitions or synthetic substitute globals.
Catalog clients migrate to explicit provider imports on both roots routes.
Every source entry (including `elaborate_module_from_roots` and
`elaborate_module_from_roots_v1`, in-memory files, declarations, REPL and
expressions) refuses an unimported bare use of any of the five with
`UnboundName`; an explicit provider import resolves to its exact
pre-source ID. The checked identity's presence in implementation globals
does not grant an ambient source name or a second identity. A file or
isolated entry without selected catalog roots cannot import a provider;
a rootless external import refuses at its module path (`33 §3.3`).
`ConsoleStream` and its qualified constructor paths apply through the
same source rule.

The implementer's token-aware census classified 1,045 candidate rows
across 164 paths. It predicts 127 ambient-pair deletions, not 127
observed deletions; seven directly affected catalog roots were measured
with zero ambient names, but the full-catalog transition sentinel was
not run locally. This Spec co-turn does not establish independent QA,
official conformance, CI, publication or landed trust. No implementation
gap authorizes a second identity or fallback route.

## 5. The standard-package tier — the dissolved stdlib

Every Ken-definable identity that the specified surface makes available to
source and that **neither** prelude arm admits is a **standard package**:
optional, explicitly imported, ordinary Ken with its **derivation path from
the built-ins stated in-spec**. A keyed identity needed only by compiler
machinery is not a source-facing package entry; under §4 it stays internal.
`Nat` and `Pair` are therefore not package carriers: they are the kernel-origin
and compiler-bootstrap members of the internal-provision arm. `Option` and
`Result` are likewise not packages: public primitive signatures name their
canonical compiler-installed identities. The source-level `Empty` is provided
by the `Core.Logic.EmptyDec` package with an identity distinct from the
compiler's; `Either` is also a package. The `Empty` required by `space`
desugaring is compiler-internal, not a package export. `Unit` instead
belongs to the internal-provision floor: the source-required effect
response needs the canonical checked identity, not an optional package
lookalike. A same-shaped source definition of `Pair` allocates a
distinct identity; it neither replaces the floor family nor converts
structural equality into floor provenance.

The reframed catalog is
`../50-stdlib/README.md` — the lawful classes (`Num`/`Ord`/`Eq`/`Monoid`/
`Functor`/`Monad`/`Foldable`), the collection combinators
(`map`/`filter`/`fold`/ `range`), and formatting (`show`/`split`/`join`/`pad`).
The monolithic **L8 stdlib dissolves** into this catalog
(`docs/program/wp/L8-stdlib-core.md` superseded); its "laws are **proved, not
postulated**" discipline carries to the package builds (ES4). Pair's admission
under the general internal-provision rule is part of the prelude boundary above,
not a package exception.

A compiler-owned identity keyed by native machinery cannot be replaced by a
same-shaped ordinary package declaration. If the surface independently needs
to name that exact identity, it joins the protected prelude by §4; otherwise
it remains internal and unresolvable from source. There is no optional
intrinsic-import module. A checked helper with no identity reader remains
ordinary package material when its behavior is promised.

**The derivation-path discipline (normative).** Every catalog entry states a
real Ken definition path from the built-ins. A catalog entry with **no** path is
a spec bug — a **hidden built-in** — caught jointly with CV's table; a built-in
with a path is **bloat** and must be reclassified. This is the surface
TB-Complete net made a documentation obligation.

## 6. Classification rulings — making the invariant true on the real code

The current `crates/ken-elaborator/src/prelude.rs` violates the invariant: it
carries **derivable** entries as postulates (needless `trusted_base()` entries)
and **mis-classifies** two runtime types. This chapter specifies the
corrections; ES2 implements the `prelude.rs` demotion. Each is a
`trusted_base()`-shrinking move that makes the built-in set and the trusted base
coincide.

- **`Equal` → checked prelude alias of the kernel's native `Eq`, not a
  postulate.** The former prelude postulate `Equal : Π(A). A → A → Ω` shadowed
  the kernel's computing `Eq` (`../10-kernel/16 §2` — a real former with
  `refl`/`J`, reduced by recursion). An assumed equality over the real one
  forfeits `Eq`'s computational and `J`-elimination behavior and adds an
  unnecessary `trusted_base()` entry. Retire that duplicate postulate, **not**
  the source spelling: §4 admits `Equal` as the exact checked, transparent floor
  definition whose body is native `Eq`. It is re-checked and adds no trust
  entry. A postulate duplicating a real kernel construct is the surface form
  of the name-shadows-the-mechanism trap.
- **`And` → the derived connective, not a postulate.** Ω-conjunction is already
  a **derived operation** from the K1 formers (`16 §1.3`). The prelude postulate
  is redundant; reference the derived connective (or
  `data And (A B : Ω) : Ω = conj A B`, which lands in Ω by the
  both-components-keyed `sort_sigma`, `13 §4`).
- **`is_sorted` / `Perm` → definitions (see `37 §6`).** These are **not**
  prelude: no primitive signature names them, and neither has an independent
  internal-provision witness. They are the verified-`sort` showcase's
  predicates, and they **must be definitions**, specified in `37 §6` (§below).
  As postulates the flagship proof proves nothing.
- **opaque `Bool` → `data Bool = True | False`** (F1). The current opaque
  primitive `Bool` is not matchable, which forced the `OrdResult` branch
  workaround (`prelude.rs`); as a 2-constructor inductive it is derivable,
  matchable, and `if` is `match` sugar (`34`, `42 §2`). Removes a built-in and
  the workaround.
- **`Map` / `Set` → proved inductives, out of `trusted_base()` (OQ-A
  supersession).** These were originally slated to *stay* in `trusted_base()` as
  **audited runtime primitives** (`declare_primitive` OpaqueType, item-2, like
  `String`/`Bytes`) — correct *given* the premise that they must be the O(1)
  content-addressed, insertion-order-independent heap form (`41 §3a`). Operator
  decision **OQ-A** (2026-07-03) **changes that premise**: it chooses a
  **proved, pure, `Ord k`-keyed program-level tree** (`../50-stdlib/52-map.md`)
  over the runtime-O(1) heap form — accepting O(log n) and extensional identity
  to gain real proofs and zero trust. So `Map`/`Set` become **ordinary inductive
  `data` + `view` defs, re-checked, out of `trusted_base()`** — the opaque
  `Map`/`Set` primitive is **retired**, shrinking `trusted_base()` (a
  net-negative delta; "proved" *requires* a transparent carrier, since an opaque
  primitive has no eliminator and its laws could only be `Axiom`). The ordinary
  transport boundary preserves extensional equality and ordered `to_list`
  through round-trip. Internal bytes, hashes, and deduplication outcomes are
  not observable. This runtime specification defines no Map-specific codec; a
  future portable serialization would be a separate ordinary-package Ken WP,
  out of `trusted_base()`. The
  content-addressed heap form is **parked** as a possible later fast-map
  (the "HAMT-later" analog, `37 §3.2`), proved if it lands. (The item-2/item-3
  audited-vs-assumed accounting distinction below still governs the entries that
  genuinely *stay* runtime, e.g. `Array`/`String`/`Bytes`.)

- **`OrdResult` → remove (bloat).** `data OrdResult = Lt | Eq | Gt`
  (`prelude.rs`) sits in the prelude but **no primitive signature names it**
  (the comparisons return `Bool`) and it has no independent internal-provision
  witness, so by the membership rule (§4) it is a **bloat vector**. It exists
  only as a workaround for the opaque `Bool` (not
  matchable); F1's `data Bool` obviates it. Remove it; where a 3-way result is
  wanted, the `Ord` package's `Ordering` (§4/§5) is it.
- **`reg_novf` — split the predicate from the per-operation obligations (only
  one is bloat; Architect pre-flag).** Two distinct things live under the
  `numbers.rs` no-overflow registration (`OQ-1a`), and they must not blur:
  - The no-overflow **predicate** (`Fits`/`inBounds : Int → Ω`, the decidable
    bound `MIN_w ≤ (a +_ℤ b) ≤ MAX_w` over the **unbounded** `Int` primitive) is
    **derivable** → a **definition**, out of `trusted_base()`. The prover / SMT
    bitvector theory is the **discharge engine** for the *defined* predicate
    (re-checked, oracle-not-authority, G3), not a trusted prover-theory atom.
  - The L1 **per-operation "no silent wrap" obligations** (the
    `declare_postulate` goal each fixed-width op emits, awaiting prover
    discharge) are **legitimate live obligation-holes**, **not**
    derivable-postulate bloat: making *these* definitions would be circular or
    **eliminate the overflow net**. An undischarged obligation is an honest
    typed hole in `trusted_base_delta` (`21 §5.2`, the four-way `unknown`
    status) — it **stays** until discharged.

  So `trusted_base()` legitimately holds **genuine irreducibles + live
  obligation-holes**; the demotion target is the **predicate only**, never the
  per-op obligation — the one place "derivable bloat" and "live obligation" must
  not be conflated.

**The rulings above are worked examples; CV's derivation-path table
(`../../conformance/surface/taxonomy/`) is the exhaustive net.** Every
`trusted_base()` entry it surfaces is classified by the **same two rules**: a
**derivable** entry demotes `postulate → definition` (out of the base); a
**genuinely runtime** entry that is *audited* (computed), not *assumed*,
re-classes `item-3 postulate → item-2 primitive` (stays, correctly described).
The highest-volume case is **literals**: today each numeric/string literal in a
program is a per-program `declare_postulate` (`elab.rs`) — an **assumed value
for a computed constant**. A literal is a **primitive-constant term** of its
built-in type (§3), computed, so it belongs **out** of `trusted_base()` entirely
(the base lists the `Int`/`String` *primitive type* once, item-2, never each
literal value). Whatever the table rules, ES2 lands it.

**Net.** Of the surface soundness entries, `Equal` remains as the checked
prelude floor alias, while `And`/`is_sorted`/`Perm`/`Bool`/`OrdResult` and the
`reg_novf` **predicate** become re-checked definitions or are removed (all
**out** of `trusted_base()`); literals become primitive-constant terms (out);
and `Map`/`Set` — under OQ-A — become **proved package inductives, retired from
`trusted_base()`** (out; `../50-stdlib/52-map.md`), the opaque primitive gone.
The **assumed-axiom** surface trusted base shrinks toward **zero** — leaving
only the genuinely-audited primitives (`Array`/`String`/`Bytes`) **and the live
proof obligations** (e.g. the per-op no-silent-wrap holes, honest until
discharged) — and the verified-`sort` showcase (§37 §6) becomes a real proof.
