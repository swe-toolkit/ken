# Filesystem owner changes

Format: `../../README.md`.
Spec: `38 §1.12`, `30-taxonomy §4`, `33 §3.3`, `62 §4.2`, and
`ADR 0019 §1` at exact tip `ff90f56f4e4930cae4e605b189853555b5be11d0`.
Frame: `docs/program/issues/RT-FS-CHANGE-OWNER.md`.
Ruling: Architect decision `evt_5pydz6a2ds9qk`.

Run source-level behavior in both `ken run` and a native artifact on Linux.
Use a fresh filesystem root `R` for each observation. Host-policy rows use a
Linux fixture with a known user namespace and compare each Ken operation with
the same native call on a fresh twin entry. This makes host privilege, not an
assumed account model in Ken, the oracle.

The wrappers are imported from `Capability.Filesystem.Authority`. Both visit
`FS` and have the same authority and result shape. Every runtime `FileError`
below carries `FileOperation.OpChangeOwner` and the original operand in
`Some path`; static effect errors are not `FileError` results.

```ken
change_owner : (a : Auth) -> Cap a -> Bytes -> Option Int -> Option Int
  -> FS a (Result FileError Unit)

change_entry_owner : (a : Auth) -> Cap a -> Bytes -> Option Int -> Option Int
  -> FS a (Result FileError Unit)
```

## surface/ffi-io/change-owner-requires-fs-and-dedicated-right

- promise class: durable invariant.
- spec: `38 §1.12` and `62 §4.2`.
- given: At source level, call each wrapper once from a procedure that
  declares `visits [FS]`, and once from an otherwise identical procedure that
  declares `visits []`. At the host admission boundary, use a valid owned
  regular file of octal mode `06755` and the request `(None, None)`. Give each
  wrapper/grant pair a fresh file. For each wrapper, compare four grants:
  `FullAccess` with only `CHANGE_OWNER`; `FullAccess` with all available rights;
  `FullAccess` with every available right except `CHANGE_OWNER`; and `ReadOnly`
  with `CHANGE_OWNER`. The last is a dispatcher-only vector; a conforming
  grant provider does not mint it.
- expect: Each `[FS]` source call accepts and each empty-row call refuses with
  `EFFECT-ESCAPE` naming `FS`. The `FullAccess` grant with only `CHANGE_OWNER` and
  the `FullAccess` grant with all rights reach the host and change mode to
  `00755`. The other two vectors refuse before the host; their files remain
  at mode `06755`. The exact dispatcher refusal cause is not pinned.
- controls: The all-rights and all-except-`CHANGE_OWNER` grants differ only
  in that bit. The mode is a positive control for host arrival: if either
  refused request reaches the host, its mode changes to `00755`. The
  `CHANGE_OWNER`-only positive also shows that no other right is required.
- why: Owner changes need the `FS` effect, `FullAccess`, and their own right; no
  other right substitutes for `CHANGE_OWNER`.

## surface/ffi-io/change-owner-range-refusal-precedes-rights-and-path

- promise class: normative compatibility vector.
- spec: `38 §1.12`.
- given: For each wrapper, make separate requests putting each of `-1`,
  `4294967295`, `4294967296`, and `18446744073709551616` in the `owner`
  position with `group = None`; repeat with each value in the `group` position
  and `owner = None`. Give every request an `FullAccess` capability without
  `CHANGE_OWNER`, a path that does not exist, and a captured host-operation
  trace.
- expect: Every request returns `FileOperation.OpChangeOwner`, `Some path`,
  and `IOError.InvalidInput`, with no `FsChangeOwner` request in the trace.
  The invalid-number result wins before the missing right or missing path.
- controls: For each wrapper, a representable current owner or group with the
  same missing-right grant on an existing path reaches the right gate, which
  refuses before the host; the trace has no host request. For each wrapper,
  a representable value with the right present and a missing path returns
  `IOError.NotFound` and records the `FsChangeOwner` request. For each wrapper
  and numeric position, `4294967294` with an `FullAccess` grant carrying
  `CHANGE_OWNER` on an existing path in a namespace where that value is
  unmapped is recorded as an in-range host request, then returns
  `IOError.InvalidInput`. These controls
  distinguish range refusal from later refusals.
