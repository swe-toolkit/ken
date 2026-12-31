# Filesystem link creation

Format: `../../README.md`.
Spec: `38 §1.12`; effect tracking is `36 §1.4`; authority is `62 §1`.
The wrapper homes and scoped `FileOperation` cases are in
`surface/modules/seed-strict-package-homes.md`.

Run static source checks through `ken check`. Run filesystem behavior cases
in both `ken run` and a native artifact on Linux. Use a fresh filesystem root
`R` for each observation, and compare stdout, stderr, exit status and the path
tree, including file bytes and raw link text. For source-level errors,
compare `FileError` with the specified `FileOperation` case, operand, and
`IOError` cause. Host-dispatcher cases record dispatch results and backend
calls; they are separate from source-level capability construction. Each error
row isolates one invalid condition; no operand-error precedence is specified.

## Source API and effect

### surface/ffi-io/link-creation-has-fs-effect-and-full-authority

- promise class: durable invariant.
- spec: `38 §1.12`; source authority types are `38 §1.3.1`; effect
  tracking is `36 §1.4`.
- given: explicitly import `create_symbolic_link` and `create_hard_link` from
  `Capability.Filesystem.Authority`. Use a program with an `FS` capability and
  `FullAccess` authority; its procedure takes `Cap FullAccess` and calls each wrapper.
  Check an otherwise-identical
  client for each operation whose procedure declares `visits []` instead of
  `visits [FS]`. Also try each operation from a program whose capability is
  `ReadOnly`, with both operands inside its root and the required rights
  present, plus a complete `[FS]` row. This keeps path and right failures from
  being the refusal reason.
- expect: the `FullAccess` clients with `[FS]` accept. The empty-row clients refuse
  with `EFFECT-ESCAPE` naming `FS`. An `ReadOnly` client cannot create the
  entry; do not pin a failure code not specified by §1.12.
- controls: each `[FS]` `FullAccess` client is the positive control for its
  empty-row pair. A valid parent and absent destination keep path errors from
  standing in for the authority boundary.
- why: the operations need full filesystem authority and the `FS` effect;
  neither declaration substitutes for the other.

## Symbolic-link text and scope

### surface/ffi-io/symbolic-link-text-is-raw-and-not-authority

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`; followed-link scope is `38 §1.12` and `62 §1`.
- given: under `R`, place a regular file `f` and an outside file beside `R`.
  Use `create_symbolic_link` to create links with text `b"f"`, `b"../outside"`,
  an absolute outside pathname, a dangling relative name, and raw bytes
  `66 0A FF`. Use a separate otherwise-valid call whose text contains NUL.
  Read each created link with `read_link` under both policies, and attempt
  `read_bytes` through the inside and outside links under both policies.
- expect: every non-NUL text is stored and read back byte-for-byte, including
  absolute, outside, dangling, newline and non-UTF-8 text. NUL returns
  `FileOperation.OpCreateSymbolicLink`, `Some path`, and `InvalidInput`, and
  makes no entry. Following the inside link succeeds only under
  `FollowWithinScope`; following the outside link is `CapabilityDenied` under
  that policy. `NoFollow` does not follow the final link in either case. The
  outside file remains unchanged.
- controls: the target file bytes differ from the link text. The inside link
  reads those bytes only when followed within scope; the outside link's raw
  text remains readable while its target is denied.
- why: symbolic-link text is stored data and grants no authority to the
  operation that later follows it.

### surface/ffi-io/hard-link-is-a-second-name-of-the-same-entry

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`.
- given: create `R/f` containing `b"one"` and directory `R/d`. Create a hard
  link from `f` to `d/twin`. Append `b" two"` through `f`, read `d/twin`,
  append `b" three"` through `d/twin`, then read `f`. Remove `f` and read
  `d/twin` again.
- expect: both lanes return `b"one two"`, then `b"one two three"`; after
  removing `f`, `d/twin` still returns `b"one two three"`. The hard link
  makes a second name for the same file, not a copy.
- controls: both names work before removal; after removing one name, the
  other remains. A separate ordinary file with the same initial bytes is not
  used as the paired name.
- why: a second name shares the file's later writes and survives removal of
  the first name.

### surface/ffi-io/hard-link-links-a-final-symlink-itself

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`.
- given: place `link -> b"missing"` in `R`, with `R/missing` absent. Create a
  hard link with `existing = b"link"` and `path = b"twin"`. Read both names
  with `read_link` and inspect each unsuffixed name with `file_metadata` under
  both symlink policies.
- expect: creation succeeds under both policies. Both reads return exactly
  `b"missing"`; both metadata results describe `FileKind.KSymlink`. The target
  remains absent. The hard link names the symlink entry itself and never
  resolves its text.
- controls: the dangling target makes a mistaken final-follow operation
  observable as `NotFound`. The no-suffix metadata and `read_link` operations
  observe the symlink entry itself.
- why: `create_hard_link` does not follow a final symlink at `existing`.

## Entry and path errors

### surface/ffi-io/link-creation-never-replaces-an-entry

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`.
- given: prepare a regular file `f`, directory `d`, and dangling symlink
  `dangling -> b"missing"` under `R`; also prepare one absent parent. For each
  existing entry, separately attempt both link operations with that name as
  the new `path` under both policies. For hard-link attempts, use valid
  `existing = b"f"`.
  Then try a new name below the absent parent. Record the complete tree before
  and after each refusal.
- expect: a taken file, directory, or dangling symlink gives
  `FileOperation.OpCreateSymbolicLink` or `FileOperation.OpCreateHardLink`
  with `AlreadyExists`; a missing parent gives `NotFound`. A symbolic-link
  error carries `Some path`; a hard-link error carries `Some existing` as
  specified, even when the new name is taken. No refused operation changes
  the tree or replaces the existing entry.
