# Filesystem timestamp changes

Format: `../../README.md`.
Spec: `38 §1.12`, `30-taxonomy §4`, `33 §3.3`, and `62 §4.2` at
exact tip `23d9ee49beb8cfc9cd4b3a83e323a29676f92e77`.
Frame: `docs/program/issues/RT-FS-SET-TIMES.md` on `main`.

Run source-level behavior in both `ken run` and a native artifact on Linux.
Use a fresh filesystem root `R` for each observation. The exact-nanosecond
readback rows require a fixture filesystem independently confirmed to store
the selected `Instant` values at that precision; this does not assert that
every filesystem has nanosecond precision. When the host filesystem has a
coarser step or narrower range, a successful write is observed by reading its
actual stored time back.

The wrappers are imported from `Capability.Filesystem.Authority`. The
`FileTime` cases are the ambient, scoped paths `FileTime.Unchanged`,
`FileTime.Now`, and `FileTime.At`. Both wrappers visit `FS`; their signature
uses the same `Auth`, `Cap`, and result shape:

```ken
set_times : (a : Auth) -> Cap a -> Bytes -> FileTime -> FileTime
  -> FS a (Result FileError Unit)

set_entry_times : (a : Auth) -> Cap a -> Bytes -> FileTime -> FileTime
  -> FS a (Result FileError Unit)
```

## surface/ffi-io/set-times-preserves-the-unselected-time

- promise class: durable invariant.
- spec: `38 §1.12`, the `FileTime` operands and metadata times.
- given: Under `FS FullAccess`, create a regular file in `R`. Use distinct,
  supported timestamps to set both times, then set only the access time to a
  representable value before 1970 with `FileTime.At`, leaving modification
  time `FileTime.Unchanged`. Read both fields with `file_metadata`. Next set
  only modification time with `FileTime.At`, leaving access time unchanged.
  Finally set both fields to different representable values. Choose values
  with nonzero nanoseconds and verify the filesystem can preserve them. Also
  capture status-change time before a one-field `At` call. Wait until a coarse
  clock reading is later than that value, then capture the coarse reading
  before and realtime reading after the call.
- expect: Each `At` sets only its selected time, each `Unchanged` preserves
  the other time, and the two-field call sets the two distinct values.
  `file_metadata` reports the stored values exactly on this fixture, including
  the negative pre-epoch value. The negative value uses floor-to-seconds
  representation, not truncation toward zero. The status-change time after
  the one-field `At` call is within the host-clock interval captured around
  that call.
- controls: The initial distinct times are the positive baseline. The two
  single-field calls vary which field is selected while leaving the other
  operand `Unchanged`; a swapped pair or an update of the unselected field is
  observable. The two distinct final values expose argument reversal.
- why: `FileTime.At` sets one named field and `FileTime.Unchanged` preserves
  the other at the filesystem's supported precision.

## surface/ffi-io/set-times-both-unchanged-resolves-without-changing

- promise class: durable invariant.
- spec: `38 §1.12`.
- given: Record a regular file's access, modification, and status-change times
  through `file_metadata`. Call `set_times` on it with both operands
  `FileTime.Unchanged`, then read the same fields again. In a separate fresh
  root, call both wrappers with both operands unchanged on a missing path.
- expect: On the existing file, all three recorded times remain unchanged.
  On the missing path, each call still returns
  `FileOperation.OpSetTimes`, `Some path`, and `IOError.NotFound`.
- controls: A valid existing path and an absent path distinguish a true no-op
  from skipping path resolution. A single-`At` call in the preceding case
  confirms that the operation is not a blanket no-op.
- why: Two unchanged operands change nothing, but do not bypass path
  resolution.

## surface/ffi-io/set-times-now-is-host-selected

- promise class: normative compatibility vector.
- spec: `38 §1.12`, `62 §4.2`.
- given: On an owned regular file, take a `CLOCK_REALTIME_COARSE` reading,
  call `set_times` with `FileTime.Now` for both fields, then take a
  `CLOCK_REALTIME` reading. Capture the host syscall arguments for this
  `FsSetTimes` call.
