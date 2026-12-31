# Surface minimality — the derivation-path table (ES1)

Format: `../../README.md`. This is the **minimality proof** of the everyday
surface (`docs/program/everyday-surface-program.md`, `cfe5172`): the
load-bearing artifact certifying the invariant

> **The surface built-in set ≡ the surface `trusted_base()` delta.** A
> prelude/standard entry with a Ken-**derivation witness** lands as a
> re-checked `definition` (out of `trusted_base()`); only a genuine
> **irreducibility witness** stays a `postulate`/primitive.

so "built-in vs package" **is** "audited trust-root vs re-checkable Ken" — the
minimality proof is simultaneously a **TCB-hygiene** proof, the surface analog
of Sec4's TB-Sound + TB-Complete (`64 §1.1`/`§1.2`). The table has **two
halves**, each a **direction** of the discriminating check (a one-directional
table proves nothing):

- **Completeness (§C):** every prelude/package feature → a **real Ken
  derivation path** from the built-ins. A feature with **no** path is a
  **hidden built-in** (the TB-Complete omission — an assumption that hid).
- **Irredundancy (§A/§D):** every built-in → its **irreducibility witness**
  (why it *can't* be Ken-defined). A built-in **with** a path is **bloat** (a
  TB-Sound phantom — a needless `trusted_base()` entry).

**Method and evidence boundary.** The historical primitive, Pair, and early
floor claims retain their grounded witnesses against landed code
(`prelude.rs`/`numbers.rs`/`bytes.rs` @ `b97ca5c`, the kernel). The exact
current floor is a normative 64-name target with source-resolution
expectations; its newer identities and `trusted_base()` relation are not
measured by this authored, unexecuted seed. The full *elaboration* witness (each
demoted definition kernel-checks in the stated sort and `trusted_base()`
shrinks by exactly the named ids) is **ES2's build-verification**, a separate
`trusted_base()`-delta assertion. The sort-analysis below remains its own
historical evidence, not a substitute for that execution.

PX12-SIGNALFD adds `ResourceKind.SignalClaim` as the fourteenth scoped
constructor path; it did not change the then-current 58-name floor count,
because constructor paths are separate from that roster. This follows Architect AC-0
`evt_3rtqj6cb0hpae` and reviewed Spec child
`b15902e210af1a050c6dfeb558b8f0538d56b254` (`evt_4r87enpyvd1aj`) on the
assigned base. It is not a measurement of this authored seed.

## A. The built-in set (irreducibility witnesses)

The surface TCB — each is **irreducible** (no Ken derivation path); a path
here would be bloat. None found (all four are genuine).

| Built-in | Witness (why not Ken-definable) |
|---|---|
| **Primitive types + literals** — `Int`/`Int8..64`/`UInt8..64`/`Float`/`Float32` (`numbers.rs reg_ty`), `String`/`Bytes` (`bytes.rs`) + literal syntax | parser-produced opaque type constants (`declare_primitive` OpaqueType, `14 §5`); `Decimal` is a checked transparent definition (`18a §5.6.1`), not a primitive. `Char` is the checked refinement in §B, not a primitive type. |
| **Audited primitive ops** (`14 §5`) — `reg_binop` (`A→A→A` arith), `reg_cmpop` (`A→A→Bool`), the `String`/`Bytes` prims (`append`/`slice`/`byteLength`/`String↔List Char`) | Registered `PrimReduction::Op` describes interpreter dispatch, not by itself kernel conversion. The registered Int and UInt8 literal operations (`16 §2.2`) and checked-literal `string_to_list_char` (`17 §1`) have separate kernel-WHNF rules; the other Ops are runtime-only/K3-deferred. Their machine semantics are not expressible as pure Ken. |
| **The effect / FFI boundary** — `foreign` + the base `IO`/effect primitive (`[Console]`/`[FS]`; `print_line` foreign) | I/O is not pure Ken — the effect boundary is where the world enters. |
| **Base elaborator syntax** — λ/app/`let`/`match`/annotation/`data`/`const`/`fn`/`proc`/`instance`, refinement types, the **operator-infix + fixity** affordance, `if`-sugar, minimal `module`/`import` | the language forms themselves; the parser/elaborator realizes them. (Note: `if` *desugars* to `match`, and operator *semantics* is package — but the **syntactic affordance** to write them is base. Syntax built-in; semantics derivable.) |

## B. The prelude floor (signature and internal-provision inventories — AC2)

**Membership rule (normative, checkable):** the floor identity roster is the
closed union of (1) Ken-defined types named by built-in primitive signatures
and (2) internally provisioned identities, of any checked declaration kind,
that the surface contract independently requires source to name and source
cannot recreate with the same `GlobalId` (`30-taxonomy §4`). The
internal-provision arm records the origin and exact pre-source identity; mere
compiler map presence is not a witness. The signature arm is derived by
traversing every `Decl::Primitive` type and retaining references to ordinary
checked inductives or transparent definitions. Internal provision may include
an operation: `eqChar` has an exact comparator source-use witness (`37 §2.5`).
Neither arm is a catch-all (`64 §1`).