- why: `Option Int` is converted only for values in `0..4294967294`;
  `4294967295` must not be confused with the host's leave-unchanged sentinel.

## surface/ffi-io/change-owner-host-authorization-and-errors

- promise class: normative compatibility vector for the Linux reference host.
- spec: `38 §1.12`.
- given: Run as an unprivileged effective user `U != 0` with no `CAP_CHOWN`.
  UID `0` is mapped as the distinct `V`. The entry's group is `G0`; provide a
  different group `G` that the process belongs to, a distinct mapped group
  `H` outside its group list and different from `G0`, and
  `X = 4294967294`, which is absent from the user-namespace mapping. Each
  entry is owned by `U`, has group `G0`, and starts with octal mode `06755`.
  Each `change_owner` call uses `FullAccess` with `CHANGE_OWNER`; add the metadata
  right solely for `file_metadata` observations. Capture the FS host trace.
  Create fresh entries with these facts. For each row, make the same native
  `fchownat` call on a held twin entry:

  | request | host condition |
  |---|---|
  | `Some U`, `Some G0` | names the entry's existing owner and group |
  | `Some U`, `Some G` | `G` is another group in the process group list |
  | `Some V`, `None` | change to a different mapped owner |
  | `None`, `Some H` | change to a mapped group outside the group list |
  | `Some X`, `None` | `X` is absent from the user namespace |

- expect: Each valid, rights-admitted request produces one `FsChangeOwner`
  host request in the trace with the supplied owner and group. The first two
  rows succeed and `file_metadata` reports the requested owner and group and
  mode `00755`. The third and fourth rows return `IOError.Other 1` for the
  host's `EPERM`; their entries remain at mode `06755`. The last row returns
  `IOError.InvalidInput` for the host's `EINVAL`, and leaves the entry at mode
  `06755`. In every row the trace answer, Ken result, and resulting metadata
  agree with the twin's native result under the specified mapping.
- controls: Each row has an independent twin with the same initial owner,
  group, and mode. The in-group success distinguishes a working operation from
  blanket refusal; the two denied requests vary owner and group independently.
- why: Ken passes the request to the host and reports its decision; it does
  not model principals or user namespaces.

