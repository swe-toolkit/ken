# Filesystem names under a declared `/`

Format: `../../README.md`.
Spec: `38 §1.12.1`, `33 §3.2.1`, and ADR 0017 §4.
Rulings: `evt_6ymmxxdm252yv`, seed-5 clarification `evt_692rj6fas4ee7`,
and seed-7 correction `evt_3jtnpr30jrzkg`.

These are authored contract expectations, not execution evidence. Run
source-level behavior in both the checked interpreter and native lane on Linux
when those paths are available. Use a fresh test-owned directory tree `T` and
an unprivileged user. Use `FS FullAccess` with the root and symlink policy
stated in each case. Fixture changes stay inside `T`; `/` itself is only
read. The proc-link case uses only the process's standard input and output
descriptors. Each case observes public results and resulting filesystem
state; a refusal is not established by process status alone. Each `FileError`
row checks the operation, original operand, and cause.

## surface/ffi-io/filesystem-whole-system-operand-forms

- promise class: durable host-behavior invariant.
- spec: `38 §1.12.1`, `33 §3.2.1`.
- given: Put the start folder at `T/start` and provide distinct marker files
  for the start folder, its parent, and an absolute path elsewhere under `T`.
  Use `FollowWithinScope` for its link input. Use the frame's six
  fixed-input operands with its `D` fixture: `etc/hostname`,
  `/etc/hostname`, `here.txt`, `D/here.txt`, `/D/here.txt`, and the link in
  `D` to `/etc/hostname` (read by its whole name). Then also read `../f`, `/`,
  `//etc/hostname`, and `/..`. Compare the six fixed inputs with native
  `cat` from the same start folder; do not use the pre-change measurements as
  expected results. Repeat with each declared root spelling `/`, `//`, and
  `/.`. For AC-3, give the grant every operation-specific right and use the
  process grant already required for program startup. Exercise
  one path operand for each filesystem operation family named in the frame:
  reading, writing, making, removing, renaming, linking, mode changes, time
  changes, owner changes, and listing. Across those rows, use absolute,
  start-relative, and `..`-relative operands that all resolve within `T`.
  Separately start a test-owned program by an absolute and a relative name;
  those names retain the system's existing lookup rules.
  Record each selected object and resulting operation outcome.
- expect: Each root spelling selects whole-system name rules. Every input
  agrees with the corresponding native operation from the same start folder.
  Absolute paths start at `/`; other names, including `../f`, start at the
  held start folder. `//etc/hostname` agrees with `/etc/hostname`. `/` and
  `/..` name `/`; reading either as file bytes returns `IsDirectory`. Each
  AC-3 operation acts on the object selected by its operand, with no
  `CapabilityDenied` caused solely by the spelling.
- controls: Give the start folder and its parent different marker bytes, and
  place an absolute-path decoy outside the start folder but inside `T`; this
  distinguishes the three starting locations. Every changed-path operation
  has a direct host-operation control on a fresh twin, and all mutations are
  confined to `T`.
- why: A declared root of `/` changes the origin of name resolution, not the
  operation's established right, suffix, link-policy, or host-error rules.

## surface/ffi-io/filesystem-smaller-root-keeps-name-boundary

- promise class: durable authority invariant.
- spec: `38 §1.12.1`, `33 §3.2.1`.
- given: Create a smaller root `T/root`, an outside marker elsewhere in `T`,
  and an in-root marker. Use `FollowWithinScope` for the link rows. In
  separate runs, use the smaller declared root and an omitted root whose
  start folder is `T/root`. Try the outside absolute
  operand, an in-root link with absolute text naming the outside marker, a
  `..` operand that leaves the root, and a link whose text uses `..` to leave
  it. Pair each with a same-operation run under declared `/`. Record each
  public `FileError` and the host-side path-opening trace.
- expect: Each smaller-root and omitted-root escape returns a `FileError`
  with the expected operation and original operand, and cause
  `IOError.CapabilityDenied`; the trace never opens the outside marker.
  Under `/`, the absolute operand, absolute link text, and `..` path reach
  the existing targets as in the native controls.
- controls: The in-root relative marker succeeds in both root modes. The
  `/` runs use the same fixtures and distinguish the path policy from missing
  entries or denied operation rights.
- why: Roots other than a declared `/`, including an omitted root, keep the
  existing confinement rules.

## surface/ffi-io/filesystem-whole-system-link-chain

- promise class: durable host-behavior invariant.
- spec: `38 §1.12.1`.
- given: Under root `/` with `FollowWithinScope`, create a unique final file
  under `T`. Create a relative link in the start folder whose text reaches a
  second link by `..`; make the second link's text an absolute path that
  itself contains `..` and reaches the final file. Read through the first
  link. Also read the final file by its absolute name.
