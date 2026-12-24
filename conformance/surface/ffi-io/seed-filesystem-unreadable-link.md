# Filesystem unreadable symlink text conformance

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.12.

## surface/ffi-io/filesystem-unreadable-link-text-refusal

- promise class: durable host-behavior invariant.
- spec: §1.12; ADR 0017 §4 step 4.
- given: On Linux, run as an ordinary user with `/proc` mounted and process 1
  owned by another user. Before testing, verify that `/proc/1/exe` and
  `/proc/1/cwd` are symlinks whose text cannot be read by this user and that
  `readlink` reports `PermissionDenied` for both; if this precondition is
  absent, the fixture fails rather than silently skipping. Resolve relative FS
  paths under `/proc`. In both the interpreted and native lanes, and under both
  `NoFollow` and `FollowWithinScope`, read `1/exe`, read
  `1/cwd/ken-row-names-nothing`, and open that latter path for
  `ResourceMetadata`.
- expect: Each listed read and open returns `PermissionDenied`, not
  `CapabilityDenied` or `NotFound`. Under either policy, `file_metadata` on
  `1/exe` still reports `FileKind.KSymlink`. A `ResourceMetadata` open of
  `1/exe` reports `FileKind.KSymlink` under `NoFollow` and `PermissionDenied`
  under `FollowWithinScope`.
- controls: `security/capabilities/i5-symlink-policy-pairs` retains the
  accessible-link control: `NoFollow` denies a link traversal and
  `FollowWithinScope` accepts an in-scope link. The final-link metadata
  results above distinguish operations that do not read the link text.
- why: this pins the explicit unreadable-text result under both policies,
  without changing the separate final-entry metadata behavior.
- gap: the concrete fixture requires Linux `/proc` and an ordinary user whose
  process 1 belongs to another user; it is not a portable fixture for every
  host's access model.