| Floor identity | Membership witness | Derivation / identity witness |
|---|---|---|
| **`Auth`** | signature: `Cap : Auth → Type` | ordinary checked `data Auth = NoAccess \| ReadOnly \| FullAccess`; the opaque primitive former needs this exact parameter identity. |
| **`Bool`** | signature: comparison result `A → A → Bool` | ordinary checked `data Bool = True \| False` — derivable, but signature-named ⇒ prelude (F1). |
| **`Bottom`** | internal provision: the kernel's `Ω₀` falsity constant (`16 §1`) | exact checked proposition constant; a source-defined equivalent cannot replace the kernel identity. |
| **`Equal`** | internal provision: the named source equality contract (`30-taxonomy §4`, `34`) | checked transparent alias to kernel `Eq`; it adds no postulate or kernel rule. |
| **`Prop`** | internal provision: surface alias for the proposition sort `Ω₀` (`30-taxonomy §4`) | checked transparent alias with kernel type `Type (suc 0)`; source uses it in type annotations. |
| **`Proved`** | internal provision: proof binding for the inhabited proposition `Top` | exact checked binding `Proved : Top`, not a type former. |
| **`Top`** | internal provision: the kernel's `Ω₀` truth constant (`16 §1`) | exact checked proposition constant inhabited by the canonical proof `Proved`. |
| **`Char`** | signature: `String ↔ List Char` | checked transparent scalar type (`35 §2.4`); the constructor-free signature member. |
| **`ConsoleStream`** | internal provision: the public `ChildInherit ConsoleStream` form (`38 §1.11.1`) | checked type whose exact complete family is scoped as `ConsoleStream.Stdin`, `ConsoleStream.Stdout`, and `ConsoleStream.Stderr`. |
| **`eqChar`** | internal provision: comparator required by `Char ==` and character-literal matching (`30-taxonomy §4`, `37 §2.5`) | checked `Char → Char → Bool` operation with an exact registered ID; not a type or constructor family. |
| **`List`** | signature: `String ↔ List Char` and `Bytes ↔ List UInt8` | ordinary checked `data List`; signature-named at two independent primitive surfaces. |
| **`Option`** | signature: `bytes_at` and `bytes_slice` results | ordinary checked `data Option a = None \| Some a`; strict source must name and eliminate the exact result family. |
| **`ResourceKind`** | signature: `Resource : ResourceKind → Type` | ordinary checked `data ResourceKind = FsHandle \| Buffer \| Mapping \| SpawnPlan \| ChildProcess \| PipeRead \| PipeWrite \| SocketListener \| SocketStream \| SocketDatagram \| ReadinessSet \| EventCounter \| MonotonicTimer \| SignalClaim`; the opaque primitive former needs this exact parameter identity. Source uses the fourteen scoped paths `ResourceKind.FsHandle`, `ResourceKind.Buffer`, `ResourceKind.Mapping`, `ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`, `ResourceKind.PipeRead`, `ResourceKind.PipeWrite`, `ResourceKind.SocketListener`, `ResourceKind.SocketStream`, `ResourceKind.SocketDatagram`, `ResourceKind.ReadinessSet`, `ResourceKind.EventCounter`, `ResourceKind.MonotonicTimer`, and `ResourceKind.SignalClaim`. |
| **`Result`** | signature: `bytes_decode : Bytes → Result Utf8Error String` | ordinary checked `data Result e a = Err e \| Ok a`; strict source must eliminate the exact result family. |
| **`SocketAddress`** | internal provision: the checked Net operations and System.Error envelope require one source identity from both homes, without an import edge | keyed pre-source type identity; Stream re-exports the same identity. `PrivateSocketIPv4`, `PrivateSocketIPv6`, and `PrivateSocketUnix` are private at their qualified paths, and none is bare-reserved. |
| **`MonotonicInstant`** | internal provision: the `monotonic_now` result and native response use the exact checked floor type (`38 §1.15`) | exact checked type identity; `MonotonicInstant.MkMonotonicInstant` is its only public qualified constructor path. |
| **`Deadline`** | internal provision: `sleep_until` input and native operand reader use the exact checked floor type (`38 §1.15`) | exact checked type identity; `Deadline.MkDeadline` is its only public qualified constructor path. |
| **`DirectoryHandle`** | internal provision: `withDirectory` produces the exact scoped handle consumed by batch reads (`38 §1.14`) | exact checked type identity; its constructor and raw-resource projection are private under bare and qualified source paths. |
| **`DirectoryProgress`** | internal provision: `readDirectoryBatch` returns the exact batch/end family (`38 §1.14`) | exact checked type identity; the complete family is `DirectoryProgress.DirectoryEntries` and `DirectoryProgress.DirectoryEnd`. |
| **`Utf8Error`** | signature: the error argument of `bytes_decode`'s result | ordinary checked `data Utf8Error = InvalidUtf8`; no replacement family can inhabit the primitive result. |
| **`Nat`** | internal provision, kernel origin: source must reach the canonical natural/index family | ordinary checked `data Nat = Zero \| Suc Nat`; strict-floor installation reuses those exact ids and allocates none. |
| **`Pair`** | internal provision, compiler-bootstrap origin: source must reach the one transparent non-dependent Sigma family | ordinary checked transparent definition; floor installation reuses its exact id. Its exact companions `mk_pair`/`pair_fst`/`pair_snd` are bindings, not type members. |
| **`ExitCode`** | internal provision: `main` returns `HostIO a ExitCode` (`33 §3.2.1`) | exact checked ABI type; `ExitCode.Success` and `ExitCode.Failure` are scoped constructors. |
| **`HostIO`** | internal provision: `main` returns `HostIO a ExitCode` | checked type-level function with no constructor family. |
| **`ProcessInput`** | internal provision: `main` accepts the exact runner input | checked type with the bare `MkProcessInput` constructor. |
| **`Prod`** | internal provision: `ProcessInput`'s environment uses `Prod Bytes Bytes` | checked inductive with bare `MkProd`; distinct from constructor-free `Pair`. |
| **`ProgramCaps`** | internal provision: `main` accepts the runner-minted capability | checked type with scoped `ProgramCaps.MkProgramCaps`; visibility unchanged. |
| **`Coproduct`** | internal provision: effect composition needs its canonical signature sum (`36 §2.3`, §4.5.7) | exact pre-source type id; injections use scoped `Coproduct.InL` and `Coproduct.InR`. |
| **`Instant`** | internal provision: `now` names its canonical clock result (`36 §1.1`) | exact pre-source type id; clock construction uses scoped `Instant.MkInstant`. |
| **`Unit`** | internal provision: effect responses require the canonical result type (`36 §1.1`, §2.1) | exact pre-source type id; its exact-parent `MkUnit` remains bare. |
| **`ITree`** | internal provision: effects require source to name the canonical tree family (`36 §2.1`, §2.4) | exact checked pre-source identity is keyed by effect lowering and the host interpreter; `ITree.Ret` and `ITree.Vis` are its complete scoped family. |
| **`FileError`** | internal provision: public `readFile`/`writeFile` result carrier (`38 §1.3.1`) | native code produces exact `MkFileError`, fixing its parent; the complete constructor family is unscoped. |
| **`IOError`** | internal provision: public file-error cause family, including `Revoked` (`38 §1.3.1`, §1.8) | native code produces all thirteen exact cause IDs; source uses scoped `IOError.C` paths. |
| **`CreatePolicy`** | internal provision: public `writeFile` parameter (`38 §1.3.1`) | the interpreter reads the four exact policy constructor IDs; the native backend maps artifact constructor suffixes to tags; source uses scoped `CreatePolicy.C` paths. |
| **`Decimal`** | internal provision: checked transparent compiler-bootstrap type identity required by decimal literals (`30-taxonomy §4`; `35 §2.3`) | canonical checked transparent alias; source-visible by its exact pre-source identity without an import, with no public constructor family. |
| **`BufferSpan`** | internal provision: public bounded-transfer argument (`38 §1.7.1–2`) | native code mints its exact private constructor ID; the scoped type is source-visible, its constructor is not. |
| **`TransferCount`** | internal provision: public read/write progress carrier (`38 §1.7.2`) | native code mints its exact private constructor ID; the scoped type is source-visible, its constructor is not. |
| **`ResourceError`** | internal provision: public resource-operation result carrier (`38 §1.7.1–2`) | the current complete family has twelve exact constructor IDs; nullary `ResourceError.Revoked` is a post-unification successor, not a current constructor; source uses scoped `ResourceError.C` paths. |
| **`ReadProgress`** | internal provision: public bounded-read progress result (`38 §1.7.2`) | checked family; `ReadProgress.ReadSome` and `ReadProgress.ReadEof` are scoped. |
| **`WriteProgress`** | internal provision: public bounded-write progress result (`38 §1.7.2`) | checked family; `WriteProgress.Wrote` is scoped. |
| **`Nonblocking`** | internal provision: the five Inc A Net operation results share one checked outcome family (`38 §1.13.4`) | exact checked `data Nonblocking a = Completed a | WouldBlock`; both Stream and Datagram re-export this same type and its scoped constructors. |
| **`ResourceOpenMode`** | internal provision: public resource acquisition mode (`38 §1.7`) | checked family; all four `ResourceOpenMode.C` paths are scoped. |
| **`MappingProt`** | internal provision: public mapping protection (`38 §1.9`) | checked family; `MappingProt.ReadOnly` and `MappingProt.ReadWrite` are scoped. |
| **`ChildExit`** | internal provision: public child wait result (`38 §1.11`) | checked family; `ChildExit.Exited` and `ChildExit.Signaled` are scoped. |
| **`run_state`** | internal provision: source-required State handler (`36 §4.2`, §4.5) | exact checked total fold identity; no new trusted primitive. |
| **`state_get`** | internal provision: source-required State read operation (`36 §4.5`) | exact checked operation identity; bare `get` remains unreserved. |
| **`state_put`** | internal provision: source-required State write operation (`36 §4.5`) | exact checked operation identity; bare `put` remains unreserved. |
| **`ReadResult`** | internal provision: Console-read reply type (`38 §1.12`) | exact checked scoped family with `ReadResult.Chunk` and `ReadResult.Eof`. |
| **`FileMetadata`** | internal provision: native metadata reply and source result use (`38 §1.12`) | exact checked scoped family with `FileMetadata.MkFileMetadata`. |
| **`FileKind`** | internal provision: native metadata and directory reply kind (`38 §1.12`) | exact checked scoped family with all eight `FileKind.C` cases. |
| **`DirEntry`** | internal provision: native directory reply (`38 §1.12`) | exact checked scoped family with `DirEntry.MkDirEntry`. |
| **`FileOperation`** | internal provision: native FileError operation and source case analysis (`33 §3.3`, `38 §1.12`) | exact checked scoped family with fifteen path-operation `FileOperation.Op*` cases; its former home retires. |
| **`FileTime`** | internal provision: source supplies timestamp operands to the native reader (`38 §1.12`) | exact checked scoped family; `FileTime.Unchanged`, `FileTime.Now`, and `FileTime.At` are its complete qualified paths. |
| **`StateOp`** | internal provision: direct State tree carrier (`36 §4.2`) | exact checked scoped `StateOp.Get`/`StateOp.Put` family; `State` is the effect label, not this type. |
| **`ConsoleOp`** | internal provision: effect reifier and direct Console trees (`36 §2.1`) | exact checked scoped four-case family, preserving its constructor IDs. |
| **`resp_state`** | internal provision: dependent State response required by direct trees (`36 §4.2`) | exact checked operation, reducing to `s` on `Get` and `Unit` on `Put`. |
| **`console_resp`** | internal provision: dependent Console response required by direct trees (`36 §2.1`) | exact checked operation with four constructor-specific reductions. |
| **`itree_bind`** | internal provision: direct State and composed-tree sequencing (`36 §4.5`) | the specific floor spelling resolves to the captured checked sequencing identity; Strict bare `bind` stays unreserved. |
| **`resp_coproduct`** | internal provision: direct composed-effect response (`36 §2.3`, §4.5.7) | exact checked response operation for both coproduct injections. |
| **`SystemNames`, `SystemProcessors`, `ProcessIdentity`, `UserAccount`, `GroupAccount`** | internal provision: host reifies the exact checked replies; source names and inspects the five answers (`38 §1.17`) | each type has one qualified constructor, with no bare leaf reserved. |
| **`Ω` (kernel-only)** | kernel syntax: no-overflow propositions land in `Ω₀` | **kernel-provided** (the strict-prop universe, `16 §1`) — a kernel built-in referenced directly, not a surface prelude binding. |