- expect: Each stored time is no earlier than the coarse reading taken before
  the call and no later than the realtime reading taken after it. The syscall
  arguments use `UTIME_NOW` for both fields; the program does not sample a
  `wall_now` value and pass it as `FileTime.At`. The operation has no `Clock`
  effect or clock-authority demand.
- controls: A syscall capture with explicit timestamps instead of
  `UTIME_NOW` fails even if its values happen to fall inside the time bounds.
  A program declaring only `visits [FS]` is the positive control for the
  separate empty-row effect refusal below.
- why: `FileTime.Now` delegates the timestamp to the host at the operation,
  rather than to a program-side clock read.

## surface/ffi-io/set-entry-times-distinguishes-final-symlinks

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`; symlink policy is `33 §3.2.1` and `62 §1`.
- given: In `R`, place a regular file `target` and a final symlink
  `link -> b"target"`. Give the link and target distinct, known times. Under
  both `NoFollow` and `FollowWithinScope`, separately call `set_times` and
  `set_entry_times` on the unsuffixed `link`, using `FileTime.At` values that
  differ from both baselines. Inspect the link and target with
  `file_metadata`. Also call `set_entry_times` on `link/`.
- expect: `set_times` under `NoFollow` refuses with
  `FileOperation.OpSetTimes`, `Some link`, and `IOError.CapabilityDenied`.
  Under `FollowWithinScope` it changes the target, not the link. Both
  `set_entry_times` calls change the link itself and leave the target
  unchanged, regardless of policy. `set_entry_times` on `link/` returns
  `FileOperation.OpSetTimes`, `Some path`, and `IOError.NotDirectory`.
- controls: Direct `target` updates are the positive controls for the
  followed-link case. Distinct initial link and target times make the two
  operations observably different. `file_metadata` describes the final link
  itself without a suffix under either policy.
- why: `set_times` follows the final link under the grant policy;
  `set_entry_times` always acts on the final entry itself.

## surface/ffi-io/set-times-directory-and-path-boundaries

- promise class: durable host-behavior invariant.
- spec: `38 §1.12` and `33 §3.2.1`.
- given: Under `FS FullAccess`, use fresh roots to set times on a directory and on
  the FS root itself (`b"."`) with both wrappers. Separately try a missing
  path, a path through an intermediate symlink whose text would leave `R`,
  and a regular file with a trailing `/.`. For each refusal, capture the full
  `FileError` and compare the path tree before and after.
- expect: The directory and FS-root calls succeed. The missing path returns
  `FileOperation.OpSetTimes`, `Some path`, and `IOError.NotFound`. The
  followed parent symlink is refused with `IOError.CapabilityDenied`; the
  non-directory suffix case returns `IOError.NotDirectory`. No refusal
  changes an entry.
- controls: The ordinary directory and `b"."` are accepted controls for the
  path refusals. Each invalid case has only one failing condition.
- why: Both setters accept directories and the grant root, while retaining
  the ordinary FS scope and suffix rules.

## surface/ffi-io/set-times-rejects-unrepresentable-instant-before-path

- promise class: normative compatibility vector.
- spec: `38 §1.12`.
- given: At the host boundary, submit an `At` instant whose floor-rounded
  whole seconds exceed signed 64-bit range, and one whose floor-rounded whole
  seconds are below that range. For each, use a missing path and omit the
  required host `WRITE` right. As a positive control, submit an ordinary
  representable `At` value on a valid path with the required right.
- expect: Both out-of-range values return `FileOperation.OpSetTimes`,
  `Some path`, and `IOError.InvalidInput` before either the rights check or
  path lookup; no backend filesystem call occurs. The positive control is not
  refused by the signed-seconds check. Do not require a filesystem to store
  every in-range value exactly when its own supported range or precision is
  smaller.
- controls: The ordinary representable value distinguishes the signed-seconds
  guard from a blanket refusal. Separate valid-time missing-path and
  missing-right controls show that those checks are reached when the time is
  representable.
- why: The `Instant` conversion guard precedes both rights and path
  observation; filesystem-specific range and step are a separate boundary.

## surface/ffi-io/set-times-requires-full-authority-write-and-fs

- promise class: durable invariant.
- spec: `38 §1.12`, `36 §1.4`, and `62 §4.2`.
- given: At source level, call `set_times` with `FileTime.Now` from a program
  declaring `visits [FS]` and holding `Cap FullAccess`, without a `Clock` grant.
  Pair it with an otherwise identical procedure declaring `visits []`. At the
  host dispatcher, use valid owned paths and compare an `FullAccess` grant with
  `WRITE` to the same grant without `WRITE`, and with an `ReadOnly` grant
  holding `WRITE`. Keep `CHANGE_MODE`, `READ`, and `CREATE` absent in the
  accepted `FullAccess`/`WRITE` arm.
- expect: The `[FS]` source call accepts and the empty-row call refuses with
  `EFFECT-ESCAPE` naming `FS`. The host call with `FullAccess` and `WRITE` reaches
  the backend without `CHANGE_MODE`, `READ`, or `CREATE`. Removing `WRITE` or
  supplying only `ReadOnly` refuses before the backend; the file remains
  unchanged. No more specific dispatcher refusal identity is pinned here.
- controls: The valid `FullAccess`/`WRITE` call is the positive control for each
  host refusal. The `[FS]` program is the positive control for the empty-row
  refusal.
- why: Timestamp changes require full FS authority, the write right, and the
  `FS` effect, but not change-mode permission or a Clock effect.

## surface/ffi-io/set-times-linux-non-owner-policy

- promise class: normative compatibility vector for the Linux reference host.
- spec: `38 §1.12`.
- given: Run as an unprivileged user who does not own the target entry, with
  the FS capability and `WRITE` right valid. Use separate entries with and
  without OS write permission. Also use an owned entry with mode `000`.
- expect: The non-owner with OS write permission may set both fields to
  `FileTime.Now`. A non-owner's other change, including `At` or a mix of
  `Now` and `Unchanged`, returns `FileOperation.OpSetTimes`, `Some path`, and
  `IOError.Other 1`. Without OS write permission, even both `Now` fields
  return `IOError.PermissionDenied`. The owner may set arbitrary times on the
  mode-`000` entry.
- controls: Each caller/permission combination uses an otherwise valid path
  and host capability. The owner and non-owner controls differ only in the
  ownership and permission facts named by the contract.
- why: Linux permits a non-owner only the both-`Now` form, and only with
  write permission on the entry.

## surface/ffi-io/set-times-host-operation-identity

- promise class: normative compatibility vector.
- spec: `30-taxonomy §4`; `38 §1.12`.
- given: Capture one valid request from each wrapper with distinct path,
  accessed, and modified operands. Observe the `HostOpV1` identity and
  canonical request at the host boundary.
- expect: Both calls use `FsSetTimes` with identity `0x031B` and request
  `FsSetTimes { path, accessed, modified, entry }`. The `entry` flag is
  `False` for `set_times` and `True` for `set_entry_times`. The preceding
  `FsCreateHardLink` identity remains `0x031A`; no existing operation moves.
  Errors from either source wrapper carry `FileOperation.OpSetTimes` and
  `Some path`.
- controls: Distinct time operands expose an accessed/modified swap; the two
  wrappers differ only in the final-entry flag. `HostOpV1::ALL` remains the
  exhaustive host-operation inventory; do not pin a duplicate aggregate
  count.
- why: The two source operations share one new host operation while retaining
  distinct final-symlink behavior.

## Mutation expectations

Each mutation is applied independently and must redden the named unchanged
case:

- Swapping accessed and modified operands reddens the single-field and
  different-value cases, and the distinct-operand host request capture.
- Replacing `FileTime.Unchanged` with zero reddens both the single-field
  preservation case and the two-unchanged no-op case.
- Dropping nanoseconds reddens the nonzero-fraction and pre-epoch exact-time
  cases. The case inputs include nonzero fractional nanoseconds, so a
  seconds-only implementation cannot pass accidentally.

## Provenance and evidence boundary

These expectations are grounded in the assigned `/spec`, the main-based
RT-FS-SET-TIMES frame, and first principles. No external or `local/refs/`
material was consulted. This is an authored contract seed; no build, runtime
execution, or official conformance-runner result is claimed.
