# Open intrinsic and package-surface ledger

> Status: **open evidence ledger, not a floor-membership witness**. The
> normative sixty-four-identity prelude and its exact
> constructor/companion closure are `30-taxonomy §4`; resolution and
> protected names are `33 §3.3`.
> This ledger alone cannot admit another member or change `trusted_base()`.
> Once D0 proves both §4 witness clauses per name, a keyed, source-required
> identity joins the reserved floor with an atomic roster/count change.
> The final list is informational for the operator, not a per-name approval
> gate.

## Reading the inventory without over-claiming

The Architect's inventory at `origin/main` `50966beb2` counted **503** entries
in `ElabEnv::new().globals`, **135** provisionally classified in the built-in
resolution set B, and **88** names reached in the roots-loaded catalog census
(83 of those outside B). Those numbers have different populations. The census
measures catalog roots and their imports, **not** isolated files, examples,
conformance, all fixtures, REPL sessions, or all compiler-registered names.
The inventory's source-literal-count column is a **lower bound**, not a
producer-to-reader proof of keying: a reader of an ID captured during prelude
registration need never repeat the name literal. Neither an absent literal nor
an unused catalog census name proves a global is safe to remove.

For unruled candidate names below, the keying column names a **native
reader to check**, not proof that the reader set is complete. The
admitted entrypoint-ABI, effect/clock, ITree, FS/resource,
`ConsoleStream`, `eqChar` and `Decimal` rows instead record ruled exact-ID keying
and independent source need (`30 §4`'s conjunction). Both proven →
reserved, always-present floor. Keyed but no independent source
need → compiler-internal, not source-resolvable. Unkeyed but promised →
explicit-import Ken package. Unkeyed and unpromised → remove only after the
full unit reach is measured. `Empty` has a measured native reader and no
independent source-name need: its disposition is internal-only. Its fixed
pre-source ID is captured and read by `elaborate_space_decl`; it is not an
unfixed spelling lookup. The source name is supplied by a catalog
package, not the prelude, with an identity distinct from the compiler's. A
copied source declaration **cannot** replace a machinery-keyed `GlobalId`;
there is **no intrinsic import module**. The unkeyed laws/helpers below are
not candidates for floor membership.

Apart from internal-only `Empty`, the original fifteen floor identities
(`30 §4`), and the admitted entrypoint-ABI, effect/clock, ITree, six
earlier FS/resource families, the five scoped
progress/acquisition/mapping/child-result families, the five
Increment 3a scoped families (`ReadResult`, `FileMetadata`, `FileKind`,
`DirEntry`, `FileOperation`), the scoped `FileTime` operand family,
the two scoped ABI-S2 directory families,
the two scoped monotonic clock types, scoped `StateOp` and checked `resp_state`,
the four direct-ITree floor identities (`ConsoleOp`, `console_resp`,
`itree_bind`, `resp_coproduct`), `ConsoleStream`, `eqChar`, `Decimal`,
and the three earlier State operations below, the other names in this table are
**observed spellings**, not names approved for permanent reservation.
Before a later slice admits a newly witnessed name, Spec checks that
its spelling closely encloses its meaning (`30 §4`). For the admitted
`IOError` family, `NotFound`, `Other` and `Unsupported` gain
specificity through `IOError.C` qualification, not
renaming or bare reservation. `write` is package material; `Stdout`
is admitted only as `ConsoleStream.Stdout`. The earlier specificity
probes are resolved by package qualification and constructor
qualification, respectively. `Instant` is admitted as a specific type
spelling, while its constructor is qualified `Instant.MkInstant`.
`Success`/`Failure` are admitted only as qualified
`ExitCode.Success`/`ExitCode.Failure`, not bare reservations. Spec owns
public naming folds in `35`/`38` and this ledger. Any necessary
renaming lands atomically with floor admission and catalog/fixture
clients. Qualification `T.C`
is now normative in expressions and patterns for every data type
(`32 §4`, `33 §3.3`, `34 §1`).
It can make a generic constructor specific without reserving its bare
name; this Console/Char slice renames only the source-visible `Stream`
carrier to `ConsoleStream`, preserving its pre-source constructor IDs
and native stable-symbol leaves.

## Per-type constructor scope choices

The operator permits a **per-type** scoped-constructors property, not a
per-constructor switch. These choices govern B if a candidate type later
satisfies both §4 witnesses; a table entry is not floor membership. An
unscoped floor type brings its entire constructor family into bare B; a scoped
one contributes only its type name and uses qualified `T.C` paths. Every
constructor still has the same checked parent and `GlobalId`.

| Type | Scoped? | Specificity judgment |
|---|---|---|
| `ResourceKind` (current floor) | Yes | `ResourceKind.FsHandle`, `ResourceKind.Buffer`, `ResourceKind.Mapping`, `ResourceKind.SpawnPlan`, `ResourceKind.ChildProcess`, `ResourceKind.PipeRead`, `ResourceKind.PipeWrite`, `ResourceKind.SocketListener`, `ResourceKind.SocketStream`, `ResourceKind.SocketDatagram`, `ResourceKind.ReadinessSet`, `ResourceKind.EventCounter`, `ResourceKind.MonotonicTimer`, and `ResourceKind.SignalClaim` are the fourteen public paths; none of their leaf names is reserved bare by this family. |
| `Auth`, `Bool`, `List`, `Nat`, `Option`, `Result`, `Utf8Error` (current floor) | No | The settled bare constructor vocabulary remains available; in particular `True`/`False`, `Zero`/`Suc`, `Nil`/`Cons`, `None`/`Some`, `Ok`/`Err` stay bare. |
| `IOError` (floor) | Yes | All thirteen causes use `IOError.C`; `NotFound`, `Other`, `Unsupported` and `Revoked` are not bare reservations. |
| `ExitCode` (floor) | Yes | `ExitCode.Success`/`ExitCode.Failure` state their exit-code meaning; the bare names are not reserved. |
| `ResourceError` (floor) | Yes | All twelve current error causes use `ResourceError.C`; no bare error name is reserved. The successor `ResourceError.Revoked` (§38 §1.3.1) is not a current checked constructor. |
| `ReadProgress` (floor) | Yes | `ReadProgress.ReadSome` and `ReadProgress.ReadEof` are the complete checked read-result family; neither leaf is bare-reserved. |
| `Nonblocking` (floor) | Yes | `Nonblocking.Completed` and `Nonblocking.WouldBlock` are the complete checked outcome family (§38 §1.13.4); neither leaf is bare-reserved. |
| `DirectoryHandle` (floor) | Yes | `PrivateDirectoryHandle` and its raw resource projection are private; no bare leaf is reserved. |
| `DirectoryProgress` (floor) | Yes | `DirectoryProgress.DirectoryEntries` and `DirectoryProgress.DirectoryEnd` are the complete checked batch-result family; neither leaf is bare-reserved. |
| `WriteProgress` (floor) | Yes | `WriteProgress.Wrote` is the checked write-result case; `Wrote` is not bare-reserved. |
| `ResourceOpenMode` (floor) | Yes | `ResourceOpenMode.ResourceRead`, `ResourceOpenMode.ResourceMetadata`, `ResourceOpenMode.ResourceWriteCreate` and `ResourceOpenMode.ResourceWriteExisting` select FS acquisition modes; their leaves are not bare-reserved. |
| `MappingProt` (floor) | Yes | `MappingProt.ReadOnly` and `MappingProt.ReadWrite` select mapping protection; the family reserves no bare leaf. The bare `ReadOnly` is a level of `Auth`. |
| `ChildExit` (floor) | Yes | `ChildExit.Exited` and `ChildExit.Signaled` are the complete checked wait-result family; neither leaf is bare-reserved. |
| `ReadResult` (floor) | Yes | `ReadResult.Chunk` and `ReadResult.Eof` are the complete checked Console-read reply family; bare leaves are not reserved. |
| `FileMetadata` (floor) | Yes | The native-selected constructor resolves only as `FileMetadata.MkFileMetadata`, with no bare reservation. |
| `FileKind` (floor) | Yes | The eight native-selected kind cases resolve only as `FileKind.KFile`, `FileKind.KDirectory`, `FileKind.KSymlink`, `FileKind.KOther`, `FileKind.KFifo`, `FileKind.KSocket`, `FileKind.KBlockDevice` and `FileKind.KCharDevice`. |
| `DirEntry` (floor) | Yes | The native-selected constructor resolves only as `DirEntry.MkDirEntry`, with no bare reservation. |
| `FileOperation` (floor; former package home) | Yes | All fifteen checked path-operation cases resolve only as `FileOperation.Op*` paths; the old bare exports and home rows were withdrawn together at Increment 3a. |
| `SocketAddress` (floor) | Yes | `PrivateSocketIPv4`, `PrivateSocketIPv6` and `PrivateSocketUnix` are private at their qualified paths and no leaf is bare-reserved; values come only from the `Capability.Net.Stream` smart constructors, which `Capability.Net.Datagram` re-exports. |
| `StateOp` (floor) | Yes | The exact checked State operation carrier resolves as `StateOp.Get` and `StateOp.Put`; neither generic leaf is bare-reserved. `State s` is its signature label, not a separate source type (§36 §4.2). |
| `ResourceBodyResult`, `ResourceBracketResult` (package) | Yes if later admitted | Both are source-promised and unkeyed: they stay outside B; qualification here is not an admission. |
| `Instant` (current floor) | Yes | `Instant.MkInstant` names the exact checked clock constructor without reserving bare `MkInstant`. |
| `MonotonicInstant` (floor) | Yes | The checked reading constructor resolves only as `MonotonicInstant.MkMonotonicInstant`, not bare `MkMonotonicInstant`. |
| `SystemNames`, `SystemProcessors`, `ProcessIdentity`, `UserAccount`, `GroupAccount` (floor) | Yes | Their constructors resolve only as the exact qualified paths in §38 §1.17; the operation names require package imports. |
| `Deadline` (floor) | Yes | The checked deadline constructor resolves only as `Deadline.MkDeadline`, not bare `MkDeadline`. |
| `ITree` (current floor) | Yes | The whole checked `Ret`/`Vis` family is reachable as `ITree.Ret`/`ITree.Vis`; bare `Ret`/`Vis` are free for source declarations, not reserved or renamed. |
| `ConsoleStream` (floor) | Yes | The complete checked console-selector family uses only `ConsoleStream.Stdin`, `ConsoleStream.Stdout` and `ConsoleStream.Stderr` in source; bare leaves and generic `Stream` are not reserved. |
| `CreatePolicy` (floor) | Yes | All four cases use `CreatePolicy.C`; the original three native artifact leaves are unchanged. |
| `FileTime` (floor) | Yes | `FileTime.Unchanged`, `FileTime.Now`, and `FileTime.At` resolve at their exact checked IDs; no bare leaf is reserved. |
| `ProcessInput` (floor) | No | Its `MkProcessInput` constructor is bare and reserved with its type. |
| `Unit` (current floor) | No | `MkUnit` names its exact checked parent and remains bare and reserved. |
| `FileError` (floor) | No | `MkFileError` remains bare and reserved with its parent. |
| `BufferWindow` (package) | No if later admitted | `MkBufferWindow` names its carrier, but neither is reserved now; same-name source declarations remain legal under the non-B rules. |
| `ProgramCaps` (floor) | Yes | Its runner-minted `MkProgramCaps` does not reserve a bare spelling; constructor visibility remains unchanged. |
| `BufferSpan`, `TransferCount` (floor) | Yes | Exact minted constructor IDs retain private visibility; neither bare spelling nor a public qualified constructor is admitted. |
| `Coproduct` (current floor) | Yes | `InL`/`InR` are generic; only `Coproduct.InL`/`Coproduct.InR` resolve to the exact constructors. |
| `Prod` (floor) | No | `MkProd` names its carrier and is bare and reserved; retargeting the constructor-backed runtime representation to floor `Pair` is not part of this slice. |

The earlier qualified-constructor/scoped-property slice established the
per-type choice and migrated `ResourceKind` to qualified paths. Each
later admission still needs both §4 witnesses and a complete constructor
family; a scoped type's constructor rows below identify exact parent
and native reader, **not** additional bare names to add to B.

## Reserved entrypoint names, other candidates, and internal identities

Each table entry is one named identity. Except for the constructor-private
`PrivateBufferSpan` and `PrivateTransferCount` (not exported through `globals`
but recorded on their types), these spellings occur in the 503-name global
inventory. `Empty` is recorded here as an **internal-only target with a measured
exact-ID reader**, not a proposed reservation: the native site uses its
captured pre-source ID and the independent source-name clause is false.
Rows sharing a reader still require individual D0 reads; a family label
is not a keying proof for every member. Reservation is
per **type and whole constructor family**, never a subset chosen by catalog
use. For a scoped type, only the type is reserved. Its constructor IDs remain
exact, and its public constructor paths are qualified. D0 traces each native
constructor producer and checks the parent type's independent source need.
The entrypoint-ABI and `Empty` rows are re-grounded on landed
`f3e71af9c`; the effect/clock rows are settled against the exact-ID
producer/reader and source requirements in the keyed-effects D0.
The six FS/resource families are admitted by the native constructor
producer/reader and parent-ID probe on `fd2f57557` (Architect AC-0),
paired with their independent `38` source need (Spec Leader AC-0).
Other inventory citations retain their stated census base. Only
marked witnessed entrypoint-ABI, effect/clock, ITree, FS/resource,
progress/acquisition/mapping/child-result, `ConsoleStream`, `eqChar`,
`Decimal` and State-operation rows below join the floor; no other row
alone reserves a name.

| Name | Possible keying mechanism and independent source obligation |
|---|---|
| `Empty` (internal-only, not floor) | `PreludeEnv.empty_id` captures the compiler's exact pre-source identity (`prelude.rs:388`); `elaborate_space_decl` reads it (`elab.rs:20897`). **Source need:** none for that exact identity under `36 §4.1–4.2`; the source name belongs to `Core.Logic.EmptyDec` with a distinct checked identity, not to the prelude. |
| `Unit` (floor, unscoped) | `PreludeEnv.unit_id` captures the exact checked effect-response result identity; source must name it (`36 §1.1`, §2.1). |
| `MkUnit` (bare floor constructor) | `CanonicalRuntimeRoles::unit` selects the exact checked constructor whose parent is `Unit`; the unscoped family remains bare and reserved. |
| `ProcessInput` (floor, unscoped) | `program_admission.rs` builds the checked `main` parameter from its registered type (`33 §3.2.1`); source must name that exact identity. |
| `MkProcessInput` (bare floor constructor) | Runner input uses its exact ID; the whole unscoped `ProcessInput` constructor family is reserved. |
| `ExitCode` (floor, scoped) | `program_admission.rs` builds the checked `main` result from this exact type (`33 §3.2.1`). |
| `Success` (qualified floor constructor) | Host-runner status uses its exact `ExitCode` constructor ID; source path `ExitCode.Success`, not bare `Success`. |
| `Failure` (qualified floor constructor) | Host-runner status uses its exact `ExitCode` constructor ID; source path `ExitCode.Failure`, not bare `Failure`. |
| `ProgramCaps` (floor, scoped) | The `main` capability parameter uses this exact source-named type despite catalog-census absence (`33 §3.2.1`). |
| `MkProgramCaps` (scoped floor constructor) | Runner-minted exact `ProgramCaps` constructor; no bare reservation and no widening of constructor visibility. |
| `HostIO` (floor type-level function) | The checked `main` result uses its exact identity as `HostIO a ExitCode` (`33 §3.2.1`); it has no constructor family. |
| `Prod` (floor, unscoped) | `ProcessInput`'s environment field names `List (Prod Bytes Bytes)`; its exact constructor-backed runtime identity is source-required. Floor `Pair` cannot replace its representation in this slice. |
| `MkProd` (bare floor constructor) | Native environment-pair consumers select its exact ID; the whole unscoped `Prod` family is reserved. |
| `host_exit` (internal-only) | Native entrypoint machinery keys this exact ID, but `33 §3.2.1` does not require programs to name it. An example use does not confer source need; the example migrates in the same build. |
| `host_program` (package) | `Capability.Process.Exit` exports its checked HostIO builder by exact ID; no new floor name. |
| `host_program_then` (package) | The same Exit package exports this checked sequencing helper, not a floor operation. |
| `host_console` (package) | The same Exit package exports the checked Console lift by exact ID. |
| `host_fs` (package) | The same Exit package exports the checked FS lift required at `33 §3.2.1`. |
| `host_pure` (package) | Checked prelude HostIO return definition homed by the Exit export, not an effect, floor name, or source definition in that package. |
| `host_bind` (package) | Checked prelude HostIO sequencing definition homed by the Exit export, not an effect, floor name, or source definition in that package. |
| `eqChar` (floor operation) | `decimal_char.rs::set_eq_entry` captures its checked ID; the Char `==` plan and character literal patterns read that registration. The string-literal-pattern reader is rekeyed to the same exact ID instead of a mutable spelling lookup. §34 literal equality and §37 Char/string operations require the canonical comparator in source. It is a checked operation, not a type or constructor family. |
| `Decimal` (floor, checked transparent definition) | The `d` literal reader types against the exact checked pre-source identity, and `+`, `-`, `*` and `==` dispatch to existing checked operations through that identity (`30-taxonomy §4`). §35 §2.3 requires source to name `Decimal` without an import. The representation is internal; no public constructor family is exposed. |
| `SocketAddress` (floor, scoped, constructor-private) | The checked Net acquisition operations and `socket_local_address` are typed against this exact pre-source identity, and the prelude records its three constructor IDs as canonical runtime roles. `38 §1.13` requires source to name it from both `Capability.Net.Stream` and `Capability.System.Error`, which have no import edge between them; `Capability.Net.Datagram` (`38 §1.13.1`) re-exports the same identity. |
| `StateOp` (floor, scoped) | The space desugarer constructs this exact checked operation carrier (`elab.rs:22321–22336`); §36 §4.2 requires source to name it for direct `run_state` trees. Its checked `Get`/`Put` leaves resolve as `StateOp.Get`/`StateOp.Put`. |
| `resp_state` (floor operation) | The same desugarer constructs this exact checked response family; §36 §4.2's dependent State response requires it in a direct tree. `resp_state` is a checked definition, not a constructor or separate `State` type. |
| `Get` (qualified floor constructor) | Exact State operation ID, source `StateOp.Get`, not bare. |
| `Put` (qualified floor constructor) | Exact State operation ID, source `StateOp.Put`, not bare. |
| `run_state` (floor operation) | The space desugarer reads its exact pre-source checked ID; §36 §4.5 requires the State runner as a source operation. Not a type or Pair companion. |
| `state_get` (floor operation) | The space desugarer reads its exact pre-source checked ID; §36 §4.5 requires source access to the State read operation. Bare `get` remains unreserved. |
| `state_put` (floor operation) | The space desugarer reads its exact pre-source checked ID; §36 §4.5 requires source access to the State write operation. Bare `put` remains unreserved. |
| `leqChar` (package) | No native exact-ID reader; §37 Char ordering still requires this checked comparison. `Core.Classes.LawfulClasses` exports its captured pre-source ID for explicit import, with no copied definition. |
| `charToInt` (package) | No native exact-ID reader; §18a §5.9.1 and §38 ASCII/parsing use its checked `Char → Int` projection. `Core.Classes.LawfulClasses` exports its captured pre-source ID for explicit import. |
| `ConsoleOp` (floor, scoped) | The effect reifier and native Console operations select its exact checked ID; source needs it for direct Console trees. The complete `Read`/`Write`/`Flush`/`IsTerminal` family resolves only as `ConsoleOp.C`. |
| `console_resp` (floor operation) | The effect reifier and direct Console trees use this exact checked response-family ID, not the `IO` alias. It has no constructor family. |
| `IO` (package) | Checked Console-ITree alias. The effect reifier selects the floor `ITree` and `ConsoleOp` checked IDs, not the `IO` alias ID. `Capability.Console.Text` exports its captured pre-source ID for explicit import. |
| `FS` (package, not floor) | Source-promised Auth-indexed ITree alias in `read_bytes`/`write_file` types (`38`); no native reader of this alias ID. The effect/capability label `FS` is a separate namespace. |
| `ITree` (floor, scoped) | `PreludeEnv.itree_id` captures the checked pre-source inductive ID; effect lowering and the host interpreter select that family by exact ID. The surface requires source to name the canonical type and its constructors (`36 §2.1`, §2.4). A same-shaped source family does not replace it. |
| `Ret` (qualified floor constructor) | `PreludeEnv.ret_id` and the runtime-role capture select its checked `ITree` constructor ID; source uses `ITree.Ret`, never a reserved bare `Ret`. The constructor itself is not renamed. |
| `Vis` (qualified floor constructor) | `PreludeEnv.vis_id` and the runtime-role capture select its checked `ITree` constructor ID; source uses `ITree.Vis`, never a reserved bare `Vis`. The constructor itself is not renamed. |
| `Coproduct` (floor, scoped) | `PreludeEnv.coproduct_id` identifies the checked effect-signature sum; native composition keys the exact injection parents and source needs the family (`36 §2.3`, §4.5.7). |
| `InL` (qualified floor constructor) | `CanonicalRuntimeRoles::in_l` selects the exact `Coproduct` constructor; only `Coproduct.InL` resolves, not bare `InL`. |
| `InR` (qualified floor constructor) | `CanonicalRuntimeRoles::in_r` selects the exact `Coproduct` constructor; only `Coproduct.InR` resolves, not bare `InR`. |
| `itree_bind` (floor operation) | The space desugarer selects `effect_sequencing_ids`' checked `bind_id`; direct State, Console and composed trees require this generic sequencing identity. The specific `itree_bind` spelling resolves to that captured ID. Bare `bind` is neither reserved nor ambiently bound by the compiler and remains legal as a user declaration. The ID comes from the capture, not `globals["bind"]`. |
| `resp_coproduct` (floor operation) | The elaborator constructs this exact checked response-family ID; direct composed-effect trees name it. It is not the `HostIO` alias or a constructor. |
| `inject_l` (package) | No native exact-ID reader; §36 §4.5.7 promises the generic checked coproduct injection. `Core.Effect.Coproduct` exports its captured pre-source ID for explicit import. Complete HostIO instances may instead use `host_fs`. |
| `inject_r` (package) | No native exact-ID reader; §36 §4.5.7 promises the generic checked coproduct injection. `Core.Effect.Coproduct` exports its captured pre-source ID for explicit import. Complete HostIO instances may instead use `host_console`. |
| `ConsoleStream` (renamed from `Stream`; floor, scoped) | Native interpreter and lowering select the exact checked constructor family and parent. Source `read` and the console output package require its canonical type. The specific source name avoids collision with §37's distinct `Stream`; its pre-source native `Stream::C` artifact leaves stay unchanged. |
| `Stdin` (qualified floor constructor) | Interpreter selects its exact checked ID; source `read` names `ConsoleStream.Stdin`, never bare `Stdin`. |
| `Stdout` (qualified floor constructor) | Interpreter selects its exact checked ID; output source names `ConsoleStream.Stdout`, never bare `Stdout`. |
| `Stderr` (qualified floor constructor) | Interpreter selects its exact checked ID; output source names `ConsoleStream.Stderr`, never bare `Stderr`. |
| `read_bytes` (package, not floor) | Source-promised checked FS wrapper; native code keys the emitted `ITree.Vis`/`ReadFile` identities, not this wrapper's ID. |
| `readFile` (package) | `Capability.Filesystem.Authority` exports the checked public read wrapper (`38 §1.3.1`); no floor identity is added. |
| `writeFile` (package) | The same Authority package exports the checked full-authority write wrapper with its `CreatePolicy` argument. |
| `withResource` (package) | `Capability.System.Resource` exports the checked FS acquisition bracket, which names floor `ResourceOpenMode` (`38 §1.3.1`). |
| `withStandardStream` (package) | The same Resource package exports the checked bracket over a standard stream (`38 §1.18`). |
| `withBuffer` (package) | The same Resource package exports the checked buffer-acquisition bracket (`38 §1.7.1`). |
| `withMapping` (package) | The same Resource package exports the checked mapping bracket using floor `MappingProt` (`38 §1.9`). |
| `release` (package) | The same Resource package exports the checked explicit settlement operation, not a floor member. |
| `BufferHandle` (package, abstract) | `Capability.System.Buffer` homes this checked type alone; its `PrivateBufferHandle` constructor is not public or a floor identity. |
| `readAt` (package) | `Capability.System.IO` exports the checked bounded read wrapper; it returns floor `ReadProgress`. |
| `readNext` (package) | The same IO package exports the bounded read in order (§38 §1.7.1); it returns floor `ReadProgress`. |
| `writeNext` (package) | The same IO package exports the bounded write in order (§38 §1.7.1); it returns floor `WriteProgress`. |
| `withDirectory` (package) | `Capability.Filesystem.Authority` exports the checked bracket for private directory acquisition (`38 §1.14`). |
| `withCapabilityAt`, `withEntryCapabilityAt` (package) | `Capability.Filesystem.Authority` exports the checked brackets that give their body a capability at an opened directory (`38 §1.14.3`); neither is a floor name. |
| `readDirectoryBatch` (package) | `Capability.System.IO` exports the checked batch wrapper; it accepts floor `DirectoryHandle` and returns a result over floor `DirectoryProgress` (`38 §1.14`). |
| `spanBytes` (package) | The same IO package exports the checked bounded span-to-bytes wrapper. |
| `write` (package) | Checked Console wrapper; native code selects the emitted `ITree.Vis` and floor `ConsoleOp.Write` IDs, not this wrapper. `Capability.Console.Text` exports its captured pre-source ID for explicit import. |
| `print_line` (package) | Checked Console helper promised by §38 and existing programs, with no native exact-ID reader. `Capability.Console.Text` exports its captured pre-source ID for explicit import. |
| `write_file` (package, not floor) | Source-promised checked FS wrapper; native code keys the emitted `ITree.Vis`/`WriteFile` identities, not this wrapper's ID. |
| `FileError` (floor, unscoped) | `38 §1.3.1` requires this public FS result carrier; native code mints the exact checked `MkFileError` constructor and thereby keys its parent. |
| `MkFileError` (bare floor constructor) | `CanonicalRuntimeRoles::file_error` selects the checked `FileError` constructor; source keeps bare `MkFileError`. |
| `IOError` (floor, scoped) | `38 §1.3.1` requires the cause carrier including `Revoked`; all thirteen checked cause IDs are produced by native code and fix their shared parent. Only `IOError.C` paths resolve. |
| `AlreadyExists` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_already_exists`; parent `IOError`; source `IOError.AlreadyExists`, not bare. |
| `BrokenPipe` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_broken_pipe`; parent `IOError`; source `IOError.BrokenPipe`, not bare. |
| `CapabilityDenied` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_capability_denied`; parent `IOError`; source `IOError.CapabilityDenied`, not bare. |
| `Interrupted` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_interrupted`; parent `IOError`; source `IOError.Interrupted`, not bare. |
| `InvalidInput` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_invalid_input`; parent `IOError`; source `IOError.InvalidInput`, not bare. |
| `IsDirectory` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_is_directory`; parent `IOError`; source `IOError.IsDirectory`, not bare. |
| `NotDirectory` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_not_directory`; parent `IOError`; source `IOError.NotDirectory`, not bare. |
| `NotEmpty` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_not_empty`; parent `IOError`; source `IOError.NotEmpty`, not bare. |
| `NotFound` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_not_found`; parent `IOError`; source `IOError.NotFound`, not bare. |
| `Other` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_other`; parent `IOError`; source `IOError.Other`, not bare. |
| `PermissionDenied` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_permission_denied`; parent `IOError`; source `IOError.PermissionDenied`, not bare. |
| `Revoked` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_revoked`; parent `IOError`; source `IOError.Revoked` names the single `38 §1.8` identity, not bare. |
| `Unsupported` (qualified floor constructor) | `CanonicalRuntimeRoles::io_error_unsupported`; parent `IOError`; source `IOError.Unsupported`, not bare. |
| `Instant` (floor, scoped) | Source names the canonical clock-response result (`36 §1.1`); the native clock response keys its checked `MkInstant` constructor and exact `Instant` parent. |
| `MkInstant` (qualified floor constructor) | `CanonicalRuntimeRoles::mk_instant` selects the checked `Instant` constructor; only `Instant.MkInstant` resolves, not bare `MkInstant`. |
| `MonotonicInstant` (floor, scoped) | Source names and inspects the reading (§38 §1.15). Native response construction and the deadline operand reader key the exact checked `MonotonicInstant.MkMonotonicInstant` and its parent. |
| `SystemNames`, `SystemProcessors`, `ProcessIdentity`, `UserAccount`, `GroupAccount` (floor, scoped) | Replies use the exact checked constructors; source names and inspects the results (§38 §1.17). |
| `MkSystemNames`, `MkSystemProcessors`, `MkProcessIdentity`, `MkUserAccount`, `MkGroupAccount` (qualified floor constructors) | Exact response constructor IDs under their respective checked families (§38 §1.17). |
| `system_names`, `system_processors`, `process_identity`, `user_by_number`, `user_by_name`, `group_by_number`, `group_by_name`, `user_groups`, `niceness` (package) | `Capability.System.Host` exports the checked operations, not bare floor names (§38 §1.17). |
| `SpanTold`, `MkSpanTold`, `ReadTold`, `ReadToldSome`, `ReadToldEof`, `HostRequest`, `AskOpen`, `AskBuffer`, `AskReadNext`, `AskFreeze`, `AskMetadata`, `AskClose`, `AskConsole`, `AskOther`, `HostReply`, `answer_told`, `span_told`, `told_length`, `buffer_told`, `read_told`, `HostAnswers`, `HostAgrees`, `run_host`, `run_result`, `run_world`, `run_host_next`, `run_host_pure`, `run_host_bind`, `FirstAnswerAgrees`, `first_answer_agrees`, `settled`, `ResourceRun`, `run_host_with_resource`, `BufferRun`, `run_host_with_buffer`, `read_window`, `ReadNextRun`, `run_host_read_next` (package) | `Capability.System.HostModel` exports the checked description of requests and answers, the run of an action and its laws (`50-stdlib/99-host-model §3`); no native reader and no floor name. |
| `Deadline` (floor, scoped) | Source constructs the sleep operand (§38 §1.15). Native seat lowering keys the exact checked `Deadline.MkDeadline` and its parent. |
| `CreatePolicy` (floor, scoped) | Source selects public `WriteFile` creation semantics (`38 §1.3.1`); the native interpreter reads its four exact constructor IDs. Source cases use `CreatePolicy.C`, with no type rename. |
| `CreateNew` (qualified floor constructor) | Exact-ID native policy reader; source `CreatePolicy.CreateNew`, not bare. The native suffix reader still sees the unchanged `CreatePolicy::CreateNew` artifact leaf. |
| `CreateOrTruncate` (qualified floor constructor) | Exact-ID native policy reader; source `CreatePolicy.CreateOrTruncate`, not bare; retain its native artifact leaf. |
| `CreateOrKeep` (qualified floor constructor) | Exact-ID native policy reader; source `CreatePolicy.CreateOrKeep`, not bare; retain its native artifact leaf. |
| `CreateNewPrivate` (qualified floor constructor) | Exact-ID native policy reader; source `CreatePolicy.CreateNewPrivate`, not bare; native artifact leaf `CreatePolicy::CreateNewPrivate`. |
| `FileTime` (floor, scoped) | The native operand reader keys the exact family and its cases; source names the family to supply timestamp operands (§38 §1.12). |
| `Unchanged` (qualified floor constructor) | Exact operand ID; source `FileTime.Unchanged`, not bare. |
| `Now` (qualified floor constructor) | Exact operand ID; source `FileTime.Now`, not bare. |
| `At` (qualified floor constructor) | Exact operand ID carrying `Instant`; source `FileTime.At`, not bare. |
| `BufferSpan` (floor, scoped) | `38 §1.7.1–2` requires this exact bounded span across operations; native code mints `PrivateBufferSpan`, fixing its checked parent. |
| `PrivateBufferSpan` (private floor constructor) | Exact checked `BufferSpan` constructor minted by the host; its parent is admitted without changing constructor privacy or reserving a bare name. |
| `BufferWindow` (package, not floor) | Source-promised public request descriptor (`38 §1.7.1`); no native ID reader. A same-name source declaration remains legal under the non-B rules. |
| `MkBufferWindow` (package constructor) | Checked request descriptor constructor; neither it nor its unkeyed parent enters B. |
| `TransferCount` (floor, scoped) | `38 §1.7.2` exposes this exact progress carrier and its count view; native code mints `PrivateTransferCount`, fixing the checked parent. |
| `PrivateTransferCount` (private floor constructor) | Exact checked `TransferCount` constructor minted by the host; constructor privacy and absence of a bare reservation remain. |
| `ResourceError` (floor, scoped) | `38 §1.7–1.9` requires this public refusal family; native code produces all twelve current exact checked constructor IDs, fixing their shared parent. Only those current `ResourceError.C` paths resolve; successor `ResourceError.Revoked` is not registered or checked yet. |
| `ResourceHostIO` (qualified floor constructor) | Native host-error wrapper ID; parent `ResourceError`; source `ResourceError.ResourceHostIO`, not bare. |
| `Closed` (qualified floor constructor) | Native closed-token refusal ID; parent `ResourceError`; source `ResourceError.Closed`, not bare. |
| `MalformedResource` (qualified floor constructor) | Native malformed-token refusal ID; parent `ResourceError`; source `ResourceError.MalformedResource`, not bare. |
| `RightNotHeld` (qualified floor constructor) | Native right-refusal ID; parent `ResourceError`; source `ResourceError.RightNotHeld`, not bare. |
| `ReleaseFailed` (qualified floor constructor) | Native release-error ID; parent `ResourceError`; source `ResourceError.ReleaseFailed`, not bare. |
| `ResourceKindMismatch` (qualified floor constructor) | `CanonicalRuntimeRoles::resource_kind_mismatch`; parent `ResourceError`; source `ResourceError.ResourceKindMismatch`, not bare. |
| `BufferLimit` (qualified floor constructor) | `CanonicalRuntimeRoles::resource_buffer_limit`; parent `ResourceError`; source `ResourceError.BufferLimit`, not bare. |
| `AllocationFailed` (qualified floor constructor) | `CanonicalRuntimeRoles::resource_allocation_failed`; parent `ResourceError`; source `ResourceError.AllocationFailed`, not bare. |
| `InvalidOffset` (qualified floor constructor) | `CanonicalRuntimeRoles::resource_invalid_offset`; parent `ResourceError`; source `ResourceError.InvalidOffset`, not bare. |
| `InvalidBounds` (qualified floor constructor) | `CanonicalRuntimeRoles::resource_invalid_bounds`; parent `ResourceError`; source `ResourceError.InvalidBounds`, not bare. |
| `NoProgress` (qualified floor constructor) | `CanonicalRuntimeRoles::resource_no_progress`; parent `ResourceError`; source `ResourceError.NoProgress`, not bare. |
| `MappingLimit` (qualified floor constructor) | `CanonicalRuntimeRoles::resource_mapping_limit`; parent `ResourceError`; source `ResourceError.MappingLimit`, not bare. |
| `ReadProgress` (floor, scoped) | Native read results carry this exact checked family (`38 §1.7.2`, §1.11); source must name its cases to handle data and EOF. |
| `ReadSome` (qualified floor constructor) | Checked span-and-count result, source `ReadProgress.ReadSome`, not bare. |
| `ReadEof` (qualified floor constructor) | Checked zero-progress result, source `ReadProgress.ReadEof`, not bare. |
| `Nonblocking` (floor, scoped) | The interpreter reifies the new operations' outcomes at the exact checked constructor IDs; source independently needs the family to handle completion and would-block (§38 §1.13.4). Both Net homes re-export the same checked family. |
| `Completed` (qualified floor constructor) | `Nonblocking.Completed` wraps the counterpart's successful payload; no bare reservation. |
| `WouldBlock` (qualified floor constructor) | `Nonblocking.WouldBlock` records the per-call outcome, neither progress nor error; no bare reservation. |
| `receive_socket_nonblocking`, `send_socket_nonblocking`, `with_socket_accept_nonblocking` (package) | `Capability.Net.Stream` exports the checked procedures; none enters the floor (§38 §1.13.4). |
| `send_datagram_nonblocking`, `receive_datagram_nonblocking` (package) | `Capability.Net.Datagram` exports the checked procedures; neither enters the floor (§38 §1.13.4). |
| `DirectoryHandle` (floor, scoped, constructor-private) | The checked wrappers use this exact pre-source family. Source needs the bracket body type; it cannot construct the handle or project its raw `FsHandle` (`38 §1.14`). |
| `DirectoryProgress` (floor, scoped) | Native batch replies use its exact checked constructors, which source matches to distinguish entries from end (`38 §1.14`). |
| `DirectoryEntries` (qualified floor constructor) | Nonempty batch, source `DirectoryProgress.DirectoryEntries`, not bare. |
| `DirectoryEnd` (qualified floor constructor) | Explicit sticky end, source `DirectoryProgress.DirectoryEnd`, not bare. |
| `WriteProgress` (floor, scoped) | Native write results carry this exact checked family (`38 §1.7.2`, §1.11); source must name its positive-count case. |
| `Wrote` (qualified floor constructor) | Checked count result, source `WriteProgress.Wrote`, not bare. |
| `ResourceOpenMode` (floor, scoped) | The exact checked FS acquisition mode is selected by native open operations (`38 §1.3.1`); source names it for `withResource`. |
| `ResourceRead` (qualified floor constructor) | Checked read mode, source `ResourceOpenMode.ResourceRead`, not bare. |
| `ResourceMetadata` (qualified floor constructor) | Checked metadata mode, source `ResourceOpenMode.ResourceMetadata`, not bare. |
| `ResourceWriteCreate` (qualified floor constructor) | Checked write mode carrying `CreatePolicy`, source `ResourceOpenMode.ResourceWriteCreate`, not bare. |
| `ResourceWriteExisting` (qualified floor constructor) | Checked write mode without creation or a policy field, source `ResourceOpenMode.ResourceWriteExisting`, not bare. |
| `MappingProt` (floor, scoped) | Native mapping acquisition uses this exact checked protection family (`38 §1.9`); source names it for `withMapping`. |
| `ReadOnly` (qualified floor constructor) | Checked mapping protection, source `MappingProt.ReadOnly`. The bare name is a level of `Auth`. |
| `ReadWrite` (qualified floor constructor) | Checked mapping protection, source `MappingProt.ReadWrite`, not bare. |
| `ChildExit` (floor, scoped) | Native child wait returns this exact checked family (`38 §1.11`); source matches its code or signal. |
| `SignalContinue` (package constructor) | Checked `ChildSignal` constructor exported by `Capability.Process.Child` for `signal_child`, not a floor name (`38 §1.11.4`). |
| `ReadResult` (floor, scoped) | The Console-read dispatcher creates exact `Chunk`/`Eof` IDs (`ken-interp/eval.rs`); §38 §1.12 requires source to name the result family. |
| `FileMetadata` (floor, scoped) | Native metadata replies create `MkFileMetadata` by exact ID; §38 §1.12 requires source to name the result. |
| `FileKind` (floor, scoped) | Native metadata and directory replies create exact kind constructors; §38 §1.12 requires source case analysis. |
| `DirEntry` (floor, scoped) | Native directory replies create `MkDirEntry` by exact ID; §38 §1.12 requires source to name it. |
| `FileOperation` (floor, scoped; former package home) | Native FileError paths create the fifteen exact path-operation cases; §33 §3.3 requires source to name this family. Its former H home and constructor rows were withdrawn together at Increment 3a. |
| `Exited` (qualified floor constructor) | Checked exit-code result, source `ChildExit.Exited`, not bare. |
| `Signaled` (qualified floor constructor) | Checked signal result, source `ChildExit.Signaled`, not bare. |
| `Chunk` (qualified floor constructor) | Native Console-read reply constructs its exact checked ID; source `ReadResult.Chunk`. |
| `Eof` (qualified floor constructor) | Native Console-read reply constructs its exact checked ID; source `ReadResult.Eof`. |
| `MkFileMetadata` (qualified floor constructor) | Native metadata reply constructs its exact checked ID; source `FileMetadata.MkFileMetadata`. |
| `KFile` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KFile`. |
| `KDirectory` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KDirectory`. |
| `KSymlink` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KSymlink`. |
| `KOther` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KOther`. |
| `KFifo` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KFifo`. |
| `KSocket` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KSocket`. |
| `KBlockDevice` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KBlockDevice`. |
| `KCharDevice` (qualified floor constructor) | Native metadata kind ID; source `FileKind.KCharDevice`. |
| `MkDirEntry` (qualified floor constructor) | Native directory entry ID; source `DirEntry.MkDirEntry`. |
| `OpReadFile` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpReadFile`. |
| `OpWriteFile` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpWriteFile`. |
| `OpAppendFile` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpAppendFile`. |
| `OpMetadata` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpMetadata`. |
| `OpReadDirectory` (qualified floor constructor) | Exact FileError operation ID for directory acquisition; source `FileOperation.OpReadDirectory`. |
| `OpCreateDirectory` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpCreateDirectory`. |
| `OpRemoveFile` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpRemoveFile`. |
| `OpRemoveDirectory` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpRemoveDirectory`. |
| `OpRename` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpRename`. |
| `OpChangeMode` (qualified floor constructor) | Exact FileError operation ID; source `FileOperation.OpChangeMode`. |
| `OpReadLink` (qualified floor constructor) | Exact FileError operation ID for `read_link`; source `FileOperation.OpReadLink`. |
| `OpCreateSymbolicLink` (qualified floor constructor) | Exact FileError operation ID for `create_symbolic_link`; source `FileOperation.OpCreateSymbolicLink`. |
| `OpCreateHardLink` (qualified floor constructor) | Exact FileError operation ID for `create_hard_link`; source `FileOperation.OpCreateHardLink`. |
| `OpSetTimes` (qualified floor constructor) | Exact FileError operation ID for both timestamp setters; source `FileOperation.OpSetTimes`. |
| `OpChangeOwner` (qualified floor constructor) | Exact FileError operation ID for both ownership setters; source `FileOperation.OpChangeOwner`. |
| `read_link` (package) | `Capability.Filesystem.Authority` exports the checked link-text wrapper (§38 §1.12); it is not a floor name. |
| `create_symbolic_link` (package) | `Capability.Filesystem.Authority` exports the checked symbolic-link creation wrapper (§38 §1.12); it is not a floor name. |
| `create_hard_link` (package) | `Capability.Filesystem.Authority` exports the checked hard-link creation wrapper (§38 §1.12); it is not a floor name. |
| `set_times`, `set_entry_times` (package) | `Capability.Filesystem.Authority` exports the checked timestamp setters (§38 §1.12); neither is a floor name. |
| `change_owner`, `change_entry_owner` (package) | `Capability.Filesystem.Authority` exports the checked ownership setters (§38 §1.12); neither is a floor name. |
| `ResourceBodyResult` (package, not floor) | Source-promised bracket body-result carrier (`38 §1.7.1`); no native reader or producer of its exact ID. |
| `ResourceBodyOk` (package constructor) | Checked `ResourceBodyResult` case, not a floor constructor or bare reservation. |
| `ResourceBodyErr` (package constructor) | Checked `ResourceBodyResult` case, not a floor constructor or bare reservation. |
| `ResourceBracketResult` (package, not floor) | Source-promised settled bracket-result carrier (`38 §1.7.1`); no native reader or producer of its exact ID. |
| `ResourceBracketOk` (package constructor) | Checked `ResourceBracketResult` case, not a floor constructor or bare reservation. |
| `ResourceBracketBodyError` (package constructor) | Checked `ResourceBracketResult` case, not a floor constructor or bare reservation. |
| `ResourceBracketReleaseError` (package constructor) | Checked `ResourceBracketResult` case, not a floor constructor or bare reservation. |
| `ResourceBracketBodyAndReleaseError` (package constructor) | Checked `ResourceBracketResult` case, not a floor constructor or bare reservation. |

The five entrypoint-ABI, three effect/clock, `ITree`, six earlier
FS/resource, five scoped progress/acquisition/mapping/child-result,
`ConsoleStream`, `eqChar`, five checked State identities (the three
prior operations plus `StateOp` and `resp_state`), five Increment 3a
result/FS scoped families, and `ConsoleOp`, `console_resp`, `itree_bind`
and `resp_coproduct` marked floor above join B alongside the original
fifteen; the checked transparent `Decimal` joins that earlier
fifty-one, giving fifty-two counted identities; PX11's `SocketAddress`
(`38 §1.13`) then gives fifty-three. ABI-S2's `DirectoryHandle` and
`DirectoryProgress` (`38 §1.14`) give fifty-five. `MonotonicInstant` and
`Deadline` (`38 §1.15`) give fifty-seven. PX12-NONBLOCKING Inc A adds
`Nonblocking` (`38 §1.13.4`), giving fifty-eight. The three scoped host-fact
types (§38 §1.17) give sixty-one. `FileTime` (§38 §1.12) brings the
count to sixty-two. `UserAccount` and `GroupAccount` (§38 §1.17) give
sixty-four. Their floor spellings are protected; scoped case leaves and
bare `get`, `put` and `bind` do not enter B through the checked operations.
The package-home roster's Increment 3a target has ninety-six rows: the
eighty-one at its base, minus seventeen retired FileOperation
family rows, plus thirty-two
new H rows (fifteen further checked wrappers/operations, four Child
names, three formerly held wrappers, eight safe fixed-width narrowings,
and two generic coproduct injections). The scoped families were never
package homes; `resp_state`, `console_resp`, `itree_bind` and
`resp_coproduct` are floor operations rather than package material. The package rows
above are not additional floor members or bare source names. The three
Console constructors retain their exact IDs and scoped paths but are
not separate
`PRELUDE_FLOOR_NAMES` entries. Unscoped constructor
families reserve bare names; scoped families retain exact IDs reachable
only through `T.C` when public, without bare B entries.
Private constructors stay hidden even when their parent type is scoped.
Other rows remain **outside** B. Capturing an ID proves keying, not
independent source need. `Empty` is read by exact ID but remains internal-only;
`host_exit` is likewise keyed without independent source need. A future
`36` contract requiring source to name that exact space identity needs
separate Spec gates. If adopted, existing Q-B admits it
to the floor without per-name operator approval, with atomic roster/count
change and retirement of the catalog `Empty`; it adds nothing to today's floor.
Both witnesses admit a type to B; its whole constructor family follows the
scoped choice above. Without source need it is internal-only, and without
keying it is package material if promised.
For checked definitions the test remains per-name: `leqChar` does not
inherit `eqChar`'s registry key. The five source-promised but unkeyed
names `IO`, `write`, `print_line`, `charToInt`, and `leqChar` remain
package identities with their exact pre-source IDs, not new copies.
On every source entry, an unimported bare use of each of the five
refuses with `UnboundName`; explicit provider imports resolve to their
exact IDs. The implementation-global table confers no separate source
route or identity. The earlier Increment 3a split between Strict roots
and standalone Legacy entries is historical; it does not describe the
current resolution rule (`33 §3.3`). `ConsoleStream` and its scoped
constructor paths follow that one rule. `IOError`'s thirteen causes are
one **scoped** family, not thirteen bare B names. Architect's D0 names each cause's
native producer separately, without inferring all readers from one cause.
The twelve `ResourceError` constructors likewise retain their exact IDs
without bare reservations. `ITree` joins the type floor without adding bare
`Ret` or `Vis` to B;
source may bind either under ordinary non-B rules. The D0 resolved
`Prod`/`MkProd` as a reserved unscoped family. A future
representation change to kernel `Pair` would be a separate Runtime successor,
not a second source-visible ABI in this slice.

The implementer's token-aware baseline classified 1,045 candidate rows
across 164 paths. The 127 ambient `(module, name)` pair deletions are
predicted, not observed: seven directly affected catalog roots were
measured zero-ambient, but the full-catalog transition sentinel was not
run locally. These candidate-local controls do not establish QA,
official conformance, CI, publication or landed trust.

## Checked laws and helpers are not intrinsic candidates

No `write_all_*`, `transfer_count_*`, or `buffer_*` lemma/helper is keyed by
native machinery just because it reasons about a keyed carrier. A checked
law with a client-expressible generic statement can have an explicit-import
package home at its existing identity; a law whose statement needs private
helpers remains an internal checked implementation equation, not a client
promise. An unneeded pure helper's prelude registration is deleted only
after its uses and reverse dependencies are measured. The 21 IO/Resource
entries below are internal equations under the Architect's Strict-vocabulary
probe, **not** H rows; their existing kernel-term and write-loop tests
check the implementation equations, not a Strict client route.

| Name | Package or removal disposition |
|---|---|
| `buffer_nat_add` | Pure internal helper: package-private only if its proof needs it; otherwise delete. |
| `buffer_span_budget` | Checked span-budget lemma: place with the buffer laws if used (`38 §1.7.3`). |
| `buffer_span_length` | Public span-length projection: export from the buffer package (`38 §1.7.1`). |
| `transfer_count_int` | Checked transfer projection in the package (`38 §1.7.2`). |
| `transfer_count_nat` | Checked transfer projection in the package (`38 §1.7.2`). |
| `transfer_count_positive` | Checked positivity witness in the package (`38 §1.7.2–3`). |
| `transfer_count_positive_prop` | Checked positivity proposition in the package (`38 §1.7.2–3`). |
| `transfer_count_remaining` | Checked remaining-count helper: package-private if needed; otherwise delete. |
| `transfer_count_request_budget` | Checked budget helper: package-private if needed; otherwise delete. |
| `transfer_count_request_budget::bounded` | Attached boundedness proof: publish with its package subject if required. |
| `write_all_all_success` | Checked law in the capability package (`38 §1.7.3`). |
| `write_all_all_success::all_success` | Attached proof in that package. |
| `write_all_call_bound` | Checked law in the capability package. |
| `write_all_call_bound::termination` | Attached proof in that package. |
| `write_all_complete` | Checked law in the capability package. |
| `write_all_complete::success_complete` | Attached proof in that package. |
| `write_all_exact_prefix_prop` | Checked proposition in the capability package. |
| `write_all_exact_prefix_prop::exact_prefix` | Attached proof in that package. |
| `write_all_first_error` | Checked law in the capability package. |
| `write_all_first_error::first_error` | Attached proof in that package. |
| `write_all_entry` | Internal checked IO loop equation: its statement names private loop machinery; no H row. |
| `write_all_stop` | Internal checked IO loop equation: its statement names private loop machinery; no H row. |
| `write_all_request` | Internal checked IO loop equation: its statement names private loop machinery; no H row. |
| `write_all_first_error_step` | Internal checked IO loop equation: its statement names private loop machinery; no H row. |
| `write_all_done` | Internal checked IO loop equation: its statement names private loop machinery; no H row. |
| `write_all_continue` | Internal checked IO loop equation: its statement names private loop machinery; no H row. |
| `resource_with_acquire` | Internal checked Resource acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `buffer_with_acquire` | Internal checked Resource acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `mapping_with_anonymous_acquire` | Internal checked Resource acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `mapping_with_file_acquire` | Internal checked Resource acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `resource_after_open_error` | Internal checked Resource post-acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `resource_after_open_success` | Internal checked Resource post-acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `buffer_after_allocate_error` | Internal checked Resource post-acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `buffer_after_allocate_success` | Internal checked Resource post-acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `mapping_after_allocate_error` | Internal checked Resource post-acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `mapping_after_allocate_success` | Internal checked Resource post-acquisition equation: its statement names private bracket or effect machinery; no H row. |
| `resource_release_settles` | Internal checked Resource release equation: its statement names private settlement machinery; no H row. |
| `resource_settle_body_ok_release_error` | Internal checked Resource settlement equation: writable only at a closed release error, where its result reduces independently; no H row. |
| `resource_settle_body_error_release_error` | Internal checked Resource settlement equation: writable only at a closed release error, where its result reduces independently; no H row. |
| `resource_settle_body_ok_clean` | Internal checked Resource settlement equation: the Strict-writable statement is reflexive; no H row. |
| `resource_settle_body_error_clean` | Internal checked Resource settlement equation: the Strict-writable statement is reflexive; no H row. |

## Unused-by-catalog does not mean unpromised

The following is a **spec-promise audit**, not proof that every member of a
family is unkeyed. L2's D0 must still check producer-to-reader keying,
source-use outside the catalog census, and exact spelling. The normative
behavior remains required even for a name no current catalog root references.
Under `30 §4`, none of these ordinary convenience families acquires ambient
availability merely by being registered. A **verified unkeyed** promised name
is an explicit-import package definition; a keyed identity joins the floor
only if source must name that exact identity, otherwise it remains internal.

| Family | Existing normative promise | Disposition once unkeyed is confirmed |
|---|---|---|
| `checked*` / `saturating*` | `35 §3.2` promises `Option`-on-overflow and clamp semantics as distinct explicit classes; `18a §5.3` derives them from bignum and safe casts. | Keep the named behavior as checked package definitions; never silently delete the class or make bare arithmetic wrap. |
| `intTo*` | `35 §5` promises explicit total/partial conversions; `18a §5.7` distinguishes safe `intToIntN` from native unchecked `int_to_*_raw`. | The eight checked safe `intToInt8/16/32/64` and `intToUInt8/16/32/64` definitions have one explicit-import home, `Data.Numeric.FixedWidth`, at their existing IDs. Native Rust captures none of these safe definition IDs outside their registration (`conversions.rs:229–242`); they do not join the floor. The raw casts keep their separate primitive role; missing non-width conversions remain gaps. |
| `decimal*` | `35 §2.3` and `18a §5.6.1` require exact decimal arithmetic and distinct value equality; `decimalPow10Unbounded` is the exceptional audited postulate. | Place ordinary derived arithmetic/comparison helpers in packages; do not silently equate value-equality with structural `Equal` or delete the deferred alignment boundary. |
| Retry/transience | `38 §1.8` requires separate error-transience and operation-idempotence inputs and one permanent `Revoked` identity. | Publish checked classification types and laws through an explicit package; a transience-only `retryable` is not a substitute. |
| Mapping/buffer | `38 §1.7` and `§1.9` require bounded, bracket-scoped buffer/mapping operations, view identities, and refusals. | Public checked brackets, descriptors, accessors and laws move into explicit-import packages; native resource operations/IDs stay behind the host boundary. |
| File/dir operations | `38 §1.3.1`, `§1.7` and `62 §4` require typed capability wrappers and file/dir effects, including static full-authority write and runtime read sufficiency. | Import checked operations from a package; moving a wrapper cannot drop its capability, error, or effect contract. |

`38 §1.7.1` and `§1.9` currently call portions of the buffer/mapping surface a
"public prelude API." That availability label conflicts with the now-closed
`30 §4` floor: it does **not** enroll those names in B. The API signatures and
behavior are retained; a follow-up normative wording reconciliation in `38`
is owed outside this S0's two-chapter edit scope. Likewise `35 §6.2`'s
"prelude propositions" label cannot authorize arbitrary numeric law names
without the §4 witness. These are explicit documentation seams, not silent
exceptions to strict resolution.

No removal or move is authorized by this ledger alone. L2 D0 measures the
full unit reach, each native ID reader, and independent source need; each L3
move checks reverse dependencies and identity before replacement. L2-3 then
adds every fully witnessed name to the floor, with the roster/count updated
atomically; its final list is shown to the operator for information. There is
no intrinsic module and no extra per-name operator approval gate. Package
conveniences and compiler-internal identities are not floor members by word
association.