- expect: Both reads return the final file's exact marker bytes. The link
  walk follows the relative and absolute texts and evaluates `..` at the
  directory where the walk stands.
- controls: The direct absolute read succeeds, and the intermediate link's
  text differs from the final file's contents. Replacing either link text
  with a missing target makes the corresponding read refuse rather than
  return the marker.
- why: Absolute and relative link texts share the root rule while preserving
  the link policy and component-by-component walk.

## surface/ffi-io/filesystem-start-folder-survives-rename

- promise class: durable host-behavior invariant.
- spec: `38 §1.12.1`.
- given: Start a program in `T/old-parent/start`, with distinct files in the
  start folder, old parent, and `T/new-parent`. After the program has started,
  use a fixture action to rename the start folder into `T/new-parent/moved`.
  Then read the start-relative marker and `../parent-marker` through the
  program's capability.
- expect: The relative read returns the original start-folder marker. The
  `..` read resolves from the moved directory's current parent and returns
  the new-parent marker.
- controls: The old-parent marker has different bytes, and a new directory
  created at the old name contains a third marker. Neither substitutes for
  the held start folder or its current parent.
- why: The start folder is the opened directory, not the name used to reach
  it; `..` follows the directory's current parent.

## surface/ffi-io/filesystem-start-folder-search-permission

- promise class: durable host-behavior invariant.
- spec: `38 §1.12.1`; existing smaller-root behavior in `38 §1.12`.
- given: Start with a searchable, test-owned `T/start` under declared `/`,
  containing a marker file. First describe the start folder with
  `file_metadata .`, list it with `read_directory .`, and read file bytes
  through `.`, `./`, `./.`, and the empty operand. Then change the start
  folder's mode to `000` through `.`, and repeat those four reads. Also try
  `file_metadata .`, `read_directory .`, `change_mode . 0700`, read `/` as
  file bytes, and read an absolute marker in a different directory under
  `T` whose path does not pass through `T/start`. In a separate run, open a
  smaller root while searchable, change its mode to `000` through the held
  capability, then describe `.` with `file_metadata`. Restore modes through
  a retained host
  handle before fixture cleanup, even on failure.
- expect: `file_metadata .` initially describes the start folder,
  `read_directory .` returns an entry for its marker, and
  `change_mode . 000` succeeds.
  Before search is removed, each start-folder read returns
  `IOError.IsDirectory`. Afterward, all four reads, `file_metadata .`, and
  `read_directory .` return `IOError.PermissionDenied`; `change_mode . 0700`
  also returns `PermissionDenied`. Reading `/` returns `IsDirectory`. The
  absolute marker read succeeds. Under the smaller root, `file_metadata .`
  succeeds and describes the held root.
- controls: The before/after calls use identical operands and differ only in
  start-folder search permission. The absolute path does not traverse that
  folder; `/` requires no lookup; the smaller-root control distinguishes the
  held grant root from the whole-system start folder.
- why: Under `/`, `.`, `./`, `./.`, and the empty operand need search
  permission on the start folder. Under a smaller root, `.` describes the
  already-held root. Reading a directory as file bytes remains `IsDirectory`
  when lookup is permitted.

## surface/ffi-io/filesystem-whole-system-nofollow

- promise class: durable host-behavior invariant.
- spec: `38 §1.12.1`, `62 §1`.
- given: Under root `/`, create an absolute-path marker and an absolute-path
  symlink to it. Run once with `NoFollow` and once with
  `FollowWithinScope`, using the same marker, path, rights, and capability
  root.
- expect: Reading the marker by its absolute name succeeds under both
  policies. Reading through the absolute link returns
  `IOError.CapabilityDenied` under `NoFollow` and the marker bytes under
  `FollowWithinScope`.
- controls: The direct marker read is the positive control for the no-follow
  refusal. The link target exists and is within the filesystem, so missing
  entry or scope escape does not explain the result.
- why: Whole-system name resolution does not weaken the grant's link policy.

## surface/ffi-io/filesystem-proc-stream-links-under-root

