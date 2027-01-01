# Private filesystem entry creation

Format: `../../README.md`.
Spec: `38 §1.3.1`, `38 §1.12`, and `62 §1` at exact tip
`8091da0a63ed4eb48f44eff7dd11b4d597386c5e`.

Run source checks through `ken check`; run filesystem behavior in both
`ken run` and a native artifact on Linux. Give each observation a fresh root
`R`. Compare the path tree, file bytes, link text, modes and results. Read
modes both with `file_metadata` and an independent host `stat` observation.

## surface/ffi-io/private-entry-modes-are-applied-at-creation

- promise class: normative compatibility vector.
- spec: `38 §1.3.1`, including the `FileMetadata` mode field in `38 §1.12`.
- given: Import `writeFile`, `readFile`, `file_metadata`,
  `create_directory` and `create_private_directory` from
  `Capability.Filesystem.Authority`; import `resourceMetadata` from
  `Capability.System.Resource`. Under `Cap FullAccess` and `[FS]`, use a Linux
  filesystem that reports `STATX_MODE` and an ordinary parent with no default
  ACL or set-group-ID bit. Run separate fresh programs with process
  masks `0000`, `0022` and `0277`. Use `writeFile` with
  `CreatePolicy.CreateNewPrivate` on one absent file and read its bytes back
  with `readFile`; use
  `ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNewPrivate` on a
  second. Write bytes through its handle, read the mode with
  `resourceMetadata` on that handle, then read the file by name with
  `readFile`. Also call `create_private_directory` on an absent directory.
  In separate roots, run the corresponding controls with
  `CreatePolicy.CreateNew` through both file APIs and with `create_directory`.
  Also pass the policy through a runtime `CreatePolicy` parameter at
  `ResourceOpenMode.ResourceWriteCreate`; select between the directory
  operations from a runtime input, exercising
  both values with separate names. Capture the mode supplied to each host call
  that creates an entry, not only the resulting mode. If the filesystem
  supports default ACLs, repeat both private file and directory creation
  beneath a parent ACL that grants group or other access; otherwise mark that
  subcase skipped.
- expect: Both lanes create the private files with requested mode `0600` and
  the private directory with requested mode `0700`. The resulting modes are
  `0600`/`0700` under masks `0000` and `0022`, and `0400`/`0500` under
  `0277`. The file data is read back unchanged. Modes from `file_metadata`
  and the handle's `resourceMetadata` agree with the independent observation.
  The controls request `0666` for files and `0777` for directories; their
  resulting modes are respectively
  `0666`/`0777`, `0644`/`0755`, and `0400`/`0500` under those masks.
  With a supported default ACL, private entries still have no effective
  group or other permission. Do not pin whether a directory inherits
  set-group-ID.
- controls: `CreatePolicy.CreateNew` and `create_directory` are the
  unchanged creation controls. A final mode alone is insufficient: under
  `0277` it can match the private mode even when the create call requested a
  wider mode and changed it later.
- why: The private mode must be part of the call that first creates the entry;
  a post-creation correction leaves a window with broader access.

## surface/ffi-io/private-entry-creation-is-exclusive

- promise class: durable invariant.
- spec: `38 §1.3.1`, `38 §1.12`, and `33 §3.2.1`.
- given: Import `writeFile`, `readFile`, `file_metadata`, `create_directory`,
  `create_private_directory` and `create_symbolic_link` from
  `Capability.Filesystem.Authority`. Under `Cap FullAccess` and `[FS]`, in fresh
  roots, prepare a regular file with distinct bytes and mode, a directory,
  and a dangling link `dangling -> b"missing"` with `missing` absent. Create
  the link with `create_symbolic_link`. With valid parents and no path
  suffixes, separately attempt
  `writeFile` with `CreatePolicy.CreateNewPrivate` and
  `ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNewPrivate` at the
  occupied file, directory and dangling link. Also pass the policy through a
  runtime `CreatePolicy` parameter to each resource-open attempt. Call
  `create_private_directory` at the same entries. Run each dangling-link
  attempt under the default no-follow policy and under a grant declared with
  `FollowWithinScope`. Repeat the occupied file, directory and dangling-link
  controls with `CreatePolicy.CreateNew` and
  `create_directory`. Use separate free names as successful controls.
- expect: Every attempt on an occupied final entry returns `AlreadyExists`
  in that operation's result family. The resource-open callback is not
  entered. Existing file bytes and mode, directory contents, and dangling
  link text remain unchanged; the dangling target remains absent. The
  `AlreadyExists` result for a dangling final link is the same under both
  policies. Free-name controls succeed.
- controls: The absent target behind `dangling` makes a mistaken final-link
  follow observable as `NotFound`. Free-name controls rule out blanket
  refusal. The `CreatePolicy.CreateNew` and `create_directory` controls retain
  no-replacement behavior.
- why: Both private operations preserve the existing entry-creation
  semantics. They act on the final entry and do not follow or replace it.

## surface/ffi-io/private-entry-creation-keeps-authority-and-effect

- promise class: durable invariant.
- spec: `38 §1.3.1`, `62 §1`, and `36 §1.4`.
- given: For each `Auth` case, compare `create_private_directory` with
  `create_directory` using the same valid root and otherwise identical
  capabilities, paths and effect rows. At host dispatch, compare
  `CreatePolicy.CreateNewPrivate` with `CreatePolicy.CreateNew` for both
  file APIs, using identical authority and rights inputs. Include one set
  accepted by the existing operation and a refusal control for each required
  creation right removed. Compare `create_private_directory` with
  `create_directory` under the same accepted and refused rights sets. At
  source type-checking, attempt `writeFile` with each policy under
  `Cap ReadOnly`, alongside the `Cap FullAccess` positives. Also compare a
  private-directory call with `[FS]` in its row to an otherwise identical
  empty-row call.
- expect: Each private form has the same authority and rights acceptance
  boundary as its existing control; a denied call makes no backend create and
  leaves no entry. The private-directory call with full authority accepts
  with `[FS]` and refuses without it as an effect escape. The
  `CreatePolicy.CreateNewPrivate` value does not change the `writeFile`
  authority type or effect.
- controls: The existing creation operations are the positive and negative
  controls for their private counterparts. The `[FS]` call is the positive
  control for the empty-row refusal.
- why: Privacy changes the creation mode, not the caller's authority, rights
  or declared effect.

## Evidence boundary

These expectations follow the first-party frame
`docs/program/issues/RT-FS-CREATE-PRIVATE-ENTRY.md`, Steward assignment
`evt_53x99a63zn8m8`, Architect ruling `evt_1g5q0d1znkwxd`, and approved spec
`8091da0a63ed4eb48f44eff7dd11b4d597386c5e` (`evt_7xtht0h1n2nya`). No
external or `local/refs/` material was consulted. CV has not run runtime tests
or the official conformance runner for this seed.
