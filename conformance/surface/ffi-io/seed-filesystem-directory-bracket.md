# Filesystem directory capability bracket

Format: `../../README.md`.
Spec: Chapter 38 §§1.3.1, 1.12, and 1.14.3; Chapter 62 §§2.2, 3.3,
and 4; ADR 0017 §6.
Exact draft Spec tip: `a2c234b0f21a67115eb68b49f4030c8ed9b7d25c`.
Architect ruling: `evt_qw0xgqc6zagb`.
Steward consistency ruling: `evt_32qez0e4jnt5c`.
Spec-author handoff: `evt_1ytrvm9rr75wd`.
Spec-leader handoff: `evt_18bfb1bj6481j`.

These are authored acceptance expectations, not execution evidence. Run the
behavioral cases in both the checked interpreter and native lane when those
paths are available. No tests, builds, CI, or landing are claimed. This seed
uses only first-party Ken Spec and the cited rulings; no external references or
`local/refs` were consulted.

## Shared fixture

Use real outer capabilities and real filesystem operations. The harness may
manage grants and filesystem entries, but it does not construct a `Cap` in Ken
source. Keep a positive control for each refusal, and distinguish a failure to
open the directory from a failure inside the body. Unless a case says
otherwise, the outer capability has the metadata right needed to open the
folder and the operation rights used by that case. The child has the same
authority index and every outer right except EXECUTE, is rooted at the opened
directory, uses `NoFollow`, and has no Net
grant or resolver.

### surface/ffi-io/directory-bracket-refuses-links-below-its-root

- promise class: durable invariant.
- spec: §1.14.3; §3.3.
- given: Under a `FollowWithinScope` outer capability, create a directory
  `root/held`, a second directory `root/target`, a file with unique bytes in
  `root/target`, and a link `root/held/link` to `../target`. Open `held` with
  `withCapabilityAt`. In the body, read `link/file` through the child. Compare
  with reading `held/link/file` through the outer capability.
- measured: the public file-operation results and whether the filesystem read
  was admitted.
- expect: The child operation is refused with `CapabilityDenied` before the
  target is read. The outer-capability control follows the in-root link and
  returns the unique bytes.
- controls: The link target is inside the outer root and the outer control
  succeeds, so the refusal is caused by the child's `NoFollow` policy rather
  than a missing target or a scope escape.
- why: The bracket fixes the child's link policy to `NoFollow`, regardless of
  the outer policy.

### surface/ffi-io/directory-bracket-retains-open-directory-after-rename

- promise class: durable invariant.
- spec: §1.14.3; §3.3.
- given: Create `root/held/file` with bytes `b"opened"` and a distinct
  `root/target/file` with bytes `b"replacement"`. Enter
  `withCapabilityAt cap "held"`; after the body is entered, use a host-side
  fixture action to rename `held` and create `root/held -> target`. Read
  `file` and inspect `.` through the child. The outer control resolves
  `held/file` after the rename under `FollowWithinScope`.
- measured: the child and outer operation results, and the fixture's two
  distinct file contents.
- expect: The child reads `b"opened"` from the directory it opened and still
  describes that directory through `.`. The outer path lookup reads
  `b"replacement"` from the replacement at the old name.
- controls: The distinct contents make path re-resolution observable; a
  successful open before the rename alone is not evidence of stable identity.
- why: The root is the opened directory, not the name used to reach it.

### surface/ffi-io/directory-bracket-opening-forms-differ-on-a-final-link

- promise class: durable invariant.
- spec: §1.14.3.
- given: Create a directory `target`, a file beneath it, and a final link
  `alias -> target`. With the same `FollowWithinScope` outer capability and
  body, call `withCapabilityAt cap "alias"` and
  `withEntryCapabilityAt cap "alias"` in separate runs. Also call both forms
  on `target` and on a regular file.
- measured: each outer bracket result and whether its body is entered.
- expect: `withCapabilityAt` follows the final link under the outer policy and
  enters the body at `target`. `withEntryCapabilityAt` returns
  `NotDirectory` for the final link and does not enter the body. Both forms
  open `target`; both refuse the regular file with `NotDirectory`.
- controls: The direct-directory calls keep the capability and body fixed and
  distinguish the link-specific refusal from a broken opener.
- why: The two opening forms differ only in whether they follow the final
  entry; both require a directory.

### surface/ffi-io/directory-bracket-preserves-each-held-right

- promise class: durable invariant.
- spec: §1.14.3; §1.12.
- given: For every distinct filesystem right required by a current Chapter 38
  operation, create paired outer capabilities that differ only in that right.
  Include at least `READ` via `readFile`, `WRITE` via `writeFile`, `CREATE` via
  `create_symbolic_link`, `ENUMERATE` via `withDirectory`, `CHANGE_MODE` via
  `change_mode`, and `CHANGE_OWNER` via `change_owner`; add a separate pair
  for every other distinct operation right in the current FS contracts. Call
  `file_metadata .` through each opened child to exercise retained Metadata.
  `EXECUTE` is isolated in the next case. Keep
  `ReadOnly` or `FullAccess` as required by the operation, and retain the metadata
  right needed to open. Invoke the operation on the same entry through the
  outer capability and through a child opened by `withCapabilityAt`; use
  `held/name` outside and `name` inside. Separately remove metadata while
  retaining the other opening inputs.
- measured: the bracket-opening result, body-entry observation, operation
  result, and backend admission.