- promise class: normative compatibility vector for the Linux reference host.
- spec: `38 §1.12`, `§1.7.1`, `§1.12.1`, and `§1.18`.
- given: Under root `/`, `FS FullAccess`, and `FollowWithinScope`, run two
  fixtures. In the regular-file fixture, attach distinct one-byte regular
  files as stdin and stdout, opened without `O_APPEND`; fd 0 is readable and
  fd 1 writable. Retain host handles and unlink both names before the program
  opens `/dev/stdin` and `/dev/stdout`. Use `read_link` on `/proc/self/fd/0`
  and `/proc/self/fd/1`,
  then try `readFile` at each returned text. Use a live one-byte
  `BufferHandle`, a valid one-byte `BufferWindow`, and a span minted from that
  handle in each fixture. In separate `withResource` brackets, use
  `ResourceOpenMode.ResourceRead` and a positive one-byte
  `readAt` at offset 0 for `/dev/stdin`; inspect its returned span with
  `spanBytes`. Use `ResourceOpenMode.ResourceWriteExisting` and a one-byte
  span for `writeAt` at offset 0 on `/dev/stdout`. In the pipe fixture,
  attach pipes to stdin and stdout. Queue one byte on stdin while keeping its
  writer open. Keep stdout's reader open with an empty pipe, and retain a
  duplicate stdin-pipe reader in the harness. In separate `withResource`
  brackets, open the same paths with the same modes; query stdin's
  `resourceMetadata`, then make positive one-byte `readAt` and `writeAt`
  requests at offset 0. Record each acquisition outcome, body-entry marker,
  and transfer result separately.
- measured: For the regular-file fixture, observe both `read_link` results,
  the follow-up `readFile` results, the returned span bytes, both acquisition
  outcomes, body-entry markers, transfers, and retained host handles' contents.
  For the pipe fixture, observe both bracket acquisitions, stdin metadata,
  both transfer results, and use nonblocking reads to check whether stdin's
  queued byte remains and stdout's reader receives a byte.
- expect: In the regular-file fixture, both `withResource` bodies are entered.
  Both `read_link` results end in ` (deleted)`. For each returned text,
  `readFile` returns `Err` with `MkFileError` fields `FileOperation.OpReadFile`,
  `Some text`, and `IOError.NotFound`. `readAt` returns
  `Ok (ReadProgress.ReadSome span 1)`, and `spanBytes` returns `Ok` with the
  stdin marker. `writeAt` returns `Ok (WriteProgress.Wrote 1)`; the retained
  output handle sees the replacement byte. The proc-link operations succeed
  although their link texts name no live pathname.
  In the pipe fixture, both acquisitions succeed and stdin metadata is
  `FileKind.KFifo`. `readAt` and `writeAt` each return
  `Err (ResourceError.ResourceHostIO (IOError.Other 29))`. The queued stdin
  byte remains queued, and stdout receives no byte.
- controls: The detached regular files have distinct one-byte contents, and
  the output replacement differs from its initial byte. The queued stdin byte
  and live stdout reader distinguish positioned-transfer errors from EOF,
  broken pipe, or a successful sequential transfer.
- why: The host follows a proc link to its held descriptor instead of
  interpreting the link text as a pathname. These are positioned transfers;
  this case does not claim sequential pipe I/O by path.

## surface/ffi-io/filesystem-whole-system-without-held-start-folder

- promise class: durable host-behavior invariant.
- spec: `38 §1.12.1`.
- given: Arrange for an unprivileged program to start with current directory
  `T/start` at mode `000`, so on Linux the host's attempt to hold that folder
  fails with `PermissionDenied`. Use a declared root `/`, with a readable
  absolute marker elsewhere under `T` and a relative marker in `T/start`.
  Capture the host error from the start-folder hold attempt.
- expect: The program starts. Reading the absolute marker succeeds. Reading
  the relative marker returns the error from the failed start-folder hold
  attempt.
- controls: Run the same program with a searchable start folder: both the
  absolute and relative markers then succeed. Keep the root and file contents
  fixed between the two runs.
- why: Failure to hold the start folder is stored for names that need it; it
  does not disable absolute names or prevent program startup.

## surface/ffi-io/directory-bracket-on-whole-system-root-stays-scoped

- promise class: durable authority invariant.
- spec: `38 §1.12.1`, §1.14.3, `62 §3.3`.
- given: Under a declared `/` capability, enter `withCapabilityAt` at `/`.
  In the parent, read a test-owned absolute marker and a parent-relative
  marker. In the bracket body, read the same absolute marker and try `..`
  from the child root; also read a child-root-relative marker.
- expect: The parent reads both markers. In the child, the absolute name and
  escaping `..` return `IOError.CapabilityDenied`; the child-root-relative
  marker succeeds.
- controls: The same absolute marker succeeds through the parent capability,
  and the child-relative read confirms the bracket body was entered and its
  root is usable.
- why: A bracket child always follows its own root's rules, even when the
  opened directory is `/`.

## Provenance and evidence boundary

These expectations are grounded in the assigned first-party Spec, the
Architect's ruling and seed-5 clarification, the frame, and existing
first-party filesystem seeds. No external or `local/refs/` material was
consulted. No tests, builds, runtime execution, CI, or official
conformance-runner result is claimed.
