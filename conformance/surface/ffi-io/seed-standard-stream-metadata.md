# Held standard-stream resource conformance

Format: `../../README.md`. RT-CONSOLE-STANDARD-INPUT-METADATA cases pin the
standard-stream bracket, held-handle behavior, and resource-lifetime export
required by `38 §1.18`, `36 §2.1`, `36 §2.5`, `62 §1`, and `71 §2.3`.

This is an authored contract seed, not a report of execution. No semantic
tests or official conformance runner were run for it. External Ward monitoring
remains Ward-delegated and out of Ken.

Every source client explicitly imports `withStandardStream` from
`Capability.System.Resource` and imports other package names from their
specified homes. The selectors use the scoped `ConsoleStream` constructors
specified by `30-taxonomy §4`.

## Operation and inventory boundary

`FsOpenStandardStream` is the one additional host operation, with ABI identity
`0x0318`. The checked acquisition is one private `FSOp` constructor carrying a
`ConsoleStream` and no `Cap`. The bracket declares `[Console, FS]`; `ConsoleOp`
retains its four existing constructors. This is a `+1` HostOp inventory delta,
not a new `ConsoleOp` case. `HostOpV1::ALL`/`COUNT` remain the authoritative
exhaustive inventory; do not duplicate their aggregate count in conformance.

## Standard-stream cases

### standard-stream/bracket-and-row-require-both-labels

- promise class: durable invariant.
- spec: `33 §3.3`; `38 §1.18`; `36 §2.1`, `§2.5`.
- given: a fresh Strict-root client explicitly imports
  `withStandardStream` and calls it with a stream selector. Its row is
  `[Console, FS]`. Compare with otherwise identical clients declaring only
  `[FS]` and only `[Console]`, and a client whose otherwise-identical Resource
  import omits only `withStandardStream`.
- expect: the full-row client accepts and reaches the real host operation
  `FsOpenStandardStream` (`0x0318`) through the private `FSOp` constructor.
  The `[FS]`-only client refuses with `EFFECT-ESCAPE` naming `Console`; the
  `[Console]`-only client refuses with `EFFECT-ESCAPE` naming `FS`. The
  omitted-import client refuses with `UnboundName` naming
  `withStandardStream`. The host request has one selector, no path, and no
  capability argument. A successful acquisition yields a duplicate descriptor
  numbered at least 3 with `FD_CLOEXEC`. The bracket adds no `ConsoleOp`
  constructor.
- controls: the fully imported, full-row client is the positive control for
  both missing-effect refusals and the omitted-import refusal.
- why: the positive client proves the public import reaches the bracket; the
  import refusal pins its provider edge, and the two row refusals show that
  neither effect can be dropped from the declared row.

### standard-stream/runtime-selector-and-rights

- promise class: durable invariant.
- spec: `38 §1.18`; `62 §1`.
- given: select `Stdin`, `Stdout`, or `Stderr` from a runtime value, not a
  constant at the call site. Back all three descriptors with valid read-write
  fixture files whose independently measured device/inode pairs are distinct.
  In separate observations, call `resourceMetadata` on each held handle and
  compare it with the host fixture's measurement. Make a positive `readAt` on
  held `Stdin` as the success control. Also attempt `writeAt`, `setLength`, and
  `sync` on every held handle, plus `readAt` on held `Stdout` and `Stderr`.
  Use a valid new length distinct from each fixture's initial size. After each
  bracket settles, read from the original stdin or write distinct bytes to the
  original stdout and stderr; observe each result and the fixture files. Use
  positive, otherwise valid ranges. In another `FullAccess` run, revoke an FS grant
  after acquiring held `Stdin`, then retry a permitted metadata or read
  operation.
- expect: each selector's metadata matches the independently measured
  descriptor it selected. In particular, the `Stderr` metadata identifies its
  distinct fixture object, not the `Stdout` object. `Stdin` permits metadata and
  reads; `Stdout` and `Stderr` permit metadata only. The positive stdin read
  returns its fixture bytes. Every `writeAt`, `setLength`, and `sync` returns
  `Err (ResourceError.RightNotHeld)` before its host operation. Each output or
  error `readAt` returns the same refusal without a host transfer, although the
  backing descriptor would allow that transfer. The requested new length is
  not applied. After release, the original stdin still returns its next
  fixture byte, and writes to original stdout and stderr reach their respective
  fixture files. The bracket takes no `Cap`; a client with `NoAccess` and the
  required `[Console, FS]` row can acquire and use held `Stdin`.
