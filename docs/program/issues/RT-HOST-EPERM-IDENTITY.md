---
id: RT-HOST-EPERM-IDENTITY
title: "chmod on a file you do not own fails with EPERM, and Ken reports PermissionDenied, the same cause as an unreadable file, so every tool prints Permission denied where GNU prints Operation not permitted. Keep the two apart"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [SPEC-SYSTEM-IO-ERROR-TEXT, RT-FS-HOLD-WITHOUT-READ-OPEN]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils tools are also a search for weaknesses in the language or compiler. Stated as a divergence by SPEC-SYSTEM-IO-ERROR-TEXT and APP-COREUTILS-ERROR-TEXT-ADOPTION. Steward-framed 2026-12-22."
---

# EPERM and EACCES are different failures

## Objective

A program can tell "this operation is not allowed to you at all" (`EPERM`)
from "the file's permission bits refuse you" (`EACCES`), and a tool that uses
`Capability.System.ErrorText` prints GNU's reason for both.

## Fixed inputs (main `a4b085a37`)

- `io_error_identity_v1` (`crates/ken-host/src/effect_v1.rs:5515`) is the one
  mapping for the interpreter and for native code. It reads Rust's
  `ErrorKind`, and Rust gives `PermissionDenied` for both errnos.
- `IOError` (`crates/ken-elaborator/src/prelude.rs:1147`) already ends in
  `Other Int`, which carries an errno.
- `ErrorText` already maps errno 1 to `Operation not permitted`. No host
  failure can reach that row today.
- Spec 38 names the mapping once, for Process operations: "`PermissionDenied`
  for EACCES or EPERM" (line 1415). `conformance/surface/ffi-io/`
  `seed-spawn-plan-wait.md` says the same at lines 475 and 491.
- Spec 38 §1.8 (3): when a facility probe is refused by a policy's `EPERM`,
  the cause is `Unsupported`. That rule stands.
- On this host, as uid 1000, `chmod` on a file owned by root gives errno 1.
- Some errors named `PermissionDenied` are made by Ken with no errno, such as
  `ScopeEscape`. They are not part of this change.

The Steward read these sites and did not run a Ken program on them. First
reproduce the merge with one, in the interpreter and natively. If a fixed
input is false on the landed base, stop and report it.

## Deliverable

**AC-0, to the Architect before code:** the representation. The default is
`Other 1` for a raw errno of 1, with `PermissionDenied` kept for `EACCES` and
for errors that carry no errno. It adds no constructor. Report every place
that consumes `PermissionDenied` and can receive an `EPERM`. Retry advice does
not change: `error_transience` gives `Permanent` for both causes.

Then the mapping, spec 38, the spawn seed, and the sentences in spec 95 §3
that call the merge possible.

## Acceptance

- **AC-1.** `change_mode` on a file owned by another user gives the new cause,
  and opening an unreadable file gives `PermissionDenied`, in `ken run` and in
  a native build. A run as root is refused, not passed.
- **AC-2.** `io_error_text` of the first is `Operation not permitted`.
- **AC-3.** A facility probe refused with `EPERM` still gives `Unsupported`.
- **AC-4.** CI is green.
- **Mutation.** Removing the errno test reddens AC-1's first row and leaves
  its second green.

## Stop

- The change needs a new `IOError` constructor or a new host operation.
- A landed program needs `EPERM` and `EACCES` to arrive as the same cause.

`ENOSYS` arriving as `Unsupported` is out of scope: §1.8 defines `Unsupported`
as host inability, and that is what `ENOSYS` means.

Checks: 2 fired: the mapping has one definition, and both executors reify its
value. 3 fired: grepped `spec/`, `conformance/`, `catalog/` and `examples/`
for `EPERM`; spec 38, spec 95 and the spawn seed are the texts that state it.