The signature arm closes to exactly **`{Auth, Bool, Char, List, Option,
ResourceKind, Result, Utf8Error}`**. The current 64-name target has these eight
signature identities and 56 internally provisioned identities, including
`DirectoryHandle`, `DirectoryProgress`, `SocketAddress`, `MonotonicInstant`,
`Deadline`, `Nonblocking`, and the five host/account types; the exact roster
and membership witnesses are listed in the AC2 case below. The earlier
32-name table is a superseded snapshot, not a current
measurement. Its milestones remain historical: the original fifteen were
realized at
`0a94e80dc11c1fab00d6b0b14addb55b0a47192e`, and the FS/resource slice later
closed the then-current 30-name roster. The 3a target is the prior forty plus
seven complete scoped families and four checked operations. The current roster
includes the `eqChar` comparator operation and adds no primitive or
`trusted_base()` entry.
For every inductive member, the floor
admits constructors only by matching their kernel-recorded parent `GlobalId`.
`ResourceKind` is scoped: its fourteen constructors are available only as
`ResourceKind.FsHandle`, `ResourceKind.Buffer`, `ResourceKind.Mapping`,
`ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`, `ResourceKind.PipeRead`,
`ResourceKind.PipeWrite`, `ResourceKind.SocketListener`,
`ResourceKind.SocketStream`, `ResourceKind.SocketDatagram`,
`ResourceKind.ReadinessSet`, `ResourceKind.EventCounter`,
`ResourceKind.MonotonicTimer`, and `ResourceKind.SignalClaim`, not as bare
names. `SocketAddress` is a floor type;
its representation constructors are private at qualified paths and have no
bare source names. `ConsoleStream` is scoped:
its complete family is `ConsoleStream.Stdin`, `ConsoleStream.Stdout`, and
`ConsoleStream.Stderr`; bare leaf names are not reserved. The unqualified
`SpawnPlan` source type is the pure plan type, distinct from the
`ResourceKind.SpawnPlan` constructor. `eqChar` is the exact checked comparator
operation in the floor roster, not a type or constructor family. `ExitCode` and
`ProgramCaps` are also scoped; their
constructor names are respectively `ExitCode.Success`, `ExitCode.Failure`,
and `ProgramCaps.MkProgramCaps`. `ProcessInput`, `Prod`, and `Unit` bring
their bare constructor names `MkProcessInput`, `MkProd`, and `MkUnit`.
`Coproduct` and `Instant` are scoped: only `Coproduct.InL`, `Coproduct.InR`,
and `Instant.MkInstant` resolve; bare `InL`, `InR`, and `MkInstant` do not.
`ITree` is scoped as a complete family: `ITree.Ret` and `ITree.Vis` retain
their exact constructor identities; bare `Ret` and `Vis` are not floor names
or reserved and remain available to source declarations. `FileError` is
unscoped, retaining bare `MkFileError`. `IOError`, `CreatePolicy`, and
`ResourceError` are scoped complete families: their source paths are
`IOError.C`, `CreatePolicy.C`, and `ResourceError.C`, with no bare cases
reserved. `BufferSpan` and `TransferCount` are scoped types whose constructors
remain private and unavailable by either bare or qualified source spelling.
`Char`, `HostIO`, and transparent `Pair` have no constructor arm. `eqChar` is
an operation, not a constructor family. Pair's companion inventory is exactly
`{mk_pair, pair_fst, pair_snd}`; each checked
type is keyed to the exact Pair id. Every listed floor identity, constructor,
and companion is outside `trusted_base()`. Compiler-installed
checked declarations outside these closed inventories are not admitted by mere
possession.