- expect: revoking an unrelated FS grant after acquisition does not revoke the
  held stream handle; a subsequent permitted metadata or stdin-read operation
  remains live.
- control: the `Stdout` and `Stderr` device/inode pairs differ. If selecting
  `Stderr` returns `Stdout`'s object, the metadata comparison fails.
- why: a constant-only fixture misses a selector accidentally hardwired to
  one descriptor. The rights controls distinguish the three selected streams
  and the `NoAccess` arm separates effect declaration from FS authority.

### standard-stream/cannot-enumerate-with-held-fshandle

- promise class: durable invariant.
- spec: `38 §1.18`; `38 §1.14.1`.
- given: explicitly import `withStandardStream` from
  `Capability.System.Resource` and `readDirectoryBatch` from
  `Capability.System.IO`. In the bracket body, attempt to pass its
  `Resource ResourceKind.FsHandle` argument to `readDirectoryBatch`.
- expect: the source is rejected at type checking because `readDirectoryBatch`
  requires `DirectoryHandle`, not the ordinary held-stream resource. No
  `FsReadDirectoryBatch` request is reachable. Do not pin diagnostic wording.
- control: the directory-stream seed obtains `DirectoryHandle` from
  `withDirectory` and calls `readDirectoryBatch` on that value.
- why: `withStandardStream` adds neither the directory wrapper nor an
  enumeration authority; the existing directory acquisition remains the only
  source route to directory batches.

### standard-stream/metadata-follows-the-held-object

- promise class: durable invariant.
- spec: `38 §1.18`, `§1.12`.
- given: pass one regular file as both standard input and standard output, then
  pass two distinct regular files in a second run. Hold both selected streams
  and observe device, inode, and size through `resourceMetadata`. In a third
  observation, grow the file behind a held stream between two metadata calls;
  obtain each expected size independently from the fixture.
- expect: for one file, the held input and output report the same device and
  inode. For two files, their pairs differ. Each metadata call reports the
  current size of the held object, including the size after external growth;
  no field is inferred from the stream's name.
- why: same-object and distinct-object controls reject a fabricated identity
  keyed only by stream role. Changing the file between calls distinguishes
  current metadata from an acquisition-time snapshot.

### standard-stream/positioned-read-does-not-move-console-input

- promise class: durable invariant.
- spec: `38 §1.18`; `36 §2.1`.
- given: a readable regular file is standard input, and the parent has already
  advanced its open-file position to a known nonzero offset before starting the
  program. Hold `Stdin`, perform positive `readAt` and `readRange` requests at
  offset zero, then call `ConsoleOp.Read` on the original standard input. Also
  call `ConsoleOp.Read` after the `withStandardStream` bracket has settled.
- expect: `readAt` and `readRange` may return earlier octets, including octets
  already read by the parent, without changing the stream position.
  `ConsoleOp.Read` starts at the parent's current position both before and
  after the bracket settles.
  Releasing the bracket closes only its duplicate and leaves the original
  stream open.
- why: the offset-zero result and the later sequential read observe different
  positions on the same open file. A shared cursor or release of the original
  descriptor changes one of those observations.

### standard-stream/linux-stdin-kind-and-positive-read-results

- promise class: normative compatibility vector for the Linux reference host.
- spec: `38 §1.18`, `§1.12`.
- given: for each row below, select that object as `Stdin` and make a positive,
  otherwise valid `readAt` request at offset zero. The read is an actual
  transfer attempt, not a zero-length short circuit.
- expect:

| Standard input object | Metadata kind | Read at offset zero |
|---|---|---|
| Readable regular file | `KFile` | octets from zero, or end if empty |
| Pipe | `KFifo` | `ResourceHostIO (IOError.Other 29)` |
| Terminal | `KCharDevice` | `ResourceHostIO (IOError.Other 29)` |
| Socket | `KSocket` | `ResourceHostIO (IOError.Other 29)` |
| `/dev/null` | `KCharDevice` | end |
| Directory | `KDirectory` | `ResourceHostIO IOError.IsDirectory` |
| Write-only regular file | `KFile` | `ResourceHostIO (IOError.Other 9)` |

- expect: a standard stream closed at startup is the `/dev/null` row, not a
  special closed-stream error.
- why: each exact kind and transfer outcome is specified by the Linux table in
  §1.18. The positive-request precondition excludes the zero-length path that
  performs no host read.

### standard-stream/closed-startup-descriptors-use-dev-null

- promise class: normative compatibility vector for Linux startup recovery.
- spec: `38 §1.10`, `§1.18`; `36 §2.1`.
- given: in each lane, run with fd 0, fd 1, or fd 2 closed before startup,
  and also with all three closed. When any descriptors remain open, attach them
  to distinct known files. For each selector, use `withStandardStream` and
  observe its metadata. For closed stdin, also call a positive
  `ConsoleOp.Read` and a positive `readAt`. The host fixture observes
  `/dev/null` metadata and the replacement descriptors' access modes.
- measured: compare each held object's device and inode with the host's
  `/dev/null`, and inspect `fcntl(F_GETFL)` on each replacement descriptor.
- expect: each `withStandardStream` call succeeds and the held object matches
  `/dev/null`. Each replacement descriptor is open for reading and writing.
  Closed stdin returns `ReadResult.Eof` from `ConsoleOp.Read` and end from
  `readAt`. The two still-open descriptors continue to name their original
  fixture objects.
- control: in a run with all descriptors open, each selector's metadata
  identifies its fixture file. A stdin read receives its fixture bytes.
- why: this distinguishes per-descriptor replacement from leaving the fd
  closed, replacing every stream, or using another character device. It also
  pins the `ConsoleOp.Read` result specified by `38 §1.10`.

### standard-stream/closed-streams-do-not-capture-later-file-opens

- promise class: durable host-behavior invariant.
- spec: `38 §1.10`.
- given: in both lanes, run a program for every subset of closed descriptors
  among 0, 1, and 2, including the empty and full subsets. Attach each open
  stream to its own known file. After startup, the program opens a known file
  under its FS root for writing but never writes to it. Then it writes distinct
  bytes to standard output and error. Observe the three files after the run.
- expect: each open stream still writes only to its attached file. Writes to
  a closed output stream are discarded, and the file opened by the program
  remains unchanged. Closing one or more descriptors never redirects a
  standard stream into a file the program opens later.
- control: with all descriptors open, both output markers reach their
  respective fixture files and the program-opened file remains unchanged.
- why: replacing each closed descriptor with `/dev/null` before the working
  directory or capability root is obtained prevents a later file open from
  taking a standard-stream descriptor.

### standard-stream/native-startup-replacement-failure-stops-before-program

- promise class: durable native-startup invariant.
- spec: `38 §1.10`.
- given: for every nonempty subset of descriptors 0, 1, and 2, close those
  descriptors before launching a native artifact. In separate runs, make the
  host fixture refuse replacement of each closed descriptor and record
  current-directory and capability-root access. The Ken program would create
  an observable marker under its declared root if it ran. Include a run with
  no descriptor closed as the positive control.
- measured: process status, marker presence, and the fixture's startup event
  order. The fixture's mechanism for injecting the open failure is a harness
  detail, not a Ken interface.
- expect: the failed replacement attempt occurs before any current-directory
  lookup or capability-root open in the startup trace; neither occurs. Native
  startup exits with status 1 and the marker is absent. In the control run, the
  program runs and creates its marker.
- why: the failure result distinguishes startup refusal from a program or
  root-opening failure; the startup trace pins replacement before working
  directory and capability-root acquisition without freezing error text.

### standard-stream/failed-duplication-skips-body-and-returns