- controls: a valid absent name beneath an existing parent succeeds for each
  operation. The dangling symlink distinguishes an entry-existence check from
  following the target.
- why: each operation creates one new entry and never replaces an entry that
  is already there.

### surface/ffi-io/link-creation-suffix-and-intermediate-path-rules

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`; symlink policy is `33 §3.2.1` and `62 §1`.
- given: use a free `new` name, existing file `f`, file `d/f`, existing
  directory `d`, dangling symlink `dangling`, symlink `alias -> d`, and
  `closed`, a test-user-owned directory with mode `0500`; run as an ordinary
  user without permission bypass.
  Exercise new-name operands `new/`, `f/`, `d/`, `dangling/`, `new/.`, and
  `.` for both operations under each policy. Exercise hard-link source
  operands `f/`, `alias/`, `d/`, `f/.`, and `.`. Separately create with
  `path = alias/new` for both operations under each policy; for the hard link
  also use `existing = alias/f`. Try `path = closed/new` for both operations,
  then an absolute path and `../outside` as each path operand, with the other
  operand valid. Each row has one invalid operand condition.
- expect: a new `path` ending in `/` gives `NotFound` when no entry exists and
  `AlreadyExists` when any entry is there, including a dangling symlink; it
  creates nothing. `path` or `existing` ending in `/.`, and the filesystem
  root as either operand, give `InvalidInput`. A non-directory `existing`
  with `/`, including a symlink that leads to a directory, gives `NotDirectory`;
  a directory `existing` gives `IOError.Other 1`. `closed/new` gives
  `PermissionDenied`. Absolute and `..` paths outside `R` give
  `CapabilityDenied`. An intermediate symlink is denied under
  `NoFollow` and followed within `R` under `FollowWithinScope`; only the latter
  creates `d/new`.
- controls: `new` without a suffix succeeds under both policies. Direct
  `d/new` is the positive control for `alias/new`; the tree remains unchanged
  after each refusal. Do not combine two invalid operands or assert an
  operand-error precedence.
- why: both operations act on the final entry, while earlier path components
  retain the filesystem policy and the operation's own suffix rules.

### surface/ffi-io/hard-link-directory-and-cross-filesystem-errors

- promise class: normative compatibility vector for the Linux reference host.
- spec: `38 §1.12`.
- given: in the same filesystem, use a directory as `existing` and an absent
  destination. Separately, place `existing` and an absent destination beneath
  two filesystems mounted under the same `R` grant root and attempt a hard
  link between them under both policies.
- expect: a directory source gives
  `FileOperation.OpCreateHardLink`, `Some existing`, and `IOError.Other 1`
  (`EPERM`). A cross-filesystem source gives the same operation and operand
  with `IOError.Other 18` (`EXDEV`). Neither call creates the destination.
- controls: a regular file source and destination on one filesystem succeeds
  in `hard-link-is-a-second-name-of-the-same-entry`.
- why: these two host errors are the specified results for a directory and
  for names on different filesystems.

## Host rights and ABI

### surface/ffi-io/link-creation-rights-are-exact

- promise class: normative compatibility vector for filesystem rights.
- spec: `38 §1.12`; rights are `62 §1`.
- given: at the host dispatcher, hold a full-root grant and use valid source
  and destination paths. For a symbolic link, try `CREATE` alone and the set of
  all available rights except `CREATE`. For a hard link, try exactly `READ`,
  `WRITE`, and `CREATE` together, then remove each one separately while holding
  the other two fixed. Observe the host-dispatch result and whether the backend
  ran.
- expect: symbolic-link creation succeeds with `CREATE` alone, and removing
  `CREATE` is refused before backend mutation. Hard-link creation succeeds
  with the three specified rights; each single-right removal is refused
  before backend mutation. Each dispatch error identifies the operation case
  and operand specified in §1.12; do not pin an internal rights-error variant.
- controls: each accepted rights set is the positive control for its
  one-right-removed refusal. For the symbolic link, `CREATE` alone also shows
  that neither `READ` nor `WRITE` is required.
- gap: restricted right masks are supplied at the host dispatcher. This case
  does not claim that Ken source can construct arbitrary host grants.

### surface/ffi-io/link-creation-host-operation-identities

- promise class: normative compatibility vector for the host ABI.
- spec: `30-taxonomy §4`; `38 §1.12`.
- given: issue one valid symbolic-link creation request with distinct raw
  `text` and `path` bytes, and one valid hard-link request with distinct
  `existing` and `path` bytes. Capture each host operation identity and
  canonical request at the host boundary.
- expect: the symbolic request is `FsCreateSymbolicLink` with ABI identity
  `0x0319` and fields `{ text, path }`. The hard-link request is
  `FsCreateHardLink` with ABI identity `0x031A` and canonical fields
  `{ existing, path }`. `HostOpV1::ALL` is the authoritative exhaustive
  inventory; do not
  pin a duplicate aggregate count here.
- controls: distinct operand bytes expose a swapped field order. Existing
  `FsOpenStandardStream` identity `0x0318` is unchanged.
- why: the two new operations append their identities after the standard
  stream operation without moving existing host-operation identities.

## Evidence boundary

These expectations follow the assigned `/spec` and Architect ruling
`evt_6k5nj114tnejd`; no external or `local/refs/` material was consulted.
No build, runtime execution, or official conformance-runner result is
claimed. The host's maximum link-text length and its error for empty or
oversized text are not pinned beyond the spec's host-defined error. The caveat
about another program or later root following a stored link is an authority
boundary, not a Ken behavior claim. No aggregate `HostOpV1::COUNT` is
duplicated; its exhaustive inventory owns that population.