### surface/taxonomy/prelude-signature-inventory-is-executable-and-closed

- promise class: **normative compatibility vector** — these exact identities are
  the public primitive-signature and internal-provision contract, including the
  `eqChar` comparator operation
- spec: `30-taxonomy §4`; `33 §3.3`; `39 §2.0`; `38 §1.11.1–§1.11.2`,
  `§1.13.4`, `§1.17`; `37 §2.5`
- given: in a fresh `ElabEnv`, walk the type term of **every**
  `Decl::Primitive`, collecting each referenced `GlobalId` whose declaration is
  `Decl::Inductive` or checked `Decl::Transparent`. Independently record the
  `GlobalId` and actual declaration kind for each name in the 64-name
  floor-identity roster, keeping type-forming identities distinct from the
  `Top`/`Bottom` proposition constants, the `Proved : Top` proof binding, and
  the `eqChar` comparator operation. Record `eqChar`'s exact ID and checked
  type. Also record each constructor id and parent, including the complete
  `ConsoleStream` family, the three `SocketAddress` representation
  constructors, `MonotonicInstant.MkMonotonicInstant`,
  `Deadline.MkDeadline`, `Nonblocking.Completed`,
  `Nonblocking.WouldBlock`, `UserAccount.MkUserAccount`, and
  `GroupAccount.MkGroupAccount`. Attempt the qualified paths
  `SocketAddress.PrivateSocketIPv4`, `SocketAddress.PrivateSocketIPv6`, and
  `SocketAddress.PrivateSocketUnix`, plus their bare leaves; pair the refusals
  with public smart-constructor controls. Record the three Pair companion ids
  and checked types,
  `declarations().len()`, `next_global_id()`, and `trusted_base()`. Through
  paired Strict clients, import `Nonblocking` and its constructors from
  `Capability.Net.Stream` and `Capability.Net.Datagram` and compare those
  resolved IDs with the recorded floor family. Through separate Strict source
  units, resolve each public scoped constructor path in
  the inventory below at its expected type and exact parent; pair it with a
  bare-leaf refusal and an accepted same-spelling local-family control. Resolve
  `ConsoleStream.Stdin`, `ConsoleStream.Stdout`, and `ConsoleStream.Stderr` as
  `ConsoleStream` values, paired with bare-leaf refusals in separate fresh
  units. Resolve `eqChar` at type `Char → Char → Bool`. Through
  `elaborate_module_from_roots` and `elaborate_module_from_roots_v1`,
  import the qualified `Capability.Process.Child` module and selectively
  import `SpawnPlan`. Resolve it in type position; pair each accepted client
  with the same source after omitting only the selective item, retaining the
  qualified module import so
  the provider remains loaded. The `ResourceKind.SpawnPlan`/bare-`SpawnPlan`
  value-position pair across root and rootless routes is specified in
  `seed-modules.md` under `prelude-floor-reuses-exact-types-and-constructors`.
  Record the distinct identities. Do not select declarations by helper name,
  source file, or a hand-picked primitive list.