- promise class: durable invariant.
- spec: `38 §1.18`.
- given: exhaust the available descriptor table after keeping the selected
  standard stream open, then call `withStandardStream`. The surrounding
  program records whether the bracket body ran and handles the returned result.
- expect: duplication failure returns outer `Err` with the system error mapped
  to `IOError`; the body is not called. The caller receives the error and
  continues its own computation. A closed-at-startup stream is not this case;
  it is already `/dev/null`.
- why: a scripted or resource-exhaustion failure at the duplication boundary
  distinguishes acquisition failure from a body error and proves that no
  partially acquired handle reaches the body.

### standard-stream/export-binds-the-second-fshandle-origin

- promise class: durable invariant for the emitted `T` body; Ward monitor
  execution is separately deferred.
- spec: `71 §2.3`; `38 §1.18`.
- given: one checked target whose denotation-derived `Σ` contains
  `FsOpenStandardStream`, `BufferAllocate`, `FsHandleMetadata`, `FsReadAt`,
  and `ResourceRelease`, but not `FsOpen`, `FsWriteAt`, or `BufferFreeze`. A
  second target's `Σ` contains both `FsOpen` and `FsOpenStandardStream`, plus
  `BufferAllocate`, `FsHandleMetadata`, `FsReadAt`, and `ResourceRelease`, but
  not `FsWriteAt` or `BufferFreeze`.
- expect: the first target's direct `plans` sequence is exactly one `FsHandle`
  plan, bound at `Successful(FsOpenStandardStream, Target)`, followed by one
  `Buffer` plan. The `FsHandle` plan's `require_same_at` is the canonical
  ordered subsequence `[(FsHandleMetadata, Target), (FsReadAt, File),
  (ResourceRelease, Target)]`. The Buffer plan binds at
  `Successful(BufferAllocate, Target)` and requires
  `[(FsReadAt, Buffer), (ResourceRelease, Target)]`. There is no `FsOpen`
  plan.
- expect: the second target's direct `plans` sequence is exactly two
  `FsHandle` plans in `FsOpen`, then `FsOpenStandardStream` order, followed by
  one `Buffer` plan. Their `bind_at` values are `Successful(FsOpen, Target)`,
  `Successful(FsOpenStandardStream, Target)`, and
  `Successful(BufferAllocate, Target)`. Both `FsHandle` plans have the
  `require_same_at` sequence `[(FsHandleMetadata, Target), (FsReadAt, File),
  (ResourceRelease, Target)]`. The Buffer plan requires
  `[(FsReadAt, Buffer), (ResourceRelease, Target)]`.
- Ward-deferred discriminator: with distinct acquisition identities `r1`,
  `r2`, and buffer identity `b`, compare the trace
  `FsOpen(r1); FsOpenStandardStream(r2); BufferAllocate(b);
  FsHandleMetadata(r1); FsHandleMetadata(r2); FsReadAt(r1,b); FsReadAt(r2,b);
  ResourceRelease(r1); ResourceRelease(r2); ResourceRelease(b)`
  with the same trace except that the first release carries `r2`. The two
  reads carry canonical bindings `[(File, r1), (Buffer, b)]` and
  `[(File, r2), (Buffer, b)]`. The monitor must accept the first trace and
  reject the second; substituting `r2` leaves `r1` unsettled and settles `r2`
  twice.
- expect: external Ward matches every use and settlement to the plan whose
  acquisition bound that identity. The closed set of use sites is the global
  `FsHandle` inventory in `71 §2.3`, filtered by exact `Σ`. Runtime monitor
  execution remains out of Ken.
- why: the first target proves `FsOpenStandardStream` is sufficient as the
  sole `FsHandle` origin, while still acquiring the required Buffer. The
  two-origin plan order makes both same-kind origins explicit; the deferred
  identity pair distinguishes per-acquisition matching from operation-name
  matching or a single shared `FsHandle` plan.

## Evidence boundary

These are spec-grounded expectations, not claims about implementation or
execution. No reference implementation or `local/refs/` material was
consulted. The file-backed mapping case for held `Stdin` is in
`seed-mapping.md`; the close-on-exec descriptor case is also added to
`behavioral/file-io/seed-descriptor-operations.md` FS-E.
