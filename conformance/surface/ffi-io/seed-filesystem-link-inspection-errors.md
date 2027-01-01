# Filesystem symlink inspection-error conformance

SPEC-LINK-READ-ERROR.

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.12; ADR 0017 §4 step 4.

`seed-filesystem-unreadable-link.md` covers `PermissionDenied` under both
policies and retains the final-entry metadata controls. The cases here add
non-permission error observations for both intermediate link inspection and
reading the final link itself.

Run each case with an `FS FullAccess` rooted at `R`, in the
checked interpreter and a native artifact. Run the policy cases under both
`NoFollow` and `FollowWithinScope`. Observe the returned `FileError` value,
not only the process exit status.

## surface/ffi-io/filesystem-link-inspection-error-propagates

- promise class: durable host-behavior invariant.
- spec: §1.12; ADR 0017 §4 step 4.
- given: Create `R/target/item` with contents `b"payload"` and a directory
  `R/sticky` with mode `01777`, owned by a user other than the effective user.
  Place `R/sticky/link -> ../target` there, owned by a third user who is
  neither the directory owner nor the effective user. Read
  `sticky/link/item`. For each lane and policy, inject `EIO` (Linux errno 5)
  at the host inspection of `link` that determines its type and owner, before
  those fields can be determined. Require the fixture to record that this
  exact inspection received the injected error.
- measured: the injected host error and the returned `FileError`, including
  its operation, path and `IOError` cause.
- expect: Each result is `Err` with a `MkFileError` whose operation is
  `FileOperation.OpReadFile` and cause is `IOError.Other 5`. The cause is not
  `PermissionDenied`, `CapabilityDenied` or `NotFound`.
- claimed: a non-permission error that prevents the host from identifying an
  intermediate symlink or reading its owner is surfaced as `IOError.Other 5`
  under either policy.
- controls: With injection disabled, the same path returns
  `CapabilityDenied` under `NoFollow` and `PermissionDenied` under
  `FollowWithinScope`. The direct target read succeeds. The existing
  `security/capabilities/i5-sticky-world-writable-link-owner` case supplies
  the owner-matched successful-follow control.
- gap: This pins `EIO` at component type/owner inspection. It does not
  enumerate other inspection errors or assert a particular host syscall
  implementation.
- why: neither symlink policy may replace an inspection error with its normal
  policy result.

## surface/ffi-io/filesystem-missing-entry-and-link-text-enoent

- promise class: durable host-behavior invariant.
- spec: §1.12; ADR 0017 §4 step 4.
- given: Create `R/target/item` with contents `b"payload"` and a symlink
  `R/link -> target`. In a separate run, read `missing/item` with no injected
  error. In another run, read `link/item` and inject `ENOENT` at the host's
  link-text read, after the fixture records that the component inspection
  identified `link` as a symlink. Run both cases in each lane and under both
  policies.
- measured: the returned `FileError` values and a fixture record that the
  missing path does not reach the link-text injector, while the second case
  reaches it after identifying `link` as a symlink.
- expect: The missing entry and the injected link-text failure each return
  `Err` with a `MkFileError` whose operation is `FileOperation.OpReadFile`
  and cause is `IOError.NotFound`. The two public error identities are the
  same; the fixture records must distinguish their failure sites. The
  injected error must not be replaced by `CapabilityDenied` under either
  policy.
- claimed: an `ENOENT` returned while reading the text of an already
  identified link is propagated as `NotFound`, and the fixture distinguishes
  that failure site from an ordinary missing-entry observation.
- controls: With injection disabled, `link/item` returns `CapabilityDenied`
  under `NoFollow` and `Ok b"payload"` under `FollowWithinScope`.
- gap: The fixture fault-injects the link-text read; it does not claim that a
  filesystem race can reliably produce this sequence on an ordinary host.
- why: both cases have the same specified `ENOENT` identity, so the fault-site
  witness, not a different public result, establishes that the known-link
  boundary was exercised.

## surface/ffi-io/filesystem-final-link-text-error-propagates

- promise class: durable host-behavior invariant.
- spec: §1.12 (`read_link`).
- given: Create `R/link` with text `b"gone"`, where `R/gone` is absent.
  Call `read_link` on `b"link"` without a suffix. Inject `EIO` or `ENOENT`
  in separate runs at the host read of the final entry's link text. The
  fixture records that the error was injected in this final read, not in
  parent resolution or component type/owner inspection.
- measured: the final-read witness and the typed public result, including
  its operation, original operand and cause.
- expect: `Err` with `MkFileError FileOperation.OpReadLink (Some b"link")`
  carrying `IOError.Other 5` for `EIO` or `IOError.NotFound` for `ENOENT`.
  No prefix is returned and no policy denial replaces the injected error.
- controls: With injection disabled, the same link returns `Ok b"gone"`
  under either policy. Without injection, `read_link` of the missing name
  gives `NotFound` but does not reach this final-link fault witness on `link`.
- why: the typed operation and fault witness distinguish this operation
  from an error during resolution of an intermediate link.

## Provenance and evidence boundary

The expectations derive from §1.12, ADR 0017 §4 step 4, and the existing
unreadable-link seed. No reference implementations were consulted. These are
authored structured expectations; no test, build or official
conformance-runner execution is claimed.
