# Directory-stream ENOENT boundaries

SPEC-REMOVED-DIRECTORY-END.

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.14.2.

The two ENOENT sites have different results. ENOENT from reading a removed,
held directory yields sticky `DirectoryProgress.DirectoryEnd`. Raw ENOENT
from the per-entry status lookup omits only that entry. All other read and
status errors remain errors.

## surface/ffi-io/removed-directory-read-enoent-is-sticky-end

- promise class: durable host-behavior invariant.
- spec: §1.14.2.
- given: In each lane, create a directory under an `FS APartial` with
  `Enumerate` authority. Put 400 regular files with distinct 200-byte ASCII
  names in it. Open it with `withDirectory`; call `readDirectoryBatch` once.
  The program reports that result and waits at a harness gate while its
  `DirectoryHandle` remains live. After the harness observes the first batch,
  it removes all children and the directory from the path, verifies removal,
  and releases the program. The program calls `readDirectoryBatch` twice more.
- measured: the initial and later public `DirectoryProgress` values, the
  initial batch's name set, the harness's removal confirmation, and the
  directory-read trace on the held descriptor. Run the same source in the
  checked interpreter and a native artifact.
- expect: The initial result is a nonempty
  `DirectoryProgress.DirectoryEntries` batch containing
  fewer than all 400 names. After removal, one `getdents64` read returns
  `ENOENT` and the next result is `DirectoryProgress.DirectoryEnd`. The
  following result is also `DirectoryProgress.DirectoryEnd`, with no further
  directory read on the held descriptor.
- claimed: ENOENT from reading the still-held descriptor after directory
  removal is end-of-stream, and that end remains sticky in both lanes.
- controls: The unremoved 400-name fixture in
  `directory-stream-multi-batch-contents-and-sticky-end` reaches further
  nonempty batches and then End. The 32768-byte per-fill bound ensures the
  first batch cannot contain all 400 200-byte names.
- gap: This is a Linux removal fixture. It does not promise the behavior of
  unrelated host filesystems or pin other directory-read syscall behavior.
- why: removal happens after a nonempty initial batch while the handle remains
  live, so the result is not a failed acquisition or an empty initial stream.

## Host-seam entry-status cases

Use a live enumerating directory handle and exercise the host's
`FsReadDirectoryBatch` operation with scripted `getdents64` fills. Every record
under test has an unreported type, so the entry-kind `statx` lookup is reached.
The `statx` facility probe succeeds before any per-entry fault is injected.
Each fill is at most 32768 bytes of kernel records. Observe the public batch
reply and the fill calls made before that reply. Entry and batch order is not
pinned; compare name sets.

### surface/ffi-io/directory-entry-status-enoent-in-middle-omits-one

- promise class: durable host-behavior invariant.
- spec: §1.14.2.
- given: One fill contains `keep-a`, `gone-middle` and `keep-b`. The status
  lookups identify both `keep` entries; the raw status result for
  `gone-middle` is `ENOENT`.
- measured: the per-entry status result and the public `DirectoryProgress`
  reply for the fill.
- expect: The reply is one nonempty `DirectoryProgress.DirectoryEntries`
  batch whose name set is
  exactly `{ keep-a, keep-b }`. `gone-middle` is absent. The ENOENT is not a
  `NotFound` error for the whole batch and does not produce
  `DirectoryProgress.DirectoryEnd`.
- claimed: a vanished entry in the middle of a fill is omitted without losing
  its surviving siblings.
- gap: This case pins the middle position in one fill; it makes no order
  promise.
- why: both sides of the vanished record remain observable in the returned
  nonempty batch.

### surface/ffi-io/directory-entry-status-enoent-at-fill-end-returns-batch

- promise class: durable host-behavior invariant.
- spec: §1.14.2.
- given: The first fill contains `keep-a` followed by `gone-last`; a second
  fill contains `keep-next`. The status lookup for `keep-a` succeeds, and the
  raw status result for `gone-last` is `ENOENT`.
- measured: the first public reply, the fill calls made before it, and the
  second public reply.
- expect: The first call returns a nonempty `DirectoryProgress.DirectoryEntries`
  batch whose
  name set is exactly `{ keep-a }`; it does not read the second fill before
  returning. The next call returns a batch whose name set is exactly
  `{ keep-next }`. No batch combines entries from these two fills.
- claimed: after an ENOENT on the last record of an exhausted fill, retained
  entries are returned before the host reads another fill.
- gap: The two scripted fills are each within the 32768-byte bound; no
  particular batch size or raw entry order is promised.
- why: a `continue` past the end-of-fill check would either consume the next
  fill into the first result or fail to return the retained entry.

### surface/ffi-io/directory-entry-status-enoent-alone-in-fill-skips-empty

- promise class: durable host-behavior invariant.
- spec: §1.14.2.
- given: The first fill contains only `gone-alone`; its raw status result is
  `ENOENT`. A second fill contains `keep-next` with a successful status.
- measured: the fills read during the call and its public `DirectoryProgress`
  reply.
- expect: The call skips the first fill and returns one nonempty
  `DirectoryProgress.DirectoryEntries` batch whose name set is exactly
  `{ keep-next }`. It never returns an empty
  `DirectoryProgress.DirectoryEntries` batch or treats the first fill as End.
- claimed: a fill with no retained entries is skipped, and later entries
  remain reachable.
- gap: This case uses one vanished entry in the first fill; it does not pin
  any particular number of records per fill.
- why: the fixture reaches the no-retained-entry boundary and supplies a
  positive retained-entry control in the next fill.

### surface/ffi-io/directory-read-and-status-eio-remain-errors

- promise class: durable host-behavior invariant.
- spec: §1.14.2.
- given: In separate host-seam runs, make `getdents64` return `EIO` (Linux
  errno 5), and make a per-entry `statx` status lookup return `EIO` after the
  facility probe succeeds. The second run uses an unreported entry type.
- measured: the injected operation and exact public `ResourceError` result.
- expect: Each call returns `Err` with `ResourceError.ResourceHostIO` and
  cause `IOError.Other 5`. Neither EIO is converted to
  `DirectoryProgress.DirectoryEnd` or
  treated as an omitted entry.
- claimed: only raw ENOENT from the per-entry status lookup is the omission
  case; other directory-read and status errors remain errors.
- gap: EIO is one non-ENOENT example at each host seam, not a census of errno
  values.
- controls: With the faults disabled, the nonempty fill and successful entry
  status return a `DirectoryProgress.DirectoryEntries` reply.
- why: the exact non-ENOENT cause remains observable rather than being folded
  into either ENOENT rule.

## Provenance and evidence boundary

The expectations derive from §1.14.2 and Architect event
`evt_6h8j2ypyr44xg`. No reference implementations were consulted. These are
structured expectations; no official conformance execution, build, or
implementation result is claimed.
