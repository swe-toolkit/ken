# Filesystem link text

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.12.

Run the public host-behavior cases in the checked interpreter and a native
artifact on Linux, with `NoFollow` and `FollowWithinScope` grants rooted at
`R`. Import `read_link` from `Capability.Filesystem.Authority`. Compare
returned `Bytes` by octet and compare errors as `MkFileError` with
`FileOperation.OpReadLink`, `Some` of the original operand, and the named
`IOError` cause. A diagnostic or process exit status alone is not a verdict
for these cases. The effect-row case checks source without running it. The
rights case is at the host dispatcher, not a source program with a
fabricated capability.

## surface/ffi-io/filesystem-link-text-is-raw-and-not-followed

- promise class: durable host-behavior invariant.
- spec: §1.12 (`read_link`).
- given: Place a regular file `R/f` with contents `b"payload"`, directory
  `R/d`, and an outside file beside `R`. Under `R`, create these links and
  call `read_link` on each link name with no suffix.

  | Link name | Stored text and exact expected `Ok` payload |
  |---|---|
  | `file-link` | `b"f"` |
  | `directory-link` | `b"d"` |
  | `dangling-link` | `b"gone"`, with `R/gone` absent |
  | `relative-outside` | `b"../outside"` |
  | `absolute-link` | the exact absolute pathname bytes of the outside file |
  | `raw-link` | hex `66 0A FF`, in that order |

- expect: Each read returns `Ok` with the exact text shown, under either
  policy. No newline is stripped and no UTF-8 decoding or replacement is
  applied.
- controls: The file's contents differ from the link text. The dangling and
  escaping links distinguish text inspection from following the final link.
- why: the right to inspect an entry does not grant access to its target.

## surface/ffi-io/filesystem-link-text-obeys-intermediate-link-policy

- promise class: durable host-behavior invariant.
- spec: §1.12 (`read_link` and the policy for earlier components).
- given: Create the directory `R/real`, `R/alias -> real`, and
  `R/real/final -> text`, with `R/real/text` absent. Call `read_link` on
  `b"alias/final"` without a suffix under each policy.
- expect: `NoFollow` returns `Err` with `FileOperation.OpReadLink`,
  `Some b"alias/final"`, and `IOError.CapabilityDenied`; `FollowWithinScope`
  returns `Ok b"text"`.
- controls: `read_link` on `b"real/final"` returns `Ok b"text"` under both
  policies with the same fixture. The absent target makes following the
  final link observably wrong even when following `alias` is allowed.
- why: allowing an unsuffixed final-link read does not exempt an earlier
  symlink from the grant's policy.

## surface/ffi-io/filesystem-link-text-dotdot-search-precedes-scope-escape

- promise class: durable host-behavior invariant.
- spec: §1.12 (`read_link`, followed-link text).
- given: Use an ordinary user without permission bypass. Under searchable
  root `R`, create `R/blocked` owned by that user and symlink
  `R/alias -> b"blocked/../.."`. Keep the parent of `R` searchable and place
  `final -> b"outside"` there, outside the grant root. With the same
  `FollowWithinScope` grant rooted at `R`, call `read_link` on
  `b"alias/final"` twice. Between calls, change only `R/blocked`'s mode:
  `0000` for the first call, `0100` for the second. Keep the symlink text,
  root, operand, and all other permissions fixed.
- expect: With mode `0000`, the error cause is `IOError.PermissionDenied`.
  With mode `0100`, search permits the first `..`, and the next `..` that
  would leave `R` gives `IOError.CapabilityDenied`. Both errors retain
  `FileOperation.OpReadLink` and `Some b"alias/final"`.
- controls: The two calls differ only in search permission on the directory
  left by the first `..`; read permission is absent in both. If scope escape
  is checked first, mode `0000` can incorrectly return the same
  `CapabilityDenied` as mode `0100`. Without the scope check, the second call
  could incorrectly return `Ok b"outside"`. The existing
  `surface/ffi-io/filesystem-link-text-suffix-and-path-errors` case supplies
  the final-`/.` `PermissionDenied` comparison.
- why: A followed link's `..` is checked step by step: search permission on
  the directory it leaves is required before a later scope-escape refusal.

## surface/ffi-io/filesystem-link-text-is-complete-and-fresh

- promise class: durable host-behavior invariant.
- spec: §1.12 (`read_link`).
- given: Create `R/link` with text of exactly 4,095 octets: 4,094 ASCII `x`
  bytes followed by `y`. Failure to create this fixture is a failure, not a
  skip. After the first result has been observed, replace the link at the
  same name with a link whose text is `b"second"`. Confirm replacement
  completed before issuing the second read with the same grant.
- expect: The first result is `Ok` with all 4,095 octets in order, including
  the final `y`; the second is `Ok b"second"`. An error fails this readable
  fixture, and an `Ok` prefix is never a permitted substitute for complete
  text. This fixture length is not a language-wide maximum.
- controls: Count and compare all bytes to distinguish a 255-byte truncation
  from the required result; the second read distinguishes current text from
  a cached first result.
- why: one read returns the whole stored text, and a later read sees the
  entry at the name at that later read.

## surface/ffi-io/filesystem-link-text-suffix-and-path-errors