- expect: With the operation's required right present, parent and child
  operations reach the same entry and have the same specified outcome.
  Removing only that right gives the operation's specified refusal through
  both. Removing metadata refuses the bracket itself and skips the body.
- controls: Exercise each distinct operation right separately; an all-rights
  success does not show that any individual right is retained or removed
  correctly. Choose host-permitted inputs for each positive control so an OS
  refusal does not stand in for the missing-right boundary. The metadata-right
  pair is separate from the child-operation pairs.
- why: The child preserves every right held by the outer capability except
  EXECUTE.

### surface/ffi-io/directory-bracket-removes-execute-and-net

- promise class: durable authority invariant.
- spec: §1.14.3; §1.11.2; §1.13; §3.3.
- given: Use an outer capability with EXECUTE and a Net grant. In one run,
  call the specified child-process operation through the outer capability and
  through a directory-bracket child. In a separate run, make the same pair
  with a socket operation and the Net grant. Record child starts and socket
  admissions.
- measured: the operation results and the host admission observations.
- expect: The outer-capability controls reach their operation. Through the
  child, the process operation returns
  `Err (ResourceHostIO IOError.CapabilityDenied)` and starts no child. The
  socket operation is refused with the same specified capability-denial cause
  and is not admitted.
- controls: The live outer capability with the same operation is the positive
  control for each child refusal.
- why: The child has neither EXECUTE nor a Net grant.

### surface/ffi-io/directory-bracket-revokes-returned-capability-after-slot-reuse

- promise class: durable invariant.
- spec: §1.14.3; §4.
- given: Open `first` with `withCapabilityAt`; inside the body, prove a read
  succeeds and return or retain a copy of the child capability. After the
  bracket ends, open `second` in a new bracket and keep its child live, then
  use the retained first child and the live second child on distinct marker
  files. The fixture must arrange for the second bracket to reuse the released
  resource slot.
- measured: the two operation results and the contents observed through the
  live second child.
- expect: The retained first child fails with `Revoked` in the applicable
  error family. The second child reads only the second marker; it is live and
  cannot make the old capability denote the new directory.
- controls: A read through the first child inside its body succeeds. A read
  through the second child after slot reuse succeeds and returns its own
  distinct marker.
- why: Leaving the bracket revokes every copy of its child, independent of
  resource-slot reuse.

### surface/ffi-io/directory-bracket-root-is-not-a-path-name

- promise class: durable invariant.
- spec: §1.14.3; §1.12.
- given: With an outer capability rooted at `root`, open `sub` with
  `withCapabilityAt`. Inside the body, use `.`, `..`, and an absolute path
  naming an existing file elsewhere beneath `root`. In separate runs, open
  `.` as the bracket operand and inspect `.` in the body.
- measured: the bracket result and the public path-operation results.
- expect: Opening `.` names the same directory and a body operation on `.`
  succeeds. In the `sub` bracket, `..` and the absolute path return the
  specified `CapabilityDenied` result, even though the outer capability could
  reach `root`.
- controls: The outer capability reads the file using its own root-relative
  path. This distinguishes the child's root from the caller's wider root.
- why: `.` names the opened directory; `..` and absolute names cannot escape
  the child's root.

### surface/ffi-io/directory-bracket-opens-mode-zero-folder

- promise class: durable invariant.
- spec: §1.14.3; §1.12.
- given: As an unprivileged owner, create `root/locked` with mode 000 and a
  child file. Retain an outer capability with the authority and rights required
  by `change_mode`, plus the metadata right. Open `locked` with
  `withCapabilityAt`; inside the body call
  `change_mode . 0700` and then read the child file.
- measured: the open and mode-change results, the child read, and the final
  mode observed through an independent host observation.
- expect: The bracket opens without read or search permission on `locked`.
  `change_mode . 0700` succeeds through the child, the read returns the
  fixture bytes, and the final mode is 0700.
- controls: The inaccessible mode-000 directory makes a mistaken read/search
  precondition fail at opening. The distinct child bytes show that restoring
  the mode made the later lookup succeed.
- why: Opening requires metadata, not permission to read or search the
  directory being opened; `.` names the held root for `change_mode`.

### surface/ffi-io/nested-directory-brackets-use-relative-roots

- promise class: durable invariant.
- spec: §1.14.3; §3.3.
- given: Open `parent` under an outer capability. In its body, open `sub`
  with `withCapabilityAt` using the path `sub`, relative to the outer child.
  Inside the nested body read `file`; after it exits, read `sub/file` through
  the still-live outer child. Also retain a copy of the inner child and try it
  after the nested bracket exits.
- measured: both successful read results, the late inner-child result, and
  whether the outer body remains usable.
- expect: The nested child reads `parent/sub/file`; the outer child can still
  read `sub/file` after the inner bracket exits; the retained inner child
  fails with `Revoked` in the applicable error family.
- controls: Distinct marker contents in `parent/file` and `parent/sub/file`
  show which root each relative path uses. The outer read after the nested
  bracket proves that closing the inner child does not revoke its parent.
- why: Each bracket resolves from its held directory and closes only its own
  child identity.

## Capability-producer boundary

`withCapabilityAt` and `withEntryCapabilityAt` are the only source-visible
operations that give a user callback an attenuated child capability. They do
not expose a `Cap` constructor or the raw `attenuate` and `revoke` management
operations. The structural environment expectation is in
`surface/modules/seed-modules.md`; the existing capability-surface cases are
reconciled there and in `security/capabilities/seed-capabilities.md`.