- expect: the checked dependency set is exactly `{Auth, Bool, Char, List,
  Option, ResourceKind, Result, Utf8Error}`. Adding the independently witnessed
  internal-provision set `{Bottom, BufferSpan, ChildExit, ConsoleOp,
  ConsoleStream, Coproduct, CreatePolicy, Decimal, DirEntry, Equal, ExitCode,
  FileError, FileKind, FileMetadata, FileOperation, FileTime, HostIO, IOError,
  ITree,
  Instant, MappingProt, Nat, Nonblocking, Pair, ProcessInput, Prod,
  ProgramCaps, Prop,
  Proved, ReadProgress, ReadResult, ResourceError, SocketAddress,
  ResourceOpenMode,
  StateOp, Top, TransferCount, Unit, WriteProgress, console_resp, eqChar,
  itree_bind, resp_coproduct, resp_state, run_state, state_get, state_put,
  DirectoryHandle, DirectoryProgress, MonotonicInstant, Deadline,
  GroupAccount, SystemNames, SystemProcessors, ProcessIdentity, UserAccount}
  closes the exact 64-name floor roster. `ConsoleStream` is an inductive
  type; `eqChar` is an operation, and `Decimal` is a checked transparent
  compiler-bootstrap type. None is a primitive-signature type. `Proved` has
  type `Top` and is a proof binding, not a type former.
  The constructor set is the exact parent-derived closure, including the exact
  constructor dispositions: `MkFileError` remains bare; all
  thirteen `IOError` causes, the four `CreatePolicy` cases, and all twelve
  `ResourceError` cases are scoped; the `BufferSpan` and `TransferCount`
  constructors retain private visibility. The additional scoped families are
  complete at these exact paths: `DirectoryProgress.DirectoryEntries` and
  `DirectoryProgress.DirectoryEnd`; `DirectoryHandle`'s constructor and
  raw-resource projection remain private. `MonotonicInstant.MkMonotonicInstant`
  and `Deadline.MkDeadline` are the full constructor paths for their types;
  bare `MkMonotonicInstant` and `MkDeadline` are not reserved. The five
  host/account types expose exactly `SystemNames.MkSystemNames`,
  `SystemProcessors.MkSystemProcessors`, and
  `ProcessIdentity.MkProcessIdentity`, `UserAccount.MkUserAccount`, and
  `GroupAccount.MkGroupAccount`, each with its exact parent and no bare
  reservation. The user constructor takes `Bytes`, `Int`, `Int` in order;
  the group constructor takes `Bytes`, `Int`. `ReadProgress.ReadSome`,
  `ReadProgress.ReadEof`, `WriteProgress.Wrote`,
  `Nonblocking.Completed`, `Nonblocking.WouldBlock`,
  `ResourceOpenMode.ResourceRead`, `ResourceOpenMode.ResourceMetadata`,
  `ResourceOpenMode.ResourceWriteCreate`,
  `ResourceOpenMode.ResourceWriteExisting`, `MappingProt.ReadOnly`,
  `MappingProt.ReadWrite`, `ChildExit.Exited`, `ChildExit.Signaled`,
  `ReadResult.Chunk`, `ReadResult.Eof`, `FileMetadata.MkFileMetadata`,
  `FileKind.KFile`, `FileKind.KDirectory`, `FileKind.KSymlink`,
  `FileKind.KOther`, `FileKind.KFifo`, `FileKind.KSocket`,
  `FileKind.KBlockDevice`, `FileKind.KCharDevice`,
  `DirEntry.MkDirEntry`, `FileOperation.OpReadFile`,
  `FileOperation.OpWriteFile`, `FileOperation.OpAppendFile`,
  `FileOperation.OpMetadata`, `FileOperation.OpReadDirectory`,
  `FileOperation.OpCreateDirectory`, `FileOperation.OpRemoveFile`,
  `FileOperation.OpRemoveDirectory`, `FileOperation.OpRename`,
  `FileOperation.OpChangeMode`, `FileOperation.OpReadLink`,
  `FileOperation.OpCreateSymbolicLink`, `FileOperation.OpCreateHardLink`,
  `FileOperation.OpSetTimes`, `FileOperation.OpChangeOwner`,
  `FileTime.Unchanged`, `FileTime.Now`,
  `FileTime.At`, `StateOp.Get`, `StateOp.Put`,
  `ConsoleOp.Read`, `ConsoleOp.Write`, `ConsoleOp.Flush`, and
  `ConsoleOp.IsTerminal`. These retain their exact parents and do not reserve
  bare scoped leaves. `ResourceKind` contributes exactly
  the fourteen qualified paths `ResourceKind.FsHandle`, `ResourceKind.Buffer`,
  `ResourceKind.Mapping`, `ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`,
  `ResourceKind.PipeRead`, `ResourceKind.PipeWrite`,
  `ResourceKind.SocketListener`, `ResourceKind.SocketStream`,
  `ResourceKind.SocketDatagram`, `ResourceKind.ReadinessSet`, and
  `ResourceKind.EventCounter`, `ResourceKind.MonotonicTimer`, and
  `ResourceKind.SignalClaim`; none is a
  bare constructor path.
  `SocketAddress` is source-visible as a floor type. `Nonblocking` is the
  shared Stream and Datagram floor identity; its complete scoped family is
  `Nonblocking.Completed` and `Nonblocking.WouldBlock`. The paired home
  clients resolve those same checked identities.
  `SocketAddress.PrivateSocketIPv4`, `SocketAddress.PrivateSocketIPv6`, and
  `SocketAddress.PrivateSocketUnix` are private at qualified paths, and none
  is bare-reserved. Each bare `ResourceKind` leaf in value position is refused
  against its accepted qualified control. `ConsoleStream` contributes the
  complete scoped family `ConsoleStream.Stdin`, `ConsoleStream.Stdout`, and
  `ConsoleStream.Stderr`; each bare leaf is refused against its qualified
  control, and only the `ConsoleStream` type name enters the roster.
  Unqualified `SpawnPlan` remains the separate pure plan type, outside the
  64-name floor roster and not a bare constructor. Its type use accepts on all
  roots entrypoints only through the explicit selective `SpawnPlan` import;
  omitting it while retaining the qualified module import refuses with
  `UnboundName(SpawnPlan)`. The value-position pair in
  `prelude-floor-reuses-exact-types-and-constructors` independently confirms
  the root and rootless qualified floor control. `eqChar` is the
  exact `Char → Char → Bool`
  operation identity, not a type or constructor family. Existing constructor
  dispositions remain unchanged, including bare `MkUnit` and scoped
  `Coproduct`, `Instant`, and `ITree`; no same-spelling constructor with another
  parent qualifies. The separate companion set is exactly
  `{mk_pair, pair_fst, pair_snd}`, and every companion type references the exact
  Pair id. Installing the floor changes neither the declaration count nor
  allocator position. None of the 64 roster identities, constructor identities,
  or Pair-companion identities enters `trusted_base()`. The two directory
  types and two clock types reuse their exact checked pre-source identities.
- controls: prove both equality directions with compile-preserving mutations.
  For under-inclusion, install a checked `Extra` type and a real test-only
  primitive whose signature names `Extra`, leaving the configured floor
  unchanged; the derived signature set grows and the assertion must red. For
  over-inclusion, add the compiler-internal `Empty` identity to the configured
  floor despite its lack of an independent source-name need; exact equality must
  red.
  Independently count a companion as a type or substitute a fresh same-shaped
  Pair id; the kind or identity assertion must red.
- why: producer traversal closes the signature dependency set. Each
  internal-provision identity, including the `eqChar` operation, needs its own
  source-need witness; a selected `reg_*` grep omits primitive signatures
  registered by another helper, and spelling cannot establish constructor
  parentage.
- **TARGET, not measured here:** the current floor is the exact 64-name set
  above with its complete parent-derived constructor closure. The later floor
  additions, including PX12, have authored companion seeds; this artifact
  makes no local test or official conformance-runner claim for them.
- **MEASURED (carried from old bases):** at `06c62313af62`, the producer
  traversal returned the exact eight-id signature set; admitting its union with
  `Nat` preserved ids, accounting, and trust. At
  `c1945c6fbbd7b0d8422123904fc6f7138fc85df9`, the compiler installed transparent
  `Pair = g232`, `mk_pair = g233`, `pair_fst = g234`, and `pair_snd = g235`, all
  outside `trusted_base()`, while the configured floor was nine. **LANDED:** the
  original fifteen-name floor and three-companion inventory were realized at
  `0a94e80dc11c1fab00d6b0b14addb55b0a47192e`. The five entrypoint-ABI
  identities formed the prior twenty-name roster. The keyed-effects build
  added `Coproduct`, `Instant`, and `Unit`, yielding the then-current
  twenty-three-name roster. The ITree slice adds the scoped family as the
  twenty-fourth name. This contract is not an execution report; no official
  conformance-runner result is claimed. **THE GAP:** executable
  derivation and Strict resolution must match this inventory. Production
  resolution must not auto-admit an unreviewed newly observed name.

The original fifteen-name roster, Pair source-reaching cases, and the five
`30-taxonomy §4` proposition/equality members are no longer staged behind
`LANG-MOD-CANONICAL-PAIR-PACKAGE` or `PRELUDE_FLOOR_NAMES`; the landed target is
`0a94e80dc11c1fab00d6b0b14addb55b0a47192e`. This records landed scope, not a
local test or CI result.

**AC2 bloat finding — `OrdResult`.** `data OrdResult = Lt | Eq | Gt`
(`prelude.rs`) sits in the elaborator prelude, but no primitive signature names
it and it has no independent internal-provision witness. By the membership rule
it is **not prelude**. Its origin is a workaround for an opaque,
non-matchable `Bool`; F1's ordinary `data Bool` removes that need. **Ruled
(`30-taxonomy §6`, `7fa08cd`):** remove `OrdResult` as bloat; the `Ord` package's
`Ordering` is the 3-way `compare` result. This is the AC2 discriminator firing
in the bloat direction.

## C. The standard-package set (completeness — derivation paths)

Every package feature has a **real Ken derivation path** from the built-ins.
No hidden built-in found — **but** each path names the built-in *floor* it
needs (remove that floor and the feature *becomes* a hidden built-in — the
load-bearing observation).

| Package feature | Derivation path from built-ins | Built-in floor |
|---|---|---|
| **operators** (`+ - * % == < >`) | `Ord`/`Eq` **class methods** (Lc, landed — `lawful_classes.ken`) back `== < >`; `+ - * %` bind directly to the audited prim ops (`int_add` etc. via `reg_binop`) + operator-infix syntax — **`class Num`/`instance Num Int` are specified-but-not-built** (named forward obligation, a future `class Num` WP), so `+`/`*` are not yet class-abstracted; user types get `== < >` by writing `Eq`/`Ord` instances | the audited prim op (`reg_binop`/`reg_cmpop`) + operator-infix syntax (base) + Lc |
| **`show`/formatting** (`Int.show`, …) | `Int` `div`/`mod` prims → digit `Char`s (literals) → `List Char` → **`list_char_to_string`** (landed) → concat via **`append`** (landed) | `div`/`mod` prims, Char literals, `list_char_to_string`, `append` (**all landed** `bytes.rs`/`numbers.rs`) |
| **named non-dependent pair** (`Pair`/`mk_pair`/`pair_fst`/`pair_snd`) | one compiler-origin floor type plus three companion bindings, reusing checked transparent definitions over kernel `Sigma`/pair introduction/projections; fst/snd β and reconstruction η are definitional (`34 §"Canonical non-dependent pair floor family"`) | internal-provision witness + exact pre-source ids; kernel Σ conversion (`13 §2`/`§6`); no package identity or import |
| **collection combinators** (`map`/`filter`/`fold`/`range`) | total structural recursion over `List`/`elim_List` (L2/L3); `range` = fuel-bounded unfold (`37 §5`, no coinduction) | `data List` + `elim_List` (L2), recursion + SCT |
| **lawful classes** (`Monoid`/`Functor`/`Monad`/`Foldable`) | `class`/`instance` records (Lc, landed) carrying law propositions | Lc (`33 §5`, landed) + Ω (laws) |
| **string manipulation** (`split`/`join`/`pad`/`toUpper`) | over `String↔List Char` (landed conversions) + `append` + the combinators | `String↔List Char` + `append` + combinators |

**Completeness verdict: PASS** — every package feature is derivable; the
built-in *floor* (the audited String/Int prims + the `String↔List Char`
conversions + Lc) is exactly what makes the surface generable. Had `append` or
`list_char_to_string` **not** been landed, `show`/string-manipulation would be
**hidden built-ins** (no path) — that is the check that matters, and it passes
on the landed set.

## D. Irredundancy findings — the prelude postulates (the ★ TCB-hygiene half)

The entries audited in `prelude.rs` (Architect-approved
`evt_5bedyc3zyhr`), with their current fate after the landed follow-ons.
Entries marked as retired below are no longer live trust-root surfaces.
Verdicts + Ω-sort witnesses:

| Entry | Form | Verdict | Witness / action |
|---|---|---|---|
| **`Equal : Π(A). A→A→Ω`** | `declare_def` (`prelude.rs:805`) | **DEMOTED (landed) — a re-checked def aliasing computing `Eq`; a §4 floor member** | the ES2 demotion landed: `Equal`'s body **is** the kernel's native `Eq A a b : Ω` (computes, with `refl`/`J` — `16 §2`, `term.rs`), so it is a `Decl::Transparent` def **out** of `trusted_base()`, not the earlier shadowing postulate. As the surface-nameable alias for kernel equality it is kernel-keyed (a source `data Equal` forfeits `Eq`'s `J`/`refl` — fails to interoperate), so it is a prelude floor member (`30-taxonomy §4`), no longer a bloat instance. |
| **`And : Ω→Ω→Ω`** | `declare_postulate` | **DERIVABLE** | `data And (A B:Ω):Ω := conj (a:A)(b:B)` → **Ω** via both-keyed `sort_sigma` (Σ of two Ω → Ω); or `16 §1.3` derived connectives. |
| **`isSorted : Π(A). List A→Ω`** | `declare_postulate` | **DERIVABLE (★ soundness)** | Ω-recursion `isSorted (x::y::r)= And (x≤y)(isSorted (y::r))`. **Needs a Prop-valued `≤ : A→A→Ω`** — if `Ord` exposes only `Bool` `leq`, add `Le`/`IsTrue (leq a b):Ω` (else it's `Type`, a relevance leak). |
| **`Perm (a : Type) (eqf : a→a→Bool) (xs ys : List a) : Ω`** | `declare_postulate` | **DERIVABLE (★ soundness)** | The pinned definition is count equality: `(x : a) → Equal Nat (count a eqf x xs) (count a eqf x ys)` (`57 §3.1`). It is natively Ω and takes explicit element equality; verified sort supplies `eqf = eq_from_ord a leq`. `‖Perm_rel‖` is the named fallback for carriers without decidable element equality, not the pin. A proof-relevant multi-constructor relation cannot be declared directly at Ω. |
| **opaque `Bool`** | `declare_primitive` (Opaque) | **DERIVABLE (F1)** | `data Bool = True\|False` (Type) — removes the opaque primitive **and** the `OrdResult` branch-workaround (§B). |
| **the former `Map`/`Set` placeholder** | historical `declare_postulate`, then `declare_primitive`, now retired | **DERIVABLE — proved package (landed `52-map`)** | The shipped carrier is ordinary inductive `Tree k v` over lawful `Ord k`; its operations and shipped laws are re-checked definitions, `Set` derives from the same carrier, and the one deferred permutation law is not postulated (`52 §1`/`§4.4`/`§7c`). It is out of `trusted_base()`. Extensional behavior and durable round-trip do not require a particular in-process representation: copying, sharing, or interning the value is private, and internal bytes are not observable (`41 §3a`/`§4`). |
| **`reg_novf` — the no-overflow PREDICATE** (`Fits`/`inBounds : Int → Ω`) | `declare_postulate` (`numbers.rs:190`) | **★ NEW (seed missed) — DERIVABLE (ruled §6)** | the reusable decidable fixed-width **bound predicate** (`(a+b)` within `[MIN_w, MAX_w]` over arbitrary-precision `Int`) → a **definition, out of `trusted_base()`** (`OQ-1a`). Same Prop-`≤`/`IsTrue` bridge as `isSorted`. My signature-grep surfaced it; §6 ruled it a definition. |
| **the L1 per-op no-silent-wrap OBLIGATION-HOLES** (`declare_postulate` goal per fixed-width op) | `declare_postulate` | **★ NOT bloat — a LIVE OBLIGATION (stays)** | the per-operation "no silent wrap" **proof obligation** awaiting prover discharge (`35 §3`, `43 §2`, [[soundness-AC-static-vs-runtime-face]]) — **legitimate trusted-until-discharged**, the overflow soundness net. Making *this* a "definition" would be circular or **eliminate the net**. It **stays** in `trusted_base()` as a live obligation (item-3, but the *good* kind). **The distinction the invariant turns on:** a *derivable* postulate is bloat; a *live proof-obligation* is not — the predicate demotes, the obligation-hole stays. If `reg_novf` does double duty, ES2 **splits** them (predicate→def / obligation→hole). Architect pre-flag `evt_57r42rsx3jx3w`. |
| **numeric + string literals** (`elab.rs:460`/`:503`, `elab_str_lit`) | `declare_postulate` (**per literal**) | **★ HIGHEST-VOLUME hygiene — TERM (ruled §3)** | each literal *value* (`42`, `"…"`, in `num_values`) is a **per-program `trusted_base()` postulate** — an *assumed* value for a *computed* constant. Ruling: a **primitive-constant TERM** (the *type* is item-2, listed once; the value is a real core term), **out of `trusted_base()`** — not a per-literal entry at all. Verified `elab.rs:460` (Architect VAL1 catch `evt_488kj79z0wqd7`). |

**Ω-sort discipline (the relevance-leak check, Architect `evt_5bedyc3zyhr`):**
every refinement predicate must land in **Ω** (proof-irrelevant), not
`Type` — a `Type`-valued "prop" cannot be the subset-Σ proof component and
would instead add relevant data to the pair.
`And` ✓ (both-keyed Σ→Ω); `isSorted` follows its Ω recursion; `Perm` is the
count-equality definition above; `Bool` is
correctly `Type` (matchable data, not a prop).

## E. Trust-class accounting (AC4) — the `trusted_base()` delta

Both `Decl::Opaque` (item-3, **assumed axiom**) and `Decl::Primitive` (item-2,
**audited**) surface in `trusted_base()` (the `matches!(Opaque | Primitive)`
filter, `64 §1.2`, my Sec4 ground) — so the *category* is a
trust-level-honesty distinction, not a listed-or-not one:

The invariant turns on a distinction the accounting must keep sharp:
**`trusted_base()` should contain only genuine irreducibles + audited
primitives + *live proof-obligations*.** A **derivable** postulate is bloat
(demote); a **live obligation** (awaiting discharge) is legitimate (stays).
Two current fates, after the later `Map`/`Set` retirement:

- **Leave `trusted_base()` entirely** — the *derivable* / *shadowing* entries,
  now re-checked `Decl::Transparent` defs (or a kernel reference / a term):
  `Equal` (→ kernel `Eq`), `And`, `isSorted`, `Perm`, `Bool`, the `reg_novf`
  **predicate** (→ decidable-bound def), and **every literal** (→
  primitive-constant terms). The former `Map`/`Set` placeholder also leaves:
  landed `52-map` supersedes it with ordinary inductive `Tree k v`, re-checked
  operations and proofs, and `Set` derived from that carrier. The
  **assumed-axiom bloat** goes to zero, and the later Map retirement removes
  those two audited primitive entries as well.
- **Stay listed as *live obligations*** (item-3, the legitimate kind): the L1
  per-op **no-silent-wrap obligation-holes** — trusted-until-discharged, the
  overflow soundness net (`soundness-AC-static-vs-runtime-face`). **Not** bloat;
  removing them would eliminate the net.

**Net:** the surface **assumed-axiom bloat** in `trusted_base()` goes to
**zero**; among the entries in this table, only the **live overflow
obligations** legitimately remain trusted. The broader surface still contains
the genuine irreducibles and audited primitives in §A. The invariant holds on
the real set: **no built-in has a derivation path** (§A, no bloat) and **no
package/prelude feature lacks one** (§B/§C, no hidden built-in). `Map`/`Set`
are the landed derived-package case: their extensional behavior is independent
of whether a conforming runtime copies, shares, or privately interns their
ordinary data representation.

## Coverage map (AC → sections)

- **AC1** (invariant normative + minimal set exact; both directions): §A
  (irreducibility, no bloat) + §C (completeness, no hidden built-in) — the
  table exercises **bloat** (§B `OrdResult`, §D `And`/…; `Equal` was the
  shadowing case, now demoted and floored per `30-taxonomy §4`) **and**
  hidden-built-in (§C, none found; the floor named).
- **AC2** (prelude closed by the two-arm rule): §B specifies the traversal of
  every primitive type and the exact identity/origin witnesses. Its current
  roster has eight signature identities and 56 internal-provision identities:
  `{Nat, Pair, Decimal}`, five proposition/equality names,
  five entrypoint-ABI names, three effect/clock names, `ITree`,
  `ConsoleStream`, `eqChar`, six original FS/resource names, `SocketAddress`,
  five earlier scoped families, three State operations, seven additional scoped
  families, four checked operations, `DirectoryHandle`, `DirectoryProgress`,
  `MonotonicInstant`, `Deadline`, `Nonblocking`, `SystemNames`,
  `SystemProcessors`, `ProcessIdentity`, `UserAccount`, and `GroupAccount`. This
  is the 64-name target,
  with Pair's three companion bindings and the full constructor closure
  accounted for separately.
  These are corpus expectations, not execution results for the later floor
  additions, including PX12; source-route controls are specified
  in `seed-modules.md` and `seed-strict-package-homes.md`. The `OrdResult`
  bloat finding proves the opposite direction (ruled remove; `Ordering`→package,
  §6).
- **AC3** (load-bearing predicates specified as definitions): §D — `And`/
  `isSorted`/`Perm` with defining equations + Ω-sort witnesses; `Perm` uses
  count equality under the sort comparator's `eq_from_ord`; the
  verified-`sort` refinement (`37 §6`) unfolds them (green-vs-green against a
  postulate otherwise).
- **AC4** (trust-class rulings exact): §E — the item-2/item-3 line per entry,
  the `trusted_base()` delta; `Equal` delete-for-`Eq`; the former `Map`/`Set`
  placeholder retired in favor of the proved package, with no replacement
  trust-root entry.

## Build-forward (current verification gate)

This artifact began as **spec + conformance only** (no crate). Its current
build-forward gate includes the later landed `52-map` supersession. The
conformance gate is the **elaboration witness** — producer-grepped, not
asserted:
1. Each demoted predicate (`And`/`isSorted`/`Perm`) **kernel-checks as a
   `Decl::Transparent` def in the stated Ω sort** (the relevance-leak check).
2. The **assumed-axiom** entries **leave** `trusted_base()` — `Equal`, `And`,
   `isSorted`, `Perm`, `Bool`, the `reg_novf` **predicate**, and the per-literal
   postulates (→ terms) — a real `trusted_base()`-delta assertion; no entry
   hides, none over-removed.
3. The former `Map`/`Set` prelude placeholders are **absent** from
   `trusted_base()` and are not `Decl::Primitive`/`Decl::Opaque`. The shipped
   package carrier and operations are re-checked inductive data/definitions;
   its observed values do not reveal whether the runtime copies, shares, or
   privately interns them.
4. **★ The live overflow obligation-holes still appear** (item-3, the
   legitimate kind) — a successor must **not** sweep them away with the
   predicate; the split (predicate→def / obligation→hole) is the load-bearing
   check, or the overflow net is lost.
A green build that hand-inserts the def or asserts "it type-checks" without
the `trusted_base()` delta (both the removals **and** the retained obligations)
is green-vs-green (`conformance-hand-feeds-the-deliverable`).