- promise class: durable host-behavior invariant.
- spec: §1.12 (`read_link` and the `/.` search rule).
- given: `f` is a regular file; `d` is a searchable directory; `missing`
  does not exist. Place `lf -> f`, `ld -> d` and `lg -> missing` in `R`.
  For the permission rows, use an ordinary user without a permission bypass:
  `R/search-only` belongs to that user with mode `0100`, and `R/closed`
  belongs to that user with mode `0400` and contains `link -> ../f`.
- measured: the full returned value for each operand under each policy.
- expect: Each cell is the cause of an `Err` with the operation and path
  specified above.

  | Operand | `NoFollow` | `FollowWithinScope` |
  |---|---|---|
  | `f`, `d`, `d/`, `d/.`, `.` | `InvalidInput` | `InvalidInput` |
  | `f/`, `f/.` | `NotDirectory` | `NotDirectory` |
  | `missing`, `missing/`, `missing/.` | `NotFound` | `NotFound` |
  | `ld/`, `ld/.` | `CapabilityDenied` | `InvalidInput` |
  | `lf/`, `lf/.` | `CapabilityDenied` | `NotDirectory` |
  | `lg/`, `lg/.` | `CapabilityDenied` | `NotFound` |
  | `search-only/.` | `InvalidInput` | `InvalidInput` |
  | `closed/link`, `closed/.` | `PermissionDenied` | `PermissionDenied` |

- controls: The unsuffixed `ld`, `lf` and `lg` return their text under both
  policies. `search-only/.` reaches the directory without read permission;
  reopening it for reading would incorrectly give `PermissionDenied`.
- why: a suffix is not ignored, and `/.` requires search, not read access.

## surface/ffi-io/filesystem-link-text-does-not-follow-a-sticky-directory-link

- promise class: durable host-behavior invariant.
- spec: §1.12 (`read_link`, sticky-directory owner check).
- given: Use a sticky world-writable directory `R/sticky` and a final link
  `R/sticky/link -> ../d`, where `R/d` is a searchable directory. Arrange
  ownership so that neither the directory owner nor the effective user
  owns the link. Use the same grant and fixture for each pair of operands.
- expect: `read_link` of `sticky/link` returns `Ok b"../d"` under either
  policy. `read_link` of `sticky/link/` returns `CapabilityDenied` under
  `NoFollow` and `PermissionDenied` under `FollowWithinScope`, with the
  original operand and `OpReadLink` in the error.
- why: reading the final entry does not follow it; with a suffix, the
  existing follow policy and its ownership check still apply.

## surface/ffi-io/filesystem-link-text-needs-metadata-not-read

- promise class: durable capability invariant.
- spec: §1.12 (`read_link` metadata right).
- given: At the host dispatcher, issue `FsReadLink` for the same readable
  final symlink under the same root and `AUTH_READ_ONLY` authority. Use grants
  holding `METADATA` alone, all available FS rights, and the same full set
  with only `METADATA` removed. Keep the grant's other fields fixed. Repeat
  under both symlink policies.
- expect: `METADATA` alone and the full set each yield the exact link bytes.
  The full set without `METADATA` gives a dispatch error with
  `FileErrorIdentityV1` naming `HostOpV1::FsReadLink` and the original path.
  Its cause is `FileErrorCauseV1::Capability` carrying
  `CapabilityDeniedV1::RightNotHeld`, with `operation` equal to
  `FsCapabilityOperationV1::ReadLink` and `held_rights` equal to the supplied
  mask without `METADATA`. The dispatcher does not call the backend for
  that request.
- controls: The `METADATA`-only grant has no `READ` and still succeeds. The
  full-set pair differs by one right, so unconditional admission and a
  mistaken requirement for `READ` are both distinguishable.
- gap: Restricted grant shapes are supplied at dispatch; the case does not
  claim that native source can mint them.

## surface/ffi-io/filesystem-link-text-requires-declared-fs-effect

- promise class: durable effect-tracking invariant.
- spec: §38.1.12 (`read_link`); §36.1.4 (`EFFECT-ESCAPE`).
- given: Check this client against the implemented catalog declaration of
  `read_link`, not a stub or an injected row annotation:

  ```ken
  import Capability.Filesystem.Authority (FS, read_link)

  proc link_text (cap : Cap ReadOnly) (path : Bytes)
      : FS ReadOnly (Result FileError Bytes)
      visits [FS] =
    read_link ReadOnly cap path
  ```

  Check a second client in the same environment, removing only `FS` from
  the declared row (`visits []`). Keep the procedure, imports, arguments,
  result type and body identical.
- expect: The `[FS]` client accepts. The `[]` client rejects statically with
  `EFFECT-ESCAPE` naming `FS`, with the call to `read_link` as its witness.
  An import, type, or authority error is not the expected rejection.
- why: if the call's `FS` row is dropped from inference while its type is
  preserved, the empty-row client wrongly accepts. The pair pins the row
  of the actual imported operation, not merely a caller's chosen annotation.
- gap: this case checks the static boundary, not execution or host rights.

## Provenance and evidence boundary

These structured expectations derive from §1.12 and the settled ruling
`evt_720ca3t28jx3g`; no reference implementations were consulted. No build,
runtime execution, or official conformance execution is claimed.
