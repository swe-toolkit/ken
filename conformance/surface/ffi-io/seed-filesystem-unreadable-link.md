# Filesystem unreadable symlink text conformance

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.12.

## surface/ffi-io/filesystem-unreadable-link-text-refusal

- promise class: durable host-behavior invariant.
- spec: §1.12; ADR 0017 §4 step 4.
- given: On Linux, run as an ordinary user with `/proc` mounted and process 1
  owned by another user. Before testing, verify that `/proc/1/exe`,
  `/proc/1/cwd`, `/proc/1/root` and `/proc/1/ns/net` are symlinks whose text
  this user cannot read and that `readlink` reports `PermissionDenied` for
  each; if this precondition is absent, the fixture fails rather than silently
  skipping. Resolve relative FS paths under `/proc`. In both the interpreted
  and native lanes, and under both `NoFollow` and `FollowWithinScope`, read
  `1/exe`, read `1/cwd/ken-row-names-nothing`, and open that latter path for
  `ResourceMetadata`. Also import `read_link` from
  `Capability.Filesystem.Authority` and call it directly on each of `1/exe`,
  `1/cwd`, `1/root` and `1/ns/net`, without a suffix.
- expect: Each direct `read_link` returns `MkFileError` with
  `FileOperation.OpReadLink`, `Some` of the original operand, and
  `IOError.PermissionDenied`. The other reads and open also return
  `PermissionDenied`, not `CapabilityDenied` or `NotFound`. Under either
  policy, `file_metadata` on
  each of the four links still reports `FileKind.KSymlink`. A
  `ResourceMetadata` open of each link reports `FileKind.KSymlink` under
  `NoFollow` and `PermissionDenied` under `FollowWithinScope`.
- controls: `security/capabilities/i5-follow-within-scope-header-policy`
  retains the readable in-scope control: `NoFollow` denies it, while
  `FollowWithinScope` accepts it. The final-link metadata results above
  distinguish operations that do not read the link text.
- why: this pins the explicit unreadable-text result under both policies,
  without changing the separate final-entry metadata behavior.
- gap: the concrete fixture requires Linux `/proc` and an ordinary user whose
  process 1 belongs to another user; it is not a portable fixture for every
  host's access model.