## surface/ffi-io/change-owner-both-unchanged-still-calls-host

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`.
- given: Under an owned `FullAccess` grant with `CHANGE_OWNER` and the metadata
  right, record owner, group, mode, and status-change time for fresh entries
  whose metadata reports that time. Use regular files with octal modes
  `06755`, `06644`, and `02644`, plus a directory with octal mode `06755`.
  Call `change_owner` on two files and `change_entry_owner` on the third
  file and directory, each with both
  operands `None`. Create an equivalent held twin for each entry and make the
  same native call on it. Before each call, wait until a coarse host clock
  reading is later than that entry's recorded status-change time; capture that
  reading before and a realtime reading after the call.
- expect: Every call succeeds; owner and group remain unchanged. The regular
  file modes become `00755`, `02644`, and `02644`, respectively. The
  directory keeps `06755`. Each resulting status-change time lies within the
  captured host-clock interval. The direct native call on each twin produces
  the same mode and time behavior.
- controls: The `06755` file makes a skipped call observable: its set-user
  and set-group bits remain set if no host call occurs. `06644` and `02644`
  distinguish the set-user bit from the set-group rule for a group without
  execute permission; the directory distinguishes regular files from
  directories. Waiting past the prior status-change time excludes a coarse
  timestamp that merely stayed unchanged.
- why: Both `None` operands preserve the numbers but still make one host call.
  Every success sets status-change time; Linux clears the regular-file
  set-user bit and clears set-group only when the group may execute, while a
  directory keeps both.

## surface/ffi-io/change-owner-final-link-versus-entry

- promise class: durable host-behavior invariant.
- spec: `38 §1.12`, `33 §3.2.1`, and `62 §1`.
- given: For each wrapper and policy, create a fresh regular target and final
  symlink with different mapped groups. Choose a third group, distinct from
  both, that the caller belongs to. Use a grant with `FullAccess`, `CHANGE_OWNER`,
  and the metadata right. Call the wrapper on the unsuffixed link with the
  caller's owner and the new group. For each wrapper/policy pair, also create
  a fresh dangling symlink and call that wrapper on it. Inspect the links and
  targets themselves with `file_metadata`.
- expect: `change_owner` under `NoFollow` returns
  `FileOperation.OpChangeOwner`, `Some path`, and `IOError.CapabilityDenied`,
  changing neither entry. Under `FollowWithinScope` it changes the target and
  leaves the link unchanged. `change_entry_owner` changes the link itself and
  leaves its target unchanged under either policy. It also changes the
  dangling link itself under either policy. `change_owner` on the dangling
  link returns `NotFound` under `FollowWithinScope` and `CapabilityDenied`
  under `NoFollow`.
- controls: Distinct initial link and target groups expose which entry
  changed; the no-follow refusal controls the policy gate. The dangling link
  distinguishes entry handling from target resolution.
- why: `change_owner` follows the final link only under the grant policy;
  `change_entry_owner` always acts on the final entry itself.

## surface/ffi-io/change-owner-root-and-path-suffixes

- promise class: durable host-behavior invariant.
- spec: `38 §1.12` and `33 §3.2.1`.
- given: Use a fresh, owned root `R` with search permission removed after the
  capability is created. With `FullAccess` and `CHANGE_OWNER`, call
  `change_owner` on `.` and `change_entry_owner` on the empty operand, then
  call each on `./.`; use `(None, None)` throughout. In another root, create
  a regular file `file` and a symlink `link -> file`. Call both wrappers on
  `file/` and `file/.`; call `change_owner` on `link/` and `link/.` under
  both policies; and call `change_entry_owner` on `link/` and `link/.` under
  both policies.
- expect: Every root call succeeds without requiring search permission. The
  regular-file suffix calls return `FileOperation.OpChangeOwner`, `Some path`,
  and `IOError.NotDirectory`. `change_owner` on the symlink with a suffix
  follows the grant policy: `NoFollow` refuses with `CapabilityDenied`, and
  `FollowWithinScope` reaches the regular target and returns `NotDirectory`.
  `change_entry_owner` on the symlink with either suffix returns
  `NotDirectory` under either policy. Every error carries
  `FileOperation.OpChangeOwner` and the original operand in `Some path`. No
  refusal changes the target or link.
- controls: The root calls, including `./.`, are positive controls while the
  root has no search permission. The directory root is the positive control
  for a suffix; the regular target and final symlink isolate the two operation
  policies.
- why: Both operations accept the held root; a suffix requires the resolved
  object to be a directory, and entry operations do not follow a final link.

## surface/ffi-io/change-owner-host-operation-identity

- promise class: normative compatibility vector.
- spec: `30-taxonomy §4`, `33 §3.3`, and `38 §1.12`.
- given: With `FullAccess` and `CHANGE_OWNER`, observe each wrapper's checked
  `FSOp` effect node and capture one valid host request with distinct path,
  owner, and group values. Inspect the
  `FS` host-operation identity and canonical request at the boundary, plus the
  public error classification for `FileOperation.OpChangeOwner`.
- expect: The checked operation is `ChangeOwner cap path owner group entry`,
  appended last after `SetTimes`. Both wrappers use `FsChangeOwner` with
  identity `0x031C` and canonical request
  `FsChangeOwner { path, owner, group, entry }`. `FsSetTimes` retains
  `0x031B`. `entry` is `False` for `change_owner` and `True` for
  `change_entry_owner`; owner and group remain in their named fields.
  Errors carry `FileOperation.OpChangeOwner` and `Some path`.
  `Capability.System.Error` classifies the operation as
  `Idempotent`.
- controls: Distinct owner and group values expose a field swap; distinct
  paths and entry flags distinguish the two wrapper requests. The case does
  not assert an aggregate HostOp count.
- why: The wrappers share one host operation but retain their distinct final
  entry behavior and stable identity.

## Provenance and evidence boundary

These expectations are grounded in the assigned Spec, the Architect ruling,
and first principles. No reference implementation was consulted; there was no
reference contact. This is an authored contract seed. No test, build, runtime
execution, CI, or official conformance-runner result is claimed.
